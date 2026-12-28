//! Platform services on a `Ui`: the clipboard, dialogs, the trash,
//! launching, notifications, later launches, menus, the tray icon and
//! quitting.

use std::future::Future;
use std::pin::Pin;
use std::rc::{Rc, Weak};
use std::task::{Context, Poll};

use crate::command::UiEvent;
use crate::services::{
    Alert, DialogId, Launch, MenuBar, MenuBarData, MenuRole, Notification, OpenFile, Reopen, SaveFile, ServiceError,
    Services, TrayData, TrayIcon, reply_future,
};
use crate::widget::NodeId;

use super::{Core, Handler0, NotificationHandler, ReopenHandler};

impl Core {
    /// Replaces the platform services (tests install a scripted fake).
    pub fn set_services(&self, services: Box<dyn Services>) {
        *self.services.borrow_mut() = services;
    }

    pub fn clipboard_text(&self) -> impl std::future::Future<Output = Option<String>> + use<> {
        let (reply, text) = reply_future();
        self.services.borrow_mut().clipboard_text(reply);
        text
    }

    /// Puts text on the clipboard. The write is issued right away; await
    /// the result to learn whether it worked.
    pub fn set_clipboard_text(
        &self,
        text: &str,
    ) -> impl std::future::Future<Output = Result<(), ServiceError>> + use<> {
        let (reply, done) = reply_future();
        self.services.borrow_mut().set_clipboard_text(text, reply);
        done
    }

    /// Shows an alert; resolves to the index of the chosen button.
    /// Dropped before then, it takes the alert down.
    pub fn alert(&self, parent: Option<NodeId>, alert: Alert) -> impl Future<Output = usize> + use<> {
        let (reply, answer) = reply_future();
        let dialog = DialogId::next();
        self.services.borrow_mut().alert(dialog, parent, &alert, reply);
        self.dismissing(dialog, answer)
    }

    /// Resolves to the chosen paths, or `None` if cancelled. Dropped
    /// before then, it takes the dialog down.
    pub fn open_file(
        &self,
        parent: Option<NodeId>,
        request: OpenFile,
    ) -> impl Future<Output = Option<Vec<std::path::PathBuf>>> + use<> {
        let (reply, answer) = reply_future();
        let dialog = DialogId::next();
        self.services.borrow_mut().open_file(dialog, parent, &request, reply);
        self.dismissing(dialog, answer)
    }

    /// Resolves to the path chosen, or `None` if cancelled. Dropped before
    /// then, it takes the dialog down.
    pub fn save_file(
        &self,
        parent: Option<NodeId>,
        request: SaveFile,
    ) -> impl Future<Output = Option<std::path::PathBuf>> + use<> {
        let (reply, answer) = reply_future();
        let dialog = DialogId::next();
        self.services.borrow_mut().save_file(dialog, parent, &request, reply);
        self.dismissing(dialog, answer)
    }

    fn dismissing<F: Future + Unpin>(&self, dialog: DialogId, answer: F) -> Dismissing<F> {
        Dismissing { answer, dialog, core: self.me.clone(), answered: false }
    }

    /// Moves files and folders to the trash; see [`Services::trash`].
    pub fn trash(
        &self,
        parent: Option<NodeId>,
        paths: Vec<std::path::PathBuf>,
    ) -> impl std::future::Future<Output = Result<(), ServiceError>> + use<> {
        let (reply, done) = reply_future();
        self.services.borrow_mut().trash(parent, &paths, reply);
        done
    }

    /// Opens a file, folder or URL in another app; see [`Services::launch`].
    pub fn launch(
        &self,
        parent: Option<NodeId>,
        target: Launch,
    ) -> impl std::future::Future<Output = Result<(), ServiceError>> + use<> {
        let (reply, done) = reply_future();
        self.services.borrow_mut().launch(parent, &target, reply);
        done
    }

