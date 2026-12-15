use mitsuami_core::UiCore;
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use mitsuami_core::task::ManualClock;

use mitsuami_core::{
    A11yNode, Appearance, Command, CurrentWindow, NativeAppInfo, NodeId, NodeInfo, Role, Size, SyntheticInput, Ui,
    View, WindowSize, find_prop,
};
use mitsuami_headless::{FakeServices, FakeServicesHandle, HeadlessHandle};
use mitsuami_reactive::{Owner, provide};

use crate::driver::{Driver, Mode};
use crate::locator::{Expectation, Locator};
use crate::query::{Query, by_label, by_role, by_test_id, by_text};
use crate::visual::VisualOptions;
use crate::{format, snapshot, visual};

pub(crate) struct TestContext {
    /// `module::path::test_name`, without the crate.
    pub name: String,
    pub file_prefix: String,
    pub manifest_dir: &'static str,
    /// Snapshots that are missing or don't match. They fail the test when
    /// it ends rather than stopping it, so one run writes every snapshot
    /// pending review.
    pub snapshot_failures: Rc<RefCell<Vec<String>>>,
    /// Messages missing from every language, or that failed to format.
    /// They fail the test when it ends, unless it takes them.
    pub l10n_errors: Rc<RefCell<Vec<String>>>,
}

impl TestContext {
    #[track_caller]
    pub(crate) fn fail_snapshot(&self, message: String) {
        let location = std::panic::Location::caller();
        self.snapshot_failures.borrow_mut().push(format!(
            "{message}
  at {}:{}",
            location.file(),
            location.line()
        ));
    }
}

/// The app under test: a [`Ui`] with one window, driven by the test.
pub struct TestApp {
    ui: Ui,
    clock: Rc<ManualClock>,
    services: FakeServicesHandle,
    driver: Driver,
    /// Holds what the app provides (the `Ui`, stores, test fakes) and
    /// outlives unmounting.
    owner: Owner,
    /// What's mounted, a child of `owner`: `unmount` disposes it, and the
    /// next mount starts a new one.
    mounted: Cell<Option<Owner>>,
    window: Cell<Option<NodeId>>,
    window_size: WindowSize,
    /// The nodes reporting hover that the pointer is over, outermost
    /// first.
    hovered: RefCell<Vec<NodeId>>,
    pub(crate) context: TestContext,
    /// Views built on the C calls (`MITSUAMI_CALLS=1`): mounted views are
    /// built there, over this core.
    #[cfg(feature = "calls")]
    calls: Option<crate::calls::OnCalls>,
}

/// How long assertions and `wait_for_tasks` wait for background work.
/// `MITSUAMI_WAIT_MS` overrides the default of 2 seconds.
pub(crate) fn wait_timeout() -> Duration {
    let ms = std::env::var("MITSUAMI_WAIT_MS").ok().and_then(|v| v.parse().ok()).unwrap_or(2000);
    Duration::from_millis(ms)
}

/// Default window content size for tests.
pub const DEFAULT_WINDOW: Size = Size::new(800.0, 600.0);

impl TestApp {
    pub(crate) fn new(context: TestContext, mode: Mode, appearance: Appearance, window_size: WindowSize) -> TestApp {
        let (ui, driver) = Driver::create(mode, appearance);
        // Tests own time: timers only fire when the test advances the clock.
        let clock = Rc::new(ManualClock::default());
        ui.core().set_clock(clock.clone());
        // Never real dialogs or the real clipboard, even on native backends.
        let (fake, services) = FakeServices::new();
        ui.core().set_services(Box::new(fake));
        let owner = Owner::new_root();
        owner.with(|| {
            mitsuami_reactive::provide(ui.clone());
            mitsuami_core::provide_stores();
        });
        #[cfg(feature = "calls")]
        let calls = crate::calls::wanted().then(|| crate::calls::OnCalls::attach(&ui));
        TestApp {
            ui,
            clock,
            services,
            driver,
            owner,
            mounted: Cell::new(None),
            window: Cell::new(None),
            window_size,
            hovered: RefCell::new(Vec::new()),
            #[cfg(feature = "calls")]
            calls,
            context,
        }
    }

    /// The scripted platform services: answer dialogs, inspect the
    /// clipboard and the menus, choose menu items.
    pub fn services(&self) -> &FakeServicesHandle {
        &self.services
    }

