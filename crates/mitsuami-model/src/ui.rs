//! The seam: what a view asks of a [`Ui`], as one list of operations.
//!
//! Views, the builders and the reactive layer only ever call these. Two
//! things can carry them out: mitsuami-core's `Core`, with its tree, layout
//! and backends, and (in a plug-in) the C API's calls into a host's core.
//! Everything else (running a UI, testing it) is the core's alone.

use std::any::Any;
use std::future::Future;
use std::pin::Pin;
use std::rc::{Rc, Weak};
use std::time::Duration;

use crate::a11y::A11yProps;
use crate::backend::PlatformMetrics;
use crate::command::UiEvent;
use crate::geometry::{Point, Rect, Size, WindowSize};
use crate::services::{Alert, Launch, MenuBar, Notification, OpenFile, Reopen, SaveFile, ServiceError, TrayIcon};
use crate::style::Style;
use crate::task::{Sleep, TaskHandle};
use crate::widget::{NodeId, Prop, RowKey, WidgetKind};

/// An event handler, as the operations take it.
pub type Handler = Rc<dyn Fn(&UiEvent)>;

/// A task, as the operations take it.
pub type LocalFuture = Pin<Box<dyn Future<Output = ()>>>;

/// A service's answer, as the operations give it.
pub type Answer<T> = Pin<Box<dyn Future<Output = T>>>;

/// What a view can ask of a [`Ui`]. Implemented by mitsuami-core's `Core`; a plug-in
/// implements it over the C API. Each operation is what the `Ui` method of
/// the same name does, with closures and strings already made concrete.
#[doc(hidden)]
pub trait Operations: Any {
    /// For reaching the core behind a `Ui`.
    fn as_any(&self) -> &dyn Any;

    // ------------------------------------------------------------- making

    fn create(&self, kind: WidgetKind, props: Vec<Prop>) -> NodeId;
    fn create_window(&self, title: String, size: WindowSize) -> NodeId;
    fn set_prop(&self, id: NodeId, prop: Prop);
    fn set_style(&self, id: NodeId, style: Style);
    fn set_a11y(&self, id: NodeId, a11y: A11yProps);
    fn set_test_id(&self, id: NodeId, test_id: String);
    /// Adds a handler as it is: the `Ui` has already put it in its scope.
    fn add_handler(&self, id: NodeId, handler: Handler);
    /// Sends `event` to the node's handlers, in the next turn, as if the
    /// platform had (a composed widget's own events).
    fn emit(&self, id: NodeId, event: UiEvent);

    // --------------------------------------------------------------- tree

    fn insert_child(&self, parent: NodeId, child: NodeId, index: Option<usize>);
    fn append_child(&self, parent: NodeId, child: NodeId);
    fn set_children(&self, parent: NodeId, children: Vec<NodeId>);
    fn destroy(&self, id: NodeId);

    // ------------------------------------------------------------- asking

    fn exists(&self, id: NodeId) -> bool;
    fn kind(&self, id: NodeId) -> Option<WidgetKind>;
    fn props(&self, id: NodeId) -> Vec<Prop>;
    fn style(&self, id: NodeId) -> Option<Style>;
    fn a11y(&self, id: NodeId) -> Option<A11yProps>;
    fn test_id(&self, id: NodeId) -> Option<String>;
    fn parent(&self, id: NodeId) -> Option<NodeId>;
    fn children(&self, id: NodeId) -> Vec<NodeId>;
    fn frame(&self, id: NodeId) -> Option<Rect>;
    fn visible_rect(&self, id: NodeId) -> Option<Rect>;
    fn window_of(&self, id: NodeId) -> Option<NodeId>;
    fn metrics(&self) -> PlatformMetrics;
    fn toolkit(&self) -> crate::backend::Toolkit;

    // ------------------------------------------------- focus and scrolling

    fn focus(&self, id: NodeId);
    fn focused(&self, window: NodeId) -> Option<NodeId>;
    fn set_tab_index(&self, id: NodeId, index: Option<u32>);
    fn select_text(&self, id: NodeId, range: std::ops::Range<usize>);
    fn present(&self, id: NodeId);
    fn scroll_to(&self, id: NodeId, offset: Point);
    fn scroll_into_view(&self, id: NodeId);
    fn scroll_to_row(&self, id: NodeId, row: RowKey);
    fn splice_rows(&self, id: NodeId, at: usize, remove: usize, insert: Vec<RowKey>);

