//! Running an app: our own message loop.

use std::rc::Rc;
use std::sync::Arc;

use mitsuami_core::services::MenuBar;
use mitsuami_core::{AppInfo, Core, RunOptions, Ui, UiCore};
use windows_core::PCWSTR;

use crate::backend::{BackendOptions, Win32Backend};
use crate::bindings as w;
use crate::runtime::{self, wide};

/// Starts the app: `setup` creates the windows, then the message loop takes
/// over. Returns when the last window closes.
///
/// The loop ticks the UI whenever it is about to sleep, and sleeps until a
/// message arrives or the UI's next timer is due. Ticks and that timer are
/// also the message window's, which modal loops (a window being moved or
/// resized, a dialog, a menu) dispatch too.
pub fn run(info: AppInfo, setup: impl FnOnce(&Ui)) {
    run_with(info, RunOptions::default(), setup);
}

/// [`run`], with options. Single instance isn't done yet: every launch
/// runs.
pub fn run_with(info: AppInfo, _options: RunOptions, setup: impl FnOnce(&Ui)) {
    let backend = Win32Backend::new(BackendOptions::default());
    let handle = backend.handle();
    let ui = Core::start(backend);
    // Before any window: the AppUserModelID must be set before the app
    // shows anything.
    ui.core().set_app_info(info);
    ui.set_menu(MenuBar::new());

    let turn: Rc<dyn Fn()> = Rc::new({
        let (weak, handle) = (ui.downgrade(), handle.clone());
        move || {
            if let Some(ui) = weak.upgrade() {
                ui.core().tick();
                handle.show_pending_windows();
                runtime::set_deadline(ui.core().time_to_next_timer());
                // Ending while a file dialog shows: it closes, so its loop
                // gives the run loop back.
                if ui.core().should_end() {
                    crate::dialogs::close_all();
                }
            }
        }
    });
    runtime::set_tick(Some(turn.clone()));
    ui.core().set_commit_scheduler(runtime::schedule_tick);
    // Background work finishing on another thread: wake our loop.
    let messages = runtime::messages();
    ui.core().set_waker(Arc::new(move || runtime::wake(messages)));

    setup(&ui);
    turn();
    loop {
        runtime::pump();
        turn();
        if ui.core().should_end() {
            break;
        }
        runtime::wait(ui.core().time_to_next_timer());
    }
    // The windows left go with the loop, as the other platforms' do: an
    // app's cleanups (a C app's NODE_DESTROYED) find them gone, and nothing
    // of it runs after the loop.
    ui.core().close_windows();
    runtime::set_tick(None);
    runtime::set_deadline(None);
    drop(ui);
    runtime::pump();
}

/// Tells the user the app can't run, in a message box, and returns once
/// they dismiss it. Themed: Common Controls 6 is activated for it as for
/// the app's windows.
pub fn fatal_error(title: &str, message: &str) {
    let (title, message) = (wide(title), wide(message));
    // Apps call this before `run`, when nothing has made the process DPI
    // aware yet.
    runtime::dpi_aware();
    runtime::activate_common_controls();
    unsafe {
        w::MessageBoxW(
            std::ptr::null_mut(),
            PCWSTR(message.as_ptr()),
            PCWSTR(title.as_ptr()),
            (w::MB_OK | w::MB_ICONERROR | w::MB_SETFOREGROUND) as u32,
        );
    }
}

/// Prepares Win32 for tests, on the thread they run on.
pub fn init_for_tests() {
    runtime::init();
}

/// Dispatches pending messages.
pub fn pump() {
    runtime::pump();
}