    /// Shows a notification outside the app's windows; see
    /// [`Services::notify`]. Resolves once the platform has it.
    pub fn notify(
        &self,
        mut notification: Notification,
    ) -> impl std::future::Future<Output = Result<(), ServiceError>> + use<> {
        if notification.id.is_none() {
            let mut inner = self.inner.borrow_mut();
            notification.id = Some(format!("mitsuami-{}", inner.next_notification));
            inner.next_notification += 1;
        }
        let (reply, done) = reply_future();
        self.services.borrow_mut().notify(&notification, self.notification_activated(), reply);
        done
    }

    /// Takes away the notification with this id, if it's still there.
    pub fn withdraw_notification(&self, id: &str) {
        self.services.borrow_mut().withdraw_notification(id);
    }

    /// Runs `handler` with a notification's id when the user clicks it,
    /// until the current scope ends. The platform has brought the app
    /// forward by then; the app shows what the notification was about.
    pub fn on_notification_activated(&self, handler: impl Fn(&str) + 'static) {
        // In the scope it was installed from, so it can spawn tasks that
        // live as long as it, as menu items do.
        let scope = mitsuami_reactive::Owner::current();
        let handler: NotificationHandler = Rc::new(move |id| match scope {
            Some(scope) if scope.is_alive() => scope.with(|| handler(id)),
            _ => handler(id),
        });
        let token = {
            let mut inner = self.inner.borrow_mut();
            let token = inner.next_notification_handler;
            inner.next_notification_handler += 1;
            inner.notification_handlers.insert(token, handler);
            token
        };
        let ui = self.me.clone();
        mitsuami_reactive::on_cleanup(move || {
            if let Some(ui) = ui.upgrade() {
                ui.inner.borrow_mut().notification_handlers.remove(&token);
            }
        });
    }

    /// What platforms call with the id of the notification clicked.
    fn notification_activated(&self) -> Rc<dyn Fn(String)> {
        let weak = self.me.clone();
        Rc::new(move |id| {
            if let Some(ui) = weak.upgrade() {
                ui.inner.borrow_mut().notification_queue.push_back(id);
                ui.changed();
            }
        })
    }

    /// Runs `handler` each time a single-instance app is launched again,
    /// with what the launch passed on, until the current scope ends. The
    /// backend has brought the last active window forward by then, with
    /// the platform's activation token; an app with none opens one here,
    /// and the token is still there for it. Without a handler, a launch
    /// only brings the window forward. On macOS a click on the Dock icon
    /// comes here too: it's how macOS apps reopen a closed window.
    pub fn on_reopen(&self, handler: impl Fn(&Reopen) + 'static) {
        let scope = mitsuami_reactive::Owner::current();
        let handler: ReopenHandler = Rc::new(move |reopen| match scope {
            Some(scope) if scope.is_alive() => scope.with(|| handler(reopen)),
            _ => handler(reopen),
        });
        let token = {
            let mut inner = self.inner.borrow_mut();
            let token = inner.next_reopen_handler;
            inner.next_reopen_handler += 1;
            inner.reopen_handlers.insert(token, handler);
            token
        };
        let ui = self.me.clone();
        mitsuami_reactive::on_cleanup(move || {
            if let Some(ui) = ui.upgrade() {
                ui.inner.borrow_mut().reopen_handlers.remove(&token);
            }
        });
    }

    /// What backends call, on the main thread, when the app is launched
    /// again, once they've brought its window forward: the `on_reopen`
    /// handlers run in the next turn.
    pub fn reopen(&self, reopen: Reopen) {
        self.inner.borrow_mut().reopen_queue.push_back(reopen);
        self.changed();
    }

    /// Installs the app's menus, replacing the ones installed before.
    /// Their reactive parts (titles, enabled and checked states, which
    /// items there are) are sent to the platform again when they change,
    /// for as long as the current scope lives.
    pub fn set_menu(&self, menu: MenuBar) {
        self.install_menu(None, menu);
    }

    /// Installs a window's own menus, shown with the app's, until the
    /// current scope ends. A [`MenuBar`] in the window's content does this.
    pub fn set_window_menu(&self, window: NodeId, menu: MenuBar) {
        let install = self.install_menu(Some(window), menu);
        let ui = self.me.clone();
        mitsuami_reactive::on_cleanup(move || {
            if let Some(ui) = ui.upgrade() {
                ui.remove_menu(Some(window), install);
            }
        });
    }