    /// Launches a single-instance app again, as the backend hands the
    /// launch over (`Core::reopen`), then settles: the app's `on_reopen`
    /// handlers run. Bringing a window forward, which the backend does
    /// first, isn't simulated.
    pub async fn reopen(&self, reopen: mitsuami_core::services::Reopen) {
        self.ui.core().reopen(reopen);
        self.settle().await;
    }

    /// Moves the test clock forward, firing due timers, then settles.
    pub async fn advance(&self, by: Duration) {
        self.clock.advance(by);
        self.settle().await;
    }

    /// Waits for a future the platform completes later (a capture, a
    /// service reply), keeping the UI turning meanwhile.
    pub(crate) fn drive<T>(&self, future: impl std::future::Future<Output = T>) -> T {
        let mut future = std::pin::pin!(future);
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        let deadline = Instant::now() + wait_timeout();
        loop {
            if let std::task::Poll::Ready(value) = future.as_mut().poll(&mut cx) {
                return value;
            }
            if Instant::now() > deadline {
                panic!("the platform did not answer within {:?}", wait_timeout());
            }
            self.settle_now();
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Settles repeatedly until no tasks are left (background work included),
    /// or fails after the wait timeout.
    pub async fn wait_for_tasks(&self) {
        let deadline = Instant::now() + wait_timeout();
        loop {
            self.settle_now();
            if self.pending_tasks() == 0 {
                return;
            }
            if Instant::now() > deadline {
                panic!("{} task(s) still running after {:?}", self.pending_tasks(), wait_timeout());
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    pub fn ui(&self) -> &Ui {
        &self.ui
    }

    /// The tasks still running that a test waits for.
    pub(crate) fn pending_tasks(&self) -> usize {
        #[cfg(feature = "calls")]
        if let Some(calls) = &self.calls {
            return calls.pending_tasks(&self.ui);
        }
        self.ui.core().pending_tasks()
    }

    /// The backend this test runs on: `"headless"`, `"appkit"`, …
    pub fn backend_name(&self) -> &'static str {
        self.driver.name()
    }

    pub fn is_headless(&self) -> bool {
        self.driver.headless().is_some()
    }

    /// Whether a `GpuSurface`'s handle has window and display handles:
    /// not headless, nor on the private displays Linux tests run on
    /// (Broadway, Qt's offscreen platform), which have no surfaces to give.
    pub fn has_surface_handles(&self) -> bool {
        !self.is_headless() && (!cfg!(target_os = "linux") || crate::driver::show_windows())
    }

    /// The headless backend, for simulating system changes. Tests using it
    /// must be marked `#[mitsuami_test::test(headless)]`.
    pub fn headless(&self) -> &HeadlessHandle {
        self.driver.headless().expect("this test uses headless-only APIs; mark it #[mitsuami_test::test(headless)]")
    }

    /// Commands the backend applied since the last call.
    pub fn take_command_log(&self) -> Vec<Command> {
        self.driver.take_command_log()
    }

    /// Number of live native widgets: a leak detector.
    pub fn native_node_count(&self) -> usize {
        self.driver.node_count()
    }

    /// What a window shows of the app's id, name and icon, read from the
    /// platform: what it took of [`Core::set_app_info`]'s.
    /// The files dragging a list's or table's row out would carry, through
    /// the backend's own drag source; see [`Locator::dragged_files`].
    pub(crate) fn dragged_files(&self, node: NodeId) -> Option<Vec<PathBuf>> {
        self.driver.dragged_files(node)
    }

    /// The node a click at `at` in the window's content reaches, as the
    /// platform hit-tests it (see `TestHooks::hit`).
    pub fn hit(&self, at: mitsuami_core::Point) -> Result<Option<NodeId>, mitsuami_core::ActionError> {
        self.driver.hit(self.window(), at)
    }

    pub fn native_app_info(&self, window: NodeId) -> NativeAppInfo {
        self.driver.app_info(window)
    }

    /// Name of the running test.
    pub fn test_name(&self) -> &str {
        &self.context.name
    }

    /// Makes `value` available to [`inject`](mitsuami_reactive::inject) in
    /// everything mounted afterwards. Use it to swap in fake stores.
    pub fn provide<T: 'static>(&self, value: T) {
        self.owner.with(|| mitsuami_reactive::provide(value));
    }

    /// Mounts a view in the test window (800×600 unless resized, or the
    /// story's size) and settles.
    pub fn mount<V: View>(&self, view: impl FnOnce() -> V) -> NodeId {
        let window = self.window();
        let mounted = self.mounted.get().unwrap_or_else(|| self.owner.child());
        self.mounted.set(Some(mounted));
        let root = mounted.with(|| {
            provide(CurrentWindow(window));
            #[cfg(feature = "calls")]
            if let Some(calls) = &self.calls {
                // As a plug-in builds it: the view's `Ui` is the calls'.
                provide(calls.ui.clone());
                return mitsuami_core::task::with_current(&calls.ui, || view().build(&calls.ui));
            }
            view().build(&self.ui)
        });
        self.ui.append_child(window, root);
        self.settle_now();
        root
    }

    /// The test window, created on first use.
    pub fn window(&self) -> NodeId {
        if let Some(window) = self.window.get() {
            return window;
        }
        let window = self.ui.create_window("mitsuami test", self.window_size);
        self.window.set(Some(window));
        window
    }

    /// Runs until the UI is idle: events dispatched, effects flushed, native
    /// tree committed and laid out.
    pub async fn settle(&self) {
        self.settle_now();
    }

    pub(crate) fn settle_now(&self) {
        // The same loop the run loop uses: events a commit produces (a
        // resize, a scroll, focus moving) are handled before we look.
        // Platforms that deliver some of them asynchronously get to catch
        // up, until nothing new arrives.
        for _ in 0..16 {
            self.ui.core().tick();
            self.driver.settle();
            if self.ui.core().events().is_empty() {
                break;
            }
        }
        self.context.l10n_errors.borrow_mut().extend(self.ui.core().take_l10n_errors());
        self.check_mirror();
    }

    /// The app's translations, as `App::locales` gives them. Set them
    /// before mounting.
    pub fn set_locales(&self, locales: mitsuami_core::l10n::Locales) {
        self.ui.core().set_locales(locales);
    }

    /// The user's languages, most preferred first, for the rest of the
    /// test: the app's language is chosen from them. Tests start with
    /// US English, whatever the machine's, and numbers and dates written
    /// as US English writes them.
    pub async fn set_languages(&self, languages: &[&str]) {
        self.ui.core().set_languages(Some(languages.iter().map(|l| l.to_string()).collect()));
        self.settle().await;
    }

    /// Messages missing from every language, and messages that failed to
    /// format, so far. The test fails on those it doesn't take.
    pub fn take_l10n_errors(&self) -> Vec<String> {
        let mut errors = std::mem::take(&mut *self.context.l10n_errors.borrow_mut());
        errors.extend(self.ui.core().take_l10n_errors());
        errors
    }

    /// Simulates the user resizing the window.
    pub async fn resize(&self, width: f32, height: f32) {
        self.driver.resize_window(self.window(), Size::new(width, height));
        self.settle().await;
    }

    /// Simulates the user resizing one of the app's windows.
    pub async fn resize_window(&self, window: NodeId, size: Size) {
        self.settle().await;
        self.driver.resize_window(window, size);
        self.settle().await;
    }

    /// Clicks a window's close button, as the user would. Whether it
    /// closes is the app's call.
    pub async fn close_window(&self, window: NodeId) {
        self.settle().await;
        self.driver.close_window(window);
        self.settle().await;
    }

    /// Moves the pointer out of the window: the nodes it was over that
    /// report hover (`on_hover`) hear it leave.
    pub async fn move_pointer_away(&self) {
        self.move_pointer(None).await;
    }

    /// Moves the pointer over `to`, or out of the window, as a real
    /// pointer moves: the nodes reporting hover that it leaves hear so
    /// first, innermost first, then the ones it comes over, outermost
    /// first. Over a node, it's over every node around it too.
    pub(crate) async fn move_pointer(&self, to: Option<NodeId>) {
        self.settle().await;
        let mut over = Vec::new();
        let mut at = to;
        while let Some(id) = at {
            if find_prop!(self.ui.props(id), Hover) == Some(true) {
                over.push(id);
            }
            at = self.ui.parent(id);
        }
        over.reverse();
        let before = self.hovered.replace(over.clone());
        let left = before.iter().rev().filter(|id| !over.contains(id) && self.ui.exists(**id));
        let entered = over.iter().filter(|id| !before.contains(id));
        let moves = left
            .map(|id| (*id, SyntheticInput::PointerLeave))
            .chain(entered.map(|id| (*id, SyntheticInput::PointerEnter)));
        for (id, input) in moves.collect::<Vec<_>>() {
            if let Err(e) = self.ui.core().synthesize(id, &input) {
                panic!("cannot move the pointer ({input:?}) on node {id}: {e}");
            }
        }
        self.settle().await;
    }

    /// The open window with this title, other than the test window.
    pub fn window_titled(&self, title: &str) -> Option<NodeId> {
        self.ui
            .core()
            .windows()
            .into_iter()
            .find(|w| self.ui.core().a11y_tree(*w).and_then(|n| n.name).as_deref() == Some(title))
    }

    pub fn get(&self, query: Query) -> Locator<'_> {
        Locator::new(self, query)
    }

    pub fn get_by_role(&self, role: Role, name: impl Into<String>) -> Locator<'_> {
        self.get(by_role(role, name))
    }

    pub fn get_by_text(&self, text: impl Into<String>) -> Locator<'_> {
        self.get(by_text(text))
    }

