//! A file dialog cancelled as soon as it's shown. GTK's portal chooser
//! asks for its window's handle as it shows, and the answer, coming later,
//! read the chooser cancelling freed: GTK 4.24 crashed on a later turn,
//! now and then (pymitsuami, 2026-12-13). Its own binary: the platform runs here, as an
//! app runs it, on GTK alone: on a private session bus and Broadway
//! display, with portals forced (`GDK_DEBUG=portals`), so GTK goes the
//! portal's way and, with no portal there to answer, no dialog shows.

use std::cell::Cell;
use std::ffi::c_void;

use mitsuami_ffi::*;

mitsuami_ffi::extensions![];

thread_local! {
    static INSTANCE: Cell<MimiInstance> = const { Cell::new(MimiInstance(0)) };
    static WINDOW: Cell<MimiNode> = const { Cell::new(MimiNode::NULL) };
    static ASKED: Cell<u32> = const { Cell::new(0) };
    static CANCELLED: Cell<u32> = const { Cell::new(0) };
}

/// Dialogs shown and cancelled, a turn apart.
const DIALOGS: u32 = 5;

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
                title: c"Dialog cancel".as_ptr(),
                size: MimiExtent2Df { width: 240.0, height: 120.0 },
                sizing: MIMI_WINDOW_SIZING_FIXED,
            };
            let mut window = MimiNode::NULL;
            assert_eq!(unsafe { mimiCreateWindow(instance, &info, &mut window) }, MIMI_SUCCESS);
            WINDOW.with(|w| w.set(window));
            // Once the window shows: GTK exports only a shown window's handle.
            timer(instance, 300);
        }
        MIMI_TYPE_EVENT_DATA_TIMER_FIRED => {
            let asked = ASKED.with(Cell::get);
            if asked == DIALOGS {
                return assert_eq!(mimiRequestExit(instance), MIMI_SUCCESS);
            }
            ASKED.with(|a| a.set(asked + 1));
            let info = MimiOpenFileDialogInfo {
                r#type: MIMI_TYPE_OPEN_FILE_DIALOG_INFO,
                next: std::ptr::null(),
                window: WINDOW.with(Cell::get),
                userData: std::ptr::null_mut(),
                flags: 0,
                title: c"Open".as_ptr(),
                startFolder: std::ptr::null(),
                filterCount: 0,
                filters: std::ptr::null(),
            };
            let mut request = MimiRequest(0);
            assert_eq!(unsafe { mimiShowOpenFileDialog(instance, &info, &mut request) }, MIMI_SUCCESS);
            // In the same turn: before GTK has the window's handle.
            assert_eq!(mimiCancelRequest(request), MIMI_SUCCESS);
            // The next, or the end, a turn later.
            timer(instance, 50);
        }
        MIMI_TYPE_EVENT_DATA_FILE_DIALOG_ANSWERED => {
            let answered = unsafe { &*(event as *const MimiEventDataFileDialogAnswered) };
            assert_eq!(answered.outcome, MIMI_REQUEST_OUTCOME_CANCELLED);
            CANCELLED.with(|c| c.set(c.get() + 1));
        }
        _ => {}
    }
}

fn main() {
    if !std::env::var("MITSUAMI_NATIVE").is_ok_and(|v| v == "1") {
        return println!("MITSUAMI_NATIVE isn't 1: no run");
    }
    // GTK's own: elsewhere the dialogs would show on the desktop.
    if !cfg!(all(target_os = "linux", not(feature = "kde"))) {
        return println!("not GTK: no run");
    }
    #[cfg(target_os = "linux")]
    if std::env::var_os("MITSUAMI_PRIVATE_BUS").is_none() {
        let Ok(me) = std::env::current_exe() else { panic!("this test's path") };
        // A bus that starts no services: the system's would start the real
        // portal, which shows its dialogs on the desktop.
        let config = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("dialog_cancel_bus.conf");
        std::fs::write(
            &config,
            "<busconfig><type>session</type><listen>unix:tmpdir=/tmp</listen>\
             <policy context=\"default\"><allow send_destination=\"*\"/><allow receive_sender=\"*\"/><allow own=\"*\"/></policy></busconfig>",
        )
        .expect("the bus's config");
        // A Broadway display of its own: the test kit's turns portals off
        // (they'd show on the desktop); on this bus none can show.
        // Not one another run holds: a second daemon would delete its socket.
        let runtime = std::env::var_os("XDG_RUNTIME_DIR").map_or_else(std::env::temp_dir, Into::into);
        let socket_of = |display: u32| std::path::Path::new(&runtime).join(format!("broadway{}.socket", display + 1));
        let first = 300 + std::process::id() % 300;
        let display = (first..first + 20)
            .find(|d| std::os::unix::net::UnixStream::connect(socket_of(*d)).is_err())
            .expect("a free Broadway display");
        let Ok(mut broadway) = std::process::Command::new("gtk4-broadwayd")
            .args(["--address", "127.0.0.1", &format!(":{display}")])
            .spawn()
        else {
            return println!("no gtk4-broadwayd: no run");
        };
        let socket = socket_of(display);
        let started = std::time::Instant::now();
        while std::os::unix::net::UnixStream::connect(&socket).is_err() {
            assert!(started.elapsed().as_secs() < 5, "Broadway :{display} didn't start");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let child = std::process::Command::new("dbus-run-session")
            .arg("--config-file")
            .arg(&config)
            .arg("--")
            .arg(me)
            .env("MITSUAMI_PRIVATE_BUS", "1")
            // Freed memory filled, so GTK's late read of the freed chooser
            // crashes each time rather than now and then.
            .env("GLIBC_TUNABLES", "glibc.malloc.perturb=165")
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("DISPLAY")
            .env("MITSUAMI_SHOW_WINDOWS", "1")
            .env("GDK_BACKEND", "broadway")
            .env("BROADWAY_DISPLAY", format!(":{display}"))
            .env("GDK_DEBUG", "portals")
            .spawn();
        let Ok(mut child) = child else {
            let _ = broadway.kill();
            return println!("no dbus-run-session: no run");
        };
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(120);
        loop {
            if let Some(status) = child.try_wait().expect("the run") {
                let _ = broadway.kill();
                return assert!(status.success(), "the run on a private bus: {status}");
            }
            if std::time::Instant::now() > deadline {
                let _ = child.kill();
                let _ = broadway.kill();
                panic!("the run on a private bus took over two minutes");
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
    mitsuami_test::init_native_platform();
    let info = MimiInstanceCreateInfo {
        r#type: MIMI_TYPE_INSTANCE_CREATE_INFO,
        next: std::ptr::null(),
        flags: 0,
        applicationInfo: MimiApplicationInfo {
            id: c"com.example.DialogCancel".as_ptr(),
            name: c"Dialog cancel".as_ptr(),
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
    assert_eq!(CANCELLED.with(Cell::get), DIALOGS, "every dialog answered as cancelled");
    println!("file dialogs cancelled at once answered and nothing crashed");
}
