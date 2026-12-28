//! A synthesized Escape dismisses a popover on screen, in a real instance:
//! WinUI took the key and left the popover open, as only tests' unseen
//! windows were closed for (mitsuamia's showcase flow). Then a second
//! instance runs after the first, on the same thread, as apps in one process
//! do. On Windows and macOS: its windows show for a moment.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;

use mitsuami_ffi::*;
use mitsuami_ffi_platform::testing::*;

mitsuami_ffi::extensions![; mitsuami_ffi_platform::EXTENSIONS];

thread_local! {
    static INSTANCE: Cell<MimiInstance> = const { Cell::new(MimiInstance(0)) };
    static POPOVER: Cell<(MimiNode, MimiNode)> = const { Cell::new((MimiNode::NULL, MimiNode::NULL)) };
    static TURNS: Cell<u32> = const { Cell::new(0) };
    /// Each `PopoverShownChanged`'s `shown`.
    static SHOWN: RefCell<Vec<MimiBool32>> = const { RefCell::new(Vec::new()) };
}

const ESCAPE: MimiShortcut = MimiShortcut { key: MIMI_KEY_ESCAPE, character: 0, modifiers: 0 };

fn node(kind: MimiNodeKind, parent: MimiNode, text: Option<&'static std::ffi::CStr>) -> MimiNode {
    let info = MimiNodeCreateInfo {
        r#type: MIMI_TYPE_NODE_CREATE_INFO,
        next: std::ptr::null(),
        flags: 0,
        kind,
        parent,
        userData: std::ptr::null_mut(),
        text: text.map_or(std::ptr::null(), |t| t.as_ptr()),
    };
    let mut made = MimiNode::NULL;
    assert_eq!(unsafe { mimiCreateNode(INSTANCE.with(Cell::get), &info, &mut made) }, MIMI_SUCCESS);
    made
}

/// A window with a popover shown by a box, a text in it.
fn open() {
    let info = MimiWindowCreateInfo {
        r#type: MIMI_TYPE_WINDOW_CREATE_INFO,
        next: std::ptr::null(),
        flags: 0,
        userData: std::ptr::null_mut(),
        title: c"Popover".as_ptr(),
        size: MimiExtent2Df { width: 240.0, height: 160.0 },
        sizing: MIMI_WINDOW_SIZING_FIXED,
    };
    let mut window = MimiNode::NULL;
    assert_eq!(unsafe { mimiCreateWindow(INSTANCE.with(Cell::get), &info, &mut window) }, MIMI_SUCCESS);
    let content = node(MIMI_NODE_KIND_CONTAINER, window, None);
    node(MIMI_NODE_KIND_BUTTON, content, Some(c"Contains in"));
    let popover = node(MIMI_NODE_KIND_POPOVER, content, None);
    let text = node(MIMI_NODE_KIND_TEXT, popover, Some(c"develop"));
    assert_eq!(mimiSetBoolProperty(popover, MIMI_BOOL_PROPERTY_POPOVER_SHOWN, MIMI_TRUE), MIMI_SUCCESS);
    POPOVER.with(|p| p.set((popover, text)));
}

fn shown(popover: MimiNode) -> MimiBool32 {
    let (mut set, mut value) = (MIMI_FALSE, MIMI_FALSE);
    let got = unsafe { mimiGetBoolProperty(popover, MIMI_BOOL_PROPERTY_POPOVER_SHOWN, &mut set, &mut value) };
    assert_eq!(got, MIMI_SUCCESS);
    value
}

fn next_turn() {
    let info = MimiTimerCreateInfo {
        r#type: MIMI_TYPE_TIMER_CREATE_INFO,
        next: std::ptr::null(),
        flags: 0,
        intervalMilliseconds: 500,
        userData: std::ptr::null_mut(),
    };
    let mut timer = MimiTimer(0);
    assert_eq!(unsafe { mimiCreateTimer(INSTANCE.with(Cell::get), &info, &mut timer) }, MIMI_SUCCESS);
}

unsafe extern "C" fn on_event(event: *const MimiEventDataBaseHeader, _user: *mut c_void) {
    match unsafe { (*event).r#type } {
        MIMI_TYPE_EVENT_DATA_INSTANCE_READY => {
            open();
            next_turn();
        }
        MIMI_TYPE_EVENT_DATA_TIMER_FIRED => {
            let (popover, text) = POPOVER.with(Cell::get);
            if TURNS.with(|t| t.replace(t.get() + 1)).is_multiple_of(2) {
                assert_eq!(shown(popover), MIMI_TRUE, "it shows before the key");
                assert_eq!(unsafe { mimiPressKeyROP(text, &ESCAPE) }, MIMI_SUCCESS);
                next_turn();
            } else {
                assert_eq!(shown(popover), MIMI_FALSE, "Escape dismissed it");
                assert_eq!(mimiRequestExit(INSTANCE.with(Cell::get)), MIMI_SUCCESS);
            }
        }
        MIMI_TYPE_EVENT_DATA_POPOVER_SHOWN_CHANGED => {
            let shown = unsafe { (*event.cast::<MimiEventDataPopoverShownChanged>()).shown };
            SHOWN.with(|s| s.borrow_mut().push(shown));
        }
        _ => {}
    }
}

fn run() {
    let names = [c"MIMI_ROP_testing".as_ptr()];
    let info = MimiInstanceCreateInfo {
        r#type: MIMI_TYPE_INSTANCE_CREATE_INFO,
        next: std::ptr::null(),
        flags: 0,
        applicationInfo: MimiApplicationInfo {
            id: c"com.example.PopoverEscape".as_ptr(),
            name: c"Popover".as_ptr(),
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
}

fn main() {
    let runs = cfg!(any(windows, target_os = "macos"));
    if !runs || !std::env::var("MITSUAMI_NATIVE").is_ok_and(|v| v == "1") {
        return println!("not Windows or macOS, or MITSUAMI_NATIVE isn't 1: no run");
    }
    mitsuami_test::init_native_platform();
    run();
    assert_eq!(SHOWN.with(|s| s.take()), [MIMI_FALSE], "the app heard it once");
    run();
    assert_eq!(SHOWN.with(|s| s.take()), [MIMI_FALSE], "the second instance's too");
    println!("Escape dismissed a popover on screen, in two instances one after the other");
}
