//! Starting an app on the native backend of the target platform.

use mitsuami_core::UiCore;

use crate::Toolkit;
use std::cell::Cell;
use std::rc::Rc;

use mitsuami_core::l10n::Locales;
use mitsuami_core::{
    AnyView, AppIcon, AppInfo, CurrentWindow, Embedded, Prop, RunOptions, Ui, UiEvent, View, WindowSize, provide_stores,
};
use mitsuami_reactive::{IntoValue, Owner, Value, effect, provide};
use mitsuami_widgets::Window;

struct WindowSpec {
    title: Value<String>,
    size: WindowSize,
    content: Box<dyn FnOnce() -> AnyView>,
}

/// Run once the app has started (`App::setup`).
type Setup = Box<dyn FnOnce(&Ui)>;

/// A window opened at startup.
enum Startup {
    Spec(WindowSpec),
    View(Box<dyn FnOnce() -> Window>),
}

/// An application: who it is, its windows and how to start it.
///
/// ```ignore
/// App::new()
///     .id("org.example.Counter")
///     .name("Counter")
///     .icon(AppIcon::bytes(include_bytes!("../icon.png")))
///     .locales(locales!("../locales"))
///     .window(t!("counter-title"), Size::new(360.0, 200.0), || counter(0))
///     .run();
/// ```
#[derive(Default)]
pub struct App {
    info: AppInfo,
    locales: Option<Locales>,
    windows: Vec<Startup>,
    setups: Vec<Setup>,
    runs_without_windows: bool,
    options: RunOptions,
    /// The toolkits it may run on; empty: any.
    toolkits: Vec<Toolkit>,
}

impl App {
    pub fn new() -> App {
        App::default()
    }

    /// Its id, in reverse DNS (`org.example.Player`): what Linux desktops
    /// match its windows to its `.desktop` file and icon by, and an
    /// unpackaged Windows app's AppUserModelID. A macOS app's id is its
    /// bundle's. See [`AppInfo::id`].
    pub fn id(mut self, id: impl Into<String>) -> App {
        self.info.id = Some(id.into());
        self
    }

    /// The name people know it by. See [`AppInfo::name`].
    pub fn name(mut self, name: impl Into<String>) -> App {
        self.info.name = Some(name.into());
        self
    }

    /// Its icon, for platforms that take one at run time. See
    /// [`AppInfo::icon`].
    pub fn icon(mut self, icon: AppIcon) -> App {
        self.info.icon = Some(icon);
        self
    }

    /// Its translations, usually `locales!("../locales")`: Fluent files per
    /// language. The app's language is the first of the user's it has,
    /// and `t!` and `tr!` show its messages. See [`mitsuami_core::l10n`].
    pub fn locales(mut self, locales: Locales) -> App {
        self.locales = Some(locales);
        self
    }

    /// Adds a window, opened at startup. `size` is the content size: a
    /// [`Size`](mitsuami_core::Size), [`WindowSize::FitHeight`] to fit
    /// the height to the content, or [`WindowSize::FollowHeight`] to follow
    /// it as it changes.
    pub fn window<V: View>(
        mut self,
        title: impl IntoValue<String>,
        size: impl Into<WindowSize>,
        content: impl FnOnce() -> V + 'static,
    ) -> App {
        let content = Box::new(move || AnyView::new(content()));
        self.windows.push(Startup::Spec(WindowSpec { title: title.into_value(), size: size.into(), content }));
        self
    }

    /// Adds a [`Window`], opened at startup (while its `open` value is
    /// true): for what only a `Window` has, such as full screen, a minimum
    /// size or a title that changes. As any `Window`'s, its close button
    /// does nothing unless it's bound (`bind`) or handled
    /// (`on_close_request`).
    ///
    /// `window` makes it in the app scope, once the app has started, so
    /// it can use stores and signals made there live as long as the app:
    ///
    /// ```ignore
    /// App::new().open(|| {
    ///     let browser = use_store::<Browser>();
    ///     let open = signal(true);
    ///     Window::new(move || browser.title()).bind(open).content(Finder::new)
    /// })
    /// ```
    pub fn open(mut self, window: impl FnOnce() -> Window + 'static) -> App {
        self.windows.push(Startup::View(Box::new(window)));
        self
    }

