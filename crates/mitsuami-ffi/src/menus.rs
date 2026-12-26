//! Menus (context menus, button menus, menu bars, the tray) and what nodes
//! take or report beyond their properties: file drops, their size.

use mitsuami::core::services::{
    Menu, MenuBar, MenuCheck, MenuData, MenuEntry, MenuItem, MenuItemData, MenuOnOpen, MenuRole,
};
use mitsuami::core::{FileDrop, Prop, Size};
use mitsuami::reactive::{Owner, watch};

use super::*;

/// What a menu item is, in a flat list: a submenu is its
/// `SUBMENU_BEGIN` (its title), its items, and its `SUBMENU_END`.
/// Submenus go 16 deep at most.
pub type MimiMenuItemKind = i32;
pub const MIMI_MENU_ITEM_KIND_ITEM: MimiMenuItemKind = 0;
pub const MIMI_MENU_ITEM_KIND_SEPARATOR: MimiMenuItemKind = 1;
pub const MIMI_MENU_ITEM_KIND_SUBMENU_BEGIN: MimiMenuItemKind = 2;
pub const MIMI_MENU_ITEM_KIND_SUBMENU_END: MimiMenuItemKind = 3;

/// A menu item's mark.
pub type MimiMenuCheck = i32;
pub const MIMI_MENU_CHECK_NONE: MimiMenuCheck = 0;
pub const MIMI_MENU_CHECK_CHECKBOX_OFF: MimiMenuCheck = 1;
pub const MIMI_MENU_CHECK_CHECKBOX_ON: MimiMenuCheck = 2;
pub const MIMI_MENU_CHECK_RADIO_OFF: MimiMenuCheck = 3;
pub const MIMI_MENU_CHECK_RADIO_ON: MimiMenuCheck = 4;

/// An item every app has, which a platform may move to a place of its own
/// (macOS's app menu). Menu bars only.
pub type MimiMenuRole = i32;
pub const MIMI_MENU_ROLE_NONE: MimiMenuRole = 0;
pub const MIMI_MENU_ROLE_ABOUT: MimiMenuRole = 1;
pub const MIMI_MENU_ROLE_SETTINGS: MimiMenuRole = 2;
pub const MIMI_MENU_ROLE_QUIT: MimiMenuRole = 3;

/// Which menu: what `mimiSetMenu` sets and what a chosen item came from.
pub type MimiMenuTarget = i32;
/// A node's context menu, shown on the platform's own gestures.
pub const MIMI_MENU_TARGET_CONTEXT_MENU: MimiMenuTarget = 1;
/// A menu button's or split button's menu.
pub const MIMI_MENU_TARGET_BUTTON_MENU: MimiMenuTarget = 2;
/// The app's or a window's menu bar.
pub const MIMI_MENU_TARGET_MENU_BAR: MimiMenuTarget = 3;
/// The tray icon's menu.
pub const MIMI_MENU_TARGET_TRAY: MimiMenuTarget = 4;
/// The menu of one of a sidebar's items (`MimiSidebarItem.menuItems`),
/// chosen from the sidebar: apart from the sidebar's own context menu.
/// Set with the sidebar's sections, not by `mimiSetMenu`.
pub const MIMI_MENU_TARGET_SIDEBAR_ITEM: MimiMenuTarget = 5;

/// What the tray's items' choices come with.
pub(crate) const TRAY_TARGET: MimiMenuTarget = MIMI_MENU_TARGET_TRAY;

/// One entry of a menu, in a flat list. It has a `type` and `next`, as
/// every struct that describes something does, so an item can grow (an
/// icon) by a struct chained on it.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct MimiMenuItem {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// An item's or a submenu's title.
    pub title: *const c_char,
    pub kind: MimiMenuItemKind,
    /// What choosing the item reports, in `MIMI_TYPE_EVENT_DATA_MENU_ITEM_CHOSEN`.
    pub id: u32,
    pub check: MimiMenuCheck,
    pub role: MimiMenuRole,
    /// Its shortcut, shown in the menu (in a menu bar it also chooses the
    /// item); a zeroed one (`MIMI_KEY_CHARACTER`, character 0) is none.
    pub shortcut: MimiShortcut,
    pub disabled: MimiBool32,
}

