//! The update pipeline: dispatching events, committing, and the run-loop
//! turn.

use crate::a11y::{A11yAction, ActionError};
use crate::backend::{
    Backend, CaptureError, EventSink, Image, MeasureRequest, NativeState, PlatformMetrics, SyntheticInput, Toolkit,
};
use crate::geometry::Size;

use crate::command::{Command, EventValue, UiEvent};
use crate::widget::{NodeId, Prop, WidgetKind};

use std::cell::RefCell;
use std::rc::Rc;

use super::{Core, Fit, Inner};

impl Core {
    /// Drains native events and dispatches them to handlers. Handlers run in
    /// one reactive batch per event.
    pub fn process_events(&self) {
        crate::task::with_current(&self.ui(), || self.dispatch_events());
    }

    fn dispatch_events(&self) {
        loop {
            let chosen = {
                let inner = self.inner.borrow();
                let id = inner.menu_queue.borrow_mut().pop_front();
                id.and_then(|id| {
                    let mut bars = inner.menu_handlers.values().chain(std::iter::once(&inner.tray_handlers));
                    bars.find_map(|handlers| handlers.get(&id)).cloned()
                })
            };
            if let Some(handler) = chosen {
                mitsuami_reactive::batch(|| handler());
                continue;
            }
            let clicked = {
                let mut inner = self.inner.borrow_mut();
                let id = inner.notification_queue.pop_front();
                id.map(|id| (id, inner.notification_handlers.values().cloned().collect::<Vec<_>>()))
            };
            if let Some((id, handlers)) = clicked {
                mitsuami_reactive::batch(|| handlers.iter().for_each(|handler| handler(&id)));
                continue;
            }
            let reopened = {
                let mut inner = self.inner.borrow_mut();
                let reopen = inner.reopen_queue.pop_front();
                reopen.map(|reopen| (reopen, inner.reopen_handlers.values().cloned().collect::<Vec<_>>()))
            };
            if let Some((reopen, handlers)) = reopened {
                mitsuami_reactive::batch(|| handlers.iter().for_each(|handler| handler(&reopen)));
                continue;
            }
            let next = self.inner.borrow().events.pop();
            let Some((id, event)) = next else { break };
            let (handlers, drawn) = {
                let mut inner = self.inner.borrow_mut();
                inner.absorb(id, &event);
                let node = inner.nodes.get(&id);
                let drawn = node.and_then(|n| n.drawn().map(|c| (c.clone(), n.frame.size)));
                let mut handlers = node.map(|n| n.handlers.clone()).unwrap_or_default();
                if matches!(event, UiEvent::WindowActiveChanged(_)) {
                    for (surface, node) in &inner.nodes {
                        if node.kind == WidgetKind::GpuSurface && inner.window_of(*surface) == Some(id) {
                            handlers.extend(node.handlers.iter().cloned());
                        }
                    }
                }
                (handlers, drawn)
            };
            // A drawn widget decides what a pointer event means, with the
            // tree free to borrow.
            let meaning = match (&event, drawn) {
                (UiEvent::Pointer(pointer), Some((custom, size))) => custom.pointer(size, pointer),
                _ => None,
            };
            self.changed();
            for event in std::iter::once(event).chain(meaning.map(UiEvent::Custom)) {
                mitsuami_reactive::batch(|| {
                    for handler in &handlers {
                        handler(&event);
                    }
                });
            }
        }
    }

