//! What a test needs from a backend beyond the `Backend` contract.

use std::rc::Rc;

use mitsuami_core::{Appearance, Command, Core, NativeAppInfo, NodeId, Size, TestHooks, Ui};
use mitsuami_headless::{HeadlessBackend, HeadlessHandle};

/// Which backend runs the test.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Headless,
    Native,
}

pub(crate) struct Driver {
    hooks: Rc<dyn TestHooks>,
    headless: Option<HeadlessHandle>,
}

impl Driver {
    pub(crate) fn create(mode: Mode, appearance: Appearance) -> (Ui, Driver) {
        match mode {
            Mode::Headless => {
                let backend = HeadlessBackend::new();
                let handle = backend.handle();
                // Tests read the commands, as native backends keep them.
                handle.record_commands(true);
                // It stands in for the toolkit the build runs on, as the C
                // library does: Kirigami built for KDE, Win32 for Win32.
                if let Some(toolkit) = stood_in_for() {
                    handle.set_toolkit(toolkit);
                }
                handle.set_metrics(mitsuami_core::PlatformMetrics {
                    dark_mode: appearance == Appearance::Dark,
                    ..mitsuami_headless::metrics()
                });
                let driver = Driver { hooks: Rc::new(handle.clone()), headless: Some(handle) };
                (Core::start(backend), driver)
            }
            Mode::Native => {
                let (ui, hooks) = native(appearance);
                let hooks: Rc<dyn TestHooks> = Rc::from(hooks);
                let idle = hooks.clone();
                crate::exec::set_idle(Some(Rc::new(move || idle.settle())));
                (ui, Driver { hooks, headless: None })
            }
        }
    }

    pub(crate) fn headless(&self) -> Option<&HeadlessHandle> {
        self.headless.as_ref()
    }

    /// Short name used in snapshot and baseline paths.
    pub(crate) fn name(&self) -> &'static str {
        self.hooks.name()
    }

    pub(crate) fn resize_window(&self, window: NodeId, size: Size) {
        self.hooks.resize_window(window, size);
    }

    pub(crate) fn close_window(&self, window: NodeId) {
        self.hooks.close_window(window);
    }

    pub(crate) fn take_command_log(&self) -> Vec<Command> {
        self.hooks.take_command_log()
    }

    pub(crate) fn node_count(&self) -> usize {
        self.hooks.node_count()
    }

    pub(crate) fn app_info(&self, window: NodeId) -> NativeAppInfo {
        self.hooks.app_info(window)
    }

    pub(crate) fn settle(&self) {
        self.hooks.settle();
    }

    pub(crate) fn dragged_files(&self, node: NodeId) -> Option<Vec<std::path::PathBuf>> {
        self.hooks.dragged_files(node)
    }

    pub(crate) fn hit(
        &self,
        window: NodeId,
        at: mitsuami_core::Point,
    ) -> Result<Option<NodeId>, mitsuami_core::ActionError> {
        self.hooks.hit(window, at)
    }
}

impl Drop for Driver {
    /// The idle hook holds the backend, whose windows live as long as it.
    fn drop(&mut self) {
        crate::exec::set_idle(None);
    }
}

pub(crate) fn show_windows() -> bool {
    std::env::var("MITSUAMI_SHOW_WINDOWS").is_ok_and(|v| v == "1")
}

/// The user's language in every test, and how numbers and dates are
/// written (in UTC), whatever the machine's: `TestApp::set_languages`
/// changes the language.
const TEST_LOCALE: &str = "en-US";

// One `native()` per platform: create the backend configured for tests
// (offscreen unless MITSUAMI_SHOW_WINDOWS=1, recording commands, the
// test's appearance and locale whatever the system's, a private
// clipboard) and return its test hooks.

#[cfg(target_os = "macos")]
fn native(appearance: Appearance) -> (Ui, Box<dyn TestHooks>) {
    use mitsuami_appkit::{AppKitBackend, BackendOptions};
    let mtm = mitsuami_appkit::init_for_tests();
    let backend = AppKitBackend::new(
        mtm,
        BackendOptions {
            show_windows: show_windows(),
            record_commands: true,
            appearance: Some(appearance),
            private_clipboard: true,
            locale: Some(TEST_LOCALE.into()),
        },
    );
    let hooks = backend.handle();
    (Core::start(backend), Box::new(hooks))
}

