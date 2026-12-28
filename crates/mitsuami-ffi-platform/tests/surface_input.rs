//! One surface's pointer lock and keyboard grab against another's, and the
//! grab against keys already down, in a real instance with real input: the
//! mouse's clip and Raw Input registration and the keyboard hook are the
//! process's, which no synthesized input reaches. Windows' own, on WinUI
//! and Win32.
//!
//! It takes the foreground, holds the pointer and presses F24 for a few
//! seconds, so it runs only with `MITSUAMI_NATIVE=1 MITSUAMI_SHOW_WINDOWS=1`.

#[cfg(windows)]
mod checks {
    use std::cell::{Cell, RefCell};
    use std::ffi::c_void;

    use mitsuami_ffi::*;

    thread_local! {
        static INSTANCE: Cell<MimiInstance> = const { Cell::new(MimiInstance(0)) };
        static SURFACES: Cell<[MimiNode; 2]> = const { Cell::new([MimiNode::NULL; 2]) };
        static STEP: Cell<u32> = const { Cell::new(0) };
        static NOT_IN_FRONT: Cell<bool> = const { Cell::new(false) };
        static LOCKS_ENDED: RefCell<Vec<MimiNode>> = const { RefCell::new(Vec::new()) };
        static GRABS_ENDED: RefCell<Vec<MimiNode>> = const { RefCell::new(Vec::new()) };
        /// F24's presses and releases, by the surface that heard them.
        static KEYS: RefCell<Vec<(MimiNode, bool)>> = const { RefCell::new(Vec::new()) };
        /// What didn't hold. Asserted once the input is let go.
        static WRONG: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    }

    const TITLE: &std::ffi::CStr = c"Mitsuami surface input test";
    /// No keyboard has it, and nothing uses it.
    const F24: u16 = 0x87;
    const F24_SCAN: u16 = 0x76;

    #[repr(C)]
    #[derive(Clone, Copy, Default, PartialEq)]
    struct Rect([i32; 4]);

    #[repr(C)]
    struct RawDevice {
        page: u16,
        usage: u16,
        flags: u32,
        target: isize,
    }

    /// `INPUT` with its keyboard member, padded as the mouse's is longer.
    #[repr(C)]
    struct KeyInput {
        kind: u32,
        /// The member starts at a pointer's alignment.
        pad: u32,
        key: u16,
        scan: u16,
        flags: u32,
        time: u32,
        extra: usize,
        rest: [u8; 8],
    }

    // The crates' bindings have only what the backends use.
    #[link(name = "user32")]
    unsafe extern "system" {
        fn FindWindowA(class: *const i8, title: *const std::ffi::c_char) -> isize;
        fn SetForegroundWindow(window: isize) -> i32;
        fn GetForegroundWindow() -> isize;
        fn GetClipCursor(rect: *mut Rect) -> i32;
        fn GetSystemMetrics(index: i32) -> i32;
        fn GetRegisteredRawInputDevices(devices: *mut RawDevice, count: *mut u32, size: u32) -> u32;
        fn SendInput(count: u32, inputs: *const KeyInput, size: i32) -> u32;
        fn GetAsyncKeyState(key: i32) -> i16;
    }

    fn window() -> isize {
        unsafe { FindWindowA(std::ptr::null(), TITLE.as_ptr()) }
    }

    /// The pointer is held to less than the whole desktop.
    fn clipped() -> bool {
        let mut rect = Rect::default();
        unsafe { GetClipCursor(&mut rect) };
        let Rect([left, top, right, bottom]) = rect;
        // SM_CXVIRTUALSCREEN and SM_CYVIRTUALSCREEN.
        right - left < unsafe { GetSystemMetrics(78) } || bottom - top < unsafe { GetSystemMetrics(79) }
    }

    /// The mouse's Raw Input comes to a window of ours.
    fn raw_mouse() -> bool {
        let mut devices: [RawDevice; 8] = std::array::from_fn(|_| RawDevice { page: 0, usage: 0, flags: 0, target: 0 });
        let mut count = devices.len() as u32;
        let size = size_of::<RawDevice>() as u32;
        let found = unsafe { GetRegisteredRawInputDevices(devices.as_mut_ptr(), &mut count, size) };
        found != u32::MAX && devices[..found as usize].iter().any(|d| d.page == 1 && d.usage == 2 && d.target != 0)
    }

    /// A real press or release, only while our window would get it.
    fn send(pressed: bool) {
        if unsafe { GetForegroundWindow() } != window() {
            return wrong("the window stayed in front");
        }
        let flags = if pressed { 0 } else { 2 };
        let input = KeyInput { kind: 1, pad: 0, key: F24, scan: F24_SCAN, flags, time: 0, extra: 0, rest: [0; 8] };
        assert_eq!(unsafe { SendInput(1, &input, size_of::<KeyInput>() as i32) }, 1);
    }