/// `MimiTrayInfo`'s flags: none yet.
pub type MimiTrayFlags = MimiFlags64;

/// The tray icon: `mimiSetTray`.
#[repr(C)]
pub struct MimiTrayInfo {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// Reserved: 0.
    pub flags: MimiTrayFlags,
    pub title: *const c_char,
    /// Its icon in the user's icon theme, by name; `iconFile` where there's
    /// no theme.
    pub iconName: *const c_char,
    /// @path
    pub iconFile: *const c_char,
    pub tooltip: *const c_char,
    pub itemCount: u32,
    /// @len itemCount
    /// @target MIMI_MENU_TARGET_TRAY
    pub items: *const MimiMenuItem,
    /// The bytes of an image file (PNG everywhere, others where the
    /// platform reads them), as the app embeds it, for `iconFile`'s place.
    /// @optional
    pub iconDataSize: u32,
    /// @len iconDataSize
    /// @optional
    pub iconData: *const u8,
    /// An image for dark backgrounds, where the platform wants one (a
    /// file); `darkIconData` its bytes. Neither: the icon above everywhere.
    /// @optional
    /// @path
    pub darkIconFile: *const c_char,
    /// @optional
    pub darkIconDataSize: u32,
    /// @len darkIconDataSize
    /// @optional
    pub darkIconData: *const u8,
}

/// What a node takes dropped on it.
pub type MimiFileDropFlags = MimiFlags64;
pub const MIMI_FILE_DROP_FOLDERS_BIT: MimiFileDropFlags = 0x1;
/// Any file, whatever its extension.
pub const MIMI_FILE_DROP_ANY_FILE_BIT: MimiFileDropFlags = 0x2;

/// What a container takes dropped on it from the platform's file manager.
#[repr(C)]
pub struct MimiFileDropInfo {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub flags: MimiFileDropFlags,
    /// Files with these extensions (without the dot), unless
    /// `MIMI_FILE_DROP_ANY_FILE_BIT` takes any.
    pub extensionCount: u32,
    /// @len extensionCount
    pub extensions: *const *const c_char,
}

in_structure!(
    MimiMenuItem = MIMI_TYPE_MENU_ITEM,
    MimiTrayInfo = MIMI_TYPE_TRAY_INFO,
    MimiFileDropInfo = MIMI_TYPE_FILE_DROP_INFO,
);

/// How deep submenus go: menus are built recursively, here and by the
/// platforms, and no menu a person reads goes deeper.
const MAX_SUBMENU_DEPTH: usize = 16;

