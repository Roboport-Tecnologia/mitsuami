//! Running an app: GTK initialization and the main loop hook.

use mitsuami_core::UiCore;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gtk::glib;
use mitsuami_core::services::MenuBar;
use mitsuami_core::{AppInfo, Core, Embedded, RunOptions, Ui};

use crate::backend::{BackendOptions, GtkBackend};

thread_local! {
    /// Schedules a tick. Background threads reach it through
    /// `MainContext::invoke`, which runs closures on the main thread.
    static SCHEDULE_TICK: RefCell<Option<Rc<dyn Fn()>>> = const { RefCell::new(None) };
}

fn init() {
    gtk::init().expect("mitsuami: cannot initialize GTK (is there a display?)");
    // libadwaita takes the dark preference from the system's color scheme
    // and warns when GTK's older setting is on, as a settings.ini for GTK 3
    // apps often leaves it. Its apps ignore the setting, so clear it first.
    if let Some(settings) = gtk::Settings::default() {
        settings.set_gtk_application_prefer_dark_theme(false);
    }
    // libadwaita's widgets (the sidebar's split view), and its style.
    adw::init().expect("mitsuami: cannot initialize libadwaita");
}

/// Tells the user the app can't run, in a `gtk::AlertDialog` of its own
/// (no parent: there may be no window yet, or ever), and returns once
/// they dismiss it. GLib's loop runs only for the dialog. It has GTK's own
/// Close button, in GTK's language: mitsuami's strings come with a `Ui`,
/// and there's none. Without a
/// display there's nowhere to show it, and it returns at once: the app's
/// own stderr is all that's left then.
pub fn fatal_error(title: &str, message: &str) {
    if !gtk::is_initialized_main_thread() && gtk::init().is_err() {
        return;
    }
    let dialog = gtk::AlertDialog::builder().message(title).detail(message).modal(true).build();
    let main_loop = glib::MainLoop::new(None, false);
    let done = main_loop.clone();
    dialog.choose(None::<&gtk::Window>, None::<&gtk::gio::Cancellable>, move |_| done.quit());
    main_loop.run();
}

/// Starts the app: `setup` creates the windows, then GLib's main loop takes
/// over. Returns when the last window closes.
pub fn run(info: AppInfo, setup: impl FnOnce(&Ui)) {
    run_with(info, RunOptions::default(), setup);
}

/// [`run`], with options. A single-instance app registers its
/// `GApplication` first, before GTK starts, and a later launch hands
/// itself to the running one there and returns.
pub fn run_with(info: AppInfo, options: RunOptions, setup: impl FnOnce(&Ui)) {
    if options.single_instance
        && let Some(id) = &info.id
        && !crate::application::claim(id)
    {
        return;
    }
    let startup_id = crate::session::take_startup_id();
    // GDK's X11 backend takes the windows' class from it as it starts.
    if let Some(id) = &info.id {
        glib::set_prgname(Some(id.as_str()));
    }
    let main_loop = glib::MainLoop::new(None, false);
    let ended: Rc<dyn Fn()> = {
        let main_loop = main_loop.clone();
        Rc::new(move || main_loop.quit())
    };
    let (ui, handle) = start_ui(info, ended.clone());
    setup(&ui);
    ui.core().tick();
    handle.show_pending_windows();
    // The session ending asks the app as its Quit does; the answer is due
    // now, so its handlers run in this turn.
    let _session = {
        let (ui, handle) = (ui.clone(), handle.clone());
        crate::session::watch(
            Rc::new(move || {
                ui.core().request_quit();
                ui.core().tick();
                handle.show_pending_windows();
                ui.core().windows().is_empty()
            }),
            ended,
            startup_id,
        )
    };
    schedule_tick();
    if !ui.core().should_end() {
        main_loop.run();
    }
    ui.core().close_windows();
    SCHEDULE_TICK.with(|s| s.borrow_mut().take());
}

/// Starts the app on a loop the host turns: GLib's default context, run by
/// a GTK app that hosts mitsuami's windows, or pumped by the host's own
/// code ([`Embedded::pump`]). `setup` creates the windows, which show on
/// the loop's first turn, as the app's first tick runs then; `ended` is
/// called once the app is done (its last window closed, or
/// [`Ui::quit`]), for the host to drop it. The host's application is the
/// app: there's no single instance, and the session is the host's to
/// answer.
pub fn start(info: AppInfo, setup: impl FnOnce(&Ui), ended: impl Fn() + 'static) -> Embedded {
    if let Some(id) = &info.id
        && glib::prgname().is_none()
    {
        glib::set_prgname(Some(id.as_str()));
    }
    let once = Cell::new(false);
    let (ui, _) = start_ui(
        info,
        Rc::new(move || {
            if !once.replace(true) {
                ended();
            }
        }),
    );
    setup(&ui);
    // The first turn is the host loop's.
    schedule_tick();
    // Let go of as it's dropped, unless another app started since took
    // the thread's: a host may start the next before this one goes.
    let ours = SCHEDULE_TICK.with(|s| s.borrow().as_ref().map(Rc::downgrade));
    Embedded::new(ui, Some(Box::new(pump)), move || {
        SCHEDULE_TICK.with(|s| {
            let mut s = s.borrow_mut();
            if s.as_ref()
                .zip(ours.as_ref())
                .is_some_and(|(now, ours)| std::ptr::addr_eq(Rc::as_ptr(now), ours.as_ptr()))
            {
                s.take();
            }
        })
    })
}

