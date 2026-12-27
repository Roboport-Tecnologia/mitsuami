//! Menus: each window's menu bar (an `HMENU`), and the pop-up menus of
//! context menus and menu buttons (`TrackPopupMenuEx`).
//!
//! Items get command ids of our own, counted from 1 in each menu built:
//! `WM_COMMAND` carries only 16 bits, and the core's ids may be larger.

use std::collections::HashMap;
use std::rc::Rc;

use mitsuami_core::services::{MenuBarData, MenuCheck, MenuData, MenuEntry, MenuItemData, MenuOnOpen, Shortcut};
use mitsuami_core::{Key, NodeId, UiEvent};
use windows_core::PCWSTR;

use crate::bindings as w;
use crate::registry::Shared;
use crate::runtime::wide;

/// The app's menus, each window's own, and what each window shows.
#[derive(Default)]
pub(crate) struct Menus {
    pub app: MenuBarData,
    pub own: HashMap<NodeId, MenuBarData>,
    pub activate: Option<Rc<dyn Fn(u32)>>,
    pub bars: HashMap<NodeId, Bar>,
}

/// A window's menu bar: the menus shown, the items' ids by command, and
/// their shortcuts.
pub(crate) struct Bar {
    pub hmenu: isize,
    pub data: MenuBarData,
    pub commands: Vec<u32>,
}

/// A node's pop-up menu: its entries, or how to build them as it opens.
#[derive(Clone, Default)]
pub(crate) struct Popup {
    pub entries: Vec<MenuEntry>,
    pub on_open: Option<MenuOnOpen>,
}

/// Installs the app's menus (`None`) or a window's own, and shows them.
pub(crate) fn set(shared: &Shared, window: Option<NodeId>, data: &MenuBarData, activate: Rc<dyn Fn(u32)>) {
    {
        let mut menus = shared.menus.borrow_mut();
        menus.activate = Some(activate);
        match window {
            None => menus.app = data.clone(),
            Some(window) if data.menus.is_empty() => _ = menus.own.remove(&window),
            Some(window) => _ = menus.own.insert(window, data.clone()),
        }
    }
    let windows: Vec<NodeId> = shared.windows.borrow().keys().copied().collect();
    for id in windows {
        if window.is_none_or(|w| w == id) {
            refresh(shared, id);
        }
    }
}

/// Shows a window's menus: in place when only states changed, so an open
/// menu stays open; else a new menu bar. The window grows to keep its
/// content's size, which a menu bar takes from.
pub(crate) fn refresh(shared: &Shared, id: NodeId) {
    let Some(info) = shared.window(id) else { return };
    let hwnd = info.hwnd as w::HWND;
    let data = {
        let menus = shared.menus.borrow();
        menus.app.for_window(menus.own.get(&id), info.modal.get())
    };
    let mut menus = shared.menus.borrow_mut();
    if let Some(bar) = menus.bars.get_mut(&id)
        && bar.data.same_structure(&data)
    {
        update_states(bar.hmenu as w::HMENU, &data.menus);
        bar.data = data;
        unsafe { _ = w::DrawMenuBar(hwnd) };
        return;
    }
    let old = menus.bars.remove(&id);
    let mut commands = Vec::new();
    let hmenu = if data.menus.is_empty() {
        std::ptr::null_mut()
    } else {
        let bar = unsafe { w::CreateMenu() };
        for menu in &data.menus {
            let popup = build(&menu.entries, &mut commands);
            append_submenu(bar, popup, &menu.title);
        }
        bar
    };
    // In full screen the bar waits for the window to come back.
    if info.full_screen.get() {
        let stored = info.menu.replace(hmenu as isize);
        if stored != 0 && old.as_ref().is_none_or(|o| o.hmenu != stored) {
            unsafe { _ = w::DestroyMenu(stored as w::HMENU) };
        }
    } else {
        unsafe { _ = w::SetMenu(hwnd, hmenu) };
    }
    if let Some(old) = old
        && old.hmenu != 0
    {
        unsafe { _ = w::DestroyMenu(old.hmenu as w::HMENU) };
    }
    if !hmenu.is_null() {
        menus.bars.insert(id, Bar { hmenu: hmenu as isize, data, commands });
    }
    drop(menus);
    // The content keeps the size the core gave it.
    if let Some(size) = info.requested.get().or(info.reported.get())
        && !info.full_screen.get()
    {
        crate::backend::resize_window(shared, id, size);
    }
}

/// A window going: its menu bar goes with it.
pub(crate) fn forget(shared: &Shared, id: NodeId) {
    shared.menus.borrow_mut().bars.remove(&id);
}

/// A menu bar's item was chosen (`WM_COMMAND` from a menu or one of our
/// shortcuts): the app hears it.
pub(crate) fn chosen(shared: &Shared, window: NodeId, command: u16) {
    let (id, activate) = {
        let menus = shared.menus.borrow();
        let id = menus.bars.get(&window).and_then(|bar| bar.commands.get(usize::from(command).checked_sub(1)?));
        (id.copied(), menus.activate.clone())
    };
    if let (Some(id), Some(activate)) = (id, activate) {
        // The core takes it from the message loop: this may be inside a
        // call of the `Ui`'s.
        crate::runtime::later(move || activate(id));
    }
}