    /// Brings the native tree up to date: styles, structure, props, layout.
    pub fn commit(&self) {
        // App code run by a backend lent out (a menu built as a synthetic
        // key opens it) can't reach it: what it changed stays queued, and
        // goes with the next commit.
        if self.inner.borrow().lent {
            self.changed();
            return;
        }
        // Dialogs on windows that are going close first, while their
        // windows are still there; their replies only wake tasks.
        let gone = std::mem::take(&mut self.inner.borrow_mut().destroyed_windows);
        for window in gone {
            self.services.borrow_mut().window_destroyed(window);
        }
        let language = self.l10n.language();
        let mut inner = self.inner.borrow_mut();
        inner.commit_scheduled = false;
        if inner.language.as_ref() != Some(&language) {
            let rtl = crate::l10n::is_rtl(&language);
            inner.backend.set_locale(&language, rtl);
            inner.language = Some(language);
            if inner.rtl != rtl {
                inner.rtl = rtl;
                inner.styles_dirty = true;
            }
        }
        let refocus = std::mem::take(&mut inner.focus_dirty) || inner.styles_dirty || !inner.resync.is_empty();
        if inner.styles_dirty {
            inner.resolve_styles();
        }
        inner.resync_all();
        if refocus {
            inner.sync_focus_orders();
        }
        // Before focus: the focus goes into the window that comes forward.
        let mut presented = Vec::new();
        for id in std::mem::take(&mut inner.pending_present) {
            if let Some(window) = inner.window_of(id).filter(|w| !presented.contains(w)) {
                presented.push(window);
                inner.pending.push(Command::Present { window });
            }
        }
        for id in std::mem::take(&mut inner.pending_focus) {
            if inner.nodes.contains_key(&id) {
                inner.pending.push(Command::Focus { id });
            }
        }
        for (id, range) in std::mem::take(&mut inner.pending_selections) {
            let Some(node) = inner.nodes.get(&id) else { continue };
            // Graphemes of the text the field has now, in its `char`s.
            let text = crate::find_prop!(node.props, Value).unwrap_or_default();
            let range = crate::graphemes::chars_of(&text, range);
            inner.pending.push(Command::SelectText { id, range });
        }
        let batch = std::mem::take(&mut inner.pending);
        inner.created.clear();
        if !batch.is_empty() {
            inner.backend.apply(&batch);
        }
        inner.layout();
        let frames = std::mem::take(&mut inner.pending);
        if !frames.is_empty() {
            inner.backend.apply(&frames);
        }
    }

    /// Closes every window left, and ticks once so they go: what a run
    /// does when its loop is done, and an [`Embedded`](crate::Embedded)
    /// when it's dropped, so nothing of the app runs after it (a drawing,
    /// a row built).
    pub fn close_windows(&self) {
        for window in self.windows() {
            self.destroy(window);
        }
        self.tick();
    }

    /// Whether a [`tick`](Core::tick) now would do anything: events or
    /// menu choices waiting, tasks ready, a timer due, or a change to
    /// commit. A loop turned from outside asks, to tell whether something
    /// came.
    pub fn has_work(&self) -> bool {
        let queued = {
            let inner = self.inner.borrow();
            !inner.events.is_empty()
                || !inner.menu_queue.borrow().is_empty()
                || !inner.notification_queue.is_empty()
                || !inner.reopen_queue.is_empty()
                || inner.commit_scheduled
        };
        queued
            || self.executor.has_ready()
            || self.executor.has_remote()
            || self.time_to_next_timer().is_some_and(|d| d.is_zero())
    }

    /// One run-loop turn: dispatch events and commit, repeating while the
    /// commit itself produced new events (e.g. a window resize) or new sizes
    /// views watch, until idle. Backends call this from their run loop,
    /// before it goes to sleep.
    pub fn tick(&self) {
        const MAX_TURNS: usize = 64;
        // Views that change with their size can change it again. Past this,
        // sizes wait for the next turn, as browsers' `ResizeObserver` does,
        // so a view that never settles doesn't hold the run loop.
        const MAX_SIZE_REPORTS: usize = 8;
        let mut reports = 0;
        for turn in 0..MAX_TURNS {
            // Tasks other threads woke run on the first turn only; one they
            // wake again meanwhile waits for the next tick (`task.rs`).
            self.executor.run_ready(&self.ui(), turn == 0);
            self.process_events();
            self.commit();
            // Views change with their sizes before anything is shown.
            if reports < MAX_SIZE_REPORTS && self.report_sizes() {
                reports += 1;
                continue;
            }
            let idle = {
                let inner = self.inner.borrow();
                inner.events.is_empty()
                    && inner.menu_queue.borrow().is_empty()
                    && inner.notification_queue.is_empty()
                    && inner.reopen_queue.is_empty()
            };
            if idle && !self.executor.has_ready() {
                return;
            }
        }
    }

    /// Asks the backend to perform an accessibility action, then dispatches
    /// the events it produced.
    ///
    /// Custom widgets the backend can't act on get the event their shared
    /// definition gives the action (e.g. `Increment` → a new value).
    ///
    /// The backend is lent out as it acts, as for
    /// [`synthesize`](Core::synthesize): an action can run the app's code
    /// at once.
    pub fn perform(&self, id: NodeId, action: &A11yAction) -> Result<(), ActionError> {
        if self.inner.borrow().hides(id) {
            return Err(ActionError::NotShown);
        }
        let (result, hidden) = self.lend(|backend| {
            let result = backend.perform(id, action);
            let hidden = result == Err(ActionError::Unsupported) && backend.shown(id) == Some(false);
            (result, hidden)
        });
        let custom = self.inner.borrow().nodes.get(&id).and_then(|n| n.custom()).cloned();
        // The widget's definition runs with the tree free to borrow.
        let result = match (result, custom) {
            (Err(ActionError::Unsupported), Some(custom)) => match custom.action(action) {
                Some(event) => {
                    self.inner.borrow().events.emit(id, UiEvent::Custom(event));
                    Ok(())
                }
                None => Err(ActionError::Unsupported),
            },
            (result, _) => result,
        };
        self.process_events();
        // What a node the platform doesn't show refuses, it refuses for that.
        match result {
            Err(ActionError::Unsupported) if hidden => Err(ActionError::NotShown),
            result => result,
        }
    }

