//! WinUI's app-wide choices (the menu bar's and toolbar's places, where
//! windows open, the menu bar in full screen) are set after making the
//! instance and before running it, as an app sets them, and refused once
//! it runs. Its own binary: the platform runs here, as an app runs it. A
//! test's instance, attached to the test kit's `Ui`, never runs, so it
//! would let them through either way (they once asked for a `Ui` there is
//! only while it runs, and no call got through both).

mitsuami_ffi::extensions![; mitsuami_ffi_platform::EXTENSIONS];

#[cfg(all(windows, not(feature = "win32")))]
mod winui {
    use std::cell::Cell;
    use std::ffi::c_void;

    use mitsuami_ffi::*;
    use mitsuami_ffi_platform::winui_native::*;

    thread_local! {
        static INSTANCE: Cell<MimiInstance> = const { Cell::new(MimiInstance(0)) };
        /// What each choice said while the instance ran, once it was ready.
        static IN_RUN: Cell<Option<[MimiResult; 4]>> = const { Cell::new(None) };
    }

    /// Each choice set to one that isn't its default, in order.
    fn choose(instance: MimiInstance) -> [MimiResult; 4] {
        [
            mimiSetMenuBarPlaceROP(instance, MIMI_MENU_BAR_PLACE_IN_TITLE_BAR_ROP),
            mimiSetToolbarPlaceROP(instance, MIMI_TOOLBAR_PLACE_IN_TITLE_BAR_END_ROP),
            mimiSetWindowPlacementROP(instance, MIMI_WINDOW_PLACEMENT_CENTRED_ROP),
            mimiSetFullScreenMenuBarROP(instance, MIMI_FULL_SCREEN_MENU_BAR_AT_TOP_EDGE_ROP),
        ]
    }

    unsafe extern "C" fn on_event(event: *const MimiEventDataBaseHeader, _user: *mut c_void) {
        let instance = INSTANCE.with(Cell::get);
        match unsafe { (*event).r#type } {
            MIMI_TYPE_EVENT_DATA_INSTANCE_READY => {
                // A window, made with the choices the run started with.
                let info = MimiWindowCreateInfo {
                    r#type: MIMI_TYPE_WINDOW_CREATE_INFO,
                    next: std::ptr::null(),
                    flags: 0,
                    userData: std::ptr::null_mut(),
                    title: c"Before the run".as_ptr(),
                    size: MimiExtent2Df { width: 200.0, height: 100.0 },
                    sizing: MIMI_WINDOW_SIZING_FIXED,
                };
                let mut window = MimiNode::NULL;
                assert_eq!(unsafe { mimiCreateWindow(instance, &info, &mut window) }, MIMI_SUCCESS);
                IN_RUN.with(|r| r.set(Some(choose(instance))));
                let timer = MimiTimerCreateInfo {
                    r#type: MIMI_TYPE_TIMER_CREATE_INFO,
                    next: std::ptr::null(),
                    flags: 0,
                    intervalMilliseconds: 300,
                    userData: std::ptr::null_mut(),
                };
                let mut handle = MimiTimer(0);
                assert_eq!(unsafe { mimiCreateTimer(instance, &timer, &mut handle) }, MIMI_SUCCESS);
            }
            MIMI_TYPE_EVENT_DATA_TIMER_FIRED => assert_eq!(mimiRequestExit(instance), MIMI_SUCCESS),
            _ => {}
        }
    }

    pub fn run() {
        let names = [c"MIMI_ROP_winui_native".as_ptr()];
        let info = MimiInstanceCreateInfo {
            r#type: MIMI_TYPE_INSTANCE_CREATE_INFO,
            next: std::ptr::null(),
            flags: 0,
            applicationInfo: MimiApplicationInfo {
                id: c"com.example.BeforeRun".as_ptr(),
                name: c"Before the run".as_ptr(),
                apiVersion: mimiGetApiVersion(),
            },
            iconName: std::ptr::null(),
            iconFile: std::ptr::null(),
            enabledExtensionCount: names.len() as u32,
            enabledExtensionNames: names.as_ptr(),
            pfnEventCallback: Some(on_event),
            userData: std::ptr::null_mut(),
        };
        let mut instance = MimiInstance(0);
        assert_eq!(unsafe { mimiCreateInstance(&info, &mut instance) }, MIMI_SUCCESS);
        INSTANCE.with(|i| i.set(instance));

        // Before the run: each takes, and refuses what isn't a choice and
        // an instance that isn't there.
        assert_eq!(choose(instance), [MIMI_SUCCESS; 4]);
        assert_eq!(mimiSetMenuBarPlaceROP(instance, 0), MIMI_ERROR_VALIDATION_FAILURE);
        assert_eq!(mimiSetToolbarPlaceROP(instance, 0), MIMI_ERROR_VALIDATION_FAILURE);
        assert_eq!(mimiSetWindowPlacementROP(instance, 0), MIMI_ERROR_VALIDATION_FAILURE);
        assert_eq!(mimiSetFullScreenMenuBarROP(instance, 0), MIMI_ERROR_VALIDATION_FAILURE);
        assert_eq!(choose(MimiInstance(instance.0 + 1)), [MIMI_ERROR_HANDLE_INVALID; 4]);

        // The run starts with them, and while it runs they're too late.
        assert_eq!(mimiRunInstance(instance), MIMI_SUCCESS);
        let in_run = IN_RUN.with(Cell::get).expect("the run was never ready");
        assert_eq!(in_run, [MIMI_ERROR_CALL_ORDER_INVALID; 4]);
        assert_eq!(mimiDestroyInstance(instance), MIMI_SUCCESS);
    }
}

fn main() {
    if !cfg!(all(windows, not(feature = "win32"))) {
        return println!("before_run: WinUI's choices are WinUI's: nothing to run here");
    }
    if !std::env::var("MITSUAMI_NATIVE").is_ok_and(|v| v == "1") {
        return println!("MITSUAMI_NATIVE isn't 1: no run");
    }
    // Built with both Windows toolkits, the app may run on Win32.
    if mitsuami_ffi::mimiGetToolkit() != mitsuami_ffi::MIMI_TOOLKIT_WINUI {
        return println!("before_run: the app runs on Win32, not WinUI: nothing to run here");
    }
    mitsuami_test::init_native_platform();
    #[cfg(all(windows, not(feature = "win32")))]
    winui::run();
    println!("before_run: ok");
}
