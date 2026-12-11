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

thread_local! {
    /// The scope the tray icon was set in: it goes with it.
    pub(crate) static TRAY: RefCell<Option<Owner>> = const { RefCell::new(None) };
}

/// The app's icon in the platform's tray (macOS's menu bar extras, Linux's
/// StatusNotifierItem hosts, Windows' notification area), replacing the
/// one shown before: `title` its accessible name, an icon by theme name
/// (`icon_name`, Linux) or image file (`icon_file`), the app's without
/// either, `tooltip` unless empty, and the menu a click opens, its entries
/// as `mitsuami_set_menu`'s; choosing an item calls `chosen(user, id)`.
/// Set again to change it.
///
/// # Safety
/// The strings are as [`string`] says, `entries` as `mitsuami_set_menu`'s.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn mitsuami_set_tray(
    title: MitsuamiStr,
    icon_name: MitsuamiStr,
    icon_file: MitsuamiStr,
    tooltip: MitsuamiStr,
    entries: *const MitsuamiMenuEntry,
    count: usize,
    chosen: extern "C" fn(*mut c_void, u32),
    user: *mut c_void,
) -> bool {
    let user = user as usize;
    guard(|| {
        let ui = ui()?;
        let text = |s: MitsuamiStr| unsafe { string(s.ptr, s.len) };
        let (title, icon_name, icon_file, tooltip) = (text(title)?, text(icon_name)?, text(icon_file)?, text(tooltip)?);
        let entries = unsafe { menu_entries(entries, count)? };
        let menu = menu_of(MenuData { title: String::new(), entries }, chosen, user);
        let mut tray = mitsuami::core::services::TrayIcon::new(title).tooltip(tooltip).menu(menu);
        let file = (!icon_file.is_empty()).then(|| mitsuami::core::AppIcon::file(icon_file));
        match (icon_name.is_empty(), file) {
            (false, Some(file)) => tray = tray.icon(mitsuami::core::AppIcon::named(icon_name).image(file)),
            (false, None) => tray = tray.icon(mitsuami::core::AppIcon::named(icon_name)),
            (true, Some(file)) => tray = tray.icon(file),
            (true, None) => {}
        }
        let owner = Owner::new_root();
        owner.with(|| ui.set_tray(tray));
        if let Some(old) = TRAY.with(|t| t.borrow_mut().replace(owner)) {
            old.dispose();
        }
        Ok(())
    })
    .is_some()
}

/// Takes the tray icon away.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_remove_tray() -> bool {
    guard(|| match TRAY.with(|t| t.borrow_mut().take()) {
        Some(owner) => {
            owner.dispose();
            Ok(())
        }
        None => Err("no tray icon".to_string()),
    })
    .is_some()
}

/// Whether the tray icon is showing: false before the platform has shown
/// it, and where nothing shows tray icons (GNOME without its extension).
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_tray_shown() -> bool {
    guard(|| Ok(ui()?.tray_shown().get_untracked())).unwrap_or(false)
}

/// Shows an error the app can't start past, in the platform's own dialog,
/// and returns once the user has read it: callable before `mitsuami_run`,
/// with no window, as a failure to start is. Where there's no desktop to
/// show it on, it returns at once: write the message to stderr too.
///
/// # Safety
/// The strings are as [`string`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_fatal_error(title: MitsuamiStr, message: MitsuamiStr) -> bool {
    guard(|| {
        let (title, message) = unsafe { (string(title.ptr, title.len)?, string(message.ptr, message.len)?) };
        mitsuami::fatal_error(&title, &message);
        Ok(())
    })
    .is_some()
}

pub(crate) fn keep_observer(owner: Owner) -> u64 {
    let observer = NEXT_OBSERVER.with(|n| n.replace(n.get() + 1));
    OBSERVERS.with(|o| o.borrow_mut().insert(observer, owner));
    observer
}
