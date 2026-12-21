//! Running an app: Qt initialization and the event loop hook.

use mitsuami_core::UiCore;
use std::cell::Cell;
use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use mitsuami_core::services::MenuBar;
use mitsuami_core::{AppInfo, Core, Embedded, RunOptions, Ui};

use crate::backend::{BackendOptions, KirigamiBackend, KirigamiHandle};
use crate::ffi;

fn init() {
    if !ffi::is_initialized() {
        ffi::init();
    }
}

/// Whether the app can run on Kirigami here, or why not: Qt's libraries
/// load (with the `dlopen` feature, where the program links none), and
/// Kirigami's QML modules and KDE's style (`qqc2-desktop-style`) are where
/// Qt's QML engine finds them. Asked without starting Qt; the answer is
/// kept for the process. A module there but broken fails as it's first
/// loaded, as it would have without asking.
pub fn available() -> Result<(), String> {
    static AVAILABLE: std::sync::OnceLock<Result<(), String>> = std::sync::OnceLock::new();
    AVAILABLE
        .get_or_init(|| {
            #[cfg(feature = "dlopen")]
            ffi::loaded().map_err(|why| format!("Qt 6 can't load: {why}"))?;
            ffi::probe()
        })
        .clone()
}

/// Tells the user the app can't run, in a `QMessageBox::critical` (KDE's
/// apps show theirs with `KMessageBox::error`, the same widget dialog),
/// the title its main text and the message its informative text, and
/// returns once they dismiss it. Qt starts for it if it hasn't. Where Qt
/// can't load (`dlopen`), it's said on stderr.
pub fn fatal_error(title: &str, message: &str) {
    #[cfg(feature = "dlopen")]
    if ffi::loaded().is_err() {
        return eprintln!("{title}: {message} (no dialog: Qt 6 can't load)");
    }
    init();
    ffi::fatal_error(title, message);
}

/// Tests: accept the next [`fatal_error`] once it's on screen, as its OK
/// button does. Call before it, which blocks.
#[doc(hidden)]
pub fn test_accept_next_fatal_error() {
    init();
    ffi::test_accept_next_fatal_error();
}

/// Tests: the title and message the fatal error
/// [`test_accept_next_fatal_error`] accepted showed in its content (not its
/// title bar, which Plasma may not show), or `None` if none was.
#[doc(hidden)]
pub fn test_accepted_fatal_error() -> Option<(String, String)> {
    ffi::test_accepted_fatal_error()
}

/// Starts the app: `setup` creates the windows, then Qt's event loop takes
/// over. Returns when the last window closes.
pub fn run(info: AppInfo, setup: impl FnOnce(&Ui)) {
    run_with(info, RunOptions::default(), setup);
}

/// [`run`], with options. A single-instance app owns its id on the
/// session bus once Qt has started, exporting `org.freedesktop.Application`
/// as KDE apps' `KDBusService(Unique)` does; a later launch calls the
/// running one's `Activate` with its arguments, and returns.
pub fn run_with(info: AppInfo, options: RunOptions, setup: impl FnOnce(&Ui)) {
    // Before Qt starts: its Wayland plugin takes the token from there.
    let token = std::env::var("XDG_ACTIVATION_TOKEN").ok().filter(|token| !token.is_empty());
    // X11's, which Qt's xcb plugin takes from the environment as it starts.
    let startup_id = std::env::var("DESKTOP_STARTUP_ID").ok().filter(|id| !id.is_empty());
    // Before the QML's first import would fail, with the window half built.
    // A GUI app's panic goes nowhere, so the user is told first, and then
    // the run fails, as WinUI's does without its runtime.
    if let Err(why) = available() {
        let title = format!("{} can't start", info.name.as_deref().unwrap_or("The app"));
        let message = format!("Kirigami can't run here: {why}");
        fatal_error(&title, &message);
        panic!("mitsuami: {message}");
    }
    init();
    if options.single_instance
        && let Some(id) = &info.id
    {
        // As they are: an argument needn't be UTF-8.
        let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
        let cwd = std::env::current_dir().ok().map(std::path::PathBuf::into_os_string);
        match ffi::claim_instance(id, token.as_deref(), startup_id.as_deref(), &args, cwd.as_deref()) {
            ffi::Instance::Primary => {}
            ffi::Instance::HandedOver => return,
            ffi::Instance::Unclaimed(why) => {
                eprintln!("mitsuami: {id} runs as its own instance, since it can't look for others: {why}");
            }
            // The running one is there but didn't take it: running a
            // second instance would do what single instance prevents.
            ffi::Instance::Failed(why) => {
                eprintln!("mitsuami: couldn't hand this launch to the running {id}: {why}");
                return;
            }
        }
    }
    let Started { ui, handle, running, .. } = start_ui(info, Rc::new(ffi::quit));
    // The session ending (logging out) is the app's Quit, as the drawer's
    // is, and runs now: the answer is due before the signal returns. A
    // window left open keeps the session. Inside a tick (Qt's loop turned
    // from within one) the Ui can't run, and the app keeps the session.
    {
        let (weak, handle, ticking) = (ui.downgrade(), handle.clone(), TICKING.with(Rc::clone));
        ffi::watch_session_end(move || {
            let Some(ui) = weak.upgrade() else { return false };
            if ticking.replace(true) {
                return true;
            }
            ui.core().request_quit();
            ui.core().tick();
            handle.show_pending_windows();
            ticking.set(false);
            !ui.core().windows().is_empty()
        });
    }
    setup(&ui);
    ui.core().tick();
    handle.show_pending_windows();
    if !ui.core().should_end() {
        ffi::exec();
    }
    ui.core().close_windows();
    running.set(false);
}