/// A flat list of items as the core's menu entries; `field` names them in
/// errors (`items`, `trayInfo.items`).
///
/// # Safety
/// `items` points to `count` items.
pub(crate) unsafe fn entries(items: *const MimiMenuItem, count: u32, field: &str) -> Result<Vec<MenuEntry>> {
    // Each open submenu: its title and entries so far.
    let mut stack: Vec<(String, Vec<MenuEntry>)> = vec![(String::new(), Vec::new())];
    for (i, item) in unsafe { array(items, count, field)? }.iter().enumerate() {
        let what = format!("{field}[{i}]");
        unsafe { input(item, &what, &[])? };
        let title = unsafe { text(item.title, &format!("{what}.title"))? };
        match item.kind {
            MIMI_MENU_ITEM_KIND_ITEM => {
                let check = match item.check {
                    MIMI_MENU_CHECK_NONE => MenuCheck::None,
                    MIMI_MENU_CHECK_CHECKBOX_OFF | MIMI_MENU_CHECK_CHECKBOX_ON => {
                        MenuCheck::Check(item.check == MIMI_MENU_CHECK_CHECKBOX_ON)
                    }
                    MIMI_MENU_CHECK_RADIO_OFF | MIMI_MENU_CHECK_RADIO_ON => {
                        MenuCheck::Radio(item.check == MIMI_MENU_CHECK_RADIO_ON)
                    }
                    other => {
                        return Err(Error::of(
                            &format!("{what}.check"),
                            "enum",
                            format!("{what}.check is {other}, which isn't a MimiMenuCheck"),
                        ));
                    }
                };
                let role = match item.role {
                    MIMI_MENU_ROLE_NONE => MenuRole::None,
                    MIMI_MENU_ROLE_ABOUT => MenuRole::About,
                    MIMI_MENU_ROLE_SETTINGS => MenuRole::Settings,
                    MIMI_MENU_ROLE_QUIT => MenuRole::Quit,
                    other => {
                        return Err(Error::of(
                            &format!("{what}.role"),
                            "enum",
                            format!("{what}.role is {other}, which isn't a MimiMenuRole"),
                        ));
                    }
                };
                let none = item.shortcut == MimiShortcut::default();
                let shortcut =
                    if none { None } else { Some(props::shortcut(&item.shortcut, &format!("{what}.shortcut"))?) };
                let enabled = !boolean(item.disabled);
                let data = MenuItemData { id: item.id, title, shortcut, enabled, check, role };
                stack.last_mut().expect("the top").1.push(MenuEntry::Item(data));
            }
            MIMI_MENU_ITEM_KIND_SEPARATOR => stack.last_mut().expect("the top").1.push(MenuEntry::Separator),
            MIMI_MENU_ITEM_KIND_SUBMENU_BEGIN if stack.len() > MAX_SUBMENU_DEPTH => {
                return Err(Error::of(
                    field,
                    "submenu-depth",
                    format!("{what} begins a submenu more than {MAX_SUBMENU_DEPTH} deep"),
                ));
            }
            MIMI_MENU_ITEM_KIND_SUBMENU_BEGIN => stack.push((title, Vec::new())),
            MIMI_MENU_ITEM_KIND_SUBMENU_END if stack.len() > 1 => {
                let (title, entries) = stack.pop().expect("a submenu");
                stack.last_mut().expect("the top").1.push(MenuEntry::Submenu(MenuData { title, entries }));
            }
            MIMI_MENU_ITEM_KIND_SUBMENU_END => {
                return Err(Error::of(field, "submenu-end", format!("{what} ends a submenu that didn't begin")));
            }
            other => {
                return Err(Error::of(
                    &format!("{what}.kind"),
                    "enum",
                    format!("{what}.kind is {other}, which isn't a MimiMenuItemKind"),
                ));
            }
        }
    }
    if stack.len() != 1 {
        return Err(Error::of(
            field,
            "submenu-begin",
            format!("a submenu in {field} doesn't end: SUBMENU_BEGIN without its SUBMENU_END"),
        ));
    }
    Ok(stack.pop().expect("the top").1)
}

/// A menu's data as the menu builder takes it, each item sending
/// `MENU_ITEM_CHOSEN` with `target`, from `node` (null: the app's).
fn menu_of(data: MenuData, target: MimiMenuTarget, node: Option<NodeId>) -> Menu {
    let mut menu = Menu::new(data.title);
    for entry in data.entries {
        menu = match entry {
            MenuEntry::Item(item) => {
                let id = item.id;
                let mut built =
                    MenuItem::new(item.title).shortcut(item.shortcut).enabled(item.enabled).role(item.role).on_select(
                        move || {
                            events::emit(&MimiEventDataMenuItemChosen {
                                r#type: MIMI_TYPE_EVENT_DATA_MENU_ITEM_CHOSEN,
                                next: std::ptr::null(),
                                node: node.map_or(MimiNode::NULL, MimiNode::from),
                                nodeUserData: node.map_or(std::ptr::null_mut(), user_data),
                                menu: target,
                                itemId: id,
                            })
                        },
                    );
                match item.check {
                    MenuCheck::Check(on) => built = built.checked(on),
                    // A radio item stays one, its group the platform's.
                    MenuCheck::Radio(on) => built = built.radio_checked(on),
                    MenuCheck::None => {}
                }
                menu.item(built)
            }
            MenuEntry::Separator => menu.separator(),
            MenuEntry::Submenu(sub) => menu.submenu(menu_of(sub, target, node)),
        };
    }
    menu
}