/// Most turns' worth of what's ready that a pump handles: GTK's frame clock
/// keeps sources ready while something animates.
const PUMP_LIMIT: usize = 64;

/// Turns GLib's default context, as [`Embedded::pump`] does.
fn pump(wait: Option<Duration>) -> bool {
    let context = glib::MainContext::default();
    let mut any = false;
    if wait != Some(Duration::ZERO) {
        let expired = Rc::new(Cell::new(false));
        let timer = wait.map(|wait| {
            let expired = expired.clone();
            glib::timeout_add_local_once(wait, move || expired.set(true))
        });
        context.iteration(true);
        any = !expired.get();
        if let Some(timer) = timer
            && !expired.get()
        {
            timer.remove();
        }
    }
    for _ in 0..PUMP_LIMIT {
        if !context.iteration(false) {
            break;
        }
        any = true;
    }
    any
}

/// GTK started and a `Ui` on it, ticking from GLib's loop: what running
/// and starting share. `ended` is called when the app is done.
fn start_ui(info: AppInfo, ended: Rc<dyn Fn()>) -> (Ui, crate::GtkHandle) {
    init();
    let backend = GtkBackend::new(BackendOptions::default());
    let handle = backend.handle();
    let ui = Core::start(backend);
    ui.core().set_app_info(info);
    // The standard menu (Quit), until the app installs its own.
    ui.set_menu(MenuBar::new());

    // One pending tick at a time, as an idle source that runs ahead of GTK's
    // own layout and drawing (those have lower priorities). After each tick,
    // one timer is re-armed for the next `sleep` deadline. The backend holds
    // it (as its wake), so it holds the backend weakly: the `Ui`, which owns
    // the backend, is upgraded first.
    let scheduled = Rc::new(Cell::new(false));
    let timer: Rc<Cell<Option<glib::SourceId>>> = Rc::default();
    let schedule: Rc<dyn Fn()> = {
        let (weak, handle) = (ui.downgrade(), handle.downgrade());
        Rc::new(move || {
            if scheduled.replace(true) {
                return;
            }
            let (weak, handle, ended, scheduled, timer) =
                (weak.clone(), handle.clone(), ended.clone(), scheduled.clone(), timer.clone());
            glib::idle_add_local_full(glib::Priority::HIGH_IDLE, move || {
                scheduled.set(false);
                let (Some(ui), Some(handle)) = (weak.upgrade(), handle.upgrade()) else {
                    return glib::ControlFlow::Break;
                };
                ui.core().tick();
                handle.show_pending_windows();
                if let Some(old) = timer.take() {
                    old.remove();
                }
                if let Some(delay) = ui.core().time_to_next_timer() {
                    let timer_slot = timer.clone();
                    timer.set(Some(glib::timeout_add_local_once(delay, move || {
                        timer_slot.set(None);
                        schedule_tick();
                    })));
                }
                if ui.core().should_end() {
                    ended();
                }
                glib::ControlFlow::Break
            });
        })
    };
    SCHEDULE_TICK.with(|s| *s.borrow_mut() = Some(schedule.clone()));
    let on_commit = schedule.clone();
    ui.core().set_commit_scheduler(move || on_commit());
    handle.set_wake(move || schedule());
    // Tasks woken from other threads (background work finishing). A source
    // on the default context, which runs on this thread: `invoke` would
    // run it on the waking thread while this one isn't in the main loop
    // (during `setup`), where `SCHEDULE_TICK` is empty.
    ui.core().set_waker(Arc::new(|| {
        glib::idle_add_full(glib::Priority::DEFAULT, || {
            schedule_tick();
            glib::ControlFlow::Break
        });
    }));

    let reopened: Rc<dyn Fn(mitsuami_core::services::Reopen)> = {
        let weak = ui.downgrade();
        Rc::new(move |reopen| {
            if let Some(ui) = weak.upgrade() {
                ui.core().reopen(reopen);
            }
        })
    };
    crate::application::connect(&handle, reopened);
    (ui, handle)
}

fn schedule_tick() {
    let schedule = SCHEDULE_TICK.with(|s| s.borrow().clone());
    if let Some(schedule) = schedule {
        schedule();
    }
}

/// Initializes GTK for tests, once per process. Unless
/// `MITSUAMI_SHOW_WINDOWS=1`, windows go to a private Broadway display (see
/// the crate's `display` module).
pub fn init_for_tests() {
    if gtk::is_initialized_main_thread() {
        return;
    }
    if !std::env::var("MITSUAMI_SHOW_WINDOWS").is_ok_and(|v| v == "1") {
        crate::display::start_private_display();
    }
    init();
}