/// Starts the app on a loop the host turns: Qt's, run by a Qt app that
/// hosts mitsuami's windows (its `QApplication` is used, with its style
/// and its say on quitting), or pumped by the host's own code
/// ([`Embedded::pump`]). `setup` creates the windows, which show on the
/// loop's first turn; `ended` is called once the app is done (its last
/// window closed, or [`Ui::quit`]), for the host to drop it. The host's
/// application is the app: there's no single instance, and the session
/// is the host's to answer.
pub fn start(info: AppInfo, setup: impl FnOnce(&Ui), ended: impl Fn() + 'static) -> Embedded {
    init();
    let once = Cell::new(false);
    let ended = move || {
        if !once.replace(true) {
            ended();
        }
    };
    let Started { ui, tick, running, .. } = start_ui(info, Rc::new(ended));
    setup(&ui);
    // The first turn is the host loop's.
    ffi::wake();
    let pump = move |wait| {
        let any = ffi::pump(wait);
        // Qt says it's about to wait only when it waits.
        tick();
        any
    };
    Embedded::new(ui, Some(Box::new(pump)), move || running.set(false))
}

thread_local! {
    /// Whether a tick is under way, which Qt's loop turned from within it
    /// mustn't start again.
    static TICKING: Rc<Cell<bool>> = Rc::new(Cell::new(false));
}

/// A `Ui` on Qt, ticking as Qt's loop is about to sleep: what running and
/// starting share. `ended` is called when the app is done. Gives the
/// tick, for a pump to run when Qt didn't wait, and whether the app runs:
/// its ticks stop once that's false (Qt keeps calling them).
fn start_ui(info: AppInfo, ended: Rc<dyn Fn()>) -> Started {
    let backend = KirigamiBackend::new(BackendOptions::default());
    let handle = backend.handle();
    let ui = Core::start(backend);
    ui.core().set_app_info(info);
    // The standard menu (Quit), until the app installs its own.
    ui.set_menu(MenuBar::new());

    // The UI ticks whenever Qt's loop is about to sleep, and anything that
    // needs a tick wakes the loop, so it goes round once more. After each
    // tick, one timer is re-armed for the next `sleep` deadline.
    let timer = Rc::new(ffi::Timer::new(ffi::wake));
    let running = Rc::new(Cell::new(true));
    let tick: Rc<dyn Fn()> = {
        let (weak, handle, timer, ticking, running) =
            (ui.downgrade(), handle.clone(), timer.clone(), TICKING.with(Rc::clone), running.clone());
        Rc::new(move || {
            if !running.get() || ticking.replace(true) {
                return;
            }
            if let Some(ui) = weak.upgrade() {
                ui.core().tick();
                handle.show_pending_windows();
                timer.stop();
                if let Some(delay) = ui.core().time_to_next_timer() {
                    timer.start(delay.as_millis().min(i32::MAX as u128) as i32);
                }
                if ui.core().should_end() {
                    running.set(false);
                    ticking.set(false);
                    return ended();
                }
            }
            ticking.set(false);
        })
    };
    {
        let tick = tick.clone();
        ffi::watch_loop(move || tick());
    }
    ui.core().set_commit_scheduler(ffi::wake);
    handle.set_wake(ffi::wake);
    // Tasks woken from other threads (background work finishing).
    ui.core().set_waker(Arc::new(ffi::wake));

    {
        let weak = ui.downgrade();
        ffi::on_reopen(move |reopen| {
            if let Some(ui) = weak.upgrade() {
                ui.core().reopen(reopen);
            }
        });
    }
    Started { ui, handle, tick, running }
}

