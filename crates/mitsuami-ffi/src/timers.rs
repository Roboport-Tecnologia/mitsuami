//! Timers and posting from other threads: both come back as events.

use std::sync::atomic::Ordering;
use std::task::Poll;

use super::*;

/// How a timer runs.
pub type MimiTimerCreateFlags = MimiFlags64;
/// It fires every interval until destroyed, not once.
pub const MIMI_TIMER_CREATE_REPEAT_BIT: MimiTimerCreateFlags = 0x1;

/// What `mimiCreateTimer` makes.
#[repr(C)]
pub struct MimiTimerCreateInfo {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub flags: MimiTimerCreateFlags,
    /// How long until it fires, in milliseconds; 0: at the next turn. A
    /// repeating timer's is at least 1: at 0 it would fire every turn, and
    /// the loop would never rest.
    pub intervalMilliseconds: u32,
    /// Given back in its `MIMI_TYPE_EVENT_DATA_TIMER_FIRED` events.
    pub userData: *mut c_void,
}

in_structure!(MimiTimerCreateInfo = MIMI_TYPE_TIMER_CREATE_INFO);

/// Makes a timer, running from now: it sends
/// `MIMI_TYPE_EVENT_DATA_TIMER_FIRED` when its time comes, and again each
/// interval if it repeats. It's the app's until `mimiDestroyTimer`: a
/// one-shot timer stops once it has fired.
///
/// # Safety
/// `createInfo` points to a valid `MimiTimerCreateInfo`; `timer` is valid
/// for a write.
///
/// @errors node
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiCreateTimer(
    instance: MimiInstance,
    createInfo: *const MimiTimerCreateInfo,
    timer: *mut MimiTimer,
) -> MimiResult {
    api("mimiCreateTimer", &[("instance", instance.0)], || {
        let out = unsafe { out_ref(timer, "timer")? };
        let (info, _) = unsafe { input(createInfo, "createInfo", &[])? };
        let ui = nodes::instance_ui(instance)?;
        if info.flags & !MIMI_TIMER_CREATE_REPEAT_BIT != 0 {
            return Err(Error::of(
                "createInfo.flags",
                "bits",
                format!("createInfo.flags has unknown bits {:#x}", info.flags),
            ));
        }
        let repeat = info.flags & MIMI_TIMER_CREATE_REPEAT_BIT != 0;
        if repeat && info.intervalMilliseconds == 0 {
            return Err(Error::of(
                "createInfo.intervalMilliseconds",
                "repeat-zero",
                "createInfo.intervalMilliseconds is 0 for a repeating timer, which would fire every turn: 1 or more",
            ));
        }
        let every = std::time::Duration::from_millis(u64::from(info.intervalMilliseconds));
        let user = info.userData as usize;
        let id = next_handle();
        let clock = ui.clone();
        let mut next = ui.sleep(every);
        let task = ui.spawn_local(async move {
            loop {
                next.await;
                next = clock.sleep(every);
                events::emit(&MimiEventDataTimerFired {
                    r#type: MIMI_TYPE_EVENT_DATA_TIMER_FIRED,
                    next: std::ptr::null(),
                    timer: MimiTimer(id),
                    userData: user as *mut c_void,
                });
                if !repeat {
                    return;
                }
            }
        });
        STATE.with(|s| s.borrow_mut().as_mut().expect("checked").timers.insert(id, task));
        *out = MimiTimer(id);
        Ok(())
    })
}

/// Stops a timer and lets go of it. `MIMI_NULL_HANDLE` does nothing.
///
/// @errors HANDLE_INVALID WRONG_THREAD CALL_ORDER_INVALID RUNTIME_FAILURE
/// @param timer optional
#[unsafe(no_mangle)]
pub extern "C" fn mimiDestroyTimer(timer: MimiTimer) -> MimiResult {
    if timer.0 == 0 {
        return MIMI_SUCCESS;
    }
    api("mimiDestroyTimer", &[("timer", timer.0)], || {
        on_instance_thread()?;
        let task = STATE.with(|s| s.borrow_mut().as_mut().and_then(|s| s.timers.remove(&timer.0)));
        let task = task.ok_or_else(|| {
            Error::new(MIMI_ERROR_HANDLE_INVALID, "timer", format!("timer {} doesn't exist", timer.0))
        })?;
        task.cancel();
        Ok(())
    })
}

/// Stops every timer: the instance is ending.
pub(crate) fn stop_all() {
    let all: Vec<_> = STATE.with(|s| s.borrow_mut().as_mut().map(|s| s.timers.drain().collect()).unwrap_or_default());
    for (_, task) in all {
        task.cancel();
    }
}

/// What other threads posted: the instance it's for, and its data.
static POSTED: Mutex<VecDeque<(u64, usize)>> = Mutex::new(VecDeque::new());
static WAKER: Mutex<Option<Waker>> = Mutex::new(None);

/// Sends `MIMI_TYPE_EVENT_DATA_POSTED` with `userData` on the instance's
/// thread, soon: the way back to it from other threads. Any thread may call
/// it, while the instance exists and its run hasn't ended; what's posted
/// before the run ends is delivered before `mimiRunInstance` returns.
///
/// @thread any
/// @errors HANDLE_INVALID CALL_ORDER_INVALID RUNTIME_FAILURE
/// @param userData optional
#[unsafe(no_mangle)]
pub extern "C" fn mimiPostEvent(instance: MimiInstance, userData: *mut c_void) -> MimiResult {
    api("mimiPostEvent", &[("instance", instance.0)], || {
        {
            let shared = SHARED.lock().map_err(|_| Error::new(MIMI_ERROR_RUNTIME_FAILURE, "internal", "poisoned"))?;
            match &*shared {
                Some(s) if s.instance == instance.0 && instance.0 != 0 => {}
                _ => {
                    return Err(Error::new(
                        MIMI_ERROR_HANDLE_INVALID,
                        "instance",
                        format!("instance {} doesn't exist", instance.0),
                    ));
                }
            }
            if ENDED.load(Ordering::Acquire) == instance.0 {
                return Err(Error::new(MIMI_ERROR_CALL_ORDER_INVALID, "run-ended", "the instance's run has ended"));
            }
            POSTED
                .lock()
                .map_err(|_| Error::new(MIMI_ERROR_RUNTIME_FAILURE, "internal", "poisoned"))?
                .push_back((instance.0, userData as usize));
        }
        if let Some(waker) = WAKER.lock().ok().and_then(|w| w.clone()) {
            waker.wake();
        }
        Ok(())
    })
}

/// The instance whose run has ended, if one has: posts to it are refused.
pub(crate) static ENDED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Delivers what was posted to `instance`; what was posted to earlier
/// instances is dropped.
pub(crate) fn deliver_posted(instance: u64) {
    loop {
        let next = POSTED.lock().ok().and_then(|mut p| p.pop_front());
        let Some((to, user)) = next else { break };
        if to == instance {
            events::emit(&MimiEventDataPosted {
                r#type: MIMI_TYPE_EVENT_DATA_POSTED,
                next: std::ptr::null(),
                userData: user as *mut c_void,
            });
        }
    }
}

/// A task on the `Ui` that delivers posts as they come. It ends with the
/// instance.
pub(crate) async fn posted_task(instance: u64) {
    std::future::poll_fn(|cx| {
        if STATE.with(|s| s.borrow().is_none()) {
            return Poll::Ready(());
        }
        *WAKER.lock().unwrap() = Some(cx.waker().clone());
        deliver_posted(instance);
        Poll::Pending
    })
    .await
}
