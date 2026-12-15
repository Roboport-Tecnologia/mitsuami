//! Running an app: NSApplication, the menu bar and the run-loop hook.

use block2::RcBlock;
use mitsuami_core::UiCore;
use mitsuami_core::services::{MenuBar, Reopen};
use std::cell::Cell;
use std::rc::Rc;

use mitsuami_core::{AppInfo, Core, Embedded, RunOptions, Ui};
use objc2::rc::Retained;
use objc2::runtime::{NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSAlert, NSAlertStyle, NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate,
    NSApplicationTerminateReply, NSEvent, NSEventMask, NSEventModifierFlags, NSEventType, NSRunningApplication,
};
use std::sync::Arc;

use objc2_core_foundation::{
    CFAbsoluteTimeGetCurrent, CFRunLoop, CFRunLoopActivity, CFRunLoopObserver, CFRunLoopTimer, kCFRunLoopCommonModes,
};
use objc2_foundation::{NSArray, NSBundle, NSDate, NSDefaultRunLoopMode, NSNumber, NSPoint, NSString, NSURL};

use crate::backend::{AppKitBackend, AppKitHandle, BackendOptions};

/// Ends `NSApplication::run`. `stop:` only takes effect once an event has
/// been processed, and we're in a run-loop observer rather than an event
/// handler, so post an empty one.
fn stop(app: &NSApplication) {
    app.stop(None);
    let event = NSEvent::otherEventWithType_location_modifierFlags_timestamp_windowNumber_context_subtype_data1_data2(
        NSEventType::ApplicationDefined,
        NSPoint::new(0.0, 0.0),
        NSEventModifierFlags::empty(),
        0.0,
        0,
        None,
        0,
        0,
        0,
    );
    if let Some(event) = event {
        app.postEvent_atStart(&event, true);
    }
}

pub(crate) struct AppIvars {
    /// Asks the app to quit, as its Quit item or its windows' close
    /// buttons would; returns whether it did (no window is left).
    quit: Box<dyn Fn() -> bool>,
}

define_class!(
    /// The app's delegate, for the system's Quit and later launches.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = AppIvars]
    struct AppDelegate;

    unsafe impl NSObjectProtocol for AppDelegate {}

    unsafe impl NSApplicationDelegate for AppDelegate {
        /// `terminate:` from anywhere: the app menu's own Quit, the Dock's,
        /// logging out or restarting. The app decides, as for its own
        /// Quit, and a quit it doesn't go through with is cancelled (macOS
        /// says the app cancelled the log out, as for TextEdit with unsaved
        /// documents). If it closed every window, the process ends here.
        #[unsafe(method(applicationShouldTerminate:))]
        fn application_should_terminate(&self, _sender: &NSApplication) -> NSApplicationTerminateReply {
            if (self.ivars().quit)() {
                NSApplicationTerminateReply::TerminateNow
            } else {
                NSApplicationTerminateReply::TerminateCancel
            }
        }

        /// Launched again (a second `open`, a click on its Dock icon):
        /// AppKit brings a window forward, restoring a minimized one, and
        /// the app hears.
        #[unsafe(method(applicationShouldHandleReopen:hasVisibleWindows:))]
        fn application_should_handle_reopen(&self, _sender: &NSApplication, _visible: bool) -> bool {
            crate::instance::reopened(Reopen::default());
            true
        }

        /// Files from Finder (Open With, a drop on the Dock icon), at
        /// launch or later.
        #[unsafe(method(application:openURLs:))]
        fn application_open_urls(&self, _application: &NSApplication, urls: &NSArray<NSURL>) {
            let files: Vec<_> = urls
                .iter()
                .filter(|url| url.isFileURL())
                .filter_map(|url| url.path())
                .map(|path| std::path::PathBuf::from(path.to_string()))
                .collect();
            if !files.is_empty() {
                crate::instance::reopened(Reopen::new(Vec::new(), None, files));
            }
        }
    }
);