    /// Synthesizes raw input on a native control, then dispatches the events
    /// it produced.
    ///
    /// The backend runs with the tree free to borrow: real input is
    /// delivered at once on some platforms (Qt's keys, GTK's shortcuts),
    /// and a key can open a menu the app builds as it opens, reading and
    /// setting its node's props. The backend is lent out meanwhile, and a
    /// stand-in that has nothing to show takes its place.
    pub fn synthesize(&self, id: NodeId, input: &crate::backend::SyntheticInput) -> Result<(), ActionError> {
        if self.inner.borrow().hides(id) {
            return Err(ActionError::NotShown);
        }
        let result = self.lend(|backend| match backend.synthesize(id, input) {
            // What a node the platform doesn't show refuses, it refuses for that.
            Err(ActionError::Unsupported) if backend.shown(id) == Some(false) => Err(ActionError::NotShown),
            result => result,
        });
        self.process_events();
        result
    }

    /// Runs `f` with the backend taken out of the tree, a stand-in in its
    /// place.
    fn lend<R>(&self, f: impl FnOnce(&mut dyn Backend) -> R) -> R {
        let deferred: Deferred = Rc::default();
        let mut lent = {
            let mut inner = self.inner.borrow_mut();
            let stand_in = Lent {
                metrics: inner.metrics.clone(),
                toolkit: inner.backend.toolkit(),
                deferred: Rc::clone(&deferred),
            };
            inner.lent = true;
            Returned { core: self, backend: Some(std::mem::replace(&mut inner.backend, Box::new(stand_in))) }
        };
        let result = f(lent.backend.as_mut().expect("lent").as_mut());
        drop(lent);
        // What was asked of the stand-in, once what the app changed has
        // reached the backend: a capture shows the tree as it is now.
        let deferred = std::mem::take(&mut *deferred.borrow_mut());
        if !deferred.is_empty() {
            self.commit();
            for f in deferred {
                f(self.inner.borrow_mut().backend.as_mut());
            }
        }
        result
    }
}

/// What the stand-in was asked that only the backend can do, for when
/// it's back.
type Deferred = Rc<RefCell<Vec<Box<dyn FnOnce(&mut dyn Backend)>>>>;

/// Puts the lent backend back, even if its input panicked.
struct Returned<'a> {
    core: &'a Core,
    backend: Option<Box<dyn Backend>>,
}

impl Drop for Returned<'_> {
    fn drop(&mut self) {
        if let Some(backend) = self.backend.take() {
            let mut inner = self.core.inner.borrow_mut();
            inner.backend = backend;
            inner.lent = false;
        }
    }
}

/// The backend's place while it's lent out: what's asked of the tree
/// works, the native side's state isn't known (frames are the core's), and
/// what must reach it waits until it's back.
struct Lent {
    metrics: PlatformMetrics,
    toolkit: Option<Toolkit>,
    deferred: Deferred,
}

impl Lent {
    fn busy() -> ! {
        panic!("the backend is synthesizing input: nothing can reach it until that returns")
    }
}

impl Backend for Lent {
    fn init(&mut self, _events: EventSink) {}

    fn metrics(&self) -> PlatformMetrics {
        self.metrics.clone()
    }

    fn toolkit(&self) -> Option<Toolkit> {
        self.toolkit
    }

    // Commits wait for the backend (`Core::commit`): only a stray batch
    // comes here.
    fn apply(&mut self, batch: &[Command]) {
        let batch = batch.to_vec();
        self.deferred.borrow_mut().push(Box::new(move |backend| backend.apply(&batch)));
    }

    fn measure(&mut self, _id: NodeId, _request: MeasureRequest) -> Size {
        Lent::busy()
    }

    fn perform(&mut self, _id: NodeId, _action: &A11yAction) -> Result<(), ActionError> {
        Lent::busy()
    }

    fn synthesize(&mut self, _id: NodeId, _input: &SyntheticInput) -> Result<(), ActionError> {
        Lent::busy()
    }