#[cfg(all(target_os = "linux", not(feature = "kde"), not(feature = "gtk-kde")))]
fn native(appearance: Appearance) -> (Ui, Box<dyn TestHooks>) {
    gtk_native(appearance)
}

#[cfg(all(target_os = "linux", feature = "kde"))]
fn native(appearance: Appearance) -> (Ui, Box<dyn TestHooks>) {
    kirigami_native(appearance)
}

/// Both Linux backends built: the one `mitsuami::toolkit` would choose,
/// by the same rule, so `platform!`'s arms match the backend the test
/// runs on.
#[cfg(all(target_os = "linux", feature = "gtk-kde", not(feature = "kde")))]
fn native(appearance: Appearance) -> (Ui, Box<dyn TestHooks>) {
    if runs_kirigami() { kirigami_native(appearance) } else { gtk_native(appearance) }
}

/// With both Linux backends built, whether the tests run on Kirigami, by
/// `mitsuami::toolkit`'s rule.
#[cfg(all(target_os = "linux", feature = "gtk-kde", not(feature = "kde")))]
fn runs_kirigami() -> bool {
    match std::env::var("MITSUAMI_BACKEND").as_deref() {
        Ok("kirigami") => true,
        Ok("gtk") => false,
        _ => {
            std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.split(':').any(|d| d.eq_ignore_ascii_case("kde")))
                && mitsuami_kirigami::available().is_ok()
        }
    }
}

/// Tests run on a private display unless MITSUAMI_SHOW_WINDOWS=1 (see
/// `mitsuami_gtk::init_for_tests`). GTK has no private clipboard, but
/// the private display's clipboard is its own.
#[cfg(all(target_os = "linux", not(feature = "kde")))]
fn gtk_native(appearance: Appearance) -> (Ui, Box<dyn TestHooks>) {
    use mitsuami_gtk::{BackendOptions, GtkBackend};
    let _ = show_windows;
    mitsuami_gtk::init_for_tests();
    let backend = GtkBackend::new(BackendOptions {
        record_commands: true,
        appearance: Some(appearance),
        locale: Some(TEST_LOCALE.into()),
    });
    let hooks = backend.handle();
    (Core::start(backend), Box::new(hooks))
}

/// Tests run on Qt's offscreen platform unless MITSUAMI_SHOW_WINDOWS=1 (see
/// `mitsuami_kirigami::init_for_tests`), whose clipboard is the process's own.
#[cfg(all(target_os = "linux", any(feature = "kde", feature = "gtk-kde")))]
fn kirigami_native(appearance: Appearance) -> (Ui, Box<dyn TestHooks>) {
    use mitsuami_kirigami::{BackendOptions, KirigamiBackend};
    let _ = show_windows;
    mitsuami_kirigami::init_for_tests();
    let backend = KirigamiBackend::new(BackendOptions {
        record_commands: true,
        appearance: Some(appearance),
        locale: Some(TEST_LOCALE.into()),
    });
    let hooks = backend.handle();
    (Core::start(backend), Box::new(hooks))
}

/// The toolkit headless stands in for where it isn't the target's own
/// (GTK on Linux, WinUI on Windows): the one native tests would run on.
fn stood_in_for() -> Option<mitsuami_core::backend::Toolkit> {
    #[cfg(all(target_os = "linux", feature = "kde"))]
    return Some(mitsuami_core::backend::Toolkit::Kirigami);
    #[cfg(all(target_os = "linux", feature = "gtk-kde", not(feature = "kde")))]
    return runs_kirigami().then_some(mitsuami_core::backend::Toolkit::Kirigami);
    #[cfg(all(windows, any(feature = "win32", feature = "win32-fallback")))]
    return runs_win32().then_some(mitsuami_core::backend::Toolkit::Win32);
    #[allow(unreachable_code)]
    None
}

/// Test windows are alive but invisible (and click-through) unless
/// MITSUAMI_SHOW_WINDOWS=1: XAML only lays out and renders live windows.
#[cfg(all(windows, not(feature = "win32"), not(feature = "win32-fallback")))]
fn native(appearance: Appearance) -> (Ui, Box<dyn TestHooks>) {
    winui_native(appearance)
}

#[cfg(all(windows, feature = "win32"))]
fn native(appearance: Appearance) -> (Ui, Box<dyn TestHooks>) {
    win32_native(appearance)
}