/// Sets a node's context menu (any node) or button menu (a menu button's or
/// a split button's). No items: none. Choosing an item sends
/// `MIMI_TYPE_EVENT_DATA_MENU_ITEM_CHOSEN`.
///
/// # Safety
/// `items` points to `itemCount` items.
///
/// @errors node
/// @param items len=itemCount
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiSetMenu(
    node: MimiNode,
    menu: MimiMenuTarget,
    itemCount: u32,
    items: *const MimiMenuItem,
) -> MimiResult {
    api("mimiSetMenu", &[("node", node.0)], || {
        kinds::node("mimiSetMenu", "node", node)?;
        let (ui, id) = crate::node(node)?;
        let entries = unsafe { entries(items, itemCount, "items")? };
        let prop = match target_prop(menu, entries) {
            Some(prop @ Prop::Menu(_)) => {
                if !ui.kind(id).is_some_and(|kind| prop.applies_to(kind)) {
                    return Err(Error::invalid(
                        "button-menu-kind",
                        "only menu buttons and split buttons have a button menu",
                    ));
                }
                prop
            }
            Some(prop) => prop,
            None => match menu {
                MIMI_MENU_TARGET_MENU_BAR | MIMI_MENU_TARGET_TRAY => {
                    return Err(Error::of(
                        "menu",
                        "own-call",
                        "menu bars and the tray are set by mimiSetMenuBar and mimiSetTray",
                    ));
                }
                MIMI_MENU_TARGET_SIDEBAR_ITEM => {
                    return Err(Error::of(
                        "menu",
                        "own-call",
                        "a sidebar's items' menus are set with its sections, by mimiSetSidebarSections",
                    ));
                }
                other => {
                    return Err(Error::of("menu", "enum", format!("menu is {other}, which isn't a MimiMenuTarget")));
                }
            },
        };
        crate::set_prop(&ui, id, prop)?;
        Ok(())
    })
}

/// The prop `mimiSetMenu` sets for a target, on the kinds it applies to
/// (the registry's `kinds=` on each target); `None` for a target it sets
/// on no node.
pub(crate) fn target_prop(target: MimiMenuTarget, entries: Vec<MenuEntry>) -> Option<Prop> {
    match target {
        MIMI_MENU_TARGET_CONTEXT_MENU => Some(Prop::ContextMenu(entries)),
        MIMI_MENU_TARGET_BUTTON_MENU => Some(Prop::Menu(entries)),
        _ => None,
    }
}

/// The menu a property says is built each time it opens; none for the
/// others. The registry's `target` on them is this.
pub(crate) fn built_menu(property: MimiBoolProperty) -> Option<MimiMenuTarget> {
    match property {
        MIMI_BOOL_PROPERTY_BUILDS_CONTEXT_MENU => Some(MIMI_MENU_TARGET_CONTEXT_MENU),
        MIMI_BOOL_PROPERTY_BUILDS_BUTTON_MENU => Some(MIMI_MENU_TARGET_BUTTON_MENU),
        _ => None,
    }
}

