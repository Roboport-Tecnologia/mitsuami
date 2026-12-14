//! Running an app: XAML's own event loop, ticking the UI from its
//! dispatcher queue.

use mitsuami_core::UiCore;
use std::cell::{Cell, RefCell};
use std::os::windows::ffi::OsStrExt;
use std::rc::Rc;
use std::sync::Arc;

use mitsuami_core::services::MenuBar;
use mitsuami_core::{AppInfo, Core, RunOptions, Ui};
use windows_core::Interface;

use crate::backend::{
    BackendOptions, FullScreenMenuBar, MenuBarPlace, ToolbarPlace, WinUiBackend, WinUiHandle, WindowPlacement,
};
use crate::bindings as w;
use crate::runtime;

thread_local! {
    /// Schedules a tick; set while an app runs.
    static SCHEDULE: RefCell<Option<Rc<dyn Fn()>>> = const { RefCell::new(None) };
    /// Where `run`'s windows put their toolbar (`set_toolbar_place`).
    static TOOLBAR: Cell<ToolbarPlace> = const { Cell::new(ToolbarPlace::BelowTitleBar) };
    /// Where `run`'s windows put their menu bar (`set_menu_bar_place`).
    static MENU_BAR: Cell<MenuBarPlace> = const { Cell::new(MenuBarPlace::BelowTitleBar) };
    /// Where `run`'s windows open (`set_window_placement`).
    static PLACEMENT: Cell<WindowPlacement> = const { Cell::new(WindowPlacement::System) };
    /// A menu bar in the title bar in full screen (`set_full_screen_menu_bar`).
    static FULL_SCREEN_MENU_BAR: Cell<FullScreenMenuBar> = const { Cell::new(FullScreenMenuBar::Hidden) };
}

/// Where the app's windows put their toolbar: called before [`run`], on
/// the thread that runs it. A WinUI-only choice, so an app makes it in a
/// `platform!` arm: `windows => mitsuami::winui::set_toolbar_place(ToolbarPlace::InTitleBar(ToolbarAlign::End))`.
pub fn set_toolbar_place(place: ToolbarPlace) {
    TOOLBAR.with(|t| t.set(place));
}

/// Where the app's windows put their menu bar: called before [`run`], on
/// the thread that runs it. A WinUI-only choice, as the toolbar's is:
/// `windows => mitsuami::winui::set_menu_bar_place(MenuBarPlace::InTitleBar)`.
pub fn set_menu_bar_place(place: MenuBarPlace) {
    MENU_BAR.with(|m| m.set(place));
}

/// Where the app's windows open: called before [`run`], on the thread
/// that runs it. A WinUI-only choice, as the menu bar's is:
/// `windows => mitsuami::winui::set_window_placement(WindowPlacement::Centred)`.
pub fn set_window_placement(placement: WindowPlacement) {
    PLACEMENT.with(|p| p.set(placement));
}

/// Whether a menu bar in the title bar
/// ([`set_menu_bar_place`]) shows in full screen when the pointer reaches
/// the top edge: called before [`run`], on the thread that runs it, as
/// the menu bar's place is:
/// `windows => mitsuami::winui::set_full_screen_menu_bar(FullScreenMenuBar::AtTopEdge)`.
pub fn set_full_screen_menu_bar(menu_bar: FullScreenMenuBar) {
    FULL_SCREEN_MENU_BAR.with(|m| m.set(menu_bar));
}

/// Starts the app: `setup` creates the windows, then XAML's event loop
/// takes over. Returns when the last window closes.
///
/// The loop is the Windows App SDK's (`DispatcherQueue::RunEventLoop`), as
/// in WinUI's own apps: XAML runs its deferred work (async events, its
/// ticks) from dispatcher queue timers, which a `PeekMessage` loop of our
/// own served too slowly, so under steady input (a list's arrow keys) that
/// work piled up and every input event took longer. The UI ticks from the
/// queue, as GTK's backend ticks from an idle source: one tick pending at a
/// time, scheduled by events, commits and background work, and a timer for
/// the next `sleep` deadline. Ticks keep working inside modal loops (window
/// moves and live resizing), which run the queue too.
pub fn run(info: AppInfo, setup: impl FnOnce(&Ui)) {
    run_with(info, RunOptions::default(), setup);
}

