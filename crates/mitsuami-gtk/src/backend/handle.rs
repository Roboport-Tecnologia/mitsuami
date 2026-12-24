//! The shared handle: settling, windows, menus and test hooks.

use std::cell::RefCell;
use std::rc::{Rc, Weak};
use std::time::Duration;

use gtk::prelude::*;
use gtk::{glib, graphene, gsk};
use mitsuami_core::services::MenuBarData;
use mitsuami_core::{ActionError, Command, NativeAppInfo, NativeIcon, NodeId, Point, Rect, Size, UiEvent};

use crate::host::Host;

use super::window::{requested, resize};
use super::{GtkHandle, State, WeakGtkHandle, Widget, pump_until};

impl WeakGtkHandle {
    pub(crate) fn upgrade(&self) -> Option<GtkHandle> {
        Some(GtkHandle { state: self.state.upgrade()? })
    }
}

impl GtkHandle {
    pub fn command_log(&self) -> Vec<Command> {
        self.state.borrow().log.clone()
    }

    pub fn take_command_log(&self) -> Vec<Command> {
        std::mem::take(&mut self.state.borrow_mut().log)
    }

    /// Number of live native nodes.
    pub fn node_count(&self) -> usize {
        self.state.borrow().nodes.len()
    }

    pub(crate) fn downgrade(&self) -> WeakGtkHandle {
        WeakGtkHandle { state: Rc::downgrade(&self.state) }
    }

    /// Called after every native event, so the run loop ticks.
    pub fn set_wake(&self, wake: impl Fn() + 'static) {
        self.state.borrow().events.set_wake(wake);
    }

    /// Resizes a window's content like the user would, no smaller than its
    /// minimum (GTK allocates no less), and waits until GTK has allocated
    /// it; the content host reports it as `WindowResized`.
    pub fn resize_window(&self, window: NodeId, size: Size) {
        let Some((gtk_window, host, _)) = self.window_parts(window) else { return };
        // The user can't resize it.
        if !gtk_window.is_resizable() {
            return;
        }
        let (min_width, min_height) = host.size_request();
        let size = Size::new(size.width.max(requested(min_width)), size.height.max(requested(min_height)));
        let (extra_width, extra_height) = self.window_extra(window, size);
        let target = (size.width as i32, size.height as i32);
        // Right after another resize, a Wayland compositor's answer to that
        // one can come after this one is asked for, and GTK takes it: asked
        // for again, up to 2 s in all.
        for _ in 0..4 {
            resize(&gtk_window, size.width as i32 + extra_width, size.height as i32 + extra_height);
            let sized = || (WidgetExt::width(&host), WidgetExt::height(&host)) == target;
            if pump_until(Duration::from_millis(500), sized) {
                break;
            }
        }
    }

    /// Presents windows whose first layout has been applied. A launch's
    /// activation token goes to the first, and is dropped either way: the
    /// launch's handlers ran in the turn before.
    pub fn show_pending_windows(&self) {
        let (pending, mut token) = {
            let mut state = self.state.borrow_mut();
            (std::mem::take(&mut state.pending_show), state.activation_token.take())
        };
        for id in pending {
            if let Some(window) = self.gtk_window(id) {
                if let Some(token) = token.take() {
                    window.set_startup_id(&token);
                }
                window.present();
            }
        }
    }

    /// Keeps a launch's activation token for the next window presented.
    pub(crate) fn set_activation_token(&self, token: Option<String>) {
        self.state.borrow_mut().activation_token = token;
    }