    // ------------------------------------------------------- watching size

    fn measured_size(&self, id: Option<NodeId>) -> Size;
    fn observe_size(&self, target: Box<dyn Fn() -> Option<NodeId>>, size: mitsuami_reactive::Signal<Size>) -> u64;
    fn unobserve_size(&self, id: u64);

    // -------------------------------------------------------------- menus

    fn set_menu(&self, menu: MenuBar);
    fn set_window_menu(&self, window: NodeId, menu: MenuBar);
    fn set_tray(&self, tray: TrayIcon);

    // -------------------------------------------------------------- tasks

    fn spawn(&self, future: LocalFuture, owner: Option<mitsuami_reactive::Owner>) -> TaskHandle;
    fn cancel_task(&self, task: u64);
    fn now(&self) -> Duration;
    /// Whether the host holds a tree row's spinner back itself, as the C
    /// API's `mimiSetTreeRowLoading` does: a tree then sends its rows'
    /// loading as the app says it, or the spinner would wait twice.
    fn delays_spinners(&self) -> bool {
        false
    }
    fn sleep_until(&self, deadline: Duration) -> Sleep;
    /// Wakes `waker` once the clock reaches `deadline`; the id takes it back.
    fn add_timer(&self, deadline: Duration, waker: std::task::Waker) -> u64;
    fn remove_timer(&self, deadline: Duration, timer: u64);

    // ----------------------------------------------------------- services

    fn clipboard_text(&self) -> Answer<Option<String>>;
    fn set_clipboard_text(&self, text: &str) -> Answer<Result<(), ServiceError>>;
    fn alert(&self, parent: Option<NodeId>, alert: Alert) -> Answer<usize>;
    fn open_file(&self, parent: Option<NodeId>, request: OpenFile) -> Answer<Option<Vec<std::path::PathBuf>>>;
    fn save_file(&self, parent: Option<NodeId>, request: SaveFile) -> Answer<Option<std::path::PathBuf>>;
    fn trash(&self, parent: Option<NodeId>, paths: Vec<std::path::PathBuf>) -> Answer<Result<(), ServiceError>>;
    fn launch(&self, parent: Option<NodeId>, target: Launch) -> Answer<Result<(), ServiceError>>;
    fn notify(&self, notification: Notification) -> Answer<Result<(), ServiceError>>;
    fn withdraw_notification(&self, id: &str);
    /// Runs `handler` in the current scope, until it ends.
    fn on_notification_activated(&self, handler: Rc<dyn Fn(&str)>);
    /// Runs `handler` in the current scope, until it ends.
    fn on_reopen(&self, handler: Rc<dyn Fn(&Reopen)>);
    fn tray_shown(&self) -> mitsuami_reactive::Signal<bool>;
    fn quit(&self);
}

/// Handle to a UI instance: what views are built on. Cheap to clone; all
/// clones share the same state.
///
/// What only the core does, running the UI (`tick`, `commit`) and testing
/// it, is mitsuami-core's `Core`'s, reached with its `UiCore::core`.
#[derive(Clone)]
pub struct Ui(Rc<dyn Operations>);

/// Non-owning [`Ui`] handle, for closures stored inside the tree itself.
#[derive(Clone)]
pub struct WeakUi(Weak<dyn Operations>);

impl WeakUi {
    pub fn upgrade(&self) -> Option<Ui> {
        self.0.upgrade().map(Ui)
    }
}

impl Ui {
    /// A `Ui` whose operations `ops` carries out.
    #[doc(hidden)]
    pub fn from_operations(ops: Rc<dyn Operations>) -> Ui {
        Ui(ops)
    }

    /// A weak handle to the `Ui` whose operations `ops` carries out.
    #[doc(hidden)]
    pub fn weak_from_operations(ops: Weak<dyn Operations>) -> WeakUi {
        WeakUi(ops)
    }

    /// What carries out this handle's operations, if it's a `T`: the
    /// core, in a host.
    pub fn host<T: Any>(&self) -> Option<&T> {
        self.0.as_any().downcast_ref::<T>()
    }

    pub fn downgrade(&self) -> WeakUi {
        WeakUi(Rc::downgrade(&self.0))
    }