/// [`run`], with options. A single-instance app registers its id with
/// the Windows App SDK's `AppInstance` before XAML starts, and a later
/// launch redirects itself to the running one there and returns.
pub fn run_with(info: AppInfo, options: RunOptions, setup: impl FnOnce(&Ui)) {
    // Without the Windows App Runtime nothing of the app can show, and a
    // GUI app's panic goes nowhere: the user would see nothing happen.
    if let Err(message) = runtime::start() {
        fatal_error(&info.name.clone().unwrap_or_default(), &message);
        panic!("{message}");
    }
    if options.single_instance
        && let Some(id) = &info.id
        && !crate::instance::claim(id)
    {
        return;
    }
    let backend = WinUiBackend::new(BackendOptions {
        toolbar: TOOLBAR.with(Cell::get),
        menu_bar: MENU_BAR.with(Cell::get),
        placement: PLACEMENT.with(Cell::get),
        full_screen_menu_bar: FULL_SCREEN_MENU_BAR.with(Cell::get),
        ..BackendOptions::default()
    });
    let handle = backend.handle();
    let ui = Core::start(backend);
    // Before any window: the AppUserModelID must be set before the app
    // shows anything.
    ui.core().set_app_info(info);
    ui.set_menu(MenuBar::new());

    let queue = w::DispatcherQueue::GetForCurrentThread().expect("a dispatcher queue on the UI thread");
    let turn = turn(&ui, &handle, &queue);
    let schedule = scheduler(&queue, turn.clone());
    SCHEDULE.with(|s| *s.borrow_mut() = Some(schedule.clone()));
    ui.core().set_commit_scheduler({
        let schedule = schedule.clone();
        move || schedule()
    });
    handle.set_wake(move || schedule());
    // Background work finishing on another thread: a tick on this one.
    ui.core().set_waker(Arc::new({
        let queue = queue.clone();
        move || {
            let handler = w::DispatcherQueueHandler::new(schedule_tick);
            _ = queue.cast::<w::IDispatcherQueue>().and_then(|q| q.TryEnqueue(&handler));
        }
    }));

    crate::instance::connect(&queue, &handle, {
        let weak = ui.downgrade();
        Rc::new(move |reopen| {
            if let Some(ui) = weak.upgrade() {
                ui.core().reopen(reopen);
            }
        })
    });
    setup(&ui);
    turn();
    // The session ending asks the app as its own Quit does; its handlers
    // run now, as the answer is due before the query returns.
    crate::session::set_quit({
        let (weak, turn) = (ui.downgrade(), turn.clone());
        move || {
            let Some(ui) = weak.upgrade() else { return true };
            ui.core().request_quit();
            turn();
            ui.core().windows().is_empty()
        }
    });
    let run = queue.cast::<w::IDispatcherQueue3>().and_then(|q| q.RunEventLoop());
    if let Err(error) = run {
        panic!("winui: XAML's event loop failed: {error}");
    }
    SCHEDULE.with(|s| s.borrow_mut().take());
    crate::notifications::unregister();
    crate::instance::disconnect();
    crate::tray::shutdown();
    // Close everything while XAML is still running.
    ui.core().close_windows();
    drop(ui);
    runtime::pump();
}

/// Schedules a tick of the running app, if there is one.
pub(crate) fn schedule_tick() {
    let schedule = SCHEDULE.with(|s| s.borrow().clone());
    if let Some(schedule) = schedule {
        schedule();
    }
}

/// One tick: the UI's, the windows it made shown, the timer armed for the
/// next deadline, and the loop left once the last window has closed.
fn turn(ui: &Ui, handle: &WinUiHandle, queue: &w::DispatcherQueue) -> Rc<dyn Fn()> {
    let timer = queue.cast::<w::IDispatcherQueue>().and_then(|q| q.CreateTimer()).expect("a dispatcher queue timer");
    let timer = timer.cast::<w::IDispatcherQueueTimer>().expect("a dispatcher queue timer");
    _ = timer.SetIsRepeating(false);
    let ticks = timer.Tick(|_, _| schedule_tick()).expect("a dispatcher queue timer's Tick");
    let (weak, handle, queue) = (ui.downgrade(), handle.clone(), queue.clone());
    Rc::new(move || {
        let _ = &ticks;
        let Some(ui) = weak.upgrade() else { return };
        // Pumping from inside a Ui call (a window coming alive): the tick
        // comes once that pump is done.
        if runtime::nested() {
            runtime::tick_after_nested();
            return;
        }
        ui.core().tick();
        handle.show_pending_windows();
        _ = timer.Stop();
        if let Some(delay) = ui.core().time_to_next_timer() {
            let micros = i64::try_from(delay.as_micros()).unwrap_or(i64::MAX);
            _ = timer.SetInterval(windows_time::TimeSpan::from_micros(micros));
            _ = timer.Start();
        }
        if ui.core().should_end() {
            _ = queue.cast::<w::IDispatcherQueue3>().and_then(|q| q.EnqueueEventLoopExit());
        }
    })
}