    /// Installs `target`'s menus, returning which install of the target's
    /// this is, for [`remove_menu`](Self::remove_menu).
    fn install_menu(&self, target: Option<NodeId>, menu: MenuBar) -> u64 {
        // Handlers run in the scope the menu was installed from, so they
        // can spawn tasks that live as long as it.
        let scope = mitsuami_reactive::Owner::current();
        let activate = self.menu_activate();
        // Weak: menus installed outside any scope (a C caller's) keep their
        // effect, which mustn't keep the `Ui` and the platform alive.
        let weak = self.me.clone();
        let mut ids = Vec::new();
        let effect = mitsuami_reactive::effect(move || {
            // Backends title some items themselves (AppKit's Quit, GNOME's
            // and KDE's), in the app's language.
            crate::l10n::track();
            let Some(ui) = weak.upgrade() else { return };
            let mut new_id = || {
                let mut inner = ui.inner.borrow_mut();
                inner.next_menu_id += 1;
                inner.next_menu_id - 1
            };
            let (data, handlers) = menu.collect(&mut ids, &mut new_id);
            let handlers = handlers
                .into_iter()
                .map(|(id, handler)| {
                    let handler: Handler0 = Rc::new(move || match scope {
                        Some(scope) if scope.is_alive() => scope.with(|| handler()),
                        _ => handler(),
                    });
                    (id, handler)
                })
                .collect();
            let quit = data.clone().take_role(MenuRole::Quit).filter(|item| item.enabled).map(|item| item.id);
            let mut inner = ui.inner.borrow_mut();
            inner.menu_handlers.insert(target, handlers);
            match quit {
                Some(id) => _ = inner.quit_items.insert(target, id),
                None => _ = inner.quit_items.remove(&target),
            }
            drop(inner);
            ui.services.borrow_mut().set_menu(target, &data, activate.clone());
        });
        let (replaced, install) = {
            let mut inner = self.inner.borrow_mut();
            let install = inner.menu_installs.entry(target).or_default();
            *install += 1;
            let install = *install;
            (inner.menu_effects.insert(target, effect), install)
        };
        if let Some(replaced) = replaced {
            replaced.dispose();
        }
        install
    }

    /// Removes a window's menus, when the scope that installed them ends:
    /// unless menus installed since have replaced them, as a C app's
    /// replacement does, whose scope ends after it.
    fn remove_menu(&self, target: Option<NodeId>, install: u64) {
        let effect = {
            let mut inner = self.inner.borrow_mut();
            if inner.menu_installs.get(&target) != Some(&install) {
                return;
            }
            inner.menu_handlers.remove(&target);
            inner.quit_items.remove(&target);
            inner.menu_effects.remove(&target)
        };
        if let Some(effect) = effect {
            effect.dispose();
            self.services.borrow_mut().set_menu(target, &MenuBarData::default(), self.menu_activate());
        }
    }

    /// Removes a destroyed window's menus, and its count of them: the
    /// scope that installed them may outlive it.
    pub(super) fn remove_window_menus(&self, window: NodeId) {
        let target = Some(window);
        let effect = {
            let mut inner = self.inner.borrow_mut();
            inner.menu_installs.remove(&target);
            inner.menu_handlers.remove(&target);
            inner.quit_items.remove(&target);
            inner.menu_effects.remove(&target)
        };
        if let Some(effect) = effect {
            effect.dispose();
            self.services.borrow_mut().set_menu(target, &MenuBarData::default(), self.menu_activate());
        }
    }