/// Builds a node's context or button menu each time it opens, as
/// `MIMI_BOOL_PROPERTY_BUILDS_CONTEXT_MENU` and `…_BUTTON_MENU` say: the
/// platform opening it sends `MENU_OPENING`, and the app sets it then.
pub(crate) fn builds(ui: &Ui, id: NodeId, target: MimiMenuTarget, on: bool) -> Result<()> {
    // Which kinds build their menus as they open is the core's table: a
    // split button's menu is set, not built.
    let weak = ui.downgrade();
    let on_open = on.then(|| {
        MenuOnOpen::new(move || {
            events::emit(&MimiEventDataMenuOpening {
                r#type: MIMI_TYPE_EVENT_DATA_MENU_OPENING,
                next: std::ptr::null(),
                node: id.into(),
                nodeUserData: user_data(id),
                menu: target,
            });
            let props = weak.upgrade().map(|ui| ui.props(id)).unwrap_or_default();
            if target == MIMI_MENU_TARGET_CONTEXT_MENU {
                mitsuami::core::find_prop!(props, ContextMenu).unwrap_or_default()
            } else {
                mitsuami::core::find_prop!(props, Menu).unwrap_or_default()
            }
        })
    });
    let prop = if target == MIMI_MENU_TARGET_CONTEXT_MENU {
        Prop::ContextMenuOnOpen(on_open)
    } else {
        Prop::MenuOnOpen(on_open)
    };
    crate::set_prop(ui, id, prop)?;
    Ok(())
}

/// Sets the app's menu bar (`window` `MIMI_NULL_HANDLE`) or a window's own
/// menus: its menus are the top-level submenus of `items`. The platform
/// shows the app's as its menu bar (macOS's, with the roles' items in the
/// app menu) or as it shows an app's menus, and a window's with them, in
/// that window. Choosing an item, by a click or its shortcut, sends
/// `MIMI_TYPE_EVENT_DATA_MENU_ITEM_CHOSEN`. Set it again to change it.
///
/// # Safety
/// `items` points to `itemCount` items.
///
/// @errors node
/// @param window optional
/// @param items len=itemCount
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiSetMenuBar(
    instance: MimiInstance,
    window: MimiNode,
    itemCount: u32,
    items: *const MimiMenuItem,
) -> MimiResult {
    api("mimiSetMenuBar", &[("instance", instance.0), ("window", window.0)], || {
        if window.0 != 0 {
            kinds::node("mimiSetMenuBar", "window", window)?;
        }
        let ui = nodes::instance_ui(instance)?;
        let owner = if window.0 == 0 { None } else { Some(windows::window(window, "window")?.1) };
        let mut menus = Vec::new();
        for entry in unsafe { entries(items, itemCount, "items")? } {
            let MenuEntry::Submenu(menu) = entry else {
                return Err(Error::of(
                    "items",
                    "menu-bar-top",
                    "a menu bar holds menus: each top-level item is a submenu",
                ));
            };
            menus.push(menu);
        }
        // Set again, the bar the platform has changes in place: its items
        // keep their ids where their places stay, as an open menu needs.
        let set = STATE.with(|s| s.borrow().as_ref().and_then(|s| s.menu_bars.get(&window.0).map(|(_, m)| *m)));
        if let Some(set) = set {
            set.set(menus);
            return Ok(());
        }
        // Installed once, in a scope of its own, not the current one: set
        // during an event (a list's ROW_ACTIVATED, in the scope of the row
        // the list then let go), the bar went with that row, and the
        // window's menu button with it (the C showcase on GTK, 2026-12-13).
        let scope = Owner::new_root();
        let set = scope.with(|| {
            let set = mitsuami::reactive::signal(menus);
            let bar = MenuBar::new().menus_with(move || {
                set.get().into_iter().map(|menu| menu_of(menu, MIMI_MENU_TARGET_MENU_BAR, owner)).collect()
            });
            match owner {
                Some(window) => ui.set_window_menu(window, bar),
                None => ui.set_menu(bar),
            }
            // Gone with it: set again after, it's installed anew.
            let key = window.0;
            mitsuami::reactive::on_cleanup(move || {
                STATE.with(|s| {
                    if let Ok(mut s) = s.try_borrow_mut()
                        && let Some(s) = s.as_mut()
                    {
                        s.menu_bars.remove(&key);
                    }
                });
            });
            set
        });
        STATE.with(|s| {
            if let Some(s) = s.borrow_mut().as_mut() {
                s.menu_bars.insert(window.0, (scope, set));
            }
        });
        // A window's menus go with the window.
        if let Some(window) = owner {
            events::dispose_with(window, scope);
        }
        Ok(())
    })
}

