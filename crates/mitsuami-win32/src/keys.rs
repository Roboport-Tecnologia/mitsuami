//! The keys a dialog manager (`IsDialogMessage`) handles, handled our way:
//! it can't reach controls in nested hosts, and Tab follows the order the
//! core sends rather than the windows' z-order. Also the keys nodes take
//! (`Prop::Keys`): those the focused control leaves, from it up.

use mitsuami_core::services::Shortcut;
use mitsuami_core::{ButtonRole, Key, NodeId, UiEvent, WidgetKind};

use crate::bindings as w;
use crate::registry::{Shared, lookup, lookup_up};

const CB_GETDROPPEDSTATE: u32 = 0x157;
const WM_CHANGEUISTATE: u32 = 0x127;
const UIS_CLEAR: usize = 2;
const UISF_HIDEFOCUS: usize = 1;

/// The modifiers held with a key.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Modifiers {
    pub control: bool,
    pub shift: bool,
    pub alt: bool,
}

impl Modifiers {
    /// The keyboard's, as this key's message came.
    pub(crate) fn now() -> Modifiers {
        let down = |vk: i32| unsafe { w::GetKeyState(vk) } < 0;
        Modifiers { control: down(w::VK_CONTROL), shift: down(w::VK_SHIFT), alt: down(w::VK_MENU) }
    }
}

/// Handles a key from the message loop: Tab, Shift+Tab, Return and
/// Escape in our windows, and the keys nodes take. Returns whether it was
/// used.
pub(crate) fn handle(msg: &w::MSG) -> bool {
    if msg.message != w::WM_KEYDOWN as u32 && msg.message != w::WM_SYSKEYDOWN as u32 {
        return false;
    }
    handle_key(msg.hwnd, msg.wParam as i32, Modifiers::now())
}

/// The menu item a key chooses. The menus' shortcuts come first, as
/// accelerators do; a text field keeps the keys that type and edit.
fn menu_item(shared: &Shared, root: w::HWND, kind: WidgetKind, shortcut: &Shortcut) -> Option<u32> {
    let (window, _) = shared.window_of_root(root)?;
    if !shortcut.primary && !shortcut.alt && is_field(kind) && !matches!(shortcut.key, Key::F(_)) {
        return None;
    }
    crate::menus::shortcut(shared, window, shortcut)
}

/// A key a test presses on this window: as `handle_key`, but a menu's item
/// has run once it returns.
pub(crate) fn press_key(hwnd: w::HWND, vk: i32, modifiers: Modifiers) -> bool {
    if let Some((shared, _, kind, control)) = lookup_up(hwnd)
        && let Some(key) = key_of(vk)
        && let root = unsafe { w::GetAncestor(control, w::GA_ROOT as u32) }
        && let shortcut = (Shortcut { key, primary: modifiers.control, shift: modifiers.shift, alt: modifiers.alt })
        && let Some(item) = menu_item(&shared, root, kind, &shortcut)
    {
        crate::menus::activate_now(&shared, item);
        return true;
    }
    handle_key(hwnd, vk, modifiers)
}