    /// Shows the app's icon in the platform's tray until the current scope
    /// ends, replacing the one shown before. Its reactive parts (title,
    /// icon, tooltip, the menu's items) are sent to the platform again
    /// when they change. Where there's no tray to show it in (plain GNOME,
    /// or a Linux tray host that isn't running yet), it shows once one
    /// comes: see [`tray_shown`](Self::tray_shown).
    pub fn set_tray(&self, tray: TrayIcon) {
        let scope = mitsuami_reactive::Owner::current();
        let activate = self.menu_activate();
        let shown = self.tray_shown_reporter();
        let weak = self.me.clone();
        let mut ids = Vec::new();
        // What the platform shows, so a change that leaves it the same
        // (a hidden item's title) isn't sent again; with the app info's
        // version, as a tray without an icon shows the app's.
        let mut sent: Option<(TrayData, u64)> = None;
        let effect = mitsuami_reactive::effect(move || {
            let Some(ui) = weak.upgrade() else { return };
            let mut new_id = || {
                let mut inner = ui.inner.borrow_mut();
                inner.next_menu_id += 1;
                inner.next_menu_id - 1
            };
            let (menu, handlers) = tray.menu.collect_entries(&mut ids, &mut new_id);
            let data = TrayData {
                title: tray.title.get(),
                icon: tray.icon.as_ref().map(|icon| icon.get()),
                tooltip: tray.tooltip.get(),
                menu,
            };
            ui.inner.borrow_mut().tray_handlers = handlers
                .into_iter()
                .map(|(id, handler)| {
                    let handler: Handler0 = Rc::new(move || match scope {
                        Some(scope) if scope.is_alive() => scope.with(|| handler()),
                        _ => handler(),
                    });
                    (id, handler)
                })
                .collect();
            let app_info = ui.inner.borrow().app_info_changes;
            let sending = (data, app_info.get());
            if sent.as_ref() != Some(&sending) {
                // Batched: the backend reports `tray_shown` from inside, and
                // effects watching it may call services themselves.
                mitsuami_reactive::batch(|| {
                    ui.services.borrow_mut().set_tray(Some(&sending.0), activate.clone(), shown.clone())
                });
                sent = Some(sending);
            }
        });
        let token = {
            let mut inner = self.inner.borrow_mut();
            let token = inner.next_tray;
            inner.next_tray += 1;
            token
        };
        if let Some((_, replaced)) = self.inner.borrow_mut().tray_effect.replace((token, effect)) {
            replaced.dispose();
        }
        let ui = self.me.clone();
        mitsuami_reactive::on_cleanup(move || {
            if let Some(ui) = ui.upgrade() {
                ui.remove_tray(token);
            }
        });
    }

    /// Takes the tray icon away when the scope that installed it ends,
    /// unless another replaced it since.
    fn remove_tray(&self, token: u64) {
        let effect = {
            let mut inner = self.inner.borrow_mut();
            if inner.tray_effect.as_ref().is_none_or(|(shown, _)| *shown != token) {
                return;
            }
            inner.tray_handlers.clear();
            inner.tray_effect.take().map(|(_, effect)| effect)
        };
        if let Some(effect) = effect {
            effect.dispose();
        }
        mitsuami_reactive::batch(|| {
            self.services.borrow_mut().set_tray(None, self.menu_activate(), self.tray_shown_reporter())
        });
    }

    /// Whether the tray icon is showing right now: false before the app
    /// sets one, where the platform has no tray (plain GNOME), and while a
    /// Linux tray host is away. An app that hides its window on close only
    /// when there's a tray to bring it back watches it. The signal lives as
    /// long as the Ui.
    pub fn tray_shown(&self) -> mitsuami_reactive::Signal<bool> {
        self.inner.borrow().tray_shown
    }

    /// What platforms call when the icon starts or stops showing.
    fn tray_shown_reporter(&self) -> Rc<dyn Fn(bool)> {
        let weak = self.me.clone();
        Rc::new(move |shown| {
            if let Some(ui) = weak.upgrade() {
                let signal = ui.inner.borrow().tray_shown;
                if signal.get_untracked() != shown {
                    signal.set(shown);
                }
                ui.changed();
            }
        })
    }

    /// Keeps the app running while no window is open, until [`Ui::quit`](crate::Ui::quit):
    /// for an app that waits before it shows one, as for a notification's
    /// click or a request from another process. Without, an app ends when
    /// its last window closes.
    pub fn set_runs_without_windows(&self, runs: bool) {
        self.inner.borrow_mut().runs_without_windows = runs;
        self.changed();
    }