    fn native_state(&self, _id: NodeId) -> Option<NativeState> {
        None
    }

    fn work_area(&self, _window: Option<NodeId>) -> Option<Size> {
        None
    }

    fn capture(&mut self, id: NodeId, reply: crate::services::Reply<Result<Image, CaptureError>>) {
        self.deferred.borrow_mut().push(Box::new(move |backend| backend.capture(id, reply)));
    }

    fn services(&self) -> Box<dyn crate::services::Services> {
        Lent::busy()
    }

    fn set_app_info(&mut self, info: &crate::app_info::AppInfo) {
        let info = info.clone();
        self.deferred.borrow_mut().push(Box::new(move |backend| backend.set_app_info(&info)));
    }

    fn locale(&self) -> std::rc::Rc<dyn crate::l10n::PlatformLocale> {
        Lent::busy()
    }

    fn set_locale(&mut self, _language: &crate::l10n::LanguageIdentifier, _right_to_left: bool) {
        Lent::busy()
    }
}

impl Inner {
    /// Updates core state from events the native side already reflects, so
    /// echoing the value back is a no-op.
    fn absorb(&mut self, id: NodeId, event: &UiEvent) {
        match event {
            UiEvent::Changed(value) => {
                let Some(node) = self.nodes.get_mut(&id) else { return };
                let prop = match (node.kind, value) {
                    (
                        WidgetKind::TextInput
                        | WidgetKind::PasswordInput
                        | WidgetKind::SearchInput
                        | WidgetKind::TextArea,
                        EventValue::Text(text),
                    ) => Prop::Value(text.clone()),
                    (WidgetKind::Checkbox | WidgetKind::Switch | WidgetKind::ToggleButton, EventValue::Bool(b)) => {
                        Prop::Checked(*b)
                    }
                    (WidgetKind::List | WidgetKind::Table | WidgetKind::Tree, EventValue::Rows(rows)) => {
                        Prop::Selected(rows.clone())
                    }
                    (WidgetKind::Table, EventValue::Sort(sort)) => Prop::Sort(Some(*sort)),
                    (
                        WidgetKind::Select
                        | WidgetKind::RadioGroup
                        | WidgetKind::Sidebar
                        | WidgetKind::Tabs
                        | WidgetKind::DocumentTabs,
                        EventValue::Index(index),
                    ) => Prop::SelectedIndex(Some(*index)),
                    (WidgetKind::Slider | WidgetKind::NumberInput, EventValue::Number(number)) => Prop::Number(*number),
                    (WidgetKind::ColorWell, EventValue::Color(color)) => Prop::ColorValue(*color),
                    // The divider the user dragged: the panes follow.
                    (WidgetKind::Split, EventValue::Number(number)) => {
                        self.styles_dirty = true;
                        Prop::Number(*number)
                    }
                    _ => return,
                };
                // A click takes a checkbox out of the mixed state, on every
                // platform.
                if node.kind == WidgetKind::Checkbox && crate::find_prop!(node.props, Mixed) == Some(true) {
                    node.props.retain(|p| !matches!(p, Prop::Mixed(_)));
                    node.props.push(Prop::Mixed(false));
                }
                // A tab view's page shown is in the Tab order.
                self.focus_dirty |= matches!(prop, Prop::SelectedIndex(_));
                // The user's choice can change the widget's size as the app's
                // can (`set_prop`), which won't see a change when it's echoed.
                if prop.affects_measure(node.kind)
                    && let Some(t) = node.taffy
                {
                    let _ = self.taffy.mark_dirty(t);
                }
                node.props.retain(|p| p.key() != prop.key());
                node.props.push(prop);
            }
            UiEvent::PointerLockEnded
            | UiEvent::KeyboardGrabEnded
            | UiEvent::FullScreenChanged(_)
            | UiEvent::MaximizedChanged(_)
            | UiEvent::FrameChanged(_)
            | UiEvent::SidebarShownChanged(_)
            | UiEvent::PopoverShownChanged(_) => {
                let Some(node) = self.nodes.get_mut(&id) else { return };
                let prop = match event {
                    UiEvent::PointerLockEnded => Prop::PointerLock(false),
                    UiEvent::KeyboardGrabEnded => Prop::KeyboardGrab(false),
                    UiEvent::FullScreenChanged(on) => Prop::FullScreen(*on),
                    UiEvent::MaximizedChanged(on) => Prop::Maximized(*on),
                    UiEvent::FrameChanged(frame) => Prop::Frame(*frame),
                    UiEvent::SidebarShownChanged(shown) => Prop::SidebarShown(*shown),
                    UiEvent::PopoverShownChanged(shown) => Prop::PopoverShown(*shown),
                    _ => unreachable!(),
                };
                node.props.retain(|p| p.key() != prop.key());
                node.props.push(prop);
            }
            // The platform shows the tab moved: its title goes with it, and
            // the chosen tab stays chosen wherever it is now.
            UiEvent::TabMoved { from, to } => {
                let Some(node) = self.nodes.get_mut(&id) else { return };
                let Some(mut titles) = crate::find_prop!(node.props, TabTitles) else { return };
                if *from >= titles.len() || *to >= titles.len() {
                    return;
                }
                let title = titles.remove(*from);
                titles.insert(*to, title);
                let chosen = crate::find_prop!(node.props, SelectedIndex)
                    .flatten()
                    .map(|i| crate::widget::moved_index(i, *from, *to));
                node.props.retain(|p| !matches!(p, Prop::TabTitles(_) | Prop::SelectedIndex(_)));
                node.props.push(Prop::TabTitles(titles));
                node.props.push(Prop::SelectedIndex(chosen));
            }
            UiEvent::FocusIn => {
                if let Some(window) = self.window_of(id) {
                    self.focused.insert(window, id);
                }
            }
            UiEvent::FocusOut => self.focused.retain(|_, focused| *focused != id),
            UiEvent::Scrolled(offset) => {
                if let Some(node) = self.nodes.get_mut(&id) {
                    node.scroll_offset = *offset;
                }
            }
            UiEvent::RowWidth(width) => {
                if let Some(node) = self.nodes.get_mut(&id) {
                    node.row_width = Some(*width);
                }
            }
            UiEvent::ViewportInsets(insets) => {
                if let Some(node) = self.nodes.get_mut(&id)
                    && node.viewport_insets != *insets
                {
                    node.viewport_insets = *insets;
                    // The style's padding takes them.
                    self.styles_dirty = true;
                }
            }
            UiEvent::ColumnWidths(widths) => {
                if let Some(node) = self.nodes.get_mut(&id) {
                    node.column_widths = Some(widths.clone());
                }
            }
            UiEvent::TreeIndent(indent) => {
                if let Some(node) = self.nodes.get_mut(&id) {
                    node.tree_indent = *indent;
                }
            }
            // The platform shows the row open or closed already; its
            // children come with the rows the tree sends next.
            UiEvent::RowExpanded(row, open) => {
                if let Some(node) = self.nodes.get_mut(&id)
                    && let Some(Prop::TreeRows(rows)) = node.props.iter_mut().find(|p| matches!(p, Prop::TreeRows(_)))
                    && let Some(tree_row) = rows.iter_mut().find(|r| r.row == *row)
                {
                    tree_row.expanded = *open;
                }
            }
            UiEvent::RowHeight(row, height) => {
                if let Some(node) = self.nodes.get_mut(&id) {
                    node.row_heights.insert(*row, *height);
                }
            }
            UiEvent::RowHidden(row) => {
                if let Some(node) = self.nodes.get_mut(&id) {
                    node.row_heights.remove(row);
                }
            }
            UiEvent::WindowResized(size) => {
                if let Some(node) = self.nodes.get_mut(&id) {
                    // A following window's height is one the core asked for
                    // (grown to the minimum, as platforms grow it), or the
                    // user's, which ends following if it's to end.
                    if let Fit::Follow { until_resized } = node.fit
                        && !node.in_full_screen()
                        && !node.heights.is_empty()
                    {
                        let min = crate::find_prop!(node.props, MinSize).map_or(0.0, |m| m.height);
                        match node.heights.iter().rposition(|h| (h.max(min) - size.height).abs() < 1.0) {
                            Some(reported) => drop(node.heights.drain(..reported)),
                            None if until_resized => {
                                node.fit = Fit::None;
                                node.heights.clear();
                            }
                            None => {}
                        }
                    }
                    node.window_size = *size;
                    self.styles_dirty = true;
                }
            }
            UiEvent::Remeasure => {
                if let Some(t) = self.nodes.get(&id).and_then(|n| n.taffy) {
                    let _ = self.taffy.mark_dirty(t);
                }
            }
            UiEvent::MetricsChanged => {
                self.metrics = self.backend.metrics();
                self.styles_dirty = true;
                for node in self.nodes.values_mut() {
                    node.drawn_at = None;
                    if let Some(t) = node.taffy {
                        let _ = self.taffy.mark_dirty(t);
                    }
                }
            }
            _ => {}
        }
    }
}
