//! An embedded instance (`MIMI_INSTANCE_CREATE_EMBEDDED_BIT`) on this
//! platform's toolkit, turned by `mimiPumpEvents` as a host with a loop of
//! its own turns it. Its own binary: the platform starts here, as a host
//! starts it, not in the test kit's `Ui`.

use std::cell::RefCell;
use std::ffi::{CStr, c_void};
use std::time::{Duration, Instant};

use mitsuami_ffi::*;

mitsuami_ffi::extensions![];

thread_local! {
    /// What the callback heard, in order.
    static HEARD: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    /// What the callback did: a call and its result.
    static DID: RefCell<Vec<(&'static str, MimiResult)>> = const { RefCell::new(Vec::new()) };
    static INSTANCE: std::cell::Cell<MimiInstance> = const { std::cell::Cell::new(MimiInstance(0)) };
}

fn heard() -> Vec<String> {
    HEARD.with(|h| h.borrow().clone())
}

fn did(call: &'static str, result: MimiResult) {
    DID.with(|d| d.borrow_mut().push((call, result)));
}

fn tag(user: *mut c_void) -> String {
    if user.is_null() { String::new() } else { unsafe { CStr::from_ptr(user.cast()) }.to_string_lossy().into() }
}

unsafe extern "C" fn on_event(event: *const MimiEventDataBaseHeader, _user: *mut c_void) {
    let ty = unsafe { (*event).r#type };
    let line = match ty {
        MIMI_TYPE_EVENT_DATA_INSTANCE_READY => {
            let instance = unsafe { (*(event as *const MimiEventDataInstanceReady)).instance };
            INSTANCE.with(|i| i.set(instance));
            // The toolkit started is the one chosen, where a build has two.
            let ui = extend::instance_ui(instance).unwrap_or_else(|_| panic!("the instance's Ui"));
            assert_eq!(ui.toolkit(), mitsuami::toolkit());
            let title = c"Embedded";
            let info = MimiWindowCreateInfo {
                r#type: MIMI_TYPE_WINDOW_CREATE_INFO,
                next: std::ptr::null(),
                flags: 0,
                userData: title.as_ptr() as *mut c_void,
                title: title.as_ptr(),
                size: MimiExtent2Df { width: 320.0, height: 200.0 },
                sizing: MIMI_WINDOW_SIZING_FIXED,
            };
            let mut window = MimiNode::NULL;
            did("mimiCreateWindow", unsafe { mimiCreateWindow(instance, &info, &mut window) });
            "ready".to_string()
        }
        MIMI_TYPE_EVENT_DATA_POSTED => {
            let user = unsafe { (*(event as *const MimiEventDataPosted)).userData };
            let instance = INSTANCE.with(|i| i.get());
            // Neither from inside the callback, but for INSTANCE_ENDED's.
            did("mimiPumpEvents", mimiPumpEvents(instance, 0));
            did("mimiDestroyInstance", mimiDestroyInstance(instance));
            format!("posted {}", tag(user))
        }
        MIMI_TYPE_EVENT_DATA_NODE_DESTROYED => {
            let user = unsafe { (*(event as *const MimiEventDataNodeDestroyed)).nodeUserData };
            format!("destroyed {}", tag(user))
        }
        MIMI_TYPE_EVENT_DATA_INSTANCE_ENDED => {
            let instance = unsafe { (*(event as *const MimiEventDataInstanceEnded)).instance };
            did("mimiDestroyInstance", mimiDestroyInstance(instance));
            "ended".to_string()
        }
        // The window's own (its size, its focus…).
        _ => return,
    };
    HEARD.with(|h| h.borrow_mut().push(line));
}

fn create(flags: MimiInstanceCreateFlags) -> (MimiResult, MimiInstance) {
    let info = MimiInstanceCreateInfo {
        r#type: MIMI_TYPE_INSTANCE_CREATE_INFO,
        next: std::ptr::null(),
        flags,
        applicationInfo: MimiApplicationInfo {
            id: c"com.example.Embedded".as_ptr(),
            name: c"Embedded".as_ptr(),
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
    let result = unsafe { mimiCreateInstance(&info, &mut instance) };
    (result, instance)
}

/// Pumps, a little at a time, until `done`, for at most ten seconds.
fn pump_until(instance: MimiInstance, what: &str, done: impl Fn() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < Duration::from_secs(10), "waited for {what}; heard {:?}", heard());
        let result = mimiPumpEvents(instance, 10_000_000);
        assert!(matches!(result, MIMI_SUCCESS | MIMI_TIMEOUT_EXPIRED), "{result}");
    }
}

fn main() {
    if !std::env::var("MITSUAMI_NATIVE").is_ok_and(|v| v == "1") {
        return println!("MITSUAMI_NATIVE isn't 1: no embedded instance");
    }
    mitsuami_test::init_native_platform();

    // The host's app is the instance.
    let (result, _) = create(MIMI_INSTANCE_CREATE_EMBEDDED_BIT | MIMI_INSTANCE_CREATE_SINGLE_INSTANCE_BIT);
    assert_eq!(result, MIMI_ERROR_VALIDATION_FAILURE);

    let (result, instance) = create(MIMI_INSTANCE_CREATE_EMBEDDED_BIT);
    if cfg!(windows) {
        // WinUI's loop is its own app's.
        assert_eq!(result, MIMI_ERROR_FEATURE_UNSUPPORTED);
        return;
    }
    assert_eq!(result, MIMI_SUCCESS);
    // Ready on the loop's first turn, not inside the call.
    assert!(heard().is_empty());
    assert_eq!(mimiRunInstance(instance), MIMI_ERROR_CALL_ORDER_INVALID);
    pump_until(instance, "ready", || heard() == ["ready"]);
    assert_eq!(DID.with(|d| d.take()), [("mimiCreateWindow", MIMI_SUCCESS)]);

    // Idle, a pump that waits says nothing came.
    let start = Instant::now();
    let mut expired = false;
    while !expired && start.elapsed() < Duration::from_secs(10) {
        expired = mimiPumpEvents(instance, 1_000_000) == MIMI_TIMEOUT_EXPIRED;
    }
    assert!(expired, "a pump with nothing to do expires");

    // From the callback: no pump, and no destroying but when it ended.
    assert_eq!(mimiPostEvent(instance, c"inside".as_ptr() as *mut c_void), MIMI_SUCCESS);
    pump_until(instance, "the post", || heard().len() == 2);
    assert_eq!(heard()[1], "posted inside");
    assert_eq!(
        DID.with(|d| d.take()),
        [("mimiPumpEvents", MIMI_ERROR_CALL_ORDER_INVALID), ("mimiDestroyInstance", MIMI_ERROR_CALL_ORDER_INVALID)]
    );

    // The app ends: its nodes go, then INSTANCE_ENDED, which destroys it.
    assert_eq!(mimiRequestExit(instance), MIMI_SUCCESS);
    pump_until(instance, "the end", || heard().last().is_some_and(|l| l == "ended"));
    assert_eq!(heard()[2..], ["destroyed Embedded", "ended"]);
    assert_eq!(DID.with(|d| d.take()), [("mimiDestroyInstance", MIMI_SUCCESS)]);
    assert_eq!(mimiPumpEvents(instance, 0), MIMI_ERROR_HANDLE_INVALID);

    // Another, which the host destroys while it runs: its nodes go first.
    HEARD.with(|h| h.borrow_mut().clear());
    let (result, instance) = create(MIMI_INSTANCE_CREATE_EMBEDDED_BIT);
    assert_eq!(result, MIMI_SUCCESS);
    pump_until(instance, "ready", || heard() == ["ready"]);
    DID.with(|d| d.take());
    assert_eq!(mimiDestroyInstance(instance), MIMI_SUCCESS);
    assert_eq!(heard(), ["ready", "destroyed Embedded"]);
    // A run instance can't pump.
    let (result, run) = create(0);
    assert_eq!(result, MIMI_SUCCESS);
    assert_eq!(mimiPumpEvents(run, 0), MIMI_ERROR_CALL_ORDER_INVALID);
    assert_eq!(mimiDestroyInstance(run), MIMI_SUCCESS);
    println!("embedded: ok");
}