impl AppDelegate {
    fn new(mtm: MainThreadMarker, quit: impl Fn() -> bool + 'static) -> Retained<AppDelegate> {
        let this = AppDelegate::alloc(mtm).set_ivars(AppIvars { quit: Box::new(quit) });
        unsafe { msg_send![super(this), init] }
    }
}

/// A fire date that never comes (about 30 years out).
const NEVER: f64 = 1.0e9;

/// Safe from any thread.
fn wake_main_run_loop() {
    if let Some(run_loop) = CFRunLoop::main() {
        run_loop.wake_up();
    }
}

fn main_thread() -> MainThreadMarker {
    MainThreadMarker::new().expect("mitsuami: AppKit must be driven from the main thread")
}

/// Tells the user the app can't run, in an app-modal critical `NSAlert`
/// (`runModal`, which runs its own loop: there may be no window to put a
/// sheet on), and returns once they dismiss it. The app comes to the
/// front for it, as a launch that fails would otherwise show nothing.
/// Off the main thread there's nothing AppKit can show, and it returns at
/// once.
pub fn fatal_error(title: &str, message: &str) {
    let Some(mtm) = MainThreadMarker::new() else { return };
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    app.activate();
    let alert = NSAlert::new(mtm);
    alert.setAlertStyle(NSAlertStyle::Critical);
    alert.setMessageText(&NSString::from_str(title));
    alert.setInformativeText(&NSString::from_str(message));
    alert.runModal();
}

/// Starts the app: `setup` creates the windows, then AppKit's run loop takes
/// over. Returns when the last window closes.
pub fn run(info: AppInfo, setup: impl FnOnce(&Ui)) {
    run_with(info, RunOptions::default(), setup);
}

/// [`run`], with options. Launch Services keeps a bundled app to one
/// process already; for a single-instance app, a process it didn't start
/// (run from a terminal, or outside a bundle) hands its launch to the
/// running one over a Unix socket and returns.
pub fn run_with(info: AppInfo, options: RunOptions, setup: impl FnOnce(&Ui)) {
    let mtm = main_thread();
    if options.single_instance
        && let Some(id) = &info.id
        && !crate::instance::claim(id)
    {
        return;
    }
    let app = NSApplication::sharedApplication(mtm);
    // A bundle with `LSUIElement` (a menu bar app) has said it wants no
    // Dock icon: Launch Services set its policy already.
    let ui_element = NSBundle::mainBundle()
        .objectForInfoDictionaryKey(&NSString::from_str("LSUIElement"))
        .and_then(|value| value.downcast::<NSNumber>().ok())
        .is_some_and(|value| value.boolValue());
    if !ui_element {
        app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    }

    let backend = AppKitBackend::new(mtm, BackendOptions::default());
    let handle = backend.handle();
    let ui = Core::start(backend);
    // Before the menus, which show the name.
    ui.core().set_app_info(info);
    // The standard app and Edit menus, until the app installs its own.
    ui.set_menu(MenuBar::new());
    ui.core().set_commit_scheduler(wake_main_run_loop);
    // Tasks woken from other threads (background work finishing) make the
    // main run loop turn, which ticks the UI.
    ui.core().set_waker(Arc::new(wake_main_run_loop));

    crate::instance::connect({
        let weak = ui.downgrade();
        std::rc::Rc::new(move |reopen| {
            if let Some(ui) = weak.upgrade() {
                ui.core().reopen(reopen);
            }
        })
    });
    setup(&ui);
    ui.core().tick();
    handle.show_pending_windows();
    let ui_was_empty = ui.core().windows().is_empty();

    // The app's own handlers run now, in this turn: the answer is due
    // before `applicationShouldTerminate:` returns.
    let delegate = {
        let (ui, handle) = (ui.clone(), handle.clone());
        AppDelegate::new(mtm, move || {
            ui.core().request_quit();
            ui.core().tick();
            handle.show_pending_windows();
            ui.core().windows().is_empty()
        })
    };
    app.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    crate::notifications::listen();

    // Every tick while the app should end: `stop:` sent while a modal loop
    // runs (an app-modal window or alert) ends that loop, not `NSApp.run`.
    let _hook =
        Hook::new(&ui, &handle, Ends::EveryTick, Rc::new(|| stop(&NSApplication::sharedApplication(main_thread()))));

    // An app that starts with no window (one that runs in the background,
    // perhaps started at login) doesn't take the focus.
    if !ui_was_empty {
        app.activate();
    }
    app.run();
    ui.core().close_windows();
}