/// A key pressed on this window, with these modifiers.
pub(crate) fn handle_key(hwnd: w::HWND, vk: i32, modifiers: Modifiers) -> bool {
    let Some((shared, id, kind, control)) = lookup_up(hwnd) else { return false };
    let root = unsafe { w::GetAncestor(control, w::GA_ROOT as u32) };
    let shortcut =
        key_of(vk).map(|key| Shortcut { key, primary: modifiers.control, shift: modifiers.shift, alt: modifiers.alt });
    if let Some(shortcut) = &shortcut
        && let Some(item) = menu_item(&shared, root, kind, shortcut)
    {
        crate::menus::activate(&shared, item);
        return true;
    }
    // A surface that takes input gets every other key, Tab too.
    if kind == WidgetKind::GpuSurface && crate::surface::takes_keys(&shared, id) {
        return false;
    }
    if let Some(shortcut) = shortcut
        && !uses(kind, control, &shortcut)
        && let Some(node) = taker(&shared, control, &shortcut)
    {
        shared.emit(node, UiEvent::Key(shortcut));
        return true;
    }
    if ![w::VK_TAB, w::VK_RETURN, w::VK_ESCAPE].contains(&vk) || modifiers.control || modifiers.alt {
        return false;
    }
    let Some((window_id, window)) = shared.window_of_root(root) else { return false };
    // An open drop-down list takes its own keys.
    if kind == WidgetKind::Select && unsafe { w::SendMessageW(control, CB_GETDROPPEDSTATE, 0, 0) } != 0 {
        return false;
    }
    match vk {
        w::VK_TAB => {
            let order = window.order.borrow().clone();
            if let Some(next) = next_in_order(&shared, &order, id, modifiers.shift) {
                unsafe {
                    w::SetFocus(next);
                    // Focus rectangles show once the keyboard is used.
                    w::SendMessageW(root, WM_CHANGEUISTATE, UIS_CLEAR | (UISF_HIDEFOCUS << 16), 0);
                }
            }
            true
        }
        // Return presses the focused button, else the window's default one.
        w::VK_RETURN if kind == WidgetKind::Button => {
            crate::backend::click(control);
            true
        }
        // A text field's Return is its own: it submits.
        w::VK_RETURN if matches!(kind, WidgetKind::TextInput | WidgetKind::PasswordInput) => {
            shared.emit(id, UiEvent::Submit);
            true
        }
        // A text area's is a new line; a list's activates its row.
        w::VK_RETURN if matches!(kind, WidgetKind::TextArea | WidgetKind::List | WidgetKind::Table) => false,
        // A number typed in counts.
        w::VK_RETURN if kind == WidgetKind::NumberInput => {
            crate::backend::fields::commit_number(&shared, id);
            true
        }
        w::VK_RETURN => press_role(&shared, root, ButtonRole::Default),
        // Escape presses the cancel button, as a dialog's Escape is its
        // Cancel button's; without one, it asks a modal window to close.
        w::VK_ESCAPE => {
            if press_role(&shared, root, ButtonRole::Cancel) {
                return true;
            }
            if window.modal.get() {
                shared.emit(window_id, UiEvent::WindowCloseRequested);
                return true;
            }
            false
        }
        _ => false,
    }
}

fn is_field(kind: WidgetKind) -> bool {
    matches!(kind, WidgetKind::TextInput | WidgetKind::PasswordInput | WidgetKind::TextArea | WidgetKind::NumberInput)
}

/// Whether the focused control does something with the key itself, so
/// the nodes round it don't get it. A text field's keys come to the nodes
/// first.
fn uses(kind: WidgetKind, control: w::HWND, shortcut: &Shortcut) -> bool {
    let key = shortcut.key;
    let plain = !shortcut.primary && !shortcut.alt;
    let arrows = matches!(key, Key::Up | Key::Down | Key::Left | Key::Right | Key::Home | Key::End);
    match kind {
        WidgetKind::Button | WidgetKind::Checkbox | WidgetKind::Switch => matches!(key, Key::Char(' ') | Key::Enter),
        WidgetKind::Slider => arrows || matches!(key, Key::PageUp | Key::PageDown),
        WidgetKind::Select => {
            arrows
                || matches!(key, Key::PageUp | Key::PageDown)
                || unsafe { w::SendMessageW(control, CB_GETDROPPEDSTATE, 0, 0) } != 0
        }
        WidgetKind::NumberInput => matches!(key, Key::Up | Key::Down),
        // Its arrows move the selection, Space selects, and Return alone
        // activates the row (with Ctrl or Alt it's the list's keys').
        WidgetKind::List | WidgetKind::Table => {
            arrows || matches!(key, Key::PageUp | Key::PageDown | Key::Char(' ')) || (key == Key::Enter && plain)
        }
        _ => false,
    }
}

/// The nearest node from `control` up that takes this key.
fn taker(shared: &Shared, control: w::HWND, shortcut: &Shortcut) -> Option<NodeId> {
    let keys = shared.keys.borrow();
    let mut hwnd = control;
    while !hwnd.is_null() {
        if let Some((_, id, _)) = lookup(hwnd)
            && keys.get(&id).is_some_and(|k| k.contains(shortcut))
        {
            return Some(id);
        }
        hwnd = unsafe { w::GetParent(hwnd) };
    }
    None
}