    /// Ends the app once this turn of its run loop is done, with any
    /// windows still open, without asking them first (unlike
    /// [`Core::request_quit`]).
    pub fn quit(&self) {
        self.inner.borrow_mut().quit_requested = true;
        self.changed();
    }

    /// Whether the run loop should end now: [`Ui::quit`](crate::Ui::quit) was called, or no
    /// window is open and the app doesn't run without them. Backends ask
    /// after each turn, and before running at all.
    pub fn should_end(&self) -> bool {
        let (end, handlers) = {
            let mut inner = self.inner.borrow_mut();
            let end = inner.quit_requested || (inner.windows.is_empty() && !inner.runs_without_windows);
            let first = end && !inner.ending_told;
            inner.ending_told |= end;
            (end, if first { inner.ending_handlers.clone() } else { Vec::new() })
        };
        // Told before the backend takes the windows down, while every node
        // is whole.
        for handler in handlers {
            handler();
        }
        end
    }

    /// Runs `handler` once, as the run loop is about to end (when
    /// [`should_end`](Self::should_end) first says so), before the backend
    /// takes the windows that are left down: for a host whose plug-ins let
    /// go of what they keep while their nodes are whole.
    pub fn on_ending(&self, handler: impl Fn() + 'static) {
        self.inner.borrow_mut().ending_handlers.push(Rc::new(handler));
    }

    /// Asks the app whether `window` may close, as its close button does:
    /// the window hears `WindowCloseRequested`, and the app decides. For
    /// tests and tools that drive an app as its user would.
    pub fn request_close(&self, window: NodeId) {
        let events = {
            let inner = self.inner.borrow();
            if !inner.windows.contains(&window) {
                return;
            }
            inner.events.clone()
        };
        events.emit(window, UiEvent::WindowCloseRequested);
        self.changed();
    }

    /// Quitting as the platform asks for it from outside the app's menus
    /// (macOS's Dock, logging out, the session ending): the app's Quit item,
    /// as if chosen, if it has one; otherwise every window is asked to
    /// close, as by its close button. Either way the app decides, and it
    /// ends when its last window closes. Backends call it, then see
    /// whether windows are left.
    pub fn request_quit(&self) {
        let (quit, events, windows) = {
            let inner = self.inner.borrow();
            // The app's own item first, else a window's.
            let quit = inner.quit_items.get(&None).or_else(|| inner.quit_items.values().next()).copied();
            (quit, inner.events.clone(), inner.windows.clone())
        };
        match quit {
            Some(id) => self.inner.borrow().menu_queue.borrow_mut().push_back(id),
            None => {
                for window in windows {
                    events.emit(window, UiEvent::WindowCloseRequested);
                }
            }
        }
        self.changed();
    }

    /// What platforms call with the id of the item chosen.
    fn menu_activate(&self) -> Rc<dyn Fn(u32)> {
        let weak = self.me.clone();
        let queue = self.inner.borrow().menu_queue.clone();
        Rc::new(move |id| {
            queue.borrow_mut().push_back(id);
            // With the tree borrowed, the platform chose it inside a call
            // of the core's (a test's synthesized shortcut), which
            // dispatches events as it returns.
            if let Some(ui) = weak.upgrade()
                && ui.inner.try_borrow_mut().is_ok()
            {
                ui.changed();
            }
        })
    }
}

/// A dialog's answer, which takes the dialog down if it's dropped first.
struct Dismissing<F> {
    answer: F,
    dialog: DialogId,
    core: Weak<Core>,
    answered: bool,
}

impl<F: Future + Unpin> Future for Dismissing<F> {
    type Output = F::Output;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<F::Output> {
        let answer = Pin::new(&mut self.answer).poll(cx);
        if answer.is_ready() {
            self.answered = true;
        }
        answer
    }
}

impl<F> Drop for Dismissing<F> {
    fn drop(&mut self) {
        if self.answered {
            return;
        }
        if let Some(core) = self.core.upgrade() {
            core.services.borrow_mut().dismiss(self.dialog);
        }
    }
}
