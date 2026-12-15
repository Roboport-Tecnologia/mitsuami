//! Timers and posting from other threads: both come back as events.

use std::sync::atomic::Ordering;
use std::task::Poll;
use std::time::Duration;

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
        // It would never fire: the end stops the timers before it.
        crate::not_ending()?;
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
        let every = Duration::from_millis(u64::from(info.intervalMilliseconds));
        let user = info.userData as usize;
        let id = next_handle();
        let clock = ui.clone();
        // Deadlines a whole interval apart, so a repeating timer keeps its
        // rate: waits measured from each wake would add its lateness.
        let mut deadline = ui.now().saturating_add(every);
        let task = ui.spawn_local(async move {
            loop {
                clock.sleep_until(deadline).await;
                deadline = next_deadline(deadline, every, clock.now());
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
        STATE.with(|s| s.borrow_mut().as_mut().expect("checked").timers.insert(id, (task, user)));
        *out = MimiTimer(id);
        Ok(())
    })
}

/// The deadline after `last`, a whole number of `every`s later: the first
/// after `now`, so a timer that fell behind (a long callback, a suspended
/// machine) fires once and then keeps its rate, rather than firing for each
/// interval it missed.
fn next_deadline(last: Duration, every: Duration, now: Duration) -> Duration {
    let next = last.saturating_add(every);
    // A timer that fires once may wait 0: it has no next.
    if next > now || every.is_zero() {
        return next;
    }
    let behind = (now - next).as_nanos() / every.as_nanos();
    let skip = u32::try_from(behind + 1).unwrap_or(u32::MAX);
    next.saturating_add(every.saturating_mul(skip))
}

/// The `userData` a timer was made with, so what a repeating timer's
/// events carry can be freed with only its handle at hand.
///
/// # Safety
/// `userData` is valid for a write.
///
/// @errors HANDLE_INVALID WRONG_THREAD CALL_ORDER_INVALID RUNTIME_FAILURE
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetTimerUserData(timer: MimiTimer, userData: *mut *mut c_void) -> MimiResult {
    api("mimiGetTimerUserData", &[("timer", timer.0)], || {
        let out = unsafe { out_ref(userData, "userData")? };
        on_instance_thread()?;
        let user = STATE.with(|s| s.borrow().as_ref().and_then(|s| s.timers.get(&timer.0).map(|(_, user)| *user)));
        let user = user.ok_or_else(|| {
            Error::new(MIMI_ERROR_HANDLE_INVALID, "timer", format!("timer {} doesn't exist", timer.0))
        })?;
        *out = user as *mut c_void;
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
        let task = STATE.with(|s| {
            let mut s = s.borrow_mut();
            let s = s.as_mut()?;
            s.timer_listeners.remove(&timer.0);
            s.timers.remove(&timer.0).map(|(task, _)| task)
        });
        let task = task.ok_or_else(|| {
            Error::new(MIMI_ERROR_HANDLE_INVALID, "timer", format!("timer {} doesn't exist", timer.0))
        })?;
        task.cancel();
        Ok(())
    })
}

/// Stops every timer: the instance is ending.
pub(crate) fn stop_all() {
    let all: Vec<_> = STATE.with(|s| {
        let mut s = s.borrow_mut();
        let Some(s) = s.as_mut() else { return Vec::new() };
        s.timer_listeners.clear();
        s.timers.drain().collect()
    });
    for (_, (task, _)) in all {
        task.cancel();
    }
}

/// What other threads posted: the instance it's for, its data, and for
/// `mimiPostCallback` the function to call with it (0: the app's event).
static POSTED: Mutex<VecDeque<(u64, usize, usize)>> = Mutex::new(VecDeque::new());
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
    api("mimiPostEvent", &[("instance", instance.0)], || post(instance, userData, 0))
}

/// Called on the instance's thread with what `mimiPostCallback` was
/// given. It may make the calls the event callback may.
pub type PFN_mimiPostedCallback = Option<unsafe extern "C" fn(userData: *mut c_void)>;

/// Calls `pfnCallback` with `userData` on the instance's thread, soon, in
/// turn with what `mimiPostEvent` posts: the way back to it from other
/// threads for what isn't the app's (an extension's own threads), whose
/// post the app's callback shouldn't get. Any thread may call it, while
/// the instance exists and its run hasn't ended; what's posted before the
/// run ends is called before `mimiRunInstance` returns.
///
/// @thread any
/// @errors VALIDATION_FAILURE HANDLE_INVALID CALL_ORDER_INVALID RUNTIME_FAILURE
/// @param userData optional
#[unsafe(no_mangle)]
pub extern "C" fn mimiPostCallback(
    instance: MimiInstance,
    pfnCallback: PFN_mimiPostedCallback,
    userData: *mut c_void,
) -> MimiResult {
    api("mimiPostCallback", &[("instance", instance.0)], || {
        let callback = pfnCallback.ok_or_else(|| Error::of("pfnCallback", "null", "pfnCallback is NULL"))?;
        post(instance, userData, callback as usize)
    })
}