/// The enabled item of a window's menus with this shortcut, if any: what
/// the keyboard chooses, before the focused control gets the key.
pub(crate) fn shortcut(shared: &Shared, window: NodeId, shortcut: &Shortcut) -> Option<u32> {
    let menus = shared.menus.borrow();
    let bar = menus.bars.get(&window)?;
    bar.data.items().into_iter().find(|item| item.enabled && item.shortcut.as_ref() == Some(shortcut)).map(|i| i.id)
}

/// Runs a shortcut's item: the app hears it as a click on it.
pub(crate) fn activate(shared: &Shared, id: u32) {
    let activate = shared.menus.borrow().activate.clone();
    if let Some(activate) = activate {
        crate::runtime::later(move || activate(id));
    }
}

/// The same at once, for a test's press: nothing of ours may be borrowed.
pub(crate) fn activate_now(shared: &Shared, id: u32) {
    let activate = shared.menus.borrow().activate.clone();
    if let Some(activate) = activate {
        activate(id);
    }
}

const MF_STRING: u32 = 0;
const MF_GRAYED: u32 = 1;
const MF_CHECKED: u32 = 8;
const MF_POPUP: u32 = 0x10;
const MF_SEPARATOR: u32 = 0x800;
const MFT_RADIOCHECK: u32 = 0x200;
const MIIM_STATE: u32 = 1;
const MIIM_FTYPE: u32 = 0x100;
const MFS_GRAYED: u32 = 3;
const MFS_CHECKED: u32 = 8;

/// A pop-up menu of these entries; items' commands are their places in
/// `commands`, from 1.
fn build(entries: &[MenuEntry], commands: &mut Vec<u32>) -> w::HMENU {
    let menu = unsafe { w::CreatePopupMenu() };
    for entry in entries {
        match entry {
            MenuEntry::Separator => unsafe {
                _ = w::AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            },
            MenuEntry::Submenu(submenu) => {
                let popup = build(&submenu.entries, commands);
                append_submenu(menu, popup, &submenu.title);
            }
            MenuEntry::Item(item) => {
                commands.push(item.id);
                let mut flags = MF_STRING | state_flags(item);
                if matches!(item.check, MenuCheck::Radio(_)) {
                    flags |= MFT_RADIOCHECK;
                }
                let text = wide(&label(item));
                unsafe { _ = w::AppendMenuW(menu, flags, commands.len(), PCWSTR(text.as_ptr())) };
            }
        }
    }
    menu
}

fn append_submenu(menu: w::HMENU, popup: w::HMENU, title: &str) {
    let text = wide(&title.replace('&', "&&"));
    unsafe { _ = w::AppendMenuW(menu, MF_POPUP, popup as usize, PCWSTR(text.as_ptr())) };
}

fn state_flags(item: &MenuItemData) -> u32 {
    let checked = matches!(item.check, MenuCheck::Check(true) | MenuCheck::Radio(true));
    (if item.enabled { 0 } else { MF_GRAYED }) | (if checked { MF_CHECKED } else { 0 })
}

/// An item's text: its title (its `&`s literal: menus take one as a
/// mnemonic's mark), then its shortcut after a tab, as Windows' menus
/// show them.
fn label(item: &MenuItemData) -> String {
    let title = item.title.replace('&', "&&");
    match &item.shortcut {
        Some(shortcut) => format!("{title}\t{}", shortcut_text(shortcut)),
        None => title,
    }
}

/// How Windows writes a shortcut: `Ctrl+Shift+N`, `Alt+F4`.
pub(crate) fn shortcut_text(shortcut: &Shortcut) -> String {
    let mut text = String::new();
    if shortcut.primary {
        text.push_str("Ctrl+");
    }
    if shortcut.shift {
        text.push_str("Shift+");
    }
    if shortcut.alt {
        text.push_str("Alt+");
    }
    text.push_str(&match shortcut.key {
        Key::Char(' ') => "Space".to_owned(),
        Key::Char(c) => c.to_uppercase().collect(),
        Key::Enter => "Enter".to_owned(),
        Key::Escape => "Esc".to_owned(),
        Key::Tab => "Tab".to_owned(),
        Key::Backspace => "Backspace".to_owned(),
        Key::Delete => "Del".to_owned(),
        Key::Up => "Up".to_owned(),
        Key::Down => "Down".to_owned(),
        Key::Left => "Left".to_owned(),
        Key::Right => "Right".to_owned(),
        Key::Home => "Home".to_owned(),
        Key::End => "End".to_owned(),
        Key::PageUp => "PgUp".to_owned(),
        Key::PageDown => "PgDn".to_owned(),
        Key::F(n) => format!("F{n}"),
    });
    text
}

