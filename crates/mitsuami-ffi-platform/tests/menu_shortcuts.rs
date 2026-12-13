//! A menu bar's shortcut, pressed through `MIMI_ROP_testing`, chooses its
//! item. GTK runs the item's action at once, inside the press, while the
//! core had its tree borrowed: the action's callback panicked where it
//! can't unwind, and the process aborted (pymitsuami's test, 2026-12-13).
//! Its own binary: the platform runs here, with its own menus, as an app
//! runs it; a test's instance shows menus only to the test kit.

use std::cell::Cell;
use std::ffi::c_void;

use mitsuami_ffi::*;
use mitsuami_ffi_platform::testing::*;

mitsuami_ffi::extensions![; mitsuami_ffi_platform::EXTENSIONS];

thread_local! {
    static INSTANCE: Cell<MimiInstance> = const { Cell::new(MimiInstance(0)) };
    static BUTTON: Cell<MimiNode> = const { Cell::new(MimiNode::NULL) };
    static PRESSED: Cell<Option<MimiResult>> = const { Cell::new(None) };
    static CHOSEN: Cell<Option<u32>> = const { Cell::new(None) };
}

const SAVE: MimiShortcut =
    MimiShortcut { key: MIMI_KEY_CHARACTER, character: 's' as u32, modifiers: MIMI_SHORTCUT_MODIFIER_PRIMARY_BIT };

fn item(kind: MimiMenuItemKind, id: u32, title: &'static std::ffi::CStr) -> MimiMenuItem {
    MimiMenuItem {
        r#type: MIMI_TYPE_MENU_ITEM,
        next: std::ptr::null(),
        kind,
        id,
        title: title.as_ptr(),
        check: 0,
        role: 0,
        shortcut: MimiShortcut::default(),
        disabled: MIMI_FALSE,
    }
}

fn timer(instance: MimiInstance, milliseconds: u32) {
    let info = MimiTimerCreateInfo {
        r#type: MIMI_TYPE_TIMER_CREATE_INFO,
        next: std::ptr::null(),
        flags: 0,
        intervalMilliseconds: milliseconds,
        userData: std::ptr::null_mut(),
    };
    let mut handle = MimiTimer(0);
    assert_eq!(unsafe { mimiCreateTimer(instance, &info, &mut handle) }, MIMI_SUCCESS);
}

unsafe extern "C" fn on_event(event: *const MimiEventDataBaseHeader, _user: *mut c_void) {
    let instance = INSTANCE.with(Cell::get);
    match unsafe { (*event).r#type } {
        MIMI_TYPE_EVENT_DATA_INSTANCE_READY => {
            let info = MimiWindowCreateInfo {
                r#type: MIMI_TYPE_WINDOW_CREATE_INFO,
                next: std::ptr::null(),
                flags: 0,
                userData: std::ptr::null_mut(),
                title: c"Menu shortcuts".as_ptr(),
                size: MimiExtent2Df { width: 240.0, height: 120.0 },
                sizing: MIMI_WINDOW_SIZING_FIXED,
            };
            let mut window = MimiNode::NULL;
            assert_eq!(unsafe { mimiCreateWindow(instance, &info, &mut window) }, MIMI_SUCCESS);
            // A button: text fields take keys with modifiers as their own
            // editing.
            let button_info = MimiNodeCreateInfo {
                r#type: MIMI_TYPE_NODE_CREATE_INFO,
                next: std::ptr::null(),
                flags: 0,
                kind: MIMI_NODE_KIND_BUTTON,
                parent: window,
                userData: std::ptr::null_mut(),
                text: c"Share".as_ptr(),
            };
            let mut button = MimiNode::NULL;
            assert_eq!(unsafe { mimiCreateNode(instance, &button_info, &mut button) }, MIMI_SUCCESS);
            BUTTON.with(|b| b.set(button));
            let menus = [
                item(MIMI_MENU_ITEM_KIND_SUBMENU_BEGIN, 0, c"File"),
                MimiMenuItem { shortcut: SAVE, ..item(MIMI_MENU_ITEM_KIND_ITEM, 7, c"Save") },
                item(MIMI_MENU_ITEM_KIND_SUBMENU_END, 0, c""),
            ];
            assert_eq!(unsafe { mimiSetMenuBar(instance, MimiNode::NULL, 3, menus.as_ptr()) }, MIMI_SUCCESS);
            assert_eq!(mimiFocusNode(button), MIMI_SUCCESS);
            // Pressed once the window shows; ended whatever happens.
            timer(instance, 300);
            timer(instance, 1500);
        }
        MIMI_TYPE_EVENT_DATA_TIMER_FIRED => {
            if PRESSED.with(Cell::get).is_none() {
                let pressed = unsafe { mimiPressKeyROP(BUTTON.with(Cell::get), &SAVE) };
                PRESSED.with(|p| p.set(Some(pressed)));
            } else {
                assert_eq!(mimiRequestExit(instance), MIMI_SUCCESS);
            }
        }
        MIMI_TYPE_EVENT_DATA_MENU_ITEM_CHOSEN => {
            let chosen = unsafe { &*(event as *const MimiEventDataMenuItemChosen) };
            CHOSEN.with(|c| c.set(Some(chosen.itemId)));
        }
        _ => {}
    }
}

fn main() {
    if !std::env::var("MITSUAMI_NATIVE").is_ok_and(|v| v == "1") {
        return println!("MITSUAMI_NATIVE isn't 1: no run");
    }
    // GTK's own: Kirigami's and the others' menus are other code.
    if !cfg!(all(target_os = "linux", not(feature = "kde"))) {
        return println!("not GTK: no run");
    }
    mitsuami_test::init_native_platform();
    let name = c"MIMI_ROP_testing";
    let names = [name.as_ptr()];
    let info = MimiInstanceCreateInfo {
        r#type: MIMI_TYPE_INSTANCE_CREATE_INFO,
        next: std::ptr::null(),
        flags: 0,
        applicationInfo: MimiApplicationInfo {
            id: c"com.example.MenuShortcuts".as_ptr(),
            name: c"Menu shortcuts".as_ptr(),
            apiVersion: mimiGetApiVersion(),
        },
        iconName: std::ptr::null(),
        iconFile: std::ptr::null(),
        enabledExtensionCount: 1,
        enabledExtensionNames: names.as_ptr(),
        pfnEventCallback: Some(on_event),
        userData: std::ptr::null_mut(),
    };
    let mut instance = MimiInstance(0);
    assert_eq!(unsafe { mimiCreateInstance(&info, &mut instance) }, MIMI_SUCCESS);
    INSTANCE.with(|i| i.set(instance));
    assert_eq!(mimiRunInstance(instance), MIMI_SUCCESS);
    assert_eq!(mimiDestroyInstance(instance), MIMI_SUCCESS);
    assert_eq!(PRESSED.with(Cell::get), Some(MIMI_SUCCESS), "the press");
    assert_eq!(CHOSEN.with(Cell::get), Some(7), "Save chosen");
    println!("a menu bar's shortcut pressed chose its item");
}