/// Starts the app on the main run loop as the host turns it: `NSApp.run`
/// in a Cocoa app that hosts mitsuami's windows (its activation policy,
/// delegate, menu bar and notifications stay its own), or the host's code
/// through [`Embedded::pump`]. A host that calls `NSApp.run` mustn't pump
/// before it: the pump launches the app, and `NSApp.run` launches it again
/// (`applicationWillFinishLaunching:` is sent twice). `setup` creates the windows, which show on
/// the loop's first turn; `ended` is called once the app is done (its last
/// window closed, or [`Ui::quit`]), for the host to drop it.
pub fn start(info: AppInfo, setup: impl FnOnce(&Ui), ended: impl Fn() + 'static) -> Embedded {
    let mtm = main_thread();
    let backend = AppKitBackend::new(mtm, BackendOptions::default());
    let handle = backend.handle();
    let ui = Core::start(backend);
    ui.core().set_app_info(info);
    ui.core().set_commit_scheduler(wake_main_run_loop);
    ui.core().set_waker(Arc::new(wake_main_run_loop));
    setup(&ui);
    let ended = Rc::new(ended);
    // On the loop's next turn, not inside the observer's callout: the host
    // may drop the instance, and this hook with it, from `ended`.
    let hook = Hook::new(
        &ui,
        &handle,
        Ends::Once,
        Rc::new(move || {
            crate::services::later({
                let ended = ended.clone();
                move || ended()
            })
        }),
    );
    // The first turn is the host loop's.
    wake_main_run_loop();
    let tick = hook.tick.clone();
    let pump = move |wait| pump(mtm, &tick, wait);
    Embedded::new(ui, Some(Box::new(pump)), move || drop(hook))
}

/// Most events a pump handles: one that keeps coming (a drag) mustn't hold
/// the host's loop.
const PUMP_LIMIT: usize = 64;

thread_local! {
    /// Whether a pump waits for an event: a tick then posts one, so the
    /// wait ends with what the tick did.
    static PUMPING: Cell<bool> = const { Cell::new(false) };
}

/// Turns the main run loop from the host's own, as [`Embedded::pump`]
/// does: AppKit's events, and the run loop's sources, timers and
/// observers (the tick among them) with them.
fn pump(mtm: MainThreadMarker, tick: &Rc<dyn Fn()>, wait: Option<std::time::Duration>) -> bool {
    let app = NSApplication::sharedApplication(mtm);
    // No `NSApp.run`: what it does first, unless the app has launched: by
    // an earlier pump (AppKit says so only some turns later), or by a host
    // whose `NSApp.run` has returned.
    if !app.isRunning()
        && !LAUNCHED.with(|l| l.replace(true))
        && !NSRunningApplication::currentApplication().isFinishedLaunching()
    {
        app.finishLaunching();
    }
    let until = match wait {
        Some(wait) if wait.is_zero() => NSDate::distantPast(),
        Some(wait) => NSDate::dateWithTimeIntervalSinceNow(wait.as_secs_f64()),
        None => NSDate::distantFuture(),
    };
    let mode = unsafe { NSDefaultRunLoopMode };
    let mut any = false;
    PUMPING.with(|p| p.set(true));
    for turn in 0..PUMP_LIMIT {
        let until = if turn == 0 { until.clone() } else { NSDate::distantPast() };
        let event = app.nextEventMatchingMask_untilDate_inMode_dequeue(NSEventMask::Any, Some(&until), mode, true);
        PUMPING.with(|p| p.set(false));
        let Some(event) = event else { break };
        any = true;
        // The tick's own, which only ended the wait.
        if event.r#type() == NSEventType::ApplicationDefined && event.subtype().0 == PUMP_SUBTYPE {
            continue;
        }
        app.sendEvent(&event);
    }
    PUMPING.with(|p| p.set(false));
    app.updateWindows();
    // The run loop says it's about to wait only when it waits.
    tick();
    any
}