    pub fn get_by_label(&self, label: impl Into<String>) -> Locator<'_> {
        self.get(by_label(label))
    }

    pub fn get_by_test_id(&self, id: impl Into<String>) -> Locator<'_> {
        self.get(by_test_id(id))
    }

    /// Starts an assertion about the node `query` finds.
    pub fn expect(&self, query: Query) -> Expectation<'_> {
        Expectation::new(self.get(query))
    }

    pub fn a11y_tree(&self) -> A11yNode {
        self.ui.core().a11y_tree(self.window()).expect("the test window exists")
    }

    pub fn inspect(&self) -> NodeInfo {
        self.ui.core().inspect(self.window()).expect("the test window exists")
    }

    /// Where the native backends' snapshots and baselines go, under
    /// `tests/snapshots/` and `tests/visual/`: `<backend>/<image>`. `None`
    /// headless, whose snapshots don't depend on the machine.
    fn machine_dir(&self) -> Option<PathBuf> {
        (!self.is_headless())
            .then(|| Path::new(self.backend_name()).join(snapshot::image(self.ui.metrics().scale_factor)))
    }

    /// Compares the native tree (kinds, text, frames in window
    /// coordinates) with `tests/snapshots/[<backend>/<image>/]<test>@<name>.tree.txt`.
    #[track_caller]
    pub fn assert_tree_snapshot(&self, name: &str) {
        let machine = self.machine_dir();
        snapshot::assert(&self.context, machine.as_deref(), name, "tree.txt", &format::tree(&self.inspect()));
    }

    /// Compares the accessibility tree with a snapshot.
    #[track_caller]
    pub fn assert_a11y_snapshot(&self, name: &str) {
        // The accessibility tree is computed by the core: one snapshot for all backends.
        snapshot::assert(&self.context, None, name, "a11y.txt", &format::a11y(&self.a11y_tree()));
    }

    /// Compares an SVG wireframe of the layout with a snapshot.
    #[track_caller]
    pub fn assert_wireframe_snapshot(&self, name: &str) {
        let machine = self.machine_dir();
        snapshot::assert(&self.context, machine.as_deref(), name, "wireframe.svg", &format::wireframe(&self.inspect()));
    }

    /// Compares the commands sent to the backend since the last call.
    #[track_caller]
    pub fn assert_commands_snapshot(&self, name: &str) {
        let log = self.driver.take_command_log();
        let machine = self.machine_dir();
        snapshot::assert(&self.context, machine.as_deref(), name, "commands.txt", &format::commands(&log));
    }

    /// Captures the window and compares it with the PNG baseline in
    /// `tests/visual/<backend>/<image>/`. Headless has no pixels, so it skips.
    pub async fn assert_visual_snapshot(&self, name: &str) {
        self.assert_visual_snapshot_with(name, &VisualOptions::default()).await;
    }

    /// [`assert_visual_snapshot`](Self::assert_visual_snapshot) with a
    /// threshold, an allowance for changed pixels, or regions to leave out.
    pub async fn assert_visual_snapshot_with(&self, name: &str, options: &VisualOptions) {
        // Where the ignored nodes are now. Resolved headless too, so a query
        // that finds nothing fails everywhere.
        let mut ignored = options.ignore_rects.clone();
        for query in &options.ignore {
            let frames = self.get(query.clone()).frames();
            assert!(!frames.is_empty(), "a visual snapshot ignores {query}, which finds nothing");
            ignored.extend(frames);
        }
        let capture = || self.drive(self.ui.core().capture(self.window()));
        match capture() {
            Ok(mut image) => {
                // Controls animate into a new state (a WinUI progress bar
                // paused, a button enabled again): captures are taken until
                // two in a row look alike, for no longer than an animation
                // runs.
                let deadline = Instant::now() + Duration::from_secs(2);
                while Instant::now() < deadline {
                    std::thread::sleep(Duration::from_millis(50));
                    self.settle_now();
                    let Ok(next) = capture() else { break };
                    let same = visual::alike(&image, &next, options, &ignored);
                    image = next;
                    if same {
                        break;
                    }
                }
                let machine = self.machine_dir().expect("only native backends capture");
                let layout = format::tree(&self.inspect());
                visual::assert(&self.context, &machine, name, &image, &layout, options, &ignored)
            }
            Err(mitsuami_core::backend::CaptureError::Unsupported) => {}
            Err(e) => panic!("cannot capture the window: {e:?}"),
        }
    }

    /// Disposes everything mounted and destroys the window.
    pub fn unmount(&self) {
        if let Some(mounted) = self.mounted.take() {
            mounted.dispose();
        }
        if let Some(window) = self.window.take() {
            self.ui.destroy(window);
        }
        self.hovered.take();
        self.settle_now();
    }

    /// The native mirror must match the core tree after every settle.
    fn check_mirror(&self) {
        let Some(window) = self.window.get() else { return };
        let Some(root) = self.ui.core().inspect(window) else { return };
        let focused = self.ui.focused(window);
        let mut stack = vec![root];
        while let Some(node) = stack.pop() {
            let native = self
                .ui
                .core()
                .native_state(node.id)
                .unwrap_or_else(|| panic!("backend desync: {} {} has no native widget", node.kind.name(), node.id));
            let children: Vec<NodeId> = node.children.iter().map(|c| c.id).collect();
            assert_eq!(native.children, children, "backend desync: children of {} {}", node.kind.name(), node.id);
            if node.kind != mitsuami_core::WidgetKind::Window {
                let frame = self.ui.frame(node.id).unwrap_or_default();
                assert_eq!(native.frame, frame, "backend desync: frame of {} {}", node.kind.name(), node.id);
            }
            // A text area's offset is the platform's alone: the core
            // never scrolls one.
            let core_offset = match node.kind {
                mitsuami_core::WidgetKind::TextArea => native.scroll_offset,
                _ => self.ui.core().scroll_offset(node.id),
            };
            assert_eq!(
                native.scroll_offset,
                core_offset,
                "backend desync: scroll offset of {} {}",
                node.kind.name(),
                node.id
            );
            assert_eq!(
                native.viewport_insets,
                self.ui.core().viewport_insets(node.id),
                "backend desync: viewport of {} {} (missing ViewportInsets event?)",
                node.kind.name(),
                node.id
            );
            let core_focused = focused == Some(node.id);
            assert_eq!(
                native.focused,
                core_focused,
                "backend desync: {} {} is {}focused natively but {}focused in the core (missing focus event?)",
                node.kind.name(),
                node.id,
                if native.focused { "" } else { "not " },
                if core_focused { "" } else { "not " },
            );
            // Looked up by kind, not compared with every prop the widget shows.
            let mut shown: std::collections::HashMap<_, Vec<&mitsuami_core::Prop>> = Default::default();
            for p in &native.props {
                shown.entry(p.key()).or_default().push(p);
            }
            for prop in &node.props {
                let same_kind = shown.get(&prop.key()).map(Vec::as_slice).unwrap_or_default();
                assert!(
                    same_kind.iter().any(|p| same_prop(p, prop)),
                    "backend desync: {} {} shows {:?}, core has {prop:?}",
                    node.kind.name(),
                    node.id,
                    same_kind.first(),
                );
            }
            stack.extend(node.children);
        }
    }
}

