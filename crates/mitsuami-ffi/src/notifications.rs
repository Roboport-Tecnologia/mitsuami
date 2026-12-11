//! Notifications and relaunches.

use super::*;

/// Shows a notification outside the app's windows, as the platform shows
/// its apps': `title`, and `body` and `id` unless empty. A notification
/// with the id of one still there replaces it. `done(user, outcome,
/// message, len)` as for [`mitsuami_launch_then`], once the platform has it
/// (2: the platform shows none, or the user turned them off).
///
/// # Safety
/// The strings are as [`string`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_notify(
    id: MitsuamiStr,
    title: MitsuamiStr,
    body: MitsuamiStr,
    done: extern "C" fn(*mut c_void, u32, *const u8, usize),
    user: *mut c_void,
) -> bool {
    let user = user as usize;
    guard(|| {
        let ui = ui()?;
        let text = |s: MitsuamiStr| unsafe { string(s.ptr, s.len) };
        let (id, title, body) = (text(id)?, text(title)?, text(body)?);
        let mut notification = mitsuami::core::services::Notification::new(title);
        if !body.is_empty() {
            notification = notification.body(body);
        }
        if !id.is_empty() {
            notification.id = Some(id);
        }
        ui.spawn_local(report_service(ui.notify(notification), done, user, "notification"));
        Ok(())
    })
    .is_some()
}

/// Takes away the notification with this id, if it's still there.
///
/// # Safety
/// The id is as [`string`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_withdraw_notification(id: MitsuamiStr) -> bool {
    guard(|| {
        let id = unsafe { string(id.ptr, id.len)? };
        ui()?.withdraw_notification(&id);
        Ok(())
    })
    .is_some()
}

/// Calls `callback(user, id, len)` with a notification's id when the user
/// clicks it; the platform has brought the app forward. Returns the
/// observer, stopped with `mitsuami_unobserve`; 0 if it fails.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_on_notification_activated(
    callback: extern "C" fn(*mut c_void, *const u8, usize),
    user: *mut c_void,
) -> u64 {
    let user = user as usize;
    guard(|| {
        let ui = ui()?;
        let owner = Owner::new_root();
        owner.with(|| {
            ui.on_notification_activated(move |id| {
                if guard(|| {
                    callback(user as *mut c_void, id.as_ptr(), id.len());
                    Ok(())
                })
                .is_none()
                {
                    eprintln!("mitsuami: a notification callback panicked");
                }
            })
        });
        Ok(keep_observer(owner))
    })
    .unwrap_or(0)
}

/// Calls `callback(user, args, count, files, file_count)` in a
/// single-instance app each time it's launched again: the launch's
/// arguments, and the files the platform opened it with. Returns the
/// observer, stopped with `mitsuami_unobserve`; 0 if it fails.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_on_reopen(
    callback: extern "C" fn(*mut c_void, *const MitsuamiStr, usize, *const MitsuamiStr, usize),
    user: *mut c_void,
) -> u64 {
    let user = user as usize;
    guard(|| {
        let ui = ui()?;
        let owner = Owner::new_root();
        owner.with(|| {
            ui.on_reopen(move |reopen| {
                let files: Vec<String> = reopen.files().iter().map(|f| f.to_string_lossy().into_owned()).collect();
                let strs = |all: &[String]| -> Vec<MitsuamiStr> {
                    all.iter().map(|a| MitsuamiStr { ptr: a.as_ptr(), len: a.len() }).collect()
                };
                let (args, files) = (strs(reopen.args()), strs(&files));
                if guard(|| {
                    callback(user as *mut c_void, args.as_ptr(), args.len(), files.as_ptr(), files.len());
                    Ok(())
                })
                .is_none()
                {
                    eprintln!("mitsuami: a reopen callback panicked");
                }
            })
        });
        Ok(keep_observer(owner))
    })
    .unwrap_or(0)
}

pub(crate) fn keep_observer(owner: Owner) -> u64 {
    let observer = NEXT_OBSERVER.with(|n| n.replace(n.get() + 1));
    OBSERVERS.with(|o| o.borrow_mut().insert(observer, owner));
    observer
}