/// Sends the choices of the app's menu bar (`MIMI_MENU_TARGET_MENU_BAR`)
/// or of the tray's menu (`MIMI_MENU_TARGET_TRAY`) to `pfnListener` from
/// now on, and no longer to the app's callback: for menus a plug-in set,
/// whose items the app wouldn't know. A window's menu bar's choices are
/// the window's, which its node listeners hear. `userData` is the
/// listener's. NULL sends them to the app's callback again.
///
/// @errors VALIDATION_FAILURE HANDLE_INVALID WRONG_THREAD CALL_ORDER_INVALID RUNTIME_FAILURE
/// @param pfnListener optional
/// @param userData optional
#[unsafe(no_mangle)]
pub extern "C" fn mimiSetMenuListener(
    instance: MimiInstance,
    menu: MimiMenuTarget,
    pfnListener: PFN_mimiNodeListener,
    userData: *mut c_void,
) -> MimiResult {
    api("mimiSetMenuListener", &[("instance", instance.0)], || {
        nodes::instance_ui(instance)?;
        if menu != MIMI_MENU_TARGET_MENU_BAR && menu != MIMI_MENU_TARGET_TRAY {
            return Err(Error::of(
                "menu",
                "app-menu",
                format!("menu is {menu}: MIMI_MENU_TARGET_MENU_BAR or MIMI_MENU_TARGET_TRAY"),
            ));
        }
        STATE.with(|s| {
            let mut s = s.borrow_mut();
            let s = s.as_mut().expect("checked");
            match pfnListener {
                Some(listener) => s.menu_listeners.insert(menu, (listener, userData as usize)),
                None => s.menu_listeners.remove(&menu),
            };
        });
        Ok(())
    })
}

/// Shows the app's tray icon (a status item on macOS, an icon in the
/// notification area elsewhere), or changes it. Choosing an item of its
/// menu sends `MIMI_TYPE_EVENT_DATA_MENU_ITEM_CHOSEN`.
///
/// # Safety
/// `trayInfo` points to a valid `MimiTrayInfo`.
///
/// @errors node
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiSetTray(instance: MimiInstance, trayInfo: *const MimiTrayInfo) -> MimiResult {
    api("mimiSetTray", &[("instance", instance.0)], || {
        let (info, _) = unsafe { input(trayInfo, "trayInfo", &[])? };
        crate::reserved_flags(info.flags, "trayInfo.flags")?;
        let ui = nodes::instance_ui(instance)?;
        let title = unsafe { text(info.title, "trayInfo.title")? };
        let icon_name = unsafe { text(info.iconName, "trayInfo.iconName")? };
        let icon_file = unsafe { paths::path(info.iconFile, "trayInfo.iconFile")? };
        let tooltip = unsafe { text(info.tooltip, "trayInfo.tooltip")? };
        let entries = unsafe { entries(info.items, info.itemCount, "trayInfo.items")? };
        let kept = entries.clone();
        let menu = menu_of(MenuData { title: String::new(), entries }, TRAY_TARGET, None);
        let mut tray = mitsuami::core::services::TrayIcon::new(title).tooltip(tooltip).menu(menu);
        use mitsuami::core::AppIcon;
        // An image: its file, else its bytes.
        let image = |file: std::path::PathBuf, data: *const u8, size: u32, what: &str| -> Result<Option<AppIcon>> {
            if !file.as_os_str().is_empty() {
                return Ok(Some(AppIcon::file(file)));
            }
            let bytes = unsafe { array(data, size, what)? };
            Ok((!bytes.is_empty()).then(|| AppIcon::bytes(bytes.to_vec())))
        };
        let light = image(icon_file, info.iconData, info.iconDataSize, "trayInfo.iconData")?;
        let dark_file = unsafe { paths::path(info.darkIconFile, "trayInfo.darkIconFile")? };
        let dark = image(dark_file, info.darkIconData, info.darkIconDataSize, "trayInfo.darkIconData")?;
        let light = match (icon_name.is_empty(), light) {
            (false, Some(image)) => Some(AppIcon::named(icon_name).image(image)),
            (false, None) => Some(AppIcon::named(icon_name)),
            (true, image) => image,
        };
        match (light, dark) {
            (Some(light), Some(dark)) => tray = tray.icon(light.dark(dark)),
            (Some(light), None) => tray = tray.icon(light),
            (None, Some(_)) => {
                return Err(Error::of("trayInfo.darkIconFile", "light", "a dark icon needs an icon to go with"));
            }
            (None, None) => {}
        }
        let owner = Owner::new_root();
        owner.with(|| ui.set_tray(tray));
        let old = STATE.with(|s| {
            let mut s = s.borrow_mut();
            let s = s.as_mut()?;
            s.tray_entries = kept;
            s.tray.replace(owner)
        });
        if let Some(old) = old {
            old.dispose();
        }
        Ok(())
    })
}