    // ------------------------------------------------------------- making

    pub fn create(&self, kind: WidgetKind, props: Vec<Prop>) -> NodeId {
        self.0.create(kind, props)
    }

    pub fn create_window(&self, title: impl Into<String>, size: impl Into<WindowSize>) -> NodeId {
        self.0.create_window(title.into(), size.into())
    }

    pub fn set_prop(&self, id: NodeId, prop: Prop) {
        self.0.set_prop(id, prop);
    }

    pub fn set_style(&self, id: NodeId, style: Style) {
        self.0.set_style(id, style);
    }

    pub fn update_style(&self, id: NodeId, f: impl FnOnce(&mut Style)) {
        let Some(mut style) = self.0.style(id) else { return };
        f(&mut style);
        self.0.set_style(id, style);
    }

    pub fn set_a11y(&self, id: NodeId, a11y: A11yProps) {
        self.0.set_a11y(id, a11y);
    }

    pub fn update_a11y(&self, id: NodeId, f: impl FnOnce(&mut A11yProps)) {
        let Some(mut a11y) = self.0.a11y(id) else { return };
        f(&mut a11y);
        self.0.set_a11y(id, a11y);
    }

    pub fn set_test_id(&self, id: NodeId, test_id: impl Into<String>) {
        self.0.set_test_id(id, test_id.into());
    }

    /// Adds an event handler. It runs in the reactive scope that is current
    /// now (usually the component being built), so `inject`, `spawn_local`
    /// and friends work inside it.
    pub fn on_event(&self, id: NodeId, handler: impl Fn(&UiEvent) + 'static) {
        let owner = mitsuami_reactive::Owner::current();
        let handler = move |event: &UiEvent| match owner {
            Some(owner) if owner.is_alive() => owner.with(|| handler(event)),
            _ => handler(event),
        };
        self.0.add_handler(id, Rc::new(handler));
    }

    /// Sends `event` to the node's handlers, in the next turn, as if the
    /// platform had (a composed widget's own events).
    pub fn emit(&self, id: NodeId, event: UiEvent) {
        self.0.emit(id, event);
    }

    /// The current owner, or, with none, a scope of its own that goes when
    /// node `id` is destroyed, so what a view built straight on a `Ui` (a
    /// `For`, a `List`) hangs off it is freed with its node.
    pub(crate) fn owner_or_node_scope(&self, id: NodeId) -> mitsuami_reactive::Owner {
        use mitsuami_reactive::Owner;
        if let Some(owner) = Owner::current() {
            return owner;
        }
        struct DisposeOnDrop(Owner);
        impl Drop for DisposeOnDrop {
            fn drop(&mut self) {
                self.0.dispose();
            }
        }
        let scope = Owner::new_root();
        let guard = DisposeOnDrop(scope);
        // Kept by a handler that does nothing: a node drops its handlers
        // when it's destroyed.
        self.0.add_handler(
            id,
            Rc::new(move |_: &UiEvent| {
                let _ = &guard;
            }),
        );
        scope
    }

    // --------------------------------------------------------------- tree

    pub fn insert_child(&self, parent: NodeId, child: NodeId, index: Option<usize>) {
        self.0.insert_child(parent, child, index);
    }

    pub fn append_child(&self, parent: NodeId, child: NodeId) {
        self.0.append_child(parent, child);
    }

    pub fn set_children(&self, parent: NodeId, children: Vec<NodeId>) {
        self.0.set_children(parent, children);
    }

    pub fn destroy(&self, id: NodeId) {
        self.0.destroy(id);
    }

    // ------------------------------------------------------------- asking

    pub fn exists(&self, id: NodeId) -> bool {
        self.0.exists(id)
    }

    pub fn kind(&self, id: NodeId) -> Option<WidgetKind> {
        self.0.kind(id)
    }

    pub fn props(&self, id: NodeId) -> Vec<Prop> {
        self.0.props(id)
    }

    pub fn style(&self, id: NodeId) -> Option<Style> {
        self.0.style(id)
    }

    pub fn a11y(&self, id: NodeId) -> Option<A11yProps> {
        self.0.a11y(id)
    }

    pub fn test_id(&self, id: NodeId) -> Option<String> {
        self.0.test_id(id)
    }