/// Enabled and checked states again, in a menu of the same structure.
fn update_states(menu: w::HMENU, menus: &[MenuData]) {
    for (i, data) in menus.iter().enumerate() {
        let popup = unsafe { w::GetSubMenu(menu, i as i32) };
        update_entries(popup, &data.entries);
    }
}

fn update_entries(menu: w::HMENU, entries: &[MenuEntry]) {
    for (i, entry) in entries.iter().enumerate() {
        match entry {
            MenuEntry::Item(item) => {
                let checked = matches!(item.check, MenuCheck::Check(true) | MenuCheck::Radio(true));
                let mut info = w::MENUITEMINFOW {
                    cbSize: size_of::<w::MENUITEMINFOW>() as u32,
                    fMask: MIIM_STATE,
                    fState: (if item.enabled { 0 } else { MFS_GRAYED }) | (if checked { MFS_CHECKED } else { 0 }),
                    ..Default::default()
                };
                if matches!(item.check, MenuCheck::Radio(_)) {
                    info.fMask |= MIIM_FTYPE;
                    info.fType = MFT_RADIOCHECK;
                }
                unsafe { _ = w::SetMenuItemInfoW(menu, i as u32, true.into(), &info) };
            }
            MenuEntry::Submenu(submenu) => {
                let popup = unsafe { w::GetSubMenu(menu, i as i32) };
                update_entries(popup, &submenu.entries);
            }
            MenuEntry::Separator => {}
        }
    }
}

const TPM_RETURNCMD: u32 = 0x100;
const TPM_RIGHTBUTTON: u32 = 2;
const TPM_TOPALIGN: u32 = 0;

/// Shows a pop-up menu at a point on the screen, owned by `owner`, and
/// returns the core's id of the item chosen. It runs a modal loop: call it
/// from the message loop, never from inside the backend.
pub(crate) fn pop_up(owner: w::HWND, entries: &[MenuEntry], at: w::POINT) -> Option<u32> {
    if entries.is_empty() {
        return None;
    }
    let mut commands = Vec::new();
    let menu = build(entries, &mut commands);
    let chosen = unsafe {
        // Menus need their owner in the foreground to close on a click
        // outside.
        _ = w::SetForegroundWindow(owner);
        w::TrackPopupMenuEx(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_TOPALIGN, at.x, at.y, owner, std::ptr::null())
    };
    unsafe { _ = w::DestroyMenu(menu) };
    let command = usize::try_from(chosen.0).ok()?;
    commands.get(command.checked_sub(1)?).copied()
}

/// A node's context menu or menu button's menu: built now if it's built
/// as it opens.
pub(crate) fn entries(popup: &Popup) -> Vec<MenuEntry> {
    match &popup.on_open {
        Some(build) => build.build(),
        None => popup.entries.clone(),
    }
}

/// The node's context menu, from the nearest node up that has one, shown
/// at the pointer (or, from the keyboard, at the control's corner).
pub(crate) fn context_menu(shared: &Shared, hwnd: w::HWND, at: w::POINT) -> bool {
    // Over a list, what's under the pointer in the row: the pointer went
    // through it to the list view.
    let mut control = crate::list::menu_target(shared, hwnd, at);
    let found = loop {
        if control.is_null() {
            break None;
        }
        if let Some((_, id, _)) = crate::registry::lookup(control)
            && let Some(popup) = shared.context_menus.borrow().get(&id).cloned()
        {
            break Some((id, popup, control));
        }
        control = unsafe { w::GetParent(control) };
    };
    let Some((id, popup, control)) = found else { return false };
    if !unsafe { w::IsWindowEnabled(control) }.as_bool() {
        return true;
    }
    let at = if at.x == -1 && at.y == -1 {
        let mut r = w::RECT::default();
        unsafe { _ = w::GetWindowRect(control, &mut r) };
        w::POINT { x: r.left, y: r.bottom }
    } else {
        at
    };
    let owner = unsafe { w::GetAncestor(control, w::GA_ROOT as u32) };
    if let Some(item) = pop_up(owner, &entries(&popup), at) {
        shared.emit(id, UiEvent::ContextMenuItem(item));
    }
    true
}

/// A menu button pressed: its menu, under it.
pub(crate) fn button_menu(shared: &Shared, id: NodeId, button: w::HWND) {
    let Some(popup) = shared.button_menus.borrow().get(&id).cloned() else { return };
    let mut r = w::RECT::default();
    unsafe { _ = w::GetWindowRect(button, &mut r) };
    let owner = unsafe { w::GetAncestor(button, w::GA_ROOT as u32) };
    if let Some(item) = pop_up(owner, &entries(&popup), w::POINT { x: r.left, y: r.bottom }) {
        shared.emit(id, UiEvent::MenuItem(item));
    }
}

/// Whether an enabled item with this id is among the entries.
pub(crate) fn has_enabled(entries: &[MenuEntry], id: u32) -> Option<bool> {
    mitsuami_core::services::menu_item_by_id(entries, id).map(|item| item.enabled)
}