    /// Runs `setup` once the app has started, in the app scope, after its
    /// windows are open: for bindings to other languages, which build
    /// their windows on the [`Ui`] directly.
    pub fn setup(mut self, setup: impl FnOnce(&Ui) + 'static) -> App {
        self.setups.push(Box::new(setup));
        self
    }

    /// Keeps it running while no window is open, until [`quit`](crate::prelude::quit):
    /// for an app that waits before showing one, as for a notification's
    /// click or another process's request. It can start with no window.
    pub fn runs_without_windows(mut self) -> App {
        self.runs_without_windows = true;
        self
    }

    /// Makes it one process per id and user session, as the platform's own
    /// apps are: launching it again hands the launch to the running one,
    /// whose [`on_reopen`](crate::prelude::on_reopen) handlers get its
    /// arguments, and brings its window forward. Needs [`id`](App::id).
    ///
    /// The later launch ends in [`run`](App::run), which returns without
    /// running `setup` or opening a window. Code before `run` still runs
    /// in it, so keep what must happen once (mounting, opening files,
    /// binding ports) in `setup`. It gets no answer back from the running
    /// app (no exit status, no output), since only Linux could send one.
    ///
    /// Each platform's own: Launch Services on macOS (a Unix socket for a
    /// process it didn't start), the session bus's
    /// `org.freedesktop.Application` on Linux, the Windows App SDK's
    /// `AppInstance` on Windows. Where the platform can't tell (Linux
    /// without a session bus), the app runs as its own instance.
    pub fn single_instance(mut self) -> App {
        self.options.single_instance = true;
        self
    }

    /// The toolkits it may run on, for a build with both of a platform's
    /// (`win32-fallback`, `gtk-kde`) whose app doesn't work well on one:
    /// [`toolkit`](crate::toolkit) is chosen among them, and
    /// `MITSUAMI_BACKEND` naming another is ignored, with a warning on
    /// stderr. An app runs on the platform's other toolkit, macOS's, or a
    /// build's only one, only if it's listed too: list every platform's
    /// you ship on. Empty, the default: any.
    ///
    /// # Panics
    /// In [`run`](App::run) and [`start`](App::start), where none of them
    /// can run (`win32-fallback` allowing only WinUI, without the Windows
    /// App Runtime), or a build has none of them.
    pub fn toolkits(mut self, allowed: &[Toolkit]) -> App {
        self.toolkits = allowed.to_vec();
        self
    }