    /// Lets list views that changed lay out now, rather than at the next
    /// frame: they bind rows (and place them) when allocated, and on a
    /// display nobody watches, frames stall. Each list's scrolled window is
    /// allocated again at its frame, as its host does; then the rows the
    /// list views report are delivered.
    fn layout_lists(&self) {
        let lists: Vec<(gtk::ScrolledWindow, Rect)> = {
            let state = self.state.borrow();
            if !state.lists_dirty.replace(false) {
                return;
            }
            let frames = state.frames.borrow();
            state
                .nodes
                .values()
                .filter_map(|n| match &n.widget {
                    Widget::List(list) if list.scrolled.is_mapped() => {
                        let frame = frames.get(list.scrolled.upcast_ref::<gtk::Widget>()).copied()?;
                        Some((list.scrolled.clone(), frame))
                    }
                    _ => None,
                })
                .collect()
        };
        for (scrolled, frame) in lists {
            // No smaller than its minimum, as its host allocates it.
            let (min_width, ..) = scrolled.measure(gtk::Orientation::Horizontal, -1);
            let width = (frame.width().round() as i32).max(min_width);
            let (min_height, ..) = scrolled.measure(gtk::Orientation::Vertical, width);
            let height = (frame.height().round() as i32).max(min_height);
            let transform = gsk::Transform::new().translate(&graphene::Point::new(frame.x(), frame.y()));
            scrolled.allocate(width, height, -1, Some(transform));
        }
        self.pump();
        // A row placed just now was scrolled to again: once more for it.
        let again = {
            let state = self.state.borrow();
            let mut again = false;
            for node in state.nodes.values() {
                if let Widget::List(list) = &node.widget {
                    again |= list.take_scrolled_again();
                }
            }
            if again {
                state.lists_dirty.set(true);
            }
            again
        };
        if again {
            self.layout_lists();
        }
    }

    /// Waits for the frame that applies widgets' new styles, after which
    /// they're measured again.
    fn wait_for_restyles(&self) {
        let restyles = self.state.borrow().restyles.clone();
        pump_until(Duration::from_secs(2), || restyles.get() == 0);
    }

    /// Waits for mapped windows to reach the size the app or their minimum
    /// asked for, which GTK allocates (and the host reports) at the next
    /// frame; a platform that gives another size is waited for no longer
    /// than a user's resize is.
    fn wait_for_resizes(&self) {
        let maximized: Vec<_> = self
            .state
            .borrow()
            .nodes
            .values()
            .filter_map(|n| match &n.widget {
                Widget::Window(parts) => Some((parts.maximized.clone(), parts.host.clone())),
                _ => None,
            })
            .collect();
        for (maximized, host) in maximized {
            maximized.wait_for_size(&host);
        }
        let ids: Vec<NodeId> = self.windows().into_iter().map(|(id, _)| id).collect();
        for (window, host, _) in ids.into_iter().filter_map(|id| self.window_parts(id)) {
            let Some(root) = host.window_root() else { continue };
            let Some(size) = root.resizing.get() else { continue };
            if !window.is_mapped() {
                continue;
            }
            let target = (size.width as i32, size.height as i32);
            pump_until(Duration::from_secs(2), || (WidgetExt::width(&host), WidgetExt::height(&host)) == target);
            root.resizing.set(None);
        }
    }

    /// Lets GPU surfaces whose frame changed take it now, rather than at
    /// the next frame, as lists do: each reports its new size when
    /// allocated, and the app draws at it.
    fn layout_surfaces(&self) {
        let surfaces: Vec<(gtk::DrawingArea, Rect)> = {
            let state = self.state.borrow();
            let frames = state.frames.borrow();
            state
                .nodes
                .values()
                .filter_map(|n| match &n.widget {
                    Widget::GpuSurface(surface) if surface.area.is_mapped() => {
                        let frame = frames.get(surface.area.upcast_ref::<gtk::Widget>()).copied()?;
                        let size = (frame.width().round() as i32, frame.height().round() as i32);
                        let allocated = (WidgetExt::width(&surface.area), WidgetExt::height(&surface.area));
                        (size != allocated).then(|| (surface.area.clone(), frame))
                    }
                    _ => None,
                })
                .collect()
        };
        for (area, frame) in surfaces {
            area.measure(gtk::Orientation::Horizontal, -1);
            let transform = gsk::Transform::new().translate(&graphene::Point::new(frame.x(), frame.y()));
            area.allocate(frame.width().round() as i32, frame.height().round() as i32, -1, Some(transform));
        }
        self.pump();
    }

    /// Lets header bars whose items changed place them now, rather than at
    /// the next frame, as lists do: each is allocated again where it is.
    fn layout_headers(&self) {
        let headers: Vec<adw::HeaderBar> = {
            let state = self.state.borrow();
            state
                .nodes
                .values()
                .filter_map(|n| match &n.widget {
                    Widget::Window(parts) if parts.header.is_mapped() && parts.header.should_layout() => {
                        Some(parts.header.clone())
                    }
                    _ => None,
                })
                .collect()
        };
        for header in headers {
            let Some(bounds) = header.parent().and_then(|p| header.compute_bounds(&p)) else { continue };
            // One GTK hasn't placed yet (just moved into a sidebar's
            // toolbar) gets its place at its first frame: allocated at no
            // size, its parts went to negative ones.
            if bounds.width() <= 0.0 || bounds.height() <= 0.0 {
                continue;
            }
            header.measure(gtk::Orientation::Horizontal, -1);
            let transform = gsk::Transform::new().translate(&graphene::Point::new(bounds.x(), bounds.y()));
            header.allocate(bounds.width().round() as i32, bounds.height().round() as i32, -1, Some(transform));
        }
        self.pump();
    }

