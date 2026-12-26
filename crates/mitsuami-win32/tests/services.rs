//! The real Win32 services, end to end: what the test kit's scripted
//! services stand in for in app tests. A task dialog runs a modal loop of
//! its own, which ticks reach only through the app's run, so each check is
//! an app run: its tasks drive the dialogs, as an app's would.
//!
//! A plain `main` (harness = false): the windows run on the thread that
//! made them.

#[cfg(all(windows, target_env = "msvc"))]
mod checks {
    use std::cell::Cell;
    use std::future::Future;
    use std::pin::{Pin, pin};
    use std::rc::Rc;
    use std::task::Poll;
    use std::time::Duration;

    use mitsuami_core::services::{Alert, OpenFile, SaveFile};
    use mitsuami_core::{AppInfo, Modality, NodeId, Prop, RunOptions, Size, Ui};

    /// Whether a dialog window (`#32770`, a task dialog's class) of this
    /// process shows.
    fn dialog_shows() -> bool {
        // The crate's bindings have only what the backend uses.
        #[link(name = "user32")]
        unsafe extern "system" {
            fn EnumWindows(visit: unsafe extern "system" fn(isize, isize) -> i32, data: isize) -> i32;
            fn GetWindowThreadProcessId(hwnd: isize, pid: *mut u32) -> u32;
            fn GetClassNameW(hwnd: isize, name: *mut u16, size: i32) -> i32;
            fn IsWindowVisible(hwnd: isize) -> i32;
        }
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetCurrentProcessId() -> u32;
        }
        unsafe extern "system" fn visit(hwnd: isize, found: isize) -> i32 {
            let mut pid = 0;
            unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
            let mut class = [0u16; 64];
            let len = unsafe { GetClassNameW(hwnd, class.as_mut_ptr(), 64) };
            let is_dialog = String::from_utf16_lossy(&class[..len.max(0) as usize]) == "#32770";
            if pid == unsafe { GetCurrentProcessId() } && is_dialog && unsafe { IsWindowVisible(hwnd) } != 0 {
                unsafe { *(found as *mut bool) = true };
                return 0;
            }
            1
        }
        let mut found = false;
        unsafe { EnumWindows(visit, &mut found as *mut bool as isize) };
        found
    }

    /// A request started, its answer left out: what's dropped.
    type Request = Pin<Box<dyn Future<Output = ()>>>;

    /// What a check saw: whether the request answered (it mustn't), its
    /// dialog showed when the request was dropped, and went once it was.
    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    struct Seen {
        answered: bool,
        shown_when_dropped: bool,
        gone_after: bool,
    }

    /// A request started with `start`, dropped while its dialog shows (a
    /// task racing it against a timer drops it, as an app's would): its
    /// dialog goes, and nothing answers.
    fn dropped_while_it_shows(what: &str, start: fn(&Ui, NodeId) -> Request) {
        let seen = Rc::new(Cell::new(Seen::default()));
        let result = seen.clone();
        let info = AppInfo {
            id: Some("com.example.Win32Services".into()),
            name: Some("Services".into()),
            ..AppInfo::default()
        };
        mitsuami_win32::run_with(info, RunOptions::default(), move |ui| {
            let host = ui.create_window("dialog host", Size::new(400.0, 300.0));
            let request = start(ui, host);
            let (timer, wait, ui2) = (ui.sleep(Duration::from_millis(500)), ui.clone(), ui.clone());
            ui.spawn_local(async move {
                let mut now = Seen::default();
                {
                    let (mut request, mut timer) = (request, pin!(timer));
                    std::future::poll_fn(|cx| {
                        if request.as_mut().poll(cx).is_ready() {
                            now.answered = true;
                            return Poll::Ready(());
                        }
                        if timer.as_mut().poll(cx).is_ready() {
                            // Still up as the timer wins: dropping it is what
                            // takes it down.
                            now.shown_when_dropped = dialog_shows();
                            return Poll::Ready(());
                        }
                        Poll::Pending
                    })
                    .await;
                }
                // Dropped: its dialog goes, at the latest in two seconds.
                for _ in 0..40 {
                    if !dialog_shows() {
                        now.gone_after = true;
                        break;
                    }
                    wait.sleep(Duration::from_millis(50)).await;
                }
                result.set(now);
                ui2.quit();
            });
        });
        let seen = seen.get();
        assert!(!seen.answered, "the {what} answered before the timer: {seen:?}");
        assert!(seen.shown_when_dropped, "no {what} showed: {seen:?}");
        assert!(seen.gone_after, "the {what} stayed: {seen:?}");
    }

    /// An alert's task dialog has its last button pressed, as closing it
    /// does (`TDM_CLICK_BUTTON`).
    pub fn an_alert_dropped_while_it_shows_closes() {
        dropped_while_it_shows("task dialog", |ui, host| {
            let alert = ui.alert(Some(host), Alert::new("Proceed?").button("Yes").button("No"));
            Box::pin(async move {
                alert.await;
            })
        });
    }

    /// The shell's open dialog is cancelled as closing it does.
    pub fn an_open_dialog_dropped_while_it_shows_closes() {
        dropped_while_it_shows("open dialog", |ui, host| {
            let open = ui.open_file(Some(host), OpenFile::new());
            Box::pin(async move {
                open.await;
            })
        });
    }

    /// And its save dialog.
    pub fn a_save_dialog_dropped_while_it_shows_closes() {
        dropped_while_it_shows("save dialog", |ui, host| {
            let save = ui.save_file(Some(host), SaveFile::new());
            Box::pin(async move {
                save.await;
            })
        });
    }

    /// Whether the window titled `title` takes input.
    fn takes_input(title: &str) -> bool {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn FindWindowW(class: *const u16, title: *const u16) -> isize;
            fn IsWindowEnabled(hwnd: isize) -> i32;
        }
        let title: Vec<u16> = title.encode_utf16().chain([0]).collect();
        let hwnd = unsafe { FindWindowW(std::ptr::null(), title.as_ptr()) };
        assert!(hwnd != 0, "no such window");
        unsafe { IsWindowEnabled(hwnd) != 0 }
    }

    /// Of two dialogs on a window, the first to close leaves it blocked by
    /// the other.
    pub fn a_window_stays_blocked_until_its_last_dialog_closes() {
        let seen = Rc::new(Cell::new(None));
        let result = seen.clone();
        mitsuami_win32::run_with(AppInfo::default(), RunOptions::default(), move |ui| {
            let owner = ui.create_window("mitsuami check: owner", Size::new(400.0, 300.0));
            let dialogs = ["one", "two"].map(|title| {
                let dialog = ui.create_window(title, Size::new(200.0, 100.0));
                ui.set_prop(dialog, Prop::Modal { owner: Some(owner), modality: Modality::Window });
                dialog
            });
            let ui = ui.clone();
            ui.clone().spawn_local(async move {
                let mut enabled = Vec::new();
                for step in 0..3 {
                    ui.sleep(Duration::from_millis(100)).await;
                    enabled.push(takes_input("mitsuami check: owner"));
                    if let Some(dialog) = dialogs.get(step) {
                        ui.destroy(*dialog);
                    }
                }
                result.set(Some((enabled[0], enabled[1], enabled[2])));
                ui.quit();
            });
        });
        assert_eq!(seen.get(), Some((false, false, true)), "with both, with one, with none");
    }
}
#[cfg(all(windows, target_env = "msvc"))]
fn main() {
    use std::panic::{AssertUnwindSafe, catch_unwind};

    // A dialog that never closes holds the thread in its modal loop, where
    // nothing of the check's can end it.
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_secs(30));
        eprintln!("services: a check didn't end in 30 s (a dialog left up?)");
        std::process::exit(101);
    });
    type Check = (&'static str, fn());
    let checks: [Check; 4] = [
        ("an_alert_dropped_while_it_shows_closes", checks::an_alert_dropped_while_it_shows_closes),
        ("an_open_dialog_dropped_while_it_shows_closes", checks::an_open_dialog_dropped_while_it_shows_closes),
        ("a_save_dialog_dropped_while_it_shows_closes", checks::a_save_dialog_dropped_while_it_shows_closes),
        (
            "a_window_stays_blocked_until_its_last_dialog_closes",
            checks::a_window_stays_blocked_until_its_last_dialog_closes,
        ),
    ];
    let filter: Vec<String> = std::env::args().skip(1).filter(|a| !a.starts_with('-')).collect();
    let mut failed = 0;
    println!("\nrunning {} tests", checks.len());
    for (name, check) in checks {
        if !filter.is_empty() && !filter.iter().any(|f| name.contains(f.as_str())) {
            continue;
        }
        let ok = catch_unwind(AssertUnwindSafe(check)).is_ok();
        println!("test {name} ... {}", if ok { "ok" } else { "FAILED" });
        failed += usize::from(!ok);
    }
    println!("\ntest result: {}. {failed} failed\n", if failed == 0 { "ok" } else { "FAILED" });
    std::process::exit(if failed == 0 { 0 } else { 101 });
}

#[cfg(not(all(windows, target_env = "msvc")))]
fn main() {}