    /// Whether Windows holds the key down.
    fn held() -> bool {
        unsafe { GetAsyncKeyState(F24 as i32) < 0 }
    }

    fn wrong(what: &'static str) {
        WRONG.with(|w| w.borrow_mut().push(what));
    }

    fn check(holds: bool, what: &'static str) {
        if !holds {
            wrong(what);
        }
    }

    fn set(node: MimiNode, property: MimiBoolProperty, on: bool) {
        assert_eq!(mimiSetBoolProperty(node, property, if on { MIMI_TRUE } else { MIMI_FALSE }), MIMI_SUCCESS);
    }

    fn has(node: MimiNode, property: MimiBoolProperty) -> bool {
        let (mut set, mut value) = (MIMI_FALSE, MIMI_FALSE);
        assert_eq!(unsafe { mimiGetBoolProperty(node, property, &mut set, &mut value) }, MIMI_SUCCESS);
        value == MIMI_TRUE
    }

    fn node(kind: MimiNodeKind, parent: MimiNode) -> MimiNode {
        let info = MimiNodeCreateInfo {
            r#type: MIMI_TYPE_NODE_CREATE_INFO,
            next: std::ptr::null(),
            flags: 0,
            kind,
            parent,
            userData: std::ptr::null_mut(),
            text: std::ptr::null(),
        };
        let mut made = MimiNode::NULL;
        assert_eq!(unsafe { mimiCreateNode(INSTANCE.with(Cell::get), &info, &mut made) }, MIMI_SUCCESS);
        made
    }