/// A `Ui` started on Qt ([`start_ui`]).
struct Started {
    ui: Ui,
    handle: KirigamiHandle,
    /// Its tick, for a pump to run when Qt didn't wait.
    tick: Rc<dyn Fn()>,
    /// Whether the app runs: its ticks stop once it's false.
    running: Rc<Cell<bool>>,
}

/// A new directory of this process's own, only it can read, for files Qt
/// reads: in the user's runtime directory if there is one. Never one that
/// was there already: another user could have made it, with links in it
/// that we'd write through, or settings of theirs for us to read.
pub(crate) fn private_dir(name: &str) -> io::Result<PathBuf> {
    let base = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .unwrap_or_else(std::env::temp_dir);
    let pid = std::process::id();
    let mut taken = None;
    for attempt in 0..100 {
        let dir = base.join(format!("{name}-{pid}-{attempt}"));
        match fs::DirBuilder::new().mode(0o700).create(&dir) {
            Ok(()) => return Ok(dir),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => taken = Some(e),
            Err(e) => return Err(e),
        }
    }
    Err(taken.expect("tried at least once"))
}

/// Writes a file that mustn't be there yet, in a [`private_dir`].
pub(crate) fn write_new(path: &Path, contents: &str) -> io::Result<()> {
    fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(path)?.write_all(contents.as_bytes())
}

/// Initializes Qt for tests, once per process. Unless
/// `MITSUAMI_SHOW_WINDOWS=1`, windows go to Qt's offscreen platform: they
/// get exactly the size they ask for, on a 1920×1080 screen, and nothing
/// else competes for focus.
/// The desktop's settings don't leak into tests: its platform theme is off,
/// and KDE's settings (`kdeglobals`) are a private file with animations off,
/// so captures never catch a control mid-animation. Plasma's default font
/// is used.
pub fn init_for_tests() {
    if ffi::is_initialized() {
        return;
    }
    let config = private_dir("mitsuami-kirigami-config").expect("mitsuami: a directory for Qt's test settings");
    write_new(&config.join("kdeglobals"), "[KDE]\nAnimationDurationFactor=0\n").expect("mitsuami: kdeglobals");
    // The offscreen screen is 800×600 unless told otherwise, too small for
    // a sidebar beside a content's minimum: a common desktop's instead.
    let screens = config.join("offscreen.json");
    write_new(
        &screens,
        r#"{"screens": [{"name": "Offscreen", "x": 0, "y": 0, "width": 1920, "height": 1080, "logicalDpi": 96}]}"#,
    )
    .expect("mitsuami: the offscreen screen's settings");
    // SAFETY: before Qt starts, while the test runner is single-threaded.
    unsafe {
        if !std::env::var("MITSUAMI_SHOW_WINDOWS").is_ok_and(|v| v == "1") {
            std::env::set_var("QT_QPA_PLATFORM", format!("offscreen:configfile={}", screens.display()));
        }
        std::env::remove_var("QT_QPA_PLATFORMTHEME");
        std::env::remove_var("QT_QUICK_CONTROLS_STYLE");
        std::env::set_var("XDG_CONFIG_HOME", &config);
        // Every desktop session names its desktop, and KDE's colour schemes
        // colour icons only in one: a container without a session (CI's)
        // would draw them all in the icon's own colours. Empty is no
        // desktop in particular, as an unset one is to Qt.
        if std::env::var_os("XDG_CURRENT_DESKTOP").is_none() {
            std::env::set_var("XDG_CURRENT_DESKTOP", "");
        }
    }
    init();
    crate::theme::use_default_font();
}