thread_local! {
    static LAUNCHED: Cell<bool> = const { Cell::new(false) };
}

/// The subtype of the event a tick posts to end a pump's wait.
const PUMP_SUBTYPE: i16 = 0x6d69;

/// Posts the event that ends a pump's wait.
fn end_pump_wait(mtm: MainThreadMarker) {
    let event = NSEvent::otherEventWithType_location_modifierFlags_timestamp_windowNumber_context_subtype_data1_data2(
        NSEventType::ApplicationDefined,
        NSPoint::new(0.0, 0.0),
        NSEventModifierFlags::empty(),
        0.0,
        0,
        None,
        PUMP_SUBTYPE,
        0,
        0,
    );
    if let Some(event) = event {
        NSApplication::sharedApplication(mtm).postEvent_atStart(&event, false);
    }
}

/// The UI's tick on the main run loop, as it's about to wait, in every
/// common mode (event tracking among them, so a live resize relayouts
/// too), with one timer re-armed after each tick for the next `sleep`
/// deadline. `ended` is called once the app is done, or on every tick
/// while it is (`Ends`); the ticks stop when this goes.
struct Hook {
    observer: Option<objc2_core_foundation::CFRetained<CFRunLoopObserver>>,
    timer: objc2_core_foundation::CFRetained<CFRunLoopTimer>,
    tick: Rc<dyn Fn()>,
}

/// How often a hook calls `ended`.
#[derive(Clone, Copy, PartialEq)]
enum Ends {
    /// Once, and the ticks stop with it.
    Once,
    /// On every tick while the app should end, which keeps ticking.
    EveryTick,
}

impl Hook {
    fn new(ui: &Ui, handle: &AppKitHandle, ends: Ends, ended: Rc<dyn Fn()>) -> Hook {
        let run_loop = CFRunLoop::main().expect("main run loop");
        let common = unsafe { kCFRunLoopCommonModes };
        // Firing just makes the loop turn; the observer does the work.
        let fire = RcBlock::new(|_: *mut CFRunLoopTimer| {});
        let timer = unsafe { CFRunLoopTimer::with_handler(None, NEVER, 1.0e9, 0, 0, Some(&fire)) }
            .expect("create run loop timer");
        run_loop.add_timer(Some(&timer), common);
        let running = Rc::new(Cell::new(true));
        let tick: Rc<dyn Fn()> = {
            let (weak, handle, timer) = (ui.downgrade(), handle.clone(), timer.clone());
            Rc::new(move || {
                if !running.get() {
                    return;
                }
                let Some(ui) = weak.upgrade() else { return };
                let busy = ui.core().has_work();
                ui.core().tick();
                handle.show_pending_windows();
                let next =
                    ui.core().time_to_next_timer().map_or(NEVER, |d| CFAbsoluteTimeGetCurrent() + d.as_secs_f64());
                timer.set_next_fire_date(next);
                // Something came: the pump's wait ends with it. An idle tick
                // (the loop about to sleep) leaves it waiting.
                if busy && PUMPING.with(Cell::get) {
                    end_pump_wait(main_thread());
                }
                if ui.core().should_end() {
                    running.set(ends == Ends::EveryTick);
                    ended();
                }
            })
        };
        let observer = {
            let tick = tick.clone();
            let block = RcBlock::new(move |_: *mut CFRunLoopObserver, _: CFRunLoopActivity| tick());
            unsafe { CFRunLoopObserver::with_handler(None, CFRunLoopActivity::BeforeWaiting.0, true, 0, Some(&block)) }
        };
        run_loop.add_observer(observer.as_deref(), common);
        Hook { observer, timer, tick }
    }
}

impl Drop for Hook {
    fn drop(&mut self) {
        if let Some(observer) = &self.observer {
            observer.invalidate();
        }
        self.timer.invalidate();
    }
}

/// Prepares AppKit for tests: no Dock icon, no menu bar takeover.
pub fn init_for_tests() -> MainThreadMarker {
    let mtm = main_thread();
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    mtm
}