    pub fn parent(&self, id: NodeId) -> Option<NodeId> {
        self.0.parent(id)
    }

    pub fn children(&self, id: NodeId) -> Vec<NodeId> {
        self.0.children(id)
    }

    pub fn frame(&self, id: NodeId) -> Option<Rect> {
        self.0.frame(id)
    }

    pub fn visible_rect(&self, id: NodeId) -> Option<Rect> {
        self.0.visible_rect(id)
    }

    pub fn window_of(&self, id: NodeId) -> Option<NodeId> {
        self.0.window_of(id)
    }

    pub fn metrics(&self) -> PlatformMetrics {
        self.0.metrics()
    }

    /// The toolkit the views show with, as the UI runs: what a view picks
    /// a platform's own strings or behaviour by, where `platform!` can't
    /// (a plug-in, built once for GTK's library and Qt's).
    pub fn toolkit(&self) -> crate::backend::Toolkit {
        self.0.toolkit()
    }

    // ------------------------------------------------- focus and scrolling

    pub fn focus(&self, id: NodeId) {
        self.0.focus(id);
    }

    pub fn focused(&self, window: NodeId) -> Option<NodeId> {
        self.0.focused(window)
    }

    pub fn set_tab_index(&self, id: NodeId, index: Option<u32>) {
        self.0.set_tab_index(id, index);
    }

    pub fn select_text(&self, id: NodeId, range: std::ops::Range<usize>) {
        self.0.select_text(id, range);
    }

    pub fn present(&self, id: NodeId) {
        self.0.present(id);
    }

    pub fn scroll_to(&self, id: NodeId, offset: Point) {
        self.0.scroll_to(id, offset);
    }

    pub fn scroll_into_view(&self, id: NodeId) {
        self.0.scroll_into_view(id);
    }

    pub(crate) fn scroll_to_row(&self, id: NodeId, row: RowKey) {
        self.0.scroll_to_row(id, row);
    }

    pub(crate) fn splice_rows(&self, id: NodeId, at: usize, remove: usize, insert: Vec<RowKey>) {
        self.0.splice_rows(id, at, remove, insert);
    }

    // ------------------------------------------------------- watching size

    pub(crate) fn measured_size(&self, id: Option<NodeId>) -> Size {
        self.0.measured_size(id)
    }

    /// Keeps `size` up to date with the size of the node `target` gives,
    /// after each layout, until [`Ui::unobserve_size`].
    pub(crate) fn observe_size(
        &self,
        target: Box<dyn Fn() -> Option<NodeId>>,
        size: mitsuami_reactive::Signal<Size>,
    ) -> u64 {
        self.0.observe_size(target, size)
    }

    pub(crate) fn unobserve_size(&self, id: u64) {
        self.0.unobserve_size(id);
    }

    // -------------------------------------------------------------- menus

    /// Installs the app's menus, replacing the ones installed before.
    /// Their reactive parts (titles, enabled and checked states, which
    /// items there are) are sent to the platform again when they change,
    /// for as long as the current scope lives.
    pub fn set_menu(&self, menu: MenuBar) {
        self.0.set_menu(menu);
    }

    /// Installs a window's own menus, shown with the app's, until the
    /// current scope ends. A [`MenuBar`] in the window's content does this.
    pub fn set_window_menu(&self, window: NodeId, menu: MenuBar) {
        self.0.set_window_menu(window, menu);
    }

    /// Shows the app's icon in the platform's tray until the current scope
    /// ends, replacing the one shown before, as the core's `set_tray` says.
    pub fn set_tray(&self, tray: TrayIcon) {
        self.0.set_tray(tray);
    }

    // -------------------------------------------------------------- tasks

    /// Runs `future` on the UI thread, polled from the core's `tick`. Unlike
    /// the free [`spawn_local`](crate::task::spawn_local), it is not tied to
    /// a reactive scope; cancel it with the returned handle.
    pub fn spawn_local(&self, future: impl Future<Output = ()> + 'static) -> TaskHandle {
        self.0.spawn(Box::pin(future), None)
    }

    pub(crate) fn spawn_in(
        &self,
        future: impl Future<Output = ()> + 'static,
        owner: Option<mitsuami_reactive::Owner>,
    ) -> TaskHandle {
        self.0.spawn(Box::pin(future), owner)
    }