/// Both Windows backends built: WinUI, or Win32 with
/// MITSUAMI_BACKEND=win32, as `mitsuami::toolkit` chooses.
#[cfg(all(windows, feature = "win32-fallback", not(feature = "win32")))]
fn native(appearance: Appearance) -> (Ui, Box<dyn TestHooks>) {
    if runs_win32() { win32_native(appearance) } else { winui_native(appearance) }
}

/// Whether the tests run on Win32: the `win32` feature, or with both
/// built, MITSUAMI_BACKEND=win32.
#[cfg(all(windows, any(feature = "win32", feature = "win32-fallback")))]
fn runs_win32() -> bool {
    cfg!(feature = "win32") || std::env::var("MITSUAMI_BACKEND").as_deref() == Ok("win32")
}

#[cfg(all(windows, not(feature = "win32")))]
fn winui_native(appearance: Appearance) -> (Ui, Box<dyn TestHooks>) {
    use mitsuami_winui::{
        BackendOptions, FullScreenMenuBar, MenuBarPlace, ToolbarPlace, WinUiBackend, WindowPlacement,
    };
    mitsuami_winui::init_for_tests();
    let backend = WinUiBackend::new(BackendOptions {
        show_windows: show_windows(),
        record_commands: true,
        appearance: Some(appearance),
        private_clipboard: true,
        locale: Some(TEST_LOCALE.into()),
        toolbar: ToolbarPlace::default(),
        menu_bar: MenuBarPlace::default(),
        placement: WindowPlacement::default(),
        full_screen_menu_bar: FullScreenMenuBar::default(),
    });
    let hooks = backend.handle();
    (Core::start(backend), Box::new(hooks))
}

/// Test windows are alive but invisible (and click-through) unless
/// MITSUAMI_SHOW_WINDOWS=1, as WinUI's: a window that isn't shown isn't
/// active, and gets no focus. Classic controls have no dark mode, so
/// the appearance is always light.
#[cfg(all(windows, any(feature = "win32", feature = "win32-fallback")))]
fn win32_native(_appearance: Appearance) -> (Ui, Box<dyn TestHooks>) {
    use mitsuami_win32::{BackendOptions, Win32Backend};
    mitsuami_win32::init_for_tests();
    let backend = Win32Backend::new(BackendOptions {
        show_windows: show_windows(),
        record_commands: true,
        private_clipboard: true,
        locale: Some(TEST_LOCALE.into()),
    });
    let hooks = backend.handle();
    (Core::start(backend), Box::new(hooks))
}

#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
fn native(_: Appearance) -> (Ui, Box<dyn TestHooks>) {
    let _ = show_windows;
    panic!("mitsuami-test: no native backend for this platform")
}

/// Whether this platform has a native backend to run `--native` tests on.
pub(crate) fn native_available() -> bool {
    cfg!(any(target_os = "macos", target_os = "linux", windows))
}

/// Runs `f` inside an autorelease pool where the platform needs one, so
/// native objects created by a test are released when it ends.
pub(crate) fn with_pool<R>(f: impl FnOnce() -> R) -> R {
    #[cfg(target_os = "macos")]
    {
        objc2::rc::autoreleasepool(|_| f())
    }
    #[cfg(not(target_os = "macos"))]
    {
        f()
    }
}

/// Starts this platform's toolkit as the native tests have it (a private
/// display, Qt offscreen…), for a test that starts an app itself, as an
/// embedded host does.
#[doc(hidden)]
pub fn init_native_platform() {
    #[cfg(target_os = "macos")]
    let _ = mitsuami_appkit::init_for_tests();
    #[cfg(all(target_os = "linux", not(feature = "kde"), not(feature = "gtk-kde")))]
    mitsuami_gtk::init_for_tests();
    #[cfg(all(target_os = "linux", feature = "kde"))]
    mitsuami_kirigami::init_for_tests();
    #[cfg(all(target_os = "linux", feature = "gtk-kde", not(feature = "kde")))]
    if runs_kirigami() {
        mitsuami_kirigami::init_for_tests();
    } else {
        mitsuami_gtk::init_for_tests();
    }
    #[cfg(all(windows, feature = "win32"))]
    mitsuami_win32::init_for_tests();
    #[cfg(all(windows, feature = "win32-fallback", not(feature = "win32")))]
    if runs_win32() {
        mitsuami_win32::init_for_tests();
    } else {
        mitsuami_winui::init_for_tests();
    }
    #[cfg(all(windows, not(feature = "win32"), not(feature = "win32-fallback")))]
    mitsuami_winui::init_for_tests();
}