    /// Runs until the last window closes, or, for an app that
    /// [runs without windows](App::runs_without_windows), until it quits.
    /// In a later launch of a [single-instance](App::single_instance) app,
    /// hands the launch over and returns at once.
    pub fn run(self) {
        assert!(
            !self.options.single_instance || self.info.id.is_some(),
            "mitsuami: App::single_instance needs App::id, which is how a later launch finds the first"
        );
        settle(&self.toolkits);
        let options = self.options.clone();
        let scope: Rc<Cell<Option<(Owner, Ui)>>> = Rc::default();
        let (info, setup) = self.into_setup(scope.clone());
        #[cfg(target_os = "macos")]
        mitsuami_appkit::run_with(info, options, setup);
        #[cfg(all(target_os = "linux", feature = "kde"))]
        mitsuami_kirigami::run_with(info, options, setup);
        #[cfg(all(target_os = "linux", feature = "gtk", not(feature = "kde"), not(feature = "gtk-kde")))]
        mitsuami_gtk::run_with(info, options, setup);
        // Only one toolkit can start in the process.
        #[cfg(all(target_os = "linux", feature = "gtk-kde", not(feature = "kde")))]
        match crate::toolkit() {
            crate::Toolkit::Kirigami => mitsuami_kirigami::run_with(info, options, setup),
            _ => mitsuami_gtk::run_with(info, options, setup),
        }
        #[cfg(all(target_os = "linux", not(any(feature = "gtk", feature = "kde", feature = "gtk-kde"))))]
        let _ = (info, options, setup);
        #[cfg(all(windows, not(feature = "win32"), not(feature = "win32-fallback")))]
        mitsuami_winui::run_with(info, options, setup);
        #[cfg(all(windows, feature = "win32"))]
        mitsuami_win32::run_with(info, options, setup);
        // Chosen before anything shows: once XAML starts on the thread,
        // there's no going back.
        #[cfg(all(windows, feature = "win32-fallback", not(feature = "win32")))]
        match crate::toolkit() {
            crate::Toolkit::Win32 => mitsuami_win32::run_with(info, options, setup),
            _ => mitsuami_winui::run_with(info, options, setup),
        }
        #[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
        {
            let _ = (info, options, setup);
            panic!("mitsuami: no native backend for this platform");
        }
        // The app's scope holds its `Ui`: the run's over, and it goes, with
        // whatever the platform still held of it. The `Ui` goes last, after
        // the scope, not from inside its disposal: its own reactive state
        // goes with it.
        if let Some((scope, ui)) = scope.take() {
            scope.dispose();
            drop(ui);
        }
    }

    /// Starts the app on a loop the host turns, in place of [`App::run`]:
    /// the platform's own, run by an app that hosts mitsuami's windows, or
    /// turned by the host's code through [`Embedded::pump`]. It returns
    /// once the windows are made; `ended` is called when the app is done
    /// (its last window closed, or [`Ui::quit`]), and dropping the
    /// `Embedded` closes what's left. `ended` may come on a later turn of
    /// the loop, after the host dropped the `Embedded` (AppKit calls it
    /// from a turn of its own), so it mustn't count on what the host
    /// let go of. `None` where the platform's loop can't be the host's
    /// (WinUI's is its own).
    ///
    /// # Panics
    /// With [`App::single_instance`]: the host's application is the
    /// instance.
    pub fn start(self, ended: impl Fn() + 'static) -> Option<Embedded> {
        assert!(
            !self.options.single_instance,
            "mitsuami: App::single_instance is for App::run: a started app's instance is its host's"
        );
        settle(&self.toolkits);
        let scope: Rc<Cell<Option<(Owner, Ui)>>> = Rc::default();
        let (info, setup) = self.into_setup(scope.clone());
        let started: Option<Embedded>;
        #[cfg(target_os = "macos")]
        {
            started = Some(mitsuami_appkit::start(info, setup, ended));
        }
        #[cfg(all(target_os = "linux", feature = "kde"))]
        {
            started = Some(mitsuami_kirigami::start(info, setup, ended));
        }
        #[cfg(all(target_os = "linux", feature = "gtk", not(feature = "kde"), not(feature = "gtk-kde")))]
        {
            started = Some(mitsuami_gtk::start(info, setup, ended));
        }
        // The one chosen, as `run` starts it.
        #[cfg(all(target_os = "linux", feature = "gtk-kde", not(feature = "kde")))]
        {
            started = Some(match crate::toolkit() {
                crate::Toolkit::Kirigami => mitsuami_kirigami::start(info, setup, ended),
                _ => mitsuami_gtk::start(info, setup, ended),
            });
        }
        #[cfg(not(any(
            target_os = "macos",
            all(target_os = "linux", any(feature = "gtk", feature = "kde", feature = "gtk-kde"))
        )))]
        {
            let _ = (info, setup, ended);
            started = None;
        }
        let mut started = started?;
        // The app's scope, which holds its `Ui` and its stores, goes with it.
        started.also_on_drop(move || {
            if let Some((scope, ui)) = scope.take() {
                scope.dispose();
                drop(ui);
            }
        });
        Some(started)
    }

    /// The app's info, and what makes its windows once a backend has a
    /// `Ui`, keeping the app's scope in `scope`, with the `Ui`.
    fn into_setup(self, scope: Rc<Cell<Option<(Owner, Ui)>>>) -> (AppInfo, impl FnOnce(&Ui)) {
        let (info, locales, windows, setups) = (self.info, self.locales, self.windows, self.setups);
        let runs_without_windows = self.runs_without_windows;
        let setup = move |ui: &Ui| {
            ui.core().set_runs_without_windows(runs_without_windows);
            // Before any window, so the first is in the app's language.
            if let Some(locales) = locales {
                ui.core().set_locales(locales);
            }
            // The app scope makes the Ui available to every component
            // (`inject::<Ui>()`, `spawn_local`, `sleep`) and holds the
            // stores; it lives as long as the app.
            let app = Owner::new_root();
            app.with(|| {
                provide(ui.clone());
                provide_stores();
            });
            scope.set(Some((app, ui.clone())));
            for window in windows {
                match window {
                    Startup::Spec(spec) => open(ui, app, spec),
                    // Made and built in the app scope; its placeholder is in
                    // no tree.
                    Startup::View(window) => {
                        app.with(|| window().build(ui));
                    }
                }
            }
            for setup in setups {
                app.with(|| setup(ui));
            }
        };
        (info, setup)
    }
}

