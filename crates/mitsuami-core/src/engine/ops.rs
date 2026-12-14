//! The core as what carries out a [`Ui`]'s operations, and the way back
//! from a host's `Ui` to its core.

use std::any::Any;
use std::rc::Rc;
use std::time::Duration;

use mitsuami_model::ui::{Answer, Handler, LocalFuture};

use crate::a11y::A11yProps;
use crate::backend::PlatformMetrics;
use crate::command::UiEvent;
use crate::geometry::{Point, Rect, Size, WindowSize};
use crate::services::{Alert, Launch, MenuBar, Notification, OpenFile, Reopen, SaveFile, ServiceError, TrayIcon};
use crate::style::Style;
use crate::task::{Sleep, TaskHandle};
use crate::widget::{NodeId, Prop, RowKey, WidgetKind};

use super::{Core, Operations, Ui};

impl Operations for Core {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn create(&self, kind: WidgetKind, props: Vec<Prop>) -> NodeId {
        Core::create(self, kind, props)
    }

    fn create_window(&self, title: String, size: WindowSize) -> NodeId {
        Core::create_window(self, title, size)
    }

    fn set_prop(&self, id: NodeId, prop: Prop) {
        Core::set_prop(self, id, prop);
    }

    fn set_style(&self, id: NodeId, style: Style) {
        Core::set_style(self, id, style);
    }

    fn set_a11y(&self, id: NodeId, a11y: A11yProps) {
        Core::set_a11y(self, id, a11y);
    }

    fn set_test_id(&self, id: NodeId, test_id: String) {
        Core::set_test_id(self, id, test_id);
    }

    fn add_handler(&self, id: NodeId, handler: Handler) {
        Core::add_handler(self, id, handler);
    }

    fn emit(&self, id: NodeId, event: UiEvent) {
        Core::events(self).emit(id, event);
    }

    fn insert_child(&self, parent: NodeId, child: NodeId, index: Option<usize>) {
        Core::insert_child(self, parent, child, index);
    }

    fn append_child(&self, parent: NodeId, child: NodeId) {
        Core::append_child(self, parent, child);
    }

    fn set_children(&self, parent: NodeId, children: Vec<NodeId>) {
        Core::set_children(self, parent, children);
    }

    fn destroy(&self, id: NodeId) {
        Core::destroy(self, id);
    }

    fn exists(&self, id: NodeId) -> bool {
        Core::exists(self, id)
    }

    fn kind(&self, id: NodeId) -> Option<WidgetKind> {
        Core::kind(self, id)
    }

    fn props(&self, id: NodeId) -> Vec<Prop> {
        Core::props(self, id)
    }

    fn style(&self, id: NodeId) -> Option<Style> {
        Core::style(self, id)
    }

    fn a11y(&self, id: NodeId) -> Option<A11yProps> {
        Core::a11y(self, id)
    }

    fn test_id(&self, id: NodeId) -> Option<String> {
        Core::test_id(self, id)
    }

    fn parent(&self, id: NodeId) -> Option<NodeId> {
        Core::parent(self, id)
    }

    fn children(&self, id: NodeId) -> Vec<NodeId> {
        Core::children(self, id)
    }

    fn frame(&self, id: NodeId) -> Option<Rect> {
        Core::frame(self, id)
    }

    fn visible_rect(&self, id: NodeId) -> Option<Rect> {
        Core::visible_rect(self, id)
    }

    fn window_of(&self, id: NodeId) -> Option<NodeId> {
        Core::window_of(self, id)
    }

    fn metrics(&self) -> PlatformMetrics {
        Core::metrics(self)
    }

    fn toolkit(&self) -> crate::backend::Toolkit {
        Core::toolkit(self)
    }

    fn focus(&self, id: NodeId) {
        Core::focus(self, id);
    }

    fn focused(&self, window: NodeId) -> Option<NodeId> {
        Core::focused(self, window)
    }

    fn set_tab_index(&self, id: NodeId, index: Option<u32>) {
        Core::set_tab_index(self, id, index);
    }

    fn select_text(&self, id: NodeId, range: std::ops::Range<usize>) {
        Core::select_text(self, id, range);
    }

    fn present(&self, id: NodeId) {
        Core::present(self, id);
    }

    fn scroll_to(&self, id: NodeId, offset: Point) {
        Core::scroll_to(self, id, offset);
    }

