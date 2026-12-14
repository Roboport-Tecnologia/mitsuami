//! A node's menus (a context menu, a menu button's) as `mimiSetMenu`
//! takes them: the model's entries flattened, submenus between a begin and
//! an end.

use std::ffi::CString;

use mitsuami_model::backend::Key;
use mitsuami_model::services::{MenuCheck, MenuEntry, MenuRole, Shortcut};
use mitsuami_sys as sys;

/// Menu items as the C API takes them, with the titles they point to.
pub(crate) struct Items {
    _titles: Vec<CString>,
    pub items: Vec<sys::MimiMenuItem>,
}

impl Items {
    pub(crate) fn new(entries: &[MenuEntry]) -> Items {
        let mut titles = Vec::new();
        let mut items = Vec::new();
        flatten(entries, &mut titles, &mut items);
        // The titles are boxed in their CStrings: moving the Vec keeps them.
        Items { _titles: titles, items }
    }

    pub(crate) fn count(&self) -> u32 {
        u32::try_from(self.items.len()).unwrap_or(u32::MAX)
    }

    pub(crate) fn as_ptr(&self) -> *const sys::MimiMenuItem {
        if self.items.is_empty() { std::ptr::null() } else { self.items.as_ptr() }
    }
}

fn flatten(entries: &[MenuEntry], titles: &mut Vec<CString>, items: &mut Vec<sys::MimiMenuItem>) {
    let title = |text: &str, titles: &mut Vec<CString>| {
        let text = CString::new(text.replace('\0', "")).unwrap_or_default();
        let pointer = text.as_ptr();
        titles.push(text);
        pointer
    };
    for entry in entries {
        match entry {
            MenuEntry::Item(item) => {
                let title = title(&item.title, titles);
                items.push(sys::MimiMenuItem {
                    r#type: sys::MIMI_TYPE_MENU_ITEM,
                    title,
                    kind: sys::MIMI_MENU_ITEM_KIND_ITEM,
                    id: item.id,
                    check: match item.check {
                        MenuCheck::None => sys::MIMI_MENU_CHECK_NONE,
                        MenuCheck::Check(false) => sys::MIMI_MENU_CHECK_CHECKBOX_OFF,
                        MenuCheck::Check(true) => sys::MIMI_MENU_CHECK_CHECKBOX_ON,
                        MenuCheck::Radio(false) => sys::MIMI_MENU_CHECK_RADIO_OFF,
                        MenuCheck::Radio(true) => sys::MIMI_MENU_CHECK_RADIO_ON,
                    },
                    role: match item.role {
                        MenuRole::None => sys::MIMI_MENU_ROLE_NONE,
                        MenuRole::About => sys::MIMI_MENU_ROLE_ABOUT,
                        MenuRole::Settings => sys::MIMI_MENU_ROLE_SETTINGS,
                        MenuRole::Quit => sys::MIMI_MENU_ROLE_QUIT,
                    },
                    shortcut: item.shortcut.as_ref().map(shortcut).unwrap_or_default(),
                    disabled: if item.enabled { sys::MIMI_FALSE } else { sys::MIMI_TRUE },
                    ..Default::default()
                });
            }
            MenuEntry::Separator => items.push(sys::MimiMenuItem {
                r#type: sys::MIMI_TYPE_MENU_ITEM,
                kind: sys::MIMI_MENU_ITEM_KIND_SEPARATOR,
                ..Default::default()
            }),
            MenuEntry::Submenu(menu) => {
                let title = title(&menu.title, titles);
                items.push(sys::MimiMenuItem {
                    r#type: sys::MIMI_TYPE_MENU_ITEM,
                    title,
                    kind: sys::MIMI_MENU_ITEM_KIND_SUBMENU_BEGIN,
                    ..Default::default()
                });
                flatten(&menu.entries, titles, items);
                items.push(sys::MimiMenuItem {
                    r#type: sys::MIMI_TYPE_MENU_ITEM,
                    kind: sys::MIMI_MENU_ITEM_KIND_SUBMENU_END,
                    ..Default::default()
                });
            }
        }
    }
}

/// A shortcut as the C API has it.
pub(crate) fn shortcut(shortcut: &Shortcut) -> sys::MimiShortcut {
    let (key, character) = match shortcut.key {
        Key::Char(c) => (sys::MIMI_KEY_CHARACTER, u32::from(c)),
        Key::Enter => (sys::MIMI_KEY_ENTER, 0),
        Key::Escape => (sys::MIMI_KEY_ESCAPE, 0),
        Key::Tab => (sys::MIMI_KEY_TAB, 0),
        Key::Backspace => (sys::MIMI_KEY_BACKSPACE, 0),
        Key::Delete => (sys::MIMI_KEY_DELETE, 0),
        Key::Up => (sys::MIMI_KEY_UP, 0),
        Key::Down => (sys::MIMI_KEY_DOWN, 0),
        Key::Left => (sys::MIMI_KEY_LEFT, 0),
        Key::Right => (sys::MIMI_KEY_RIGHT, 0),
        Key::Home => (sys::MIMI_KEY_HOME, 0),
        Key::End => (sys::MIMI_KEY_END, 0),
        Key::PageUp => (sys::MIMI_KEY_PAGE_UP, 0),
        Key::PageDown => (sys::MIMI_KEY_PAGE_DOWN, 0),
        Key::F(n) => (sys::MIMI_KEY_FUNCTION, u32::from(n)),
    };
    let bit = |on: bool, bit: sys::MimiShortcutModifierFlags| if on { bit } else { 0 };
    sys::MimiShortcut {
        key,
        character,
        modifiers: bit(shortcut.primary, sys::MIMI_SHORTCUT_MODIFIER_PRIMARY_BIT)
            | bit(shortcut.shift, sys::MIMI_SHORTCUT_MODIFIER_SHIFT_BIT)
            | bit(shortcut.alt, sys::MIMI_SHORTCUT_MODIFIER_ALT_BIT),
    }
}
