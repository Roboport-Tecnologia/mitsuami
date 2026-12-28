//! A menu bar's shortcut, pressed through `MIMI_ROP_testing`, chooses its
//! item. GTK runs the item's action at once, inside the press, while the
//! core had its tree borrowed: the action's callback panicked where it
//! can't unwind, and the process aborted (pymitsuami's test, 2026-12-13).
//! Pressed at a text field too, which passes on what it doesn't edit
//! with: Kirigami took keys only where a node's own keys did, and GTK's
//! and Kirigami's text fields refused keys with modifiers (pymitsuami).
//! And a window's own menu bar's, set once the window shows, as an app's
//! page brings it, pressed at the window; and one pressed at a focused
//! list, which passes on what it doesn't move with (mitsuamia's flows on
//! Kirigami, which this doesn't reproduce: they pass here, offscreen too).
//! And a window an item's action opens, whose own shortcut is pressed in
//! the same turn: Kirigami's key went to it before it showed.
//! On Windows and macOS, a disabled item's shortcut too, which nothing takes, and
//! Copy at the text field, whose editing it is.
//! Its own binary: the platform runs here, with its own menus, as an app
//! runs it; a test's instance shows menus only to the test kit.

use std::cell::Cell;
use std::ffi::c_void;

use mitsuami_ffi::*;
use mitsuami_ffi_platform::testing::*;

mitsuami_ffi::extensions![; mitsuami_ffi_platform::EXTENSIONS];

thread_local! {
    static INSTANCE: Cell<MimiInstance> = const { Cell::new(MimiInstance(0)) };
    /// Where each shortcut is pressed, in turn: Save at a button and at a
    /// text field, Run (the window's own menu bar's) at the window, Back at
    /// a focused list.
    static AT: Cell<[(MimiNode, MimiShortcut); 4]> = const { Cell::new([(MimiNode::NULL, SAVE); 4]) };
    static PRESSED: std::cell::RefCell<Vec<MimiResult>> = const { std::cell::RefCell::new(Vec::new()) };
    static LATE: Cell<bool> = const { Cell::new(false) };
    /// The editor Edit Notes opens.
    static EDITOR: Cell<MimiNode> = const { Cell::new(MimiNode::NULL) };
    static CHOSEN: std::cell::RefCell<Vec<u32>> = const { std::cell::RefCell::new(Vec::new()) };
}

const SAVE: MimiShortcut =
    MimiShortcut { key: MIMI_KEY_CHARACTER, character: 's' as u32, modifiers: MIMI_SHORTCUT_MODIFIER_PRIMARY_BIT };
const RUN: MimiShortcut =
    MimiShortcut { key: MIMI_KEY_CHARACTER, character: 'r' as u32, modifiers: MIMI_SHORTCUT_MODIFIER_PRIMARY_BIT };
const BACK: MimiShortcut = MimiShortcut { key: MIMI_KEY_LEFT, character: 0, modifiers: MIMI_SHORTCUT_MODIFIER_ALT_BIT };
const EDIT: MimiShortcut =
    MimiShortcut { key: MIMI_KEY_CHARACTER, character: 'e' as u32, modifiers: MIMI_SHORTCUT_MODIFIER_PRIMARY_BIT };
const COPY: MimiShortcut =
    MimiShortcut { key: MIMI_KEY_CHARACTER, character: 'c' as u32, modifiers: MIMI_SHORTCUT_MODIFIER_PRIMARY_BIT };
/// A disabled item's.
const PRINT: MimiShortcut =
    MimiShortcut { key: MIMI_KEY_CHARACTER, character: 'p' as u32, modifiers: MIMI_SHORTCUT_MODIFIER_PRIMARY_BIT };
/// Finder's Move to Trash: its key's character isn't its key equivalent's.
const TRASH: MimiShortcut =
    MimiShortcut { key: MIMI_KEY_BACKSPACE, character: 0, modifiers: MIMI_SHORTCUT_MODIFIER_PRIMARY_BIT };
const BOLD: MimiShortcut =
    MimiShortcut { key: MIMI_KEY_CHARACTER, character: 'b' as u32, modifiers: MIMI_SHORTCUT_MODIFIER_PRIMARY_BIT };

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