/// The next control after `from` in the order that can take focus,
/// wrapping around; the first if `from` isn't in it.
fn next_in_order(shared: &Shared, order: &[NodeId], from: NodeId, back: bool) -> Option<w::HWND> {
    let len = order.len();
    let start = order.iter().position(|n| *n == from);
    (1..=len)
        .map(|step| match (start, back) {
            (Some(i), false) => order[(i + step) % len],
            (Some(i), true) => order[(i + len * 2 - step) % len],
            (None, false) => order[step - 1],
            (None, true) => order[len - step],
        })
        .filter_map(|id| shared.focus_target(id))
        .find(|hwnd| focusable(*hwnd))
}

/// Enabled, and shown with all its parents.
pub(crate) fn focusable(hwnd: w::HWND) -> bool {
    unsafe { w::IsWindowEnabled(hwnd).as_bool() && w::IsWindowVisible(hwnd).as_bool() }
}

fn press_role(shared: &Shared, root: w::HWND, role: ButtonRole) -> bool {
    let buttons: Vec<NodeId> = shared.roles.borrow().iter().filter(|(_, r)| **r == role).map(|(id, _)| *id).collect();
    let button = buttons
        .into_iter()
        .filter_map(|id| shared.hwnd(id))
        .find(|hwnd| unsafe { w::GetAncestor(*hwnd, w::GA_ROOT as u32) == root } && focusable(*hwnd));
    match button {
        Some(button) => {
            crate::backend::click(button);
            true
        }
        None => false,
    }
}

/// A US keyboard's punctuation keys, by their unshifted character: the
/// `VK_OEM_*` keys.
const OEM: [(char, i32); 11] = [
    (';', 0xBA),
    ('=', 0xBB),
    (',', 0xBC),
    ('-', 0xBD),
    ('.', 0xBE),
    ('/', 0xBF),
    ('`', 0xC0),
    ('[', 0xDB),
    ('\\', 0xDC),
    (']', 0xDD),
    ('\'', 0xDE),
];

/// The virtual key of a key: a letter's or digit's is its upper case
/// character.
pub(crate) fn virtual_key(key: Key) -> Option<i32> {
    Some(match key {
        Key::Char(c) => {
            let c = c.to_ascii_uppercase();
            if c.is_ascii_uppercase() || c.is_ascii_digit() || c == ' ' {
                c as i32
            } else {
                OEM.iter().find(|(o, _)| *o == c)?.1
            }
        }
        Key::Enter => 0x0D,
        Key::Escape => 0x1B,
        Key::Tab => 0x09,
        Key::Backspace => 0x08,
        Key::Delete => 0x2E,
        Key::Up => 0x26,
        Key::Down => 0x28,
        Key::Left => 0x25,
        Key::Right => 0x27,
        Key::Home => 0x24,
        Key::End => 0x23,
        Key::PageUp => 0x21,
        Key::PageDown => 0x22,
        Key::F(n @ 1..=24) => 0x6F + i32::from(n),
        Key::F(_) => return None,
    })
}

/// The key a virtual key stands for; a letter's is lower case.
pub(crate) fn key_of(vk: i32) -> Option<Key> {
    Some(match vk {
        0x0D => Key::Enter,
        0x1B => Key::Escape,
        0x09 => Key::Tab,
        0x08 => Key::Backspace,
        0x2E => Key::Delete,
        0x26 => Key::Up,
        0x28 => Key::Down,
        0x25 => Key::Left,
        0x27 => Key::Right,
        0x24 => Key::Home,
        0x23 => Key::End,
        0x21 => Key::PageUp,
        0x22 => Key::PageDown,
        code @ 0x70..=0x87 => Key::F((code - 0x6F) as u8),
        code @ (0x20 | 0x30..=0x39 | 0x41..=0x5A) => Key::Char(char::from_u32(code as u32)?.to_ascii_lowercase()),
        code => Key::Char(OEM.iter().find(|(_, o)| *o == code)?.0),
    })
}