    fn scroll_into_view(&self, id: NodeId) {
        Core::scroll_into_view(self, id);
    }

    fn scroll_to_row(&self, id: NodeId, row: RowKey) {
        Core::scroll_to_row(self, id, row);
    }

    fn splice_rows(&self, id: NodeId, at: usize, remove: usize, insert: Vec<RowKey>) {
        Core::splice_rows(self, id, at, remove, insert);
    }

    fn measured_size(&self, id: Option<NodeId>) -> Size {
        Core::measured_size(self, id)
    }

    fn observe_size(&self, target: Box<dyn Fn() -> Option<NodeId>>, size: mitsuami_reactive::Signal<Size>) -> u64 {
        Core::observe_size(self, target, size)
    }

    fn unobserve_size(&self, id: u64) {
        Core::unobserve_size(self, id);
    }

    fn set_menu(&self, menu: MenuBar) {
        Core::set_menu(self, menu);
    }

    fn set_window_menu(&self, window: NodeId, menu: MenuBar) {
        Core::set_window_menu(self, window, menu);
    }

    fn set_tray(&self, tray: TrayIcon) {
        Core::set_tray(self, tray);
    }

    fn spawn(&self, future: LocalFuture, owner: Option<mitsuami_reactive::Owner>) -> TaskHandle {
        Core::spawn_in(self, future, owner)
    }

    fn now(&self) -> Duration {
        Core::now(self)
    }

    fn sleep_until(&self, deadline: Duration) -> Sleep {
        Core::sleep_until(self, deadline)
    }

    fn cancel_task(&self, task: u64) {
        self.executor.cancel(task);
    }

    fn add_timer(&self, deadline: Duration, waker: std::task::Waker) -> u64 {
        self.executor.add_timer(deadline, waker)
    }

    fn remove_timer(&self, deadline: Duration, timer: u64) {
        self.executor.remove_timer(deadline, timer);
    }

    fn clipboard_text(&self) -> Answer<Option<String>> {
        Box::pin(Core::clipboard_text(self))
    }

    fn set_clipboard_text(&self, text: &str) -> Answer<Result<(), ServiceError>> {
        Box::pin(Core::set_clipboard_text(self, text))
    }

    fn alert(&self, parent: Option<NodeId>, alert: Alert) -> Answer<usize> {
        Box::pin(Core::alert(self, parent, alert))
    }

    fn open_file(&self, parent: Option<NodeId>, request: OpenFile) -> Answer<Option<Vec<std::path::PathBuf>>> {
        Box::pin(Core::open_file(self, parent, request))
    }

    fn save_file(&self, parent: Option<NodeId>, request: SaveFile) -> Answer<Option<std::path::PathBuf>> {
        Box::pin(Core::save_file(self, parent, request))
    }

    fn trash(&self, parent: Option<NodeId>, paths: Vec<std::path::PathBuf>) -> Answer<Result<(), ServiceError>> {
        Box::pin(Core::trash(self, parent, paths))
    }

    fn launch(&self, parent: Option<NodeId>, target: Launch) -> Answer<Result<(), ServiceError>> {
        Box::pin(Core::launch(self, parent, target))
    }

    fn notify(&self, notification: Notification) -> Answer<Result<(), ServiceError>> {
        Box::pin(Core::notify(self, notification))
    }

    fn withdraw_notification(&self, id: &str) {
        Core::withdraw_notification(self, id);
    }

    fn on_notification_activated(&self, handler: Rc<dyn Fn(&str)>) {
        Core::on_notification_activated(self, move |id| handler(id));
    }

    fn on_reopen(&self, handler: Rc<dyn Fn(&Reopen)>) {
        Core::on_reopen(self, move |reopen| handler(reopen));
    }

    fn tray_shown(&self) -> mitsuami_reactive::Signal<bool> {
        Core::tray_shown(self)
    }

    fn quit(&self) {
        Core::quit(self);
    }
}

/// The core behind a host's [`Ui`]: what runs it and tests it.
pub trait UiCore {
    /// The core. Panics on a `Ui` that isn't one (a plug-in's).
    fn core(&self) -> &Core;
}

impl UiCore for Ui {
    fn core(&self) -> &Core {
        self.host::<Core>().expect("mitsuami: this runs on the core only, and this Ui is a plug-in's")
    }
}