/// Whether the native widget shows `core`'s prop: equal, or with NaN where
/// it has NaN. A number that isn't one is shown as it was set, but NaN never
/// equals itself. Their `Debug` forms are compared number by number, so
/// -0.0 still matches 0.0.
fn same_prop(native: &mitsuami_core::Prop, core: &mitsuami_core::Prop) -> bool {
    if native == core {
        return true;
    }
    let (a, b) = (format!("{native:?}"), format!("{core:?}"));
    if !a.contains("NaN") {
        return false;
    }
    let (mut a, mut b) = (a.as_str(), b.as_str());
    let mut after_word = false;
    loop {
        match (number_at(a, after_word), number_at(b, after_word)) {
            (Some((x, len_a)), Some((y, len_b))) => {
                if !(x == y || (x.is_nan() && y.is_nan())) {
                    return false;
                }
                (a, b) = (&a[len_a..], &b[len_b..]);
                after_word = true;
            }
            (None, None) => {
                let (Some(c), Some(d)) = (a.chars().next(), b.chars().next()) else { return a == b };
                if c != d {
                    return false;
                }
                (a, b) = (&a[c.len_utf8()..], &b[d.len_utf8()..]);
                after_word = c.is_alphanumeric() || c == '_';
            }
            _ => return false,
        }
    }
}