/// A turn on the dispatcher queue, at most one pending at a time.
fn scheduler(queue: &w::DispatcherQueue, turn: Rc<dyn Fn()>) -> Rc<dyn Fn()> {
    let queue = queue.clone();
    let scheduled = Rc::new(Cell::new(false));
    let tick: Rc<dyn Fn()> = Rc::new({
        let scheduled = scheduled.clone();
        move || {
            // Cleared first, whatever happens: a flag left set would stop
            // all later scheduling (live resizing relies on it).
            scheduled.set(false);
            turn();
        }
    });
    Rc::new(move || {
        if scheduled.replace(true) {
            return;
        }
        let tick = tick.clone();
        let queued = queue
            .cast::<w::IDispatcherQueue>()
            .and_then(|q| q.TryEnqueue(&w::DispatcherQueueHandler::new(move || tick())));
        if !queued.unwrap_or(false) {
            scheduled.set(false);
        }
    })
}

/// Tells the user the app can't run, in a Win32 message box, and returns
/// once they dismiss it. A message box needs no Windows App Runtime and no
/// XAML, so it works when they're what's missing.
pub fn fatal_error(title: &str, message: &str) {
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (title, message) = (wide(title), wide(message));
    // Apps call this before `run`, when nothing has made the process DPI
    // aware yet.
    runtime::dpi_aware();
    let context = visual_styles();
    let mut cookie = 0;
    unsafe {
        let active = context.is_some_and(|context| w::ActivateActCtx(context, &mut cookie).as_bool());
        w::MessageBoxW(
            std::ptr::null_mut(),
            windows_core::PCWSTR(message.as_ptr()),
            windows_core::PCWSTR(title.as_ptr()),
            (w::MB_OK | w::MB_ICONERROR | w::MB_SETFOREGROUND) as u32,
        );
        if active {
            _ = w::DeactivateActCtx(0, cookie);
        }
        if let Some(context) = context {
            w::ReleaseActCtx(context);
        }
    }
}

/// An activation context with Common Controls 6, so the message box has
/// the current button styles: without one, Windows draws it with the
/// unthemed controls of Windows 2000. Apps get them from a manifest in
/// their executable; a library can't put one there (a dependency's
/// resources don't reach the final link), so we make the context from a
/// manifest file, as `Application.EnableVisualStyles` does from its DLL's.
/// Windows reads the file when the context is created; `None` if it can't
/// be written, and the box shows unthemed.
fn visual_styles() -> Option<w::HANDLE> {
    const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0"
        processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
    </dependentAssembly>
  </dependency>
</assembly>
"#;
    let path = std::env::temp_dir().join(format!("mitsuami-{}.manifest", std::process::id()));
    std::fs::write(&path, MANIFEST).ok()?;
    let source = path.as_os_str().encode_wide().chain([0]).collect::<Vec<u16>>();
    let info = w::ACTCTXW {
        cbSize: size_of::<w::ACTCTXW>() as u32,
        lpSource: windows_core::PCWSTR(source.as_ptr()),
        ..Default::default()
    };
    let context = unsafe { w::CreateActCtxW(&info) };
    _ = std::fs::remove_file(&path);
    (context != w::INVALID_HANDLE_VALUE).then_some(context)
}

/// Prepares WinUI for tests. XAML starts on the calling thread, which must
/// be the thread the tests run on.
pub fn init_for_tests() {
    runtime::init();
}

/// Dispatches pending platform messages. Tests call this while settling:
/// XAML reports some changes (text edits, scrolling, focus) asynchronously.
pub fn pump() {
    runtime::pump();
}
