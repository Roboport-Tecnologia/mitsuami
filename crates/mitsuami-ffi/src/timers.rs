//! Timers on the UI thread's clock.

use super::*;

thread_local! {
    pub(crate) static TIMERS: RefCell<HashMap<u64, mitsuami::core::task::TaskHandle>> = RefCell::new(HashMap::new());
    pub(crate) static NEXT_TIMER: Cell<u64> = const { Cell::new(1) };
}

/// Calls `callback(user)` on the UI thread after `ms` milliseconds, and
/// again every `ms` while `repeat`, until `mitsuami_cancel_timer`: what a
/// C app has in place of mitsuami's `sleep` in a task. Returns the timer,
/// never 0; 0 if it fails.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_timer(
    ms: u32,
    repeat: bool,
    callback: extern "C" fn(*mut c_void),
    user: *mut c_void,
) -> u64 {
    let user = user as usize;
    guard(|| {
        let ui = ui()?;
        let id = NEXT_TIMER.with(|n| n.replace(n.get() + 1));
        let (clock, every) = (ui.clone(), std::time::Duration::from_millis(u64::from(ms)));
        // Made now, so the interval starts now and not when the task first
        // runs.
        let mut next = ui.sleep(every);
        let handle = ui.spawn_local(async move {
            loop {
                next.await;
                next = clock.sleep(every);
                if !repeat {
                    // Gone before the call, so the callback can't cancel it.
                    TIMERS.with(|t| t.borrow_mut().remove(&id));
                }
                if guard(|| {
                    callback(user as *mut c_void);
                    Ok(())
                })
                .is_none()
                {
                    eprintln!("mitsuami: a timer's callback panicked");
                }
                if !repeat {
                    return;
                }
            }
        });
        TIMERS.with(|t| t.borrow_mut().insert(id, handle));
        Ok(id)
    })
    .unwrap_or(0)
}

/// Stops a timer: its callback isn't called again. False if it has
/// already fired (one that doesn't repeat) or was cancelled.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_cancel_timer(timer: u64) -> bool {
    guard(|| match TIMERS.with(|t| t.borrow_mut().remove(&timer)) {
        Some(handle) => {
            handle.cancel();
            Ok(())
        }
        None => Err(format!("no timer {timer}")),
    })
    .is_some()
}