    /// Lets tab views that switched pages, or got new ones, splits whose
    /// divider moved or whose panes changed, and text areas with new text
    /// (which follow their end as they're allocated), place them now,
    /// rather than at the next frame, as header bars do.
    fn layout_tabs(&self) {
        let views: Vec<gtk::Widget> = {
            let state = self.state.borrow();
            state
                .nodes
                .values()
                .filter_map(|n| match &n.widget {
                    Widget::Tabs(tabs) if tabs.root().is_mapped() && tabs.root().should_layout() => {
                        Some(tabs.root().clone())
                    }
                    Widget::Split(split) if split.paned.is_mapped() && split.paned.should_layout() => {
                        Some(split.paned.clone().upcast())
                    }
                    Widget::TextArea { scrolled, .. } if scrolled.is_mapped() && scrolled.should_layout() => {
                        Some(scrolled.clone().upcast())
                    }
                    _ => None,
                })
                .collect()
        };
        for view in views {
            let Some(bounds) = view.parent().and_then(|p| view.compute_bounds(&p)) else { continue };
            view.measure(gtk::Orientation::Horizontal, -1);
            let transform = gsk::Transform::new().translate(&graphene::Point::new(bounds.x(), bounds.y()));
            view.allocate(bounds.width().round() as i32, bounds.height().round() as i32, -1, Some(transform));
        }
        self.pump();
    }

    /// Waits for file icons being read, as a user would see them come: they
    /// finish on GIO's threads, then on the main context.
    fn wait_for_loads(&self) {
        let loads = self.state.borrow().loads.clone();
        pump_until(Duration::from_secs(5), || loads.get() == 0);
    }

    /// Dispatches whatever the GTK main context has ready, without waiting.
    pub fn pump(&self) {
        let context = glib::MainContext::default();
        while context.iteration(false) {}
    }

    /// Escape hatch: the native window of a window node.
    pub fn gtk_window(&self, id: NodeId) -> Option<gtk::Window> {
        self.window_parts(id).map(|(window, _, _)| window)
    }

    /// The actions of a window's primary menu, for tests: GTK has no getter
    /// for a widget's action groups.
    #[doc(hidden)]
    pub fn menu_actions(&self, window: NodeId) -> Option<gtk::gio::ActionGroup> {
        self.state.borrow().menus.actions(window)
    }

    /// Escape hatch: the native widget of any node (a window's content host).
    pub fn gtk_widget(&self, id: NodeId) -> Option<gtk::Widget> {
        self.state.borrow().nodes.get(&id).map(|n| n.widget.widget().clone())
    }

    fn window_parts(&self, id: NodeId) -> Option<(gtk::Window, Host, i32)> {
        match &self.state.borrow().nodes.get(&id)?.widget {
            Widget::Window(parts) => Some((parts.window.clone(), parts.host.clone(), parts.header_height)),
            _ => None,
        }
    }

    /// How much larger than a content of this size a window is.
    fn window_extra(&self, id: NodeId, content: Size) -> (i32, i32) {
        match self.state.borrow().nodes.get(&id).map(|n| &n.widget) {
            Some(Widget::Window(parts)) => parts.extra(content),
            _ => (0, 0),
        }
    }

    /// Every window, for services (menus, dialog parents).
    pub(crate) fn windows(&self) -> Vec<(NodeId, gtk::Window)> {
        let state = self.state.borrow();
        let mut windows: Vec<(NodeId, gtk::Window)> = state
            .nodes
            .iter()
            .filter_map(|(id, n)| match &n.widget {
                Widget::Window(parts) => Some((*id, parts.window.clone())),
                _ => None,
            })
            .collect();
        windows.sort_by_key(|(id, _)| *id);
        windows
    }

