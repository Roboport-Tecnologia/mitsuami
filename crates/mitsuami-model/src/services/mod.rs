//! Platform services: clipboard, dialogs, the menu bar, the trash,
//! opening files in other apps, notifications, later launches of a
//! single-instance app and the tray icon.
//! Widgets' context menus are made of the same menus.
//!
//! [`Services`] is the contract each platform implements, separately from
//! the widget [`Backend`](crate::Backend). Tests install a scripted fake in
//! its place, so they never open real dialogs or touch the real clipboard.
//!
//! App code uses the async functions here (`alert(...).await`, …) or the
//! same methods on [`Ui`](crate::Ui).

mod dialogs;
mod futures;
mod menu;
mod menu_collect;
mod menu_data;
mod notifications;
mod reopen;
mod tray;

pub use dialogs::{Alert, AlertStyle, FileFilter, Launch, OpenFile, SaveFile, existing_folder};
#[doc(hidden)]
pub use futures::reply_future;
pub use futures::{
    alert, clipboard_text, launch, launch_url, notify, on_notification_activated, on_reopen, open_file, quit,
    save_file, set_clipboard_text, set_menu, set_tray, trash, tray_shown, withdraw_notification,
};
pub use menu::{Menu, MenuBar, MenuEntries, MenuItem, MenuSeparator, Menus};
#[doc(hidden)]
pub use menu_collect::{ItemMenus, install_button_menu, install_button_menu_on_open};
pub(crate) use menu_collect::{install_context_menu, install_context_menu_on_open};
pub use menu_data::{
    MenuBarData, MenuCheck, MenuData, MenuEntry, MenuItemData, MenuOnOpen, MenuRole, Shortcut, find_menu_item,
    menu_item_by_id,
};
pub use notifications::Notification;
pub use reopen::Reopen;
pub use tray::{TrayData, TrayIcon};

use std::path::PathBuf;
use std::rc::Rc;

use crate::widget::NodeId;

/// Delivers the user's answer. Called once, possibly long after the request.
pub type Reply<T> = Box<dyn FnOnce(T)>;

/// An alert or a file dialog, as the `Ui` asked for it: what
/// [`Services::dismiss`] takes down. Each is its own, in the process.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DialogId(pub u64);

impl DialogId {
    /// One no dialog has had.
    pub fn next() -> DialogId {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        DialogId(NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
    }
}

/// Why a service request failed.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ServiceError {
    /// The platform doesn't offer this service (or not right now).
    Unavailable,
    /// The user said no to a question the platform asked.
    Cancelled,
    Failed(String),
}

impl std::fmt::Display for ServiceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ServiceError::Unavailable => f.write_str("the service is not available"),
            ServiceError::Cancelled => f.write_str("the user cancelled"),
            ServiceError::Failed(why) => write!(f, "the service failed: {why}"),
        }
    }
}

impl std::error::Error for ServiceError {}

/// What a platform provides beyond widgets.
pub trait Services {
    /// Reads the clipboard's text. Async because GTK and WinUI only read the
    /// clipboard asynchronously; platforms that can may reply right away.
    fn clipboard_text(&mut self, reply: Reply<Option<String>>);
    /// Writes the clipboard (it can fail: e.g. another process holds it).
    fn set_clipboard_text(&mut self, text: &str, reply: Reply<Result<(), ServiceError>>);

