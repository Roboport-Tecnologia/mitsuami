//! Notifications, as GNOME apps send them: a `GNotification` from the
//! app's `GApplication` (see `application`). GIO hands it to GNOME Shell,
//! to the portal in a sandbox, or to the freedesktop notification server
//! elsewhere. GIO doesn't say whether the user turned the app's
//! notifications off, so it never answers `Cancelled`: GNOME Shell drops
//! them, as it does every GNOME app's.
//!
//! An embedded app's application is the host's, the process's default:
//! it sends from that one, and registers none of its own, which would
//! own a second name on the bus.

use std::rc::Rc;

use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gio, glib};
use mitsuami_core::services::{Notification, ServiceError};

use crate::application::{NOTIFICATION_ACTION, app};
use crate::backend::GtkHandle;

/// Before an embedded app's ids, so they don't replace the host's own
/// notifications.
const EMBEDDED_PREFIX: &str = "mitsuami-";

pub(crate) fn notify(
    backend: &GtkHandle,
    notification: &Notification,
    activated: Rc<dyn Fn(String)>,
) -> Result<(), ServiceError> {
    let id = notification.id.clone().unwrap_or_default();
    let shown = gio::Notification::new(&notification.title);
    shown.set_body(notification.body.as_deref());
    shown.set_default_action_and_target_value(&format!("app.{NOTIFICATION_ACTION}"), Some(&id.to_variant()));
    if backend.embedded() {
        let Some(host) = host_app() else { return Err(ServiceError::Unavailable) };
        // The host's application runs the click's action: ours, made for
        // this app, which a later one's replaces.
        let action = gio::SimpleAction::new(NOTIFICATION_ACTION, Some(glib::VariantTy::STRING));
        let weak = backend.downgrade();
        action.connect_activate(move |_, id| {
            let Some(id) = id.and_then(|id| id.str()) else { return };
            if let Some(window) = weak.upgrade().and_then(|backend| backend.last_active_window()) {
                window.present();
            }
            activated(id.to_owned());
        });
        host.add_action(&action);
        host.send_notification(Some(&format!("{EMBEDDED_PREFIX}{id}")), &shown);
        return Ok(());
    }
    let Some(app_id) = backend.app_id() else { return Err(ServiceError::Unavailable) };
    let Some(app) = app(&app_id) else { return Err(ServiceError::Unavailable) };
    *app.imp().activated.borrow_mut() = Some(activated);
    *app.imp().backend.borrow_mut() = Some(backend.downgrade());
    app.send_notification(Some(&id), &shown);
    Ok(())
}

pub(crate) fn withdraw(backend: &GtkHandle, id: &str) {
    if backend.embedded() {
        if let Some(host) = host_app() {
            host.withdraw_notification(&format!("{EMBEDDED_PREFIX}{id}"));
        }
    } else if let Some(app) = backend.app_id().and_then(|app_id| app(&app_id)) {
        app.withdraw_notification(id);
    }
}

/// The host's application, if it has one that can send: registered, and
/// the primary instance.
fn host_app() -> Option<gio::Application> {
    gio::Application::default().filter(|app| app.is_registered() && !app.is_remote())
}