    /// A future that completes after `duration` on this `Ui`'s clock.
    pub fn sleep(&self, duration: Duration) -> Sleep {
        self.0.sleep_until(self.0.now().saturating_add(duration))
    }

    /// The time on this `Ui`'s clock, from an arbitrary start: what
    /// [`sleep_until`](Self::sleep_until) takes.
    pub fn now(&self) -> Duration {
        self.0.now()
    }

    #[doc(hidden)]
    pub fn delays_spinners(&self) -> bool {
        self.0.delays_spinners()
    }

    /// A future that completes once this `Ui`'s clock reaches `deadline`
    /// (see [`now`](Self::now)): a schedule that doesn't drift, as each
    /// wait doesn't start late with the wake that ended the last.
    pub fn sleep_until(&self, deadline: Duration) -> Sleep {
        self.0.sleep_until(deadline)
    }

    pub(crate) fn cancel_task(&self, task: u64) {
        self.0.cancel_task(task);
    }

    pub(crate) fn add_timer(&self, deadline: Duration, waker: std::task::Waker) -> u64 {
        self.0.add_timer(deadline, waker)
    }

    pub(crate) fn remove_timer(&self, deadline: Duration, timer: u64) {
        self.0.remove_timer(deadline, timer);
    }

    // ----------------------------------------------------------- services

    /// The clipboard's text, if it holds text.
    pub fn clipboard_text(&self) -> impl Future<Output = Option<String>> + use<> {
        self.0.clipboard_text()
    }

    /// Puts text on the clipboard right away; await to learn whether it worked.
    pub fn set_clipboard_text(&self, text: &str) -> impl Future<Output = Result<(), ServiceError>> + use<> {
        self.0.set_clipboard_text(text)
    }

    /// Shows an alert, on `parent`'s window or the active one; resolves to
    /// the chosen button's index.
    pub fn alert(&self, parent: Option<NodeId>, alert: Alert) -> impl Future<Output = usize> + use<> {
        self.0.alert(parent, alert)
    }

    pub fn open_file(
        &self,
        parent: Option<NodeId>,
        request: OpenFile,
    ) -> impl Future<Output = Option<Vec<std::path::PathBuf>>> + use<> {
        self.0.open_file(parent, request)
    }

    pub fn save_file(
        &self,
        parent: Option<NodeId>,
        request: SaveFile,
    ) -> impl Future<Output = Option<std::path::PathBuf>> + use<> {
        self.0.save_file(parent, request)
    }

    /// Moves files and folders to the trash; see [`Services::trash`](crate::services::Services::trash).
    pub fn trash(
        &self,
        parent: Option<NodeId>,
        paths: Vec<std::path::PathBuf>,
    ) -> impl Future<Output = Result<(), ServiceError>> + use<> {
        self.0.trash(parent, paths)
    }

    /// Opens a file, folder or URL in another app; see
    /// [`Services::launch`](crate::services::Services::launch).
    pub fn launch(
        &self,
        parent: Option<NodeId>,
        target: Launch,
    ) -> impl Future<Output = Result<(), ServiceError>> + use<> {
        self.0.launch(parent, target)
    }

    /// Shows a notification; see [`Services::notify`](crate::services::Services::notify).
    pub fn notify(&self, notification: Notification) -> impl Future<Output = Result<(), ServiceError>> + use<> {
        self.0.notify(notification)
    }

    pub fn withdraw_notification(&self, id: &str) {
        self.0.withdraw_notification(id);
    }

    /// Runs `handler` with a notification's id when the user clicks it,
    /// until the current scope ends.
    pub fn on_notification_activated(&self, handler: impl Fn(&str) + 'static) {
        self.0.on_notification_activated(Rc::new(handler));
    }

    /// Runs `handler` in a single-instance app each time it's launched
    /// again, until the current scope ends.
    pub fn on_reopen(&self, handler: impl Fn(&Reopen) + 'static) {
        self.0.on_reopen(Rc::new(handler));
    }

    /// Whether the tray icon is showing right now.
    pub fn tray_shown(&self) -> mitsuami_reactive::Signal<bool> {
        self.0.tray_shown()
    }

    /// Ends the app once this turn is done, windows open or not.
    pub fn quit(&self) {
        self.0.quit();
    }
}