    /// Shows an alert, attached to `parent` if given (a sheet on macOS) or
    /// to the active window. Must not block: reply when the user answers.
    /// `dialog` is what [`dismiss`](Services::dismiss) names it by.
    fn alert(&mut self, dialog: DialogId, parent: Option<NodeId>, alert: &Alert, reply: Reply<usize>);
    /// Replies with the chosen paths, or `None` if cancelled.
    fn open_file(
        &mut self,
        dialog: DialogId,
        parent: Option<NodeId>,
        request: &OpenFile,
        reply: Reply<Option<Vec<PathBuf>>>,
    );
    fn save_file(
        &mut self,
        dialog: DialogId,
        parent: Option<NodeId>,
        request: &SaveFile,
        reply: Reply<Option<PathBuf>>,
    );
    /// The app stopped waiting for an alert or a file dialog (it dropped
    /// the future): take it down, and reply as its cancel would, the
    /// alert's last button or no paths, if it hasn't answered. A dialog
    /// waiting to be shown (WinUI shows one alert at a time) is never
    /// shown. Nothing happens for one that has answered.
    fn dismiss(&mut self, dialog: DialogId);
    /// A window is about to be destroyed: close the alerts and file
    /// dialogs open on it (asked for with it as `parent`, or shown on it as
    /// the focused window) and reply as their cancel would, the alert's last
    /// button or no paths. Called before the window's `Destroy` goes to the
    /// backend, outside `apply`, so the dialogs close while their window is
    /// still there.
    fn window_destroyed(&mut self, window: NodeId);

    /// Moves files and folders to the user's trash, as the platform's file
    /// manager does, so they can be put back from there. Items go one after
    /// another; the reply comes once all have gone, or with the first
    /// failure, and those before it stay in the trash. `Unavailable`: the
    /// item's disk has no trash. `Cancelled`: the user said no where the
    /// platform asks first (Windows, when its settings say so).
    fn trash(&mut self, parent: Option<NodeId>, paths: &[PathBuf], reply: Reply<Result<(), ServiceError>>);

    /// Opens a file, folder or URL in the app the platform picks for it,
    /// as its file manager would on a double-click. The platform may ask
    /// which app when none is set; `Cancelled` if the user dismissed it,
    /// `Unavailable` if no app opens it. Replies once the platform has
    /// handed it over, not when the app has opened it.
    fn launch(&mut self, parent: Option<NodeId>, target: &Launch, reply: Reply<Result<(), ServiceError>>);

    /// Shows a notification outside the app's windows, as the platform
    /// shows its apps', replacing the one with the same id
    /// (`notification.id` is always set). Replies once the platform has it:
    /// `Cancelled` if the user turned the app's notifications off or said
    /// no when the platform asked, `Unavailable` if there's nothing to show
    /// it (no notification server, a macOS app outside a bundle). When the
    /// user clicks it, the platform brings the app forward, as it does for
    /// its own apps, and the backend calls `activated` with its id.
    fn notify(
        &mut self,
        notification: &Notification,
        activated: Rc<dyn Fn(String)>,
        reply: Reply<Result<(), ServiceError>>,
    );
    /// Takes the notification with this id away, from the screen and the
    /// platform's list. Nothing happens if there's none.
    fn withdraw_notification(&mut self, id: &str);

    /// Installs a menu bar: the app's (`window` is `None`), or one
    /// window's own menus, which it shows with the app's
    /// ([`MenuBarData::merged`]). Called again whenever the bar changes;
    /// an empty bar removes a window's menus. A window's menus may arrive
    /// before the window is created, and after it's destroyed.
    ///
    /// Platforms keep their standard menus (e.g. the macOS app and Edit
    /// menus) and call `activate` with an item's id when it is chosen.
    fn set_menu(&mut self, window: Option<NodeId>, menu: &MenuBarData, activate: Rc<dyn Fn(u32)>);

    /// Shows the app's icon in the platform's tray, or takes it away
    /// (`None`). Called again whenever it changes. A click opens its menu
    /// (there's no other click), and the backend calls `activate` with
    /// the id of the item chosen. Call `shown` whenever whether it's
    /// showing changes: on Linux the tray's host can come and go, and
    /// plain GNOME has none. A platform without a tray keeps the default,
    /// which shows nothing.
    fn set_tray(&mut self, tray: Option<&TrayData>, activate: Rc<dyn Fn(u32)>, shown: Rc<dyn Fn(bool)>) {
        let _ = (tray, activate, shown);
    }
}