    /// The app's id, as `Core::set_app_info` gave it.
    pub(crate) fn app_id(&self) -> Option<String> {
        self.state.borrow().app_id.clone()
    }

    /// Whether the app was started on a host's loop, whose application
    /// is the app's.
    pub(crate) fn embedded(&self) -> bool {
        self.state.borrow().embedded
    }

    /// The window the app comes forward with: the one active last, as
    /// `GtkApplication` keeps them, or the first if none was.
    pub(crate) fn last_active_window(&self) -> Option<gtk::Window> {
        let last = self.state.borrow().last_active.get();
        let windows = self.windows();
        let found = windows.iter().find(|(id, _)| Some(*id) == last).or_else(|| windows.first());
        found.map(|(_, window)| window.clone())
    }

    /// Asks the app to close every window (the Quit command).
    pub(crate) fn request_quit(&self) {
        let events = self.state.borrow().events.clone();
        for (id, _) in self.windows() {
            events.emit(id, UiEvent::WindowCloseRequested);
        }
    }

    pub(crate) fn from_weak(state: &Weak<RefCell<State>>) -> Option<GtkHandle> {
        state.upgrade().map(|state| GtkHandle { state })
    }

    /// Takes the app's menus (`window` is `None`) or a window's own, and
    /// brings the primary menus showing them up to date.
    pub(crate) fn set_menu(&self, window: Option<NodeId>, menu: &MenuBarData, activate: Rc<dyn Fn(u32)>) {
        let mut state = self.state.borrow_mut();
        let State { nodes, menus, .. } = &mut *state;
        menus.set(window, menu, activate);
        for (id, node) in nodes.iter() {
            if let Widget::Window(parts) = &node.widget
                && window.is_none_or(|w| w == *id)
            {
                menus.show_in(*id, parts);
            }
        }
    }
}

impl mitsuami_core::TestHooks for GtkHandle {
    fn name(&self) -> &'static str {
        "gtk"
    }

    fn dragged_files(&self, node: NodeId) -> Option<Vec<std::path::PathBuf>> {
        let state = self.state.borrow();
        let host = state.nodes.get(&node)?;
        match &state.nodes.get(&host.parent?)?.widget {
            Widget::List(list) => list.dragged_files(host.row?),
            _ => None,
        }
    }

    /// GTK's own `pick` on the window's content, then the nearest widget
    /// up from what it picked that's a node's.
    fn hit(&self, window: NodeId, at: Point) -> Result<Option<NodeId>, ActionError> {
        let state = self.state.borrow();
        let content = state.nodes.get(&window).ok_or(ActionError::UnknownNode)?.widget.widget().clone();
        let mut picked = content.pick(at.x as f64, at.y as f64, gtk::PickFlags::DEFAULT);
        while let Some(widget) = picked {
            if let Some((id, _)) = state.nodes.iter().find(|(_, n)| *n.widget.widget() == widget) {
                return Ok(Some(*id));
            }
            if widget == content {
                break;
            }
            picked = widget.parent();
        }
        Ok(None)
    }

    fn resize_window(&self, window: NodeId, size: Size) {
        GtkHandle::resize_window(self, window, size);
    }

    /// As the close button does: GTK emits `close-request`.
    fn close_window(&self, window: NodeId) {
        if let Some((gtk_window, _, _)) = self.window_parts(window) {
            gtk_window.close();
        }
    }

    fn take_command_log(&self) -> Vec<Command> {
        GtkHandle::take_command_log(self)
    }

    fn node_count(&self) -> usize {
        GtkHandle::node_count(self)
    }

    fn app_info(&self, window: NodeId) -> NativeAppInfo {
        let icon = self
            .window_parts(window)
            .and_then(|(window, _, _)| window.icon_name())
            .or_else(gtk::Window::default_icon_name);
        NativeAppInfo {
            id: glib::prgname().map(Into::into),
            name: glib::application_name().map(Into::into),
            icon: icon.map(|name| NativeIcon::Named(name.into())),
        }
    }

    /// Windows are shown once laid out, and GTK delivers what it queued
    /// (allocations, scroll adjustments, focus).
    fn settle(&self) {
        self.show_pending_windows();
        self.pump();
        self.wait_for_loads();
        self.wait_for_restyles();
        self.layout_lists();
        self.layout_headers();
        self.layout_tabs();
        self.layout_surfaces();
        self.wait_for_resizes();
    }
}