    fn open() {
        let info = MimiWindowCreateInfo {
            r#type: MIMI_TYPE_WINDOW_CREATE_INFO,
            next: std::ptr::null(),
            flags: 0,
            userData: std::ptr::null_mut(),
            title: TITLE.as_ptr(),
            size: MimiExtent2Df { width: 300.0, height: 300.0 },
            sizing: MIMI_WINDOW_SIZING_FIXED,
        };
        let mut window = MimiNode::NULL;
        assert_eq!(unsafe { mimiCreateWindow(INSTANCE.with(Cell::get), &info, &mut window) }, MIMI_SUCCESS);
        let content = node(MIMI_NODE_KIND_CONTAINER, window);
        let surface = || {
            let surface = node(MIMI_NODE_KIND_GPU_SURFACE, content);
            // Zeroed: only what the mask names is read.
            let mut layout = MimiLayoutInfo { r#type: MIMI_TYPE_LAYOUT_INFO, ..unsafe { std::mem::zeroed() } };
            layout.mask = MIMI_LAYOUT_WIDTH_BIT | MIMI_LAYOUT_HEIGHT_BIT;
            layout.width = MimiLength { unit: MIMI_LENGTH_UNIT_POINTS, value: 200.0 };
            layout.height = MimiLength { unit: MIMI_LENGTH_UNIT_POINTS, value: 100.0 };
            assert_eq!(unsafe { mimiSetLayout(surface, &layout) }, MIMI_SUCCESS);
            set(surface, MIMI_BOOL_PROPERTY_TAKES_INPUT, true);
            surface
        };
        SURFACES.with(|s| s.set([surface(), surface()]));
    }

    /// One thing a turn: the hook and the events come between.
    fn step(step: u32) -> bool {
        const LOCK: MimiBoolProperty = MIMI_BOOL_PROPERTY_POINTER_LOCK;
        const GRAB: MimiBoolProperty = MIMI_BOOL_PROPERTY_KEYBOARD_GRAB;
        let [first, second] = SURFACES.with(Cell::get);
        match step {
            0 => _ = unsafe { SetForegroundWindow(window()) },
            1 => {
                if unsafe { GetForegroundWindow() } != window() {
                    NOT_IN_FRONT.with(|n| n.set(true));
                    return false;
                }
                set(first, LOCK, true);
            }
            2 => {
                check(has(first, LOCK) && clipped() && raw_mouse(), "the first locks the pointer");
                set(second, LOCK, true);
            }
            3 => {
                check(LOCKS_ENDED.with(|e| *e.borrow() == [first]), "the first hears its lock end");
                check(has(second, LOCK), "the second has the lock");
                set(first, LOCK, false);
            }
            4 => {
                check(clipped() && raw_mouse(), "the second keeps the pointer as the first lets go");
                set(second, LOCK, false);
            }
            5 => {
                check(!clipped() && !raw_mouse(), "the pointer is free again");
                set(first, GRAB, true);
            }
            6 => {
                check(has(first, GRAB), "the first grabs the keyboard");
                set(second, GRAB, true);
            }
            7 => {
                check(GRABS_ENDED.with(|e| *e.borrow() == [first]), "the first hears its grab end");
                check(has(second, GRAB), "the second has the grab");
                send(true);
            }
            8 => {
                check(KEYS.with(|k| *k.borrow() == [(second, true)]), "the second hears the key");
                check(!held(), "the second's hook keeps the key from Windows");
                send(false);
            }
            9 => {
                check(KEYS.with(|k| *k.borrow() == [(second, true), (second, false)]), "and its release");
                set(second, GRAB, false);
            }
            // A key down before the grab, let go in it.
            10 => {
                KEYS.with(|k| k.borrow_mut().clear());
                send(true);
            }
            11 => {
                check(held(), "Windows has a key pressed with no grab");
                set(second, GRAB, true);
            }
            12 => send(false),
            13 => {
                check(!held(), "Windows hears the release of a key down before the grab");
                check(KEYS.with(|k| k.borrow().last() == Some(&(second, false))), "the surface does too");
                set(second, GRAB, false);
            }
            // The same, the key repeating as it's held.
            14 => {
                if held() {
                    send(false);
                }
            }
            15 => send(true),
            16 => set(second, GRAB, true),
            17 => send(true),
            18 => send(false),
            19 => {
                check(!held(), "Windows hears the release of a key that repeated in the grab");
                set(second, GRAB, false);
            }
            20 => {
                if held() {
                    send(false);
                }
            }
            _ => return false,
        }
        true
    }

    unsafe extern "C" fn on_event(event: *const MimiEventDataBaseHeader, _user: *mut c_void) {
        let instance = INSTANCE.with(Cell::get);
        match unsafe { (*event).r#type } {
            MIMI_TYPE_EVENT_DATA_INSTANCE_READY => {
                open();
                let info = MimiTimerCreateInfo {
                    r#type: MIMI_TYPE_TIMER_CREATE_INFO,
                    next: std::ptr::null(),
                    flags: MIMI_TIMER_CREATE_REPEAT_BIT,
                    intervalMilliseconds: 150,
                    userData: std::ptr::null_mut(),
                };
                let mut timer = MimiTimer(0);
                assert_eq!(unsafe { mimiCreateTimer(instance, &info, &mut timer) }, MIMI_SUCCESS);
            }
            MIMI_TYPE_EVENT_DATA_TIMER_FIRED => {
                if !step(STEP.with(|s| s.replace(s.get() + 1))) {
                    assert_eq!(mimiRequestExit(instance), MIMI_SUCCESS);
                }
            }
            MIMI_TYPE_EVENT_DATA_POINTER_LOCK_ENDED => {
                let node = unsafe { (*event.cast::<MimiEventDataPointerLockEnded>()).node };
                LOCKS_ENDED.with(|e| e.borrow_mut().push(node));
            }
            MIMI_TYPE_EVENT_DATA_KEYBOARD_GRAB_ENDED => {
                let node = unsafe { (*event.cast::<MimiEventDataKeyboardGrabEnded>()).node };
                GRABS_ENDED.with(|e| e.borrow_mut().push(node));
            }
            MIMI_TYPE_EVENT_DATA_SURFACE_KEY => {
                let key = unsafe { &*event.cast::<MimiEventDataSurfaceKey>() };
                KEYS.with(|k| k.borrow_mut().push((key.node, key.pressed == MIMI_TRUE)));
            }
            _ => {}
        }
    }

    pub fn run() {
        mitsuami_test::init_native_platform();
        let info = MimiInstanceCreateInfo {
            r#type: MIMI_TYPE_INSTANCE_CREATE_INFO,
            next: std::ptr::null(),
            flags: 0,
            applicationInfo: MimiApplicationInfo {
                id: c"com.example.SurfaceInput".as_ptr(),
                name: c"Surface input".as_ptr(),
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
        assert_eq!(unsafe { mimiCreateInstance(&info, &mut instance) }, MIMI_SUCCESS);
        INSTANCE.with(|i| i.set(instance));
        assert_eq!(mimiRunInstance(instance), MIMI_SUCCESS);
        assert_eq!(mimiDestroyInstance(instance), MIMI_SUCCESS);
        if NOT_IN_FRONT.with(Cell::get) {
            return println!("Windows kept the window from the front: no run");
        }
        let wrong = WRONG.with(|w| w.take());
        assert!(wrong.is_empty(), "didn't hold: {wrong:#?}");
        println!("surfaces took the pointer and the keyboard from each other, and gave keys back");
    }
}

fn main() {
    let on = |name| std::env::var(name).is_ok_and(|v| v == "1");
    if cfg!(windows) && on("MITSUAMI_NATIVE") && on("MITSUAMI_SHOW_WINDOWS") {
        #[cfg(windows)]
        checks::run();
    } else {
        println!("not Windows, or MITSUAMI_NATIVE and MITSUAMI_SHOW_WINDOWS aren't 1: no run");
    }
}
