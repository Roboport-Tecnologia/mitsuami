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
    use std::pin::pin;
    use std::rc::Rc;
    use std::task::Poll;
    use std::time::Duration;

    use mitsuami_core::services::Alert;
    use mitsuami_core::{AppInfo, RunOptions, Size};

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

    /// What the check saw: whether the alert answered (it mustn't), showed
    /// when it was dropped, and went once it was.
    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    struct Seen {
        answered: bool,
        shown_when_dropped: bool,
        gone_after: bool,
    }

    /// An alert whose answer no one waits for any more (its future dropped
    /// while it shows, as a task racing it against a timer drops it) goes:
    /// its task dialog's last button is pressed, as closing it does.
    pub fn an_alert_dropped_while_it_shows_closes() {
        let seen = Rc::new(Cell::new(Seen::default()));
        let result = seen.clone();
        let info = AppInfo {
            id: Some("com.example.Win32Services".into()),
            name: Some("Services".into()),
            ..AppInfo::default()
        };
        mitsuami_win32::run_with(info, RunOptions::default(), move |ui| {
            let host = ui.create_window("alert host", Size::new(400.0, 300.0));
            let alert = ui.alert(Some(host), Alert::new("Proceed?").button("Yes").button("No"));
            let (timer, wait, ui2) = (ui.sleep(Duration::from_millis(500)), ui.clone(), ui.clone());
            ui.spawn_local(async move {
                let mut now = Seen::default();
                {
                    let (mut alert, mut timer) = (pin!(alert), pin!(timer));
                    std::future::poll_fn(|cx| {
                        if alert.as_mut().poll(cx).is_ready() {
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
        assert!(!seen.answered, "the alert answered before the timer: {seen:?}");
        assert!(seen.shown_when_dropped, "no task dialog showed: {seen:?}");
        assert!(seen.gone_after, "the task dialog stayed: {seen:?}");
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
    let checks: [Check; 1] =
        [("an_alert_dropped_while_it_shows_closes", checks::an_alert_dropped_while_it_shows_closes)];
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
