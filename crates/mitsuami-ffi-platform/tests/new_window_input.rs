//! Input given through `MIMI_ROP_testing` in the turn a window opens gets the
//! answers a later turn's does. XAML loads a window's controls at its next
//! frame, so a button was refused as not shown until then, though its state
//! said it was shown (pymitsuami's click test). Windows' own: its windows
//! show for a moment, as this runs a real instance.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::time::{Duration, Instant};

use mitsuami_ffi::*;
use mitsuami_ffi_platform::testing::*;

mitsuami_ffi::extensions![; mitsuami_ffi_platform::EXTENSIONS];

thread_local! {
    static INSTANCE: Cell<MimiInstance> = const { Cell::new(MimiInstance(0)) };
    static CLICKS: Cell<u32> = const { Cell::new(0) };
    static TURNS: Cell<u32> = const { Cell::new(0) };
    static SEEN: RefCell<Vec<(&'static str, MimiResult)>> = const { RefCell::new(Vec::new()) };
}

const SPACE: MimiShortcut = MimiShortcut { key: MIMI_KEY_CHARACTER, character: ' ' as u32, modifiers: 0 };

fn node(
    instance: MimiInstance,
    kind: MimiNodeKind,
    parent: MimiNode,
    text: Option<&'static std::ffi::CStr>,
) -> MimiNode {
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
    assert_eq!(unsafe { mimiCreateNode(instance, &info, &mut made) }, MIMI_SUCCESS);
    made
}

/// Opens a window and gives its controls input at once: a button in a box,
/// one in a scroll view (whose content XAML puts in place as it lays it
/// out), and one hidden, which stays refused, without a wait.
fn open_and_press(instance: MimiInstance) {
    let info = MimiWindowCreateInfo {
        r#type: MIMI_TYPE_WINDOW_CREATE_INFO,
        next: std::ptr::null(),
        flags: 0,
        userData: std::ptr::null_mut(),
        title: c"New window".as_ptr(),
        size: MimiExtent2Df { width: 240.0, height: 160.0 },
        sizing: MIMI_WINDOW_SIZING_FIXED,
    };
    let mut window = MimiNode::NULL;
    assert_eq!(unsafe { mimiCreateWindow(instance, &info, &mut window) }, MIMI_SUCCESS);
    let content = node(instance, MIMI_NODE_KIND_CONTAINER, window, None);
    let button = node(instance, MIMI_NODE_KIND_BUTTON, content, Some(c"Share"));
    // Zeroed otherwise.
    let info = MimiScrollViewCreateInfo {
        r#type: MIMI_TYPE_SCROLL_VIEW_CREATE_INFO,
        parent: content,
        ..unsafe { std::mem::zeroed() }
    };
    let (mut scroll, mut scrolled) = (MimiNode::NULL, MimiNode::NULL);
    assert_eq!(unsafe { mimiCreateScrollView(instance, &info, &mut scroll, &mut scrolled) }, MIMI_SUCCESS);
    let inner = node(instance, MIMI_NODE_KIND_BUTTON, scrolled, Some(c"Inside"));
    let hidden = node(instance, MIMI_NODE_KIND_BUTTON, content, Some(c"Hidden"));
    // Zeroed: only what the mask names is read.
    let mut layout = MimiLayoutInfo { r#type: MIMI_TYPE_LAYOUT_INFO, ..unsafe { std::mem::zeroed() } };
    layout.mask = MIMI_LAYOUT_HIDDEN_BIT;
    layout.hidden = MIMI_TRUE;
    assert_eq!(unsafe { mimiSetLayout(hidden, &layout) }, MIMI_SUCCESS);
    let see = |what, result| SEEN.with(|s| s.borrow_mut().push((what, result)));
    see("click", mimiClickROP(button));
    see("press", unsafe { mimiPressKeyROP(button, &SPACE) });
    see("press inside", unsafe { mimiPressKeyROP(inner, &SPACE) });
    let start = Instant::now();
    see("hidden", mimiClickROP(hidden));
    assert!(start.elapsed() < Duration::from_millis(100), "refused at once: {:?}", start.elapsed());
}

unsafe extern "C" fn on_event(event: *const MimiEventDataBaseHeader, _user: *mut c_void) {
    let instance = INSTANCE.with(Cell::get);
    match unsafe { (*event).r#type } {
        MIMI_TYPE_EVENT_DATA_INSTANCE_READY | MIMI_TYPE_EVENT_DATA_TIMER_FIRED => {
            let turn = TURNS.with(|t| t.replace(t.get() + 1));
            // As the app starts, then as it runs.
            if turn < 2 {
                open_and_press(instance);
                let info = MimiTimerCreateInfo {
                    r#type: MIMI_TYPE_TIMER_CREATE_INFO,
                    next: std::ptr::null(),
                    flags: 0,
                    intervalMilliseconds: 300,
                    userData: std::ptr::null_mut(),
                };
                let mut timer = MimiTimer(0);
                assert_eq!(unsafe { mimiCreateTimer(instance, &info, &mut timer) }, MIMI_SUCCESS);
            } else {
                assert_eq!(mimiRequestExit(instance), MIMI_SUCCESS);
            }
        }
        MIMI_TYPE_EVENT_DATA_CLICKED => CLICKS.with(|c| c.set(c.get() + 1)),
        _ => {}
    }
}

fn main() {
    if !cfg!(windows) || !std::env::var("MITSUAMI_NATIVE").is_ok_and(|v| v == "1") {
        return println!("not Windows, or MITSUAMI_NATIVE isn't 1: no run");
    }
    mitsuami_test::init_native_platform();
    let names = [c"MIMI_ROP_testing".as_ptr()];
    let info = MimiInstanceCreateInfo {
        r#type: MIMI_TYPE_INSTANCE_CREATE_INFO,
        next: std::ptr::null(),
        flags: 0,
        applicationInfo: MimiApplicationInfo {
            id: c"com.example.NewWindowInput".as_ptr(),
            name: c"New window input".as_ptr(),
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
    let turn = [
        ("click", MIMI_ERROR_FEATURE_UNSUPPORTED),
        ("press", MIMI_SUCCESS),
        ("press inside", MIMI_SUCCESS),
        ("hidden", MIMI_ERROR_CALL_ORDER_INVALID),
    ];
    assert_eq!(SEEN.with(|s| s.take()), [turn, turn].concat());
    assert_eq!(CLICKS.with(Cell::get), 4, "each press clicked its button");
    println!("a new window's controls took input at once");
}