/// A row: its text.
unsafe extern "C" fn build_row(list: MimiNode, row: MimiNode, key: MimiRowKey, _user: *mut c_void) {
    let mut instance = MimiInstance(0);
    assert_eq!(unsafe { mimiGetNodeInstance(list, &mut instance) }, MIMI_SUCCESS);
    let text = std::ffi::CString::new(format!("Row {key}")).unwrap();
    let info = MimiNodeCreateInfo {
        r#type: MIMI_TYPE_NODE_CREATE_INFO,
        next: std::ptr::null(),
        flags: 0,
        kind: MIMI_NODE_KIND_TEXT,
        parent: row,
        userData: std::ptr::null_mut(),
        text: text.as_ptr(),
    };
    let mut made = MimiNode::NULL;
    assert_eq!(unsafe { mimiCreateNode(instance, &info, &mut made) }, MIMI_SUCCESS);
}

/// The editor Edit Notes opens: as high as its field, with Bold in its
/// own menu bar.
fn open_editor(instance: MimiInstance) {
    let info = MimiWindowCreateInfo {
        r#type: MIMI_TYPE_WINDOW_CREATE_INFO,
        next: std::ptr::null(),
        flags: MIMI_WINDOW_CREATE_DESTROY_ON_CLOSE_BIT,
        userData: std::ptr::null_mut(),
        title: c"Editor".as_ptr(),
        size: MimiExtent2Df { width: 240.0, height: 0.0 },
        sizing: MIMI_WINDOW_SIZING_FOLLOW_CONTENT_HEIGHT,
    };
    let mut editor = MimiNode::NULL;
    assert_eq!(unsafe { mimiCreateWindow(instance, &info, &mut editor) }, MIMI_SUCCESS);
    let field = MimiNodeCreateInfo {
        r#type: MIMI_TYPE_NODE_CREATE_INFO,
        next: std::ptr::null(),
        flags: 0,
        kind: MIMI_NODE_KIND_TEXT_INPUT,
        parent: editor,
        userData: std::ptr::null_mut(),
        text: std::ptr::null(),
    };
    let mut made = MimiNode::NULL;
    assert_eq!(unsafe { mimiCreateNode(instance, &field, &mut made) }, MIMI_SUCCESS);
    let own = [
        item(MIMI_MENU_ITEM_KIND_SUBMENU_BEGIN, 0, c"Format"),
        MimiMenuItem { shortcut: BOLD, ..item(MIMI_MENU_ITEM_KIND_ITEM, 11, c"Bold") },
        item(MIMI_MENU_ITEM_KIND_SUBMENU_END, 0, c""),
    ];
    assert_eq!(unsafe { mimiSetMenuBar(instance, editor, 3, own.as_ptr()) }, MIMI_SUCCESS);
    EDITOR.with(|e| e.set(editor));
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
            // A sidebar beside the content: on Kirigami the content is the
            // current page, with the page row's own Back (Alt+Left) on.
            let sidebar_info = MimiNodeCreateInfo {
                r#type: MIMI_TYPE_NODE_CREATE_INFO,
                next: std::ptr::null(),
                flags: 0,
                kind: MIMI_NODE_KIND_SIDEBAR,
                parent: window,
                userData: std::ptr::null_mut(),
                text: std::ptr::null(),
            };
            let mut sidebar = MimiNode::NULL;
            assert_eq!(unsafe { mimiCreateNode(instance, &sidebar_info, &mut sidebar) }, MIMI_SUCCESS);
            let places = [MimiSidebarItem {
                r#type: MIMI_TYPE_SIDEBAR_ITEM,
                next: std::ptr::null(),
                title: c"Home".as_ptr(),
                icon: std::ptr::null(),
                subtitle: std::ptr::null(),
                menuItemCount: 0,
                menuItems: std::ptr::null(),
            }];
            let sections = [MimiSidebarSection {
                r#type: MIMI_TYPE_SIDEBAR_SECTION,
                next: std::ptr::null(),
                title: std::ptr::null(),
                itemCount: 1,
                items: places.as_ptr(),
            }];
            assert_eq!(unsafe { mimiSetSidebarSections(sidebar, 1, sections.as_ptr()) }, MIMI_SUCCESS);
            let content_info = MimiNodeCreateInfo { kind: MIMI_NODE_KIND_CONTAINER, ..sidebar_info };
            let mut content = MimiNode::NULL;
            assert_eq!(unsafe { mimiCreateNode(instance, &content_info, &mut content) }, MIMI_SUCCESS);
            // A button, and a text field, which passes on the keys it
            // doesn't edit with.
            let button_info = MimiNodeCreateInfo {
                r#type: MIMI_TYPE_NODE_CREATE_INFO,
                next: std::ptr::null(),
                flags: 0,
                kind: MIMI_NODE_KIND_BUTTON,
                parent: content,
                userData: std::ptr::null_mut(),
                text: c"Share".as_ptr(),
            };
            let mut button = MimiNode::NULL;
            assert_eq!(unsafe { mimiCreateNode(instance, &button_info, &mut button) }, MIMI_SUCCESS);
            let field_info =
                MimiNodeCreateInfo { kind: MIMI_NODE_KIND_TEXT_INPUT, text: std::ptr::null(), ..button_info };
            let mut field = MimiNode::NULL;
            assert_eq!(unsafe { mimiCreateNode(instance, &field_info, &mut field) }, MIMI_SUCCESS);
            let list_info = MimiListCreateInfo {
                r#type: MIMI_TYPE_LIST_CREATE_INFO,
                next: std::ptr::null(),
                parent: content,
                userData: std::ptr::null_mut(),
                moveFlags: 0,
                flags: 0,
                estimatedRowHeight: 0.0,
                pfnBuildRow: Some(build_row),
            };
            let mut list = MimiNode::NULL;
            assert_eq!(unsafe { mimiCreateList(instance, &list_info, &mut list) }, MIMI_SUCCESS);
            let keys = [1u64, 2];
            assert_eq!(unsafe { mimiSetRows(list, 2, keys.as_ptr()) }, MIMI_SUCCESS);
            AT.with(|a| a.set([(button, SAVE), (field, SAVE), (window, RUN), (list, BACK)]));
            let menus = [
                item(MIMI_MENU_ITEM_KIND_SUBMENU_BEGIN, 0, c"File"),
                MimiMenuItem { shortcut: SAVE, ..item(MIMI_MENU_ITEM_KIND_ITEM, 7, c"Save") },
                MimiMenuItem { shortcut: EDIT, ..item(MIMI_MENU_ITEM_KIND_ITEM, 10, c"Edit Notes") },
                MimiMenuItem { shortcut: COPY, ..item(MIMI_MENU_ITEM_KIND_ITEM, 12, c"Copy") },
                MimiMenuItem { shortcut: PRINT, disabled: MIMI_TRUE, ..item(MIMI_MENU_ITEM_KIND_ITEM, 13, c"Print") },
                MimiMenuItem { shortcut: TRASH, ..item(MIMI_MENU_ITEM_KIND_ITEM, 14, c"Move to Trash") },
                item(MIMI_MENU_ITEM_KIND_SUBMENU_END, 0, c""),
                item(MIMI_MENU_ITEM_KIND_SUBMENU_BEGIN, 0, c"Go"),
                MimiMenuItem { shortcut: BACK, ..item(MIMI_MENU_ITEM_KIND_ITEM, 8, c"Back") },
                item(MIMI_MENU_ITEM_KIND_SUBMENU_END, 0, c""),
            ];
            assert_eq!(unsafe { mimiSetMenuBar(instance, MimiNode::NULL, 10, menus.as_ptr()) }, MIMI_SUCCESS);

            assert_eq!(mimiFocusNode(button), MIMI_SUCCESS);
            // Pressed once the window shows, a turn apart; ended whatever
            // happens.
            timer(instance, 300);
        }
        MIMI_TYPE_EVENT_DATA_TIMER_FIRED => {
            let pressed = PRESSED.with(|p| p.borrow().len());
            if pressed == 2 && !LATE.with(Cell::get) {
                LATE.with(|l| l.set(true));
                let window = AT.with(Cell::get)[2].0;
                // The window's own, as a window's menus are (a `MenuBar` in it).
                let own = [
                    item(MIMI_MENU_ITEM_KIND_SUBMENU_BEGIN, 0, c"Machine"),
                    MimiMenuItem { shortcut: RUN, ..item(MIMI_MENU_ITEM_KIND_ITEM, 9, c"Start") },
                    item(MIMI_MENU_ITEM_KIND_SUBMENU_END, 0, c""),
                ];
                assert_eq!(unsafe { mimiSetMenuBar(instance, window, 3, own.as_ptr()) }, MIMI_SUCCESS);
                return timer(instance, 300);
            }
            match AT.with(Cell::get).get(pressed) {
                Some(&(at, shortcut)) => {
                    // A window takes no focus of its own: the key goes to
                    // its focus.
                    if shortcut.character != 'r' as u32 {
                        assert_eq!(mimiFocusNode(at), MIMI_SUCCESS);
                    }
                    let result = unsafe { mimiPressKeyROP(at, &shortcut) };
                    PRESSED.with(|p| p.borrow_mut().push(result));
                    timer(instance, 300);
                }
                // Edit Notes opens an editor, whose own Bold is pressed in
                // the same turn: Kirigami showed a window laid out this
                // turn only as the turn ended, so the key went to a window
                // not shown, without the focus to take it (mitsuamia's).
                None if pressed == AT.with(Cell::get).len() => {
                    let [(button, _), (field, _), (main, _), _] = AT.with(Cell::get);
                    if cfg!(any(windows, target_os = "macos")) {
                        assert_eq!(unsafe { mimiPressKeyROP(button, &PRINT) }, MIMI_ERROR_FEATURE_UNSUPPORTED);
                        // Copy at a text field: XAML's keeps it, and a press
                        // doesn't simulate it; Win32's and AppKit's menus
                        // come first.
                        let kept = mitsuami::toolkit() == mitsuami::Toolkit::WinUI;
                        let copied = unsafe { mimiPressKeyROP(field, &COPY) };
                        assert_eq!(copied, if kept { MIMI_ERROR_FEATURE_UNSUPPORTED } else { MIMI_SUCCESS });
                        assert_eq!(CHOSEN.with(|c| c.borrow().last() == Some(&12)), !kept);
                        CHOSEN.with(|c| c.borrow_mut().retain(|id| *id != 12));
                    }
                    if cfg!(target_os = "macos") {
                        assert_eq!(unsafe { mimiPressKeyROP(button, &TRASH) }, MIMI_SUCCESS);
                        assert_eq!(CHOSEN.with(|c| c.borrow_mut().pop()), Some(14));
                    }
                    let opened = unsafe { mimiPressKeyROP(main, &EDIT) };
                    let editor = EDITOR.with(Cell::get);
                    let bold = if editor == MimiNode::NULL {
                        MIMI_ERROR_HANDLE_INVALID
                    } else {
                        unsafe { mimiPressKeyROP(editor, &BOLD) }
                    };
                    PRESSED.with(|p| p.borrow_mut().extend([opened, bold]));
                    timer(instance, 300);
                }
                None => assert_eq!(mimiRequestExit(instance), MIMI_SUCCESS),
            }
        }
        MIMI_TYPE_EVENT_DATA_MENU_ITEM_CHOSEN => {
            let chosen = unsafe { &*(event as *const MimiEventDataMenuItemChosen) };
            CHOSEN.with(|c| c.borrow_mut().push(chosen.itemId));
            if chosen.itemId == 10 {
                open_editor(instance);
            }
        }
        _ => {}
    }
}

// Linux's platform: GTK's, and Kirigami's on Qt's offscreen one; Windows' and
// macOS', whose windows show for a moment.
fn main() {
    if !std::env::var("MITSUAMI_NATIVE").is_ok_and(|v| v == "1") {
        return println!("MITSUAMI_NATIVE isn't 1: no run");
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
    assert_eq!(PRESSED.with(|p| p.take()), [MIMI_SUCCESS; 6], "the presses");
    assert_eq!(
        CHOSEN.with(|c| c.take()),
        [7, 7, 9, 8, 10, 11],
        "Save from both, the window's Start, Back at the list, Edit Notes, then the editor's Bold"
    );
    println!("a menu bar's shortcut pressed chose its item");
}