/// Takes the tray icon away. Without one, it does nothing.
///
/// @errors node
#[unsafe(no_mangle)]
pub extern "C" fn mimiRemoveTray(instance: MimiInstance) -> MimiResult {
    api("mimiRemoveTray", &[("instance", instance.0)], || {
        nodes::instance_ui(instance)?;
        let taken = STATE.with(|s| {
            let mut s = s.borrow_mut();
            let s = s.as_mut()?;
            s.tray_entries.clear();
            s.tray.take()
        });
        if let Some(owner) = taken {
            owner.dispose();
        }
        Ok(())
    })
}

/// Whether the tray icon shows: a desktop may have nowhere to show one
/// (GNOME without its extension).
///
/// # Safety
/// `shown` is valid for a write.
///
/// @errors node
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetTrayShown(instance: MimiInstance, shown: *mut MimiBool32) -> MimiResult {
    api("mimiGetTrayShown", &[("instance", instance.0)], || {
        let out = unsafe { out_ref(shown, "shown")? };
        let ui = nodes::instance_ui(instance)?;
        *out = events::flag(ui.tray_shown().get_untracked());
        Ok(())
    })
}

/// Lets a container take files and folders dropped on it from the
/// platform's file manager, as `dropInfo` says; NULL: none. It then sends
/// `MIMI_TYPE_EVENT_DATA_FILE_DROP_HOVER_CHANGED` and `…_FILES_DROPPED`.
///
/// # Safety
/// `dropInfo` is null or points to a valid `MimiFileDropInfo`.
///
/// @errors node
/// @param dropInfo optional
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiSetFileDrop(node: MimiNode, dropInfo: *const MimiFileDropInfo) -> MimiResult {
    api("mimiSetFileDrop", &[("node", node.0)], || {
        kinds::node("mimiSetFileDrop", "node", node)?;
        let (ui, id) = crate::node(node)?;
        let drop = if dropInfo.is_null() {
            None
        } else {
            let (info, _) = unsafe { input(dropInfo, "dropInfo", &[])? };
            let known = MIMI_FILE_DROP_FOLDERS_BIT | MIMI_FILE_DROP_ANY_FILE_BIT;
            if info.flags & !known != 0 {
                return Err(Error::of(
                    "dropInfo.flags",
                    "bits",
                    format!("dropInfo.flags has unknown bits {:#x}", info.flags & !known),
                ));
            }
            let extensions: Vec<String> =
                unsafe { array(info.extensions, info.extensionCount, "dropInfo.extensions")? }
                    .iter()
                    .map(|&e| unsafe { text(e, "one of dropInfo.extensions") })
                    .collect::<Result<_>>()?;
            let folders = info.flags & MIMI_FILE_DROP_FOLDERS_BIT != 0;
            match (info.flags & MIMI_FILE_DROP_ANY_FILE_BIT != 0, extensions.is_empty()) {
                (true, _) => Some(FileDrop { extensions: None, folders }),
                (false, true) if !folders => None,
                (false, _) => Some(FileDrop { extensions: Some(extensions), folders }),
            }
        };
        crate::set_prop(&ui, id, Prop::FileDrop(drop))?;
        Ok(())
    })
}