/// Settles the toolkit among the app's, before anything starts.
fn settle(allowed: &[Toolkit]) {
    match crate::settle_toolkit(allowed) {
        Ok((_, Some(warning))) => eprintln!("mitsuami: {warning}"),
        Ok(_) => {}
        Err(why) => panic!("mitsuami: {why}"),
    }
}

pub fn fatal_error(title: &str, message: &str) {
    #[cfg(target_os = "macos")]
    mitsuami_appkit::fatal_error(title, message);
    #[cfg(all(target_os = "linux", feature = "kde"))]
    mitsuami_kirigami::fatal_error(title, message);
    #[cfg(all(target_os = "linux", feature = "gtk", not(feature = "kde"), not(feature = "gtk-kde")))]
    mitsuami_gtk::fatal_error(title, message);
    #[cfg(all(target_os = "linux", feature = "gtk-kde", not(feature = "kde")))]
    match crate::toolkit() {
        crate::Toolkit::Kirigami => mitsuami_kirigami::fatal_error(title, message),
        _ => mitsuami_gtk::fatal_error(title, message),
    }
    #[cfg(all(target_os = "linux", not(any(feature = "gtk", feature = "kde", feature = "gtk-kde"))))]
    let _ = (title, message);
    #[cfg(all(windows, not(feature = "win32"), not(feature = "win32-fallback")))]
    mitsuami_winui::fatal_error(title, message);
    // Either toolkit's message box is Win32's; this one's is themed.
    #[cfg(all(windows, any(feature = "win32", feature = "win32-fallback")))]
    mitsuami_win32::fatal_error(title, message);
    #[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
    let _ = (title, message);
}

fn open(ui: &Ui, app: Owner, spec: WindowSpec) {
    let title = spec.title;
    let window = ui.create_window(mitsuami_reactive::untrack(|| title.get()), spec.size);
    // Each window owns its reactive state; closing it disposes everything,
    // including the tasks it started.
    let owner = app.child();
    let root = owner.with(|| {
        if let Value::Dynamic(_) = title {
            let ui = ui.clone();
            effect(move || ui.set_prop(window, Prop::Title(title.get())));
        }
        provide(CurrentWindow(window));
        (spec.content)().build(ui)
    });
    ui.append_child(window, root);
    let weak = ui.downgrade();
    ui.on_event(window, move |event| {
        if *event == UiEvent::WindowCloseRequested
            && let Some(ui) = weak.upgrade()
        {
            owner.dispose();
            ui.destroy(window);
        }
    });
}
