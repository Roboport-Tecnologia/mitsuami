//! Instances one after another in one process, run (`mimiRunInstance`) and
//! embedded: once one is destroyed, nothing of it calls the app back, as
//! its `userData` may be gone. Its own binary: the platform runs here, as
//! an app runs it.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;

use mitsuami_ffi::*;

mitsuami_ffi::extensions![];

thread_local! {
    /// Which run is on.
    static RUN: Cell<u32> = const { Cell::new(0) };
    /// Each drawing: the run its widget was made in, and the run it came in.
    static DRAWN: RefCell<Vec<(u32, u32)>> = const { RefCell::new(Vec::new()) };
}

unsafe extern "C" fn draw(_drawn: MimiNode, _canvas: MimiCanvas, _size: MimiExtent2Df, user: *mut c_void) {
    // `user` points to the run it was made in, which the test keeps alive
    // and leaves as it was: reading it is safe, and says which run's it is.
    let made_in = unsafe { *(user as *const u32) };
    DRAWN.with(|d| d.borrow_mut().push((made_in, RUN.with(Cell::get))));
}

/// The runs' numbers, which their drawn widgets point to.
static RUNS: [u32; 4] = [1, 2, 3, 4];

unsafe extern "C" fn on_event(event: *const MimiEventDataBaseHeader, _user: *mut c_void) {
    let run = RUN.with(Cell::get);
    match unsafe { (*event).r#type } {
        MIMI_TYPE_EVENT_DATA_INSTANCE_READY => {
            let instance = unsafe { (*(event as *const MimiEventDataInstanceReady)).instance };
            let title = c"Runs";
            let info = MimiWindowCreateInfo {
                r#type: MIMI_TYPE_WINDOW_CREATE_INFO,
                next: std::ptr::null(),
                flags: 0,
                userData: std::ptr::null_mut(),
                title: title.as_ptr(),
                size: MimiExtent2Df { width: 200.0, height: 100.0 },
                sizing: MIMI_WINDOW_SIZING_FIXED,
            };
            let mut window = MimiNode::NULL;
            assert_eq!(unsafe { mimiCreateWindow(instance, &info, &mut window) }, MIMI_SUCCESS);
            // Only the first of each pair draws.
            if run % 2 == 1 {
                let info = MimiDrawnCreateInfo {
                    r#type: MIMI_TYPE_DRAWN_CREATE_INFO,
                    next: std::ptr::null(),
                    flags: 0,
                    parent: window,
                    userData: &RUNS[run as usize - 1] as *const u32 as *mut c_void,
                    size: MimiExtent2Df { width: 50.0, height: 20.0 },
                    actionFlags: 0,
                    pfnDraw: Some(draw),
                };
                let mut drawn = MimiNode::NULL;
                assert_eq!(unsafe { mimiCreateDrawn(instance, &info, &mut drawn) }, MIMI_SUCCESS);
            }
            // In no window, so the platform doesn't take it down with them.
            let loose = MimiNodeCreateInfo {
                r#type: MIMI_TYPE_NODE_CREATE_INFO,
                next: std::ptr::null(),
                flags: 0,
                kind: MIMI_NODE_KIND_TEXT,
                parent: MimiNode::NULL,
                userData: std::ptr::null_mut(),
                text: c"loose".as_ptr(),
            };
            let mut kept = MimiNode::NULL;
            assert_eq!(unsafe { mimiCreateNode(instance, &loose, &mut kept) }, MIMI_SUCCESS);
            // Made last, so it hears its end first, as the run ends: its
            // handler then reaches the others, which haven't heard theirs.
            let text = MimiNodeCreateInfo {
                r#type: MIMI_TYPE_NODE_CREATE_INFO,
                next: std::ptr::null(),
                flags: 0,
                kind: MIMI_NODE_KIND_TEXT,
                parent: window,
                userData: std::ptr::null_mut(),
                text: c"ends first".as_ptr(),
            };
            let mut node = MimiNode::NULL;
            assert_eq!(unsafe { mimiCreateNode(instance, &text, &mut node) }, MIMI_SUCCESS);
            NODES.with(|n| n.set((window, kept, node)));
            // A run ends by itself, a little later, its window still open.
            let timer = MimiTimerCreateInfo {
                r#type: MIMI_TYPE_TIMER_CREATE_INFO,
                next: std::ptr::null(),
                flags: 0,
                intervalMilliseconds: 300,
                userData: std::ptr::null_mut(),
            };
            let mut handle = MimiTimer(0);
            assert_eq!(unsafe { mimiCreateTimer(instance, &timer, &mut handle) }, MIMI_SUCCESS);
            INSTANCE.with(|i| i.set(instance));
        }
        MIMI_TYPE_EVENT_DATA_TIMER_FIRED => {
            assert_eq!(mimiRequestExit(INSTANCE.with(Cell::get)), MIMI_SUCCESS);
        }
        MIMI_TYPE_EVENT_DATA_NODE_DESTROYED => {
            let gone = unsafe { (*(event as *const MimiEventDataNodeDestroyed)).node };
            let (window, kept, first) = NODES.with(Cell::get);
            if gone == first {
                let set = unsafe { mimiSetTextProperty(kept, MIMI_TEXT_PROPERTY_TEXT, c"undone".as_ptr()) };
                let closed = unsafe { mimiSetTextProperty(window, MIMI_TEXT_PROPERTY_TITLE, c"Ending".as_ptr()) };
                SET_AT_END.with(|s| s.set(Some((set, closed))));
            }
        }
        MIMI_TYPE_EVENT_DATA_INSTANCE_ENDED => ENDED.with(|e| e.set(true)),
        _ => {}
    }
}