/// Starts or stops `NODE_RESIZED` for a node:
/// `MIMI_BOOL_PROPERTY_REPORTS_SIZE`.
pub(crate) fn reports_size(ui: &Ui, id: NodeId, on: bool) {
    let old = STATE.with(|s| s.borrow_mut().as_mut().and_then(|s| s.sizes.remove(&id.raw())));
    if let Some(old) = old {
        old.dispose();
    }
    if !on {
        return;
    }
    let send = move |size: Size| {
        events::emit(&MimiEventDataNodeResized {
            r#type: MIMI_TYPE_EVENT_DATA_NODE_RESIZED,
            next: std::ptr::null(),
            node: id.into(),
            nodeUserData: user_data(id),
            size: size.into(),
        })
    };
    let owner = Owner::new_root();
    owner.with(|| {
        mitsuami::reactive::provide(ui.clone());
        let target = mitsuami::core::node_ref();
        target.attach(ui, id);
        let size = mitsuami::core::use_size(target);
        watch(move || size.get(), move |now, _| send(*now));
    });
    // Kept before the first size goes, so the app turning reports off or
    // on again from that event finds this one to replace.
    let kept = STATE.with(|s| s.borrow_mut().as_mut().map(|s| s.sizes.insert(id.raw(), owner)));
    match kept {
        Some(Some(other)) => other.dispose(),
        Some(None) => {}
        None => {
            owner.dispose();
            return;
        }
    }
    // Now, as `use_size` starts from the size the node has.
    send(ui.frame(id).map(|f| f.size).unwrap_or(Size::ZERO));
}

/// The titles that lead to the item with the app's id `id` in `entries`:
/// its submenus', then its own.
fn path_to(entries: &[MenuEntry], id: u32) -> Option<Vec<String>> {
    entries.iter().find_map(|entry| match entry {
        MenuEntry::Item(item) if item.id == id => Some(vec![item.title.clone()]),
        MenuEntry::Submenu(menu) => {
            let mut path = path_to(&menu.entries, id)?;
            path.insert(0, menu.title.clone());
            Some(path)
        }
        _ => None,
    })
}

/// The titles that lead to the item with the app's id `id` in its menu
/// bars (`MIMI_MENU_TARGET_MENU_BAR`, the app's then its windows') or the
/// tray's menu (`…_TRAY`), as the app set them: a menu's, its submenus',
/// then the item's, as the Rust test kit chooses an item. The platform's
/// items have ids of their own.
pub(crate) fn menu_item_path(target: MimiMenuTarget, id: u32) -> Option<Vec<String>> {
    STATE.with(|s| {
        let s = s.borrow();
        let s = s.as_ref()?;
        match target {
            MIMI_MENU_TARGET_TRAY => path_to(&s.tray_entries, id),
            MIMI_MENU_TARGET_MENU_BAR => {
                let mut bars: Vec<_> = s.menu_bars.iter().collect();
                // The app's (0) first, as the Rust test kit looks.
                bars.sort_by_key(|(window, _)| **window);
                bars.into_iter().find_map(|(_, (_, menus))| {
                    menus.get_untracked().into_iter().find_map(|menu| {
                        let mut path = path_to(&menu.entries, id)?;
                        path.insert(0, menu.title);
                        Some(path)
                    })
                })
            }
            _ => None,
        }
    })
}