/// The float a `Debug` form starts with, and its length: `NaN`, `inf`, or
/// digits with an optional sign, point and exponent. Not inside a word
/// (`u32`'s 32).
fn number_at(s: &str, after_word: bool) -> Option<(f64, usize)> {
    if after_word {
        return None;
    }
    let bytes = s.as_bytes();
    let sign = usize::from(bytes.first() == Some(&b'-'));
    let rest = &s[sign..];
    let digits = rest.starts_with(|c: char| c.is_ascii_digit());
    let mut len = if digits {
        rest.bytes().take_while(|c| c.is_ascii_digit() || *c == b'.').count()
    } else if rest.starts_with("NaN") || rest.starts_with("inf") {
        3
    } else {
        return None;
    };
    if digits && rest[len..].starts_with('e') {
        let exp = &rest[len + 1..];
        let exp_sign = usize::from(exp.starts_with('-'));
        let digits = exp[exp_sign..].bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0 {
            len += 1 + exp_sign + digits;
        }
    }
    // A word that only starts like one (`NaNa`, `info`) isn't a number.
    if rest[len..].starts_with(|c: char| c.is_alphanumeric() || c == '_') {
        return None;
    }
    s[..sign + len].parse().ok().map(|v| (v, sign + len))
}

impl Drop for TestApp {
    fn drop(&mut self) {
        if self.owner.is_alive() {
            self.owner.dispose();
        }
        // The views' scopes went first; then the instance, as a plug-in's.
        // What the calls couldn't carry, or the library refused, fails the
        // test once the windows are gone too.
        #[allow(unused_mut)]
        let mut failures: Vec<String> = Vec::new();
        #[cfg(feature = "calls")]
        if let Some(calls) = self.calls.take() {
            let gaps = calls.gaps();
            let refused = calls.take_refused();
            drop(calls);
            if !gaps.is_empty() {
                failures.push(format!("not on the C API yet: {gaps:?}"));
            }
            if !refused.is_empty() {
                failures.push(format!("the library refused calls:\n  {}", refused.join("\n  ")));
            }
        }
        // Then the windows, as closing one does: nodes no scope built (a C
        // caller's) go with it. Every window, not only the mounted one: a
        // test may build one in a scope of its own, which can outlive the
        // test (one holding the `Ui`, as the app scope does), and WinUI
        // fails fast when a window is still open as the process exits.
        if let Some(window) = self.window.get() {
            self.ui.destroy(window);
        }
        for window in self.ui.core().windows() {
            self.ui.destroy(window);
        }
        // Destroying only queues it, and a `Ui` that outlives the test never
        // drops its backend, so the windows close in a tick of their own.
        // Not while a failed test unwinds: a panic in the tick would abort.
        if !std::thread::panicking() {
            self.ui.core().tick();
            self.driver.settle();
            if !failures.is_empty() {
                panic!("{}", failures.join("\n"));
            }
        }
    }
}