thread_local! {
    static INSTANCE: Cell<MimiInstance> = const { Cell::new(MimiInstance(0)) };
    static ENDED: Cell<bool> = const { Cell::new(false) };
    /// The run's window, a node in none, and the node that hears its end
    /// first.
    static NODES: Cell<(MimiNode, MimiNode, MimiNode)> =
        const { Cell::new((MimiNode::NULL, MimiNode::NULL, MimiNode::NULL)) };
    /// What setting the node in none and the window returned as that node
    /// heard its end.
    static SET_AT_END: Cell<Option<(MimiResult, MimiResult)>> = const { Cell::new(None) };
}

/// As the run ended, a node's NODE_DESTROYED reached a node that hadn't
/// heard its own, as a Rust app's cleanups reach the `Ui`. A run's window
/// is gone, taken down by the platform as its loop ended, as a node
/// destroyed is before its NODE_DESTROYED; an embedded one's closes only
/// once the host destroys the instance, so it's still there.
fn set_as_it_ended(what: &str, window: MimiResult) {
    assert_eq!(SET_AT_END.with(|s| s.take()), Some((MIMI_SUCCESS, window)), "{what}: the loose node set, the window");
}

/// A new instance, or none where the platform refuses `flags`.
fn create(flags: MimiInstanceCreateFlags) -> Option<MimiInstance> {
    let info = MimiInstanceCreateInfo {
        r#type: MIMI_TYPE_INSTANCE_CREATE_INFO,
        next: std::ptr::null(),
        flags,
        applicationInfo: MimiApplicationInfo {
            id: c"com.example.Runs".as_ptr(),
            name: c"Runs".as_ptr(),
            apiVersion: mimiGetApiVersion(),
        },
        iconName: std::ptr::null(),
        iconFile: std::ptr::null(),
        enabledExtensionCount: 0,
        enabledExtensionNames: std::ptr::null(),
        pfnEventCallback: Some(on_event),
        userData: std::ptr::null_mut(),
    };
    let mut instance = MimiInstance(0);
    match unsafe { mimiCreateInstance(&info, &mut instance) } {
        MIMI_SUCCESS => Some(instance),
        MIMI_ERROR_FEATURE_UNSUPPORTED => None,
        other => panic!("mimiCreateInstance: {other}"),
    }
}

/// No drawing came in a run other than its widget's.
fn drawn_only_in_their_runs(what: &str) {
    let drawn = DRAWN.with(|d| d.take());
    assert!(drawn.iter().any(|(made, _)| *made % 2 == 1), "{what}: nothing was drawn at all");
    let stale: Vec<_> = drawn.iter().filter(|(made, run)| made != run).collect();
    assert!(stale.is_empty(), "{what}: drawn in another run (made in, drawn in): {stale:?}");
}

fn main() {
    if !std::env::var("MITSUAMI_NATIVE").is_ok_and(|v| v == "1") {
        return println!("MITSUAMI_NATIVE isn't 1: no runs");
    }
    mitsuami_test::init_native_platform();

    // Run: the first draws, the second doesn't, and draws none of the
    // first's.
    for run in [1, 2] {
        RUN.with(|r| r.set(run));
        let instance = create(0).expect("a run instance");
        assert_eq!(mimiRunInstance(instance), MIMI_SUCCESS);
        set_as_it_ended("run", MIMI_ERROR_HANDLE_INVALID);
        assert_eq!(mimiDestroyInstance(instance), MIMI_SUCCESS);
    }
    drawn_only_in_their_runs("run");

    // Embedded, where the platform supports it: the same.
    for run in [3, 4] {
        RUN.with(|r| r.set(run));
        ENDED.with(|e| e.set(false));
        let Some(instance) = create(MIMI_INSTANCE_CREATE_EMBEDDED_BIT) else {
            return println!("runs: ok (no embedded instance here)");
        };
        let start = std::time::Instant::now();
        while !ENDED.with(Cell::get) {
            assert!(start.elapsed() < std::time::Duration::from_secs(10), "run {run} didn't end");
            let result = mimiPumpEvents(instance, 10_000_000);
            assert!(matches!(result, MIMI_SUCCESS | MIMI_TIMEOUT_EXPIRED), "{result}");
        }
        set_as_it_ended("embedded", MIMI_SUCCESS);
        assert_eq!(mimiDestroyInstance(instance), MIMI_SUCCESS);
    }
    drawn_only_in_their_runs("embedded");
    println!("runs: ok");
}