/// Queues a post for `instance`'s thread and wakes it.
fn post(instance: MimiInstance, user: *mut c_void, callback: usize) -> Result<()> {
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
        // Checked under the queue's lock, which the run's end takes to
        // set `ENDED`: a post it accepts is in the queue the end drains.
        let mut posted = POSTED.lock().map_err(|_| Error::new(MIMI_ERROR_RUNTIME_FAILURE, "internal", "poisoned"))?;
        if ENDED.load(Ordering::Acquire) == instance.0 {
            return Err(Error::new(MIMI_ERROR_CALL_ORDER_INVALID, "run-ended", "the instance's run has ended"));
        }
        posted.push_back((instance.0, user as usize, callback));
    }
    if let Some(waker) = WAKER.lock().ok().and_then(|w| w.clone()) {
        waker.wake();
    }
    Ok(())
}

/// Lets go of the instance's task's waker: the instance is gone.
pub(crate) fn forget_waker() {
    if let Ok(mut waker) = WAKER.lock() {
        *waker = None;
    }
}

/// The instance whose run has ended, if one has: posts to it are refused.
static ENDED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Refuses posts to `instance` from now on, and delivers those it took.
pub(crate) fn end_posts(instance: u64) {
    let posted = POSTED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    ENDED.store(instance, Ordering::Release);
    drop(posted);
    deliver_posted(instance);
}

/// Delivers what was posted to `instance`; what was posted to earlier
/// instances is dropped.
///
/// It takes what's there now, at once: what's posted while it delivers
/// waits for the next turn, so threads posting faster than the app handles
/// them don't keep the instance's thread from the rest of its work.
pub(crate) fn deliver_posted(instance: u64) {
    let batch = POSTED.lock().map(|mut p| std::mem::take(&mut *p)).unwrap_or_default();
    for (to, user, callback) in batch {
        if to != instance {
            continue;
        }
        if callback == 0 {
            events::emit(&MimiEventDataPosted {
                r#type: MIMI_TYPE_EVENT_DATA_POSTED,
                next: std::ptr::null(),
                userData: user as *mut c_void,
            });
        } else {
            // SAFETY: `mimiPostCallback` took it as this type, non-null.
            let callback = unsafe { std::mem::transmute::<usize, unsafe extern "C" fn(*mut c_void)>(callback) };
            events::in_callback_do(|| unsafe { callback(user as *mut c_void) });
        }
    }
}

/// A task on the `Ui` that delivers posts as they come. It ends with the
/// instance: a host's `Ui` outlives it, and the next instance's posts are
/// its own task's.
pub(crate) async fn posted_task(instance: u64) {
    std::future::poll_fn(|cx| {
        if !crate::is_live(instance) {
            return Poll::Ready(());
        }
        *WAKER.lock().unwrap() = Some(cx.waker().clone());
        deliver_posted(instance);
        Poll::Pending
    })
    .await
}

/// Sends a timer's `MIMI_TYPE_EVENT_DATA_TIMER_FIRED` to `pfnListener`
/// from now on, and no longer to the app's callback: for a timer that
/// isn't the app's (an extension's), whose `userData` the app wouldn't
/// know. `userData` is the listener's; the event has the timer's. It goes
/// with the timer.
///
/// @errors VALIDATION_FAILURE HANDLE_INVALID WRONG_THREAD CALL_ORDER_INVALID RUNTIME_FAILURE
/// @param userData optional
#[unsafe(no_mangle)]
pub extern "C" fn mimiSetTimerListener(
    timer: MimiTimer,
    pfnListener: PFN_mimiNodeListener,
    userData: *mut c_void,
) -> MimiResult {
    api("mimiSetTimerListener", &[("timer", timer.0)], || {
        ui()?;
        let listener = pfnListener.ok_or_else(|| Error::of("pfnListener", "null", "pfnListener is NULL"))?;
        STATE.with(|s| {
            let mut s = s.borrow_mut();
            let s = s.as_mut().expect("checked");
            if !s.timers.contains_key(&timer.0) {
                return Err(Error::new(MIMI_ERROR_HANDLE_INVALID, "timer", format!("timer {} doesn't exist", timer.0)));
            }
            s.timer_listeners.insert(timer.0, (listener, userData as usize));
            Ok(())
        })
    })
}

/// How far the instance's clock has run, in microseconds: the time its
/// timers run by, and a plug-in's own, so they fire together. Real time
/// in an app; in a test, the test's own clock.
///
/// # Safety
/// `microseconds` is valid for a write.
///
/// @errors HANDLE_INVALID WRONG_THREAD CALL_ORDER_INVALID RUNTIME_FAILURE
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetInstanceTime(instance: MimiInstance, microseconds: *mut u64) -> MimiResult {
    api("mimiGetInstanceTime", &[("instance", instance.0)], || {
        let out = unsafe { out_ref(microseconds, "microseconds")? };
        let ui = nodes::instance_ui(instance)?;
        *out = u64::try_from(mitsuami::core::UiCore::core(&ui).now().as_micros()).unwrap_or(u64::MAX);
        Ok(())
    })
}
