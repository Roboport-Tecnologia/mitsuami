//! A [`Ui`] whose operations are the C API's calls: what a plug-in's views
//! are built on. It has no tree of its own: the host's core is the tree.
//!
//! What the calls can't carry yet is a gap: said through the debug
//! messenger, as a C app's mistakes are, kept for [`Calls::gaps`], and the
//! operation does nothing (DESIGN.md §14, "What differs on the calls").

use std::any::Any;
use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::{CString, c_void};
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::time::Duration;

use mitsuami_model::a11y::A11yProps;
use mitsuami_model::backend::{FontSizes, PlatformMetrics, Toolkit};
use mitsuami_model::command::{EventValue, UiEvent};
use mitsuami_model::draw::Color;
use mitsuami_model::geometry::{Insets, Point, Rect, Size, WindowSize};
use mitsuami_model::input::{KeyCode, Modifiers, MouseButton, ScrollDelta, SurfaceInput};
use mitsuami_model::services::{
    Alert, Launch, MenuBar, Notification, OpenFile, Reopen, Reply, SaveFile, ServiceError, TrayIcon, reply_future,
};
use mitsuami_model::style::Style;
use mitsuami_model::surface::SurfaceSize;
use mitsuami_model::task::{Executor, Sleep, TaskHandle};
use mitsuami_model::ui::{Answer, Handler, LocalFuture, Operations, Ui};
use mitsuami_model::units::SpacingScale;
use mitsuami_model::widget::{NodeId, Prop, RowKey, WidgetKind};
use mitsuami_sys as sys;

use crate::table::{self, Carried};

/// The calls' side of the seam: a plug-in's `Ui`.
pub struct Calls {
    api: &'static sys::Api,
    instance: sys::MimiInstance,
    me: Weak<Calls>,
    executor: Executor,
    /// What this side set, which the C API reads back only in part: a
    /// style changed in place (`update_style`) starts from it.
    styles: RefCell<HashMap<NodeId, Style>>,
    a11y: RefCell<HashMap<NodeId, A11yProps>>,
    props: RefCell<HashMap<NodeId, Vec<Prop>>>,
    test_ids: RefCell<HashMap<NodeId, String>>,
    gaps: RefCell<Vec<String>>,
    /// Each node's handlers, for the events a composed widget sends its
    /// own (`emit`), which never cross the C API.
    handlers: RefCell<HashMap<NodeId, Vec<Handler>>>,
    emitted: RefCell<Vec<(NodeId, UiEvent)>>,
    /// Sizes watched (`use_size`, `use_viewport`), the nodes that report
    /// theirs, and the last each reported.
    observers: RefCell<HashMap<u64, Observer>>,
    next_observer: std::cell::Cell<u64>,
    reporting: RefCell<std::collections::HashSet<NodeId>>,
    sizes: RefCell<HashMap<NodeId, Size>>,
    /// GPU surfaces, which hear their window go active and inactive, as on
    /// the core, and the windows listened to for them.
    surfaces: RefCell<Vec<NodeId>>,
    surfaces_waiting: RefCell<Vec<NodeId>>,
    windows_heard: RefCell<std::collections::HashSet<NodeId>>,
    /// Lists: each one's rows, the row the library is building, and each
    /// row node's list and key, so the model's `List` mounts into the
    /// library's rows and hears them go.
    rows: RefCell<HashMap<NodeId, Vec<RowKey>>>,
    building: RefCell<Option<(RowKey, NodeId)>>,
    row_nodes: RefCell<HashMap<NodeId, (NodeId, RowKey)>>,
    /// Tables: each cell node's table, key and column; the cells the model
    /// made before the library built theirs; how many of a row's cells live.
    cell_nodes: RefCell<HashMap<NodeId, (NodeId, RowKey, usize)>>,
    cell_hosts: RefCell<HashMap<(NodeId, RowKey, usize), NodeId>>,
    live_cells: RefCell<HashMap<(NodeId, RowKey), usize>>,
    building_cells: RefCell<Option<BuildingCells>>,
    /// A turn is posted and not yet run: posts in between are one turn.
    posted: std::cell::Cell<bool>,
    /// The same for wakes from other threads, which share it.
    wake_posted: Arc<std::sync::atomic::AtomicBool>,
    /// The kinds of prop a gap was said for, so each is formatted once.
    gapped: RefCell<std::collections::HashSet<std::mem::Discriminant<Prop>>>,
    /// Each list's row node by key, and each table's cell node by key and
    /// column: what `build` and `build_cell` look up as rows are built.
    row_of_key: RefCell<HashMap<(NodeId, RowKey), NodeId>>,
    cell_of_key: RefCell<HashMap<(NodeId, RowKey, usize), NodeId>>,
    /// The deadline the one armed C timer fires for, if one is.
    armed: std::cell::Cell<Option<Duration>>,
    /// Menus built as they open, by node and C menu target.
    menus_on_open: RefCell<HashMap<(NodeId, sys::MimiMenuTarget), mitsuami_model::services::MenuOnOpen>>,
}

/// A size a view watches: the node its target gives now, and the signal.
struct Observer {
    target: Rc<dyn Fn() -> Option<NodeId>>,
    size: mitsuami_reactive::Signal<Size>,
    node: Option<NodeId>,
}

/// The row whose cells the library is building: its table, its key and
/// the cell nodes built so far, by column.
type BuildingCells = (NodeId, RowKey, HashMap<usize, NodeId>);

/// A node's one C listener: it decodes each event once and hands it to
/// every handler the node has on this side (`Calls::handlers`).
struct Listener {
    calls: Weak<Calls>,
    id: NodeId,
}

impl Calls {
    /// The `Ui` over `api`'s calls into `instance`, whose run has started:
    /// one per instance, made by the first call and given again by the
    /// others while it lives.
    pub fn start(api: &'static sys::Api, instance: sys::MimiInstance) -> Ui {
        thread_local! {
            static STARTED: RefCell<HashMap<u64, Weak<Calls>>> = RefCell::default();
        }
        if let Some(calls) = STARTED.with(|s| s.borrow().get(&instance.0).and_then(Weak::upgrade)) {
            return Ui::from_operations(calls);
        }
        let ui = Calls::make(api, instance);
        let calls = ui.host::<Calls>().expect("just made").me.clone();
        STARTED.with(|s| {
            let mut started = s.borrow_mut();
            started.retain(|_, c| c.strong_count() > 0);
            started.insert(instance.0, calls);
        });
        ui
    }

    fn make(api: &'static sys::Api, instance: sys::MimiInstance) -> Ui {
        let calls = Rc::new_cyclic(|me| Calls {
            api,
            instance,
            me: me.clone(),
            executor: Executor::default(),
            styles: RefCell::default(),
            a11y: RefCell::default(),
            props: RefCell::default(),
            test_ids: RefCell::default(),
            gaps: RefCell::default(),
            handlers: RefCell::default(),
            emitted: RefCell::default(),
            observers: RefCell::default(),
            next_observer: std::cell::Cell::new(1),
            reporting: RefCell::default(),
            sizes: RefCell::default(),
            surfaces: RefCell::default(),
            surfaces_waiting: RefCell::default(),
            windows_heard: RefCell::default(),
            rows: RefCell::default(),
            building: RefCell::default(),
            row_nodes: RefCell::default(),
            menus_on_open: RefCell::default(),
            armed: std::cell::Cell::new(None),
            posted: std::cell::Cell::new(false),
            wake_posted: Arc::default(),
            gapped: RefCell::default(),
            row_of_key: RefCell::default(),
            cell_of_key: RefCell::default(),
            cell_nodes: RefCell::default(),
            cell_hosts: RefCell::default(),
            live_cells: RefCell::default(),
            building_cells: RefCell::default(),
        });
        // A task woken (by another thread too) is polled from a posted
        // callback, on the instance's thread.
        let post = api.mimiPostCallback;
        let raw = Weak::into_raw(Rc::downgrade(&calls)) as usize;
        let posted = calls.wake_posted.clone();
        calls.executor.set_wake_ui(Arc::new(move || {
            // One turn for any number of wakes before it runs.
            if !posted.swap(true, std::sync::atomic::Ordering::AcqRel) {
                unsafe { post(instance, Some(poll), raw as *mut c_void) };
            }
        }));
        Ui::from_operations(calls)
    }

    /// Gives node `id` the `userData` its C events carry, as a C caller
    /// makes nodes with one: what a plug-in's C functions promise for the
    /// nodes its views make.
    // The pointer is handed back in events, never read here.
    #[allow(clippy::not_unsafe_ptr_arg_deref)]
    pub fn set_user_data(&self, id: NodeId, user_data: *mut c_void) {
        self.ok(unsafe { (self.api.mimiSetNodeUserData)(node(id), user_data) });
    }

    /// What the calls couldn't carry, in the order it came up.
    pub fn gaps(&self) -> Vec<String> {
        self.gaps.borrow().clone()
    }

    fn ui(&self) -> Ui {
        Ui::from_operations(self.me.upgrade().expect("mitsuami: the plug-in's Ui is gone"))
    }

    /// Says a gap once.
    fn gap(&self, what: impl Into<String>) {
        let what = what.into();
        if self.gaps.borrow().contains(&what) {
            return;
        }
        let message = c(&format!("not on the C API yet: {what}"));
        let data = sys::MimiDebugMessengerCallbackData {
            r#type: sys::MIMI_TYPE_DEBUG_MESSENGER_CALLBACK_DATA,
            messageId: c"MIMI-calls-gap".as_ptr(),
            functionName: c"mitsuami-calls".as_ptr(),
            message: message.as_ptr(),
            result: sys::MIMI_ERROR_FEATURE_UNSUPPORTED,
            ..Default::default()
        };
        unsafe {
            (self.api.mimiSubmitDebugMessage)(self.instance, sys::MIMI_DEBUG_MESSAGE_SEVERITY_WARNING_BIT, &data)
        };
        self.gaps.borrow_mut().push(what);
    }

    /// A call's result: a failure is the library's to say, to the debug
    /// messenger, as for a C app's call.
    fn ok(&self, _result: sys::MimiResult) {}

    fn run_tasks(&self) {
        let ui = self.ui();
        let emitted = std::mem::take(&mut *self.emitted.borrow_mut());
        for (id, event) in emitted {
            let handlers = self.handlers.borrow().get(&id).cloned().unwrap_or_default();
            mitsuami_model::task::with_current(&ui, || {
                mitsuami_reactive::batch(|| handlers.iter().for_each(|h| h(&event)));
            });
        }
        self.executor.run_ready(&ui, true);
        self.watch_sizes();
        self.watch_windows();
        self.arm_timer();
    }

    /// Listens to each GPU surface's window, once the surface is in one:
    /// its going active or inactive goes to the surface's handlers too.
    fn watch_windows(&self) {
        // Only the surfaces not yet in a window: each turn would otherwise
        // walk every surface's parents through the calls.
        let waiting = std::mem::take(&mut *self.surfaces_waiting.borrow_mut());
        for surface in waiting {
            let Some(window) = self.window_of(surface) else {
                self.surfaces_waiting.borrow_mut().push(surface);
                continue;
            };
            if !self.windows_heard.borrow_mut().insert(window) {
                continue;
            }
            let me = self.me.clone();
            let forward: Handler = Rc::new(move |event: &UiEvent| {
                let Some(calls) = me.upgrade() else { return };
                if !matches!(event, UiEvent::WindowActiveChanged(_)) {
                    return;
                }
                let surfaces = calls.surfaces.borrow().clone();
                for surface in surfaces {
                    if calls.window_of(surface) == Some(window) {
                        let handlers = calls.handlers.borrow().get(&surface).cloned().unwrap_or_default();
                        handlers.iter().for_each(|h| h(event));
                    }
                }
            });
            self.add_handler(window, forward);
        }
    }

    /// Asks the C API for posted work: tasks, emitted events.
    fn post(&self) {
        if self.posted.replace(true) {
            return;
        }
        let raw = Weak::into_raw(self.me.clone()) as *mut c_void;
        if unsafe { (self.api.mimiPostCallback)(self.instance, Some(poll_once), raw) } != sys::MIMI_SUCCESS {
            // Refused (the run ended): the handle is the calls' again.
            drop(unsafe { Weak::from_raw(raw as *const Calls) });
            self.posted.set(false);
        }
    }

    /// Points each watched size at the node its target gives now, which
    /// reports its size from then on.
    fn watch_sizes(&self) {
        // The targets are views' code: run with no borrow held, as they may
        // watch or stop watching a size themselves.
        let watched: Vec<_> = self.observers.borrow().iter().map(|(key, o)| (*key, o.target.clone(), o.node)).collect();
        let mut moved = Vec::new();
        for (key, target, node) in watched {
            let now = mitsuami_reactive::untrack(|| target());
            if now != node {
                moved.push((key, now));
            }
        }
        for (key, node) in moved {
            if let Some(id) = node
                && self.reporting.borrow_mut().insert(id)
            {
                self.add_handler(id, Rc::new(|_: &UiEvent| {}));
                self.ok(unsafe {
                    (self.api.mimiSetBoolProperty)(self::node(id), sys::MIMI_BOOL_PROPERTY_REPORTS_SIZE, sys::MIMI_TRUE)
                });
            }
            let size = node.map(|id| self.measured_size(Some(id)));
            let signal = self.observers.borrow_mut().get_mut(&key).map(|observer| {
                observer.node = node;
                observer.size
            });
            if let (Some(signal), Some(size)) = (signal, size) {
                self.set_sizes(vec![(signal, size)]);
            }
        }
    }

    /// A node that reports its size was laid out at `size`.
    fn resized(&self, id: NodeId, size: Size) {
        self.sizes.borrow_mut().insert(id, size);
        let signals: Vec<_> = self.observers.borrow().values().filter(|o| o.node == Some(id)).map(|o| o.size).collect();
        self.set_sizes(signals.into_iter().map(|s| (s, size)).collect());
    }

    /// Sets watched sizes, with no borrow held (an effect they run may
    /// watch another), only those that changed and still live, in the
    /// views' scope, as the core's layout does.
    fn set_sizes(&self, sizes: Vec<(mitsuami_reactive::Signal<Size>, Size)>) {
        let ui = self.ui();
        mitsuami_model::task::with_current(&ui, || {
            mitsuami_reactive::batch(|| {
                for (signal, size) in sizes {
                    if signal.is_alive() && signal.get_untracked() != size {
                        signal.set(size);
                    }
                }
            });
        });
    }

    /// Hands `event` to node `id`'s handlers, in its scope, then runs what
    /// they woke.
    fn dispatch(&self, id: NodeId, event: &UiEvent) {
        let handlers = self.handlers.borrow().get(&id).cloned().unwrap_or_default();
        let ui = self.ui();
        mitsuami_model::task::with_current(&ui, || {
            mitsuami_reactive::batch(|| handlers.iter().for_each(|h| h(event)));
        });
        self.run_tasks();
    }

    /// Hears node `id`, once: its `NODE_DESTROYED` clears what's kept
    /// about it, however it goes (with its parent, a row the library let
    /// go of).
    fn track(&self, id: NodeId) {
        if !self.handlers.borrow().contains_key(&id) {
            self.add_handler(id, Rc::new(|_: &UiEvent| {}));
        }
    }

    /// A node is gone: what's kept about it goes.
    fn forget(&self, id: NodeId) {
        self.styles.borrow_mut().remove(&id);
        self.a11y.borrow_mut().remove(&id);
        self.props.borrow_mut().remove(&id);
        self.test_ids.borrow_mut().remove(&id);
        {
            let mut menus = self.menus_on_open.borrow_mut();
            menus.remove(&(id, sys::MIMI_MENU_TARGET_CONTEXT_MENU));
            menus.remove(&(id, sys::MIMI_MENU_TARGET_BUTTON_MENU));
        }
        // A row the library let go of: its list hears it, in the next turn.
        let row = self.row_nodes.borrow_mut().remove(&id);
        if let Some((list, key)) = row {
            self.row_of_key.borrow_mut().remove(&(list, key));
            self.emitted.borrow_mut().push((list, UiEvent::RowHidden(key)));
            self.post();
        }
        // A table's cell the library let go of: its row goes with its last.
        let cell = self.cell_nodes.borrow_mut().remove(&id);
        if let Some((table, key, column)) = cell {
            self.cell_of_key.borrow_mut().remove(&(table, key, column));
            self.cell_hosts.borrow_mut().remove(&(table, key, column));
            let gone = {
                let mut live = self.live_cells.borrow_mut();
                let left = live.entry((table, key)).or_default();
                *left = left.saturating_sub(1);
                *left == 0
            };
            if gone {
                self.live_cells.borrow_mut().remove(&(table, key));
                self.emitted.borrow_mut().push((table, UiEvent::RowHidden(key)));
                self.post();
            }
        }
        self.rows.borrow_mut().remove(&id);
        self.surfaces.borrow_mut().retain(|s| *s != id);
        self.surfaces_waiting.borrow_mut().retain(|s| *s != id);
        self.windows_heard.borrow_mut().remove(&id);
        self.handlers.borrow_mut().remove(&id);
        self.reporting.borrow_mut().remove(&id);
        self.sizes.borrow_mut().remove(&id);
    }

    /// A one-shot C timer for the next deadline, which polls the tasks:
    /// one at a time, armed again only for an earlier deadline or once it
    /// has fired, so tasks waiting don't pile up timers with each event.
    fn arm_timer(&self) {
        let Some(deadline) = self.executor.next_deadline() else { return };
        if self.armed.get().is_some_and(|armed| armed <= deadline) {
            return;
        }
        let wait = deadline.saturating_sub(self.executor.now());
        let info = sys::MimiTimerCreateInfo {
            r#type: sys::MIMI_TYPE_TIMER_CREATE_INFO,
            intervalMilliseconds: u32::try_from(wait.as_millis()).unwrap_or(u32::MAX).max(1),
            ..Default::default()
        };
        let mut timer = sys::MimiTimer::NULL;
        if unsafe { (self.api.mimiCreateTimer)(self.instance, &info, &mut timer) } != sys::MIMI_SUCCESS {
            return;
        }
        // One fire: its listener destroys it, then frees this, so it never
        // fires with this gone, even with the Calls gone first.
        let data =
            Box::into_raw(Box::new(Fire { calls: self.me.clone(), destroy: self.api.mimiDestroyTimer, deadline }));
        if unsafe { (self.api.mimiSetTimerListener)(timer, Some(timer_fired), data as *mut c_void) }
            != sys::MIMI_SUCCESS
        {
            unsafe { (self.api.mimiDestroyTimer)(timer) };
            drop(unsafe { Box::from_raw(data) });
            return;
        }
        self.armed.set(Some(deadline));
    }
}

fn c(text: &str) -> CString {
    match CString::new(text) {
        Ok(text) => text,
        // A NUL can't reach C: it's dropped.
        Err(_) => CString::new(text.replace('\0', "")).unwrap_or_default(),
    }
}

fn node(id: NodeId) -> sys::MimiNode {
    sys::MimiNode(id.raw())
}

fn id(node: sys::MimiNode) -> NodeId {
    NodeId::from_raw(node.0)
}

fn flag(on: bool) -> sys::MimiBool32 {
    if on { sys::MIMI_TRUE } else { sys::MIMI_FALSE }
}

fn color_value(color: Color) -> sys::MimiColor {
    let semantic = |semantic| sys::MimiColor { semantic, r: 0, g: 0, b: 0, a: 0 };
    match color {
        Color::Rgba(r, g, b, a) => sys::MimiColor { semantic: sys::MIMI_SEMANTIC_COLOR_NONE, r, g, b, a },
        Color::Label => semantic(sys::MIMI_SEMANTIC_COLOR_LABEL),
        Color::SecondaryLabel => semantic(sys::MIMI_SEMANTIC_COLOR_SECONDARY_LABEL),
        Color::Placeholder => semantic(sys::MIMI_SEMANTIC_COLOR_PLACEHOLDER),
        Color::Accent => semantic(sys::MIMI_SEMANTIC_COLOR_ACCENT),
        Color::OnAccent => semantic(sys::MIMI_SEMANTIC_COLOR_ON_ACCENT),
        Color::Separator => semantic(sys::MIMI_SEMANTIC_COLOR_SEPARATOR),
        Color::ControlBackground => semantic(sys::MIMI_SEMANTIC_COLOR_CONTROL_BACKGROUND),
        Color::WindowBackground => semantic(sys::MIMI_SEMANTIC_COLOR_WINDOW_BACKGROUND),
        Color::Error => semantic(sys::MIMI_SEMANTIC_COLOR_ERROR),
        Color::Warning => semantic(sys::MIMI_SEMANTIC_COLOR_WARNING),
        Color::Success => semantic(sys::MIMI_SEMANTIC_COLOR_SUCCESS),
    }
}

/// Runs a C callback's body: a panic in a view's code (a handler, a row
/// builder) is said and stops there, as unwinding out of a C callback
/// would abort the host app, whose code it isn't.
fn guard(what: &str, f: impl FnOnce()) {
    if let Err(panic) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        let message = panic
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| panic.downcast_ref::<String>().cloned())
            .unwrap_or_default();
        eprintln!("mitsuami-calls: a plug-in's view panicked in {what}: {message}");
    }
}

/// Polls the tasks, for the wake every task shares: `user_data` is one
/// weak handle to the `Calls`, posted again for each wake, so it's kept.
unsafe extern "C" fn poll(user_data: *mut c_void) {
    guard("poll", || unsafe { poll_unguarded(user_data) });
}

unsafe fn poll_unguarded(user_data: *mut c_void) {
    let weak = unsafe { Weak::from_raw(user_data as *const Calls) };
    // The handle's count for the next post, which reuses the pointer.
    std::mem::forget(weak.clone());
    if let Some(calls) = weak.upgrade() {
        calls.wake_posted.store(false, std::sync::atomic::Ordering::Release);
        calls.run_tasks();
    }
}

/// Polls the tasks, for a post that handed over a weak handle of its own.
unsafe extern "C" fn poll_once(user_data: *mut c_void) {
    guard("poll_once", || unsafe { poll_once_unguarded(user_data) });
}

unsafe fn poll_once_unguarded(user_data: *mut c_void) {
    let weak = unsafe { Weak::from_raw(user_data as *const Calls) };
    if let Some(calls) = weak.upgrade() {
        calls.posted.set(false);
        calls.run_tasks();
    }
}

/// What a one-shot timer's listener holds.
struct Fire {
    calls: Weak<Calls>,
    destroy: unsafe extern "C" fn(sys::MimiTimer) -> sys::MimiResult,
    deadline: Duration,
}

unsafe extern "C" fn timer_fired(event: *const sys::MimiEventDataBaseHeader, user_data: *mut c_void) {
    guard("timer_fired", || unsafe { timer_fired_unguarded(event, user_data) });
}

unsafe fn timer_fired_unguarded(event: *const sys::MimiEventDataBaseHeader, user_data: *mut c_void) {
    let Some(event) = (unsafe { event.as_ref() }) else { return };
    if event.r#type != sys::MIMI_TYPE_EVENT_DATA_TIMER_FIRED {
        return;
    }
    let fired = unsafe { &*(event as *const _ as *const sys::MimiEventDataTimerFired) };
    let fire = unsafe { Box::from_raw(user_data as *mut Fire) };
    unsafe { (fire.destroy)(fired.timer) };
    if let Some(calls) = fire.calls.upgrade() {
        // The one armed: the next deadline arms the next.
        if calls.armed.get() == Some(fire.deadline) {
            calls.armed.set(None);
        }
        calls.run_tasks();
    }
}

/// A node's event, decoded; `None` for what the calls' side doesn't hear
/// yet, and `Some(None)` for the node going.
unsafe fn decode(event: &sys::MimiEventDataBaseHeader) -> Option<Option<UiEvent>> {
    macro_rules! as_ {
        ($t:ty) => {
            unsafe { &*(event as *const _ as *const $t) }
        };
    }
    let text = |p: *const std::ffi::c_char| {
        if p.is_null() { String::new() } else { unsafe { std::ffi::CStr::from_ptr(p) }.to_string_lossy().into_owned() }
    };
    Some(Some(match event.r#type {
        sys::MIMI_TYPE_EVENT_DATA_NODE_DESTROYED => return Some(None),
        sys::MIMI_TYPE_EVENT_DATA_CLICKED => UiEvent::Click,
        sys::MIMI_TYPE_EVENT_DATA_DOUBLE_CLICKED => UiEvent::DoubleClick,
        sys::MIMI_TYPE_EVENT_DATA_TEXT_CHANGED => {
            UiEvent::Changed(EventValue::Text(text(as_!(sys::MimiEventDataTextChanged).text)))
        }
        sys::MIMI_TYPE_EVENT_DATA_TOGGLED => {
            UiEvent::Changed(EventValue::Bool(as_!(sys::MimiEventDataToggled).checked != sys::MIMI_FALSE))
        }
        sys::MIMI_TYPE_EVENT_DATA_NUMBER_CHANGED => {
            UiEvent::Changed(EventValue::Number(as_!(sys::MimiEventDataNumberChanged).value))
        }
        sys::MIMI_TYPE_EVENT_DATA_SELECTION_CHANGED => {
            let index = as_!(sys::MimiEventDataSelectionChanged).index;
            UiEvent::Changed(EventValue::Index(usize::try_from(index).ok()?))
        }
        sys::MIMI_TYPE_EVENT_DATA_SUBMITTED => UiEvent::Submit,
        sys::MIMI_TYPE_EVENT_DATA_SEARCHED => UiEvent::Search(text(as_!(sys::MimiEventDataSearched).text)),
        sys::MIMI_TYPE_EVENT_DATA_FOCUS_CHANGED => {
            if as_!(sys::MimiEventDataFocusChanged).focused != sys::MIMI_FALSE {
                UiEvent::FocusIn
            } else {
                UiEvent::FocusOut
            }
        }
        sys::MIMI_TYPE_EVENT_DATA_HOVER_CHANGED => {
            UiEvent::Hover(as_!(sys::MimiEventDataHoverChanged).hovered != sys::MIMI_FALSE)
        }
        sys::MIMI_TYPE_EVENT_DATA_WINDOW_CLOSE_REQUESTED => UiEvent::WindowCloseRequested,
        sys::MIMI_TYPE_EVENT_DATA_TABLE_SORT_CHANGED => {
            let e = as_!(sys::MimiEventDataTableSortChanged);
            UiEvent::Changed(EventValue::Sort(mitsuami_model::widget::ColumnSort {
                column: e.column as usize,
                order: if e.order == sys::MIMI_SORT_ORDER_DESCENDING {
                    mitsuami_model::widget::SortOrder::Descending
                } else {
                    mitsuami_model::widget::SortOrder::Ascending
                },
            }))
        }
        sys::MIMI_TYPE_EVENT_DATA_MENU_ITEM_CHOSEN => {
            let e = as_!(sys::MimiEventDataMenuItemChosen);
            match e.menu {
                sys::MIMI_MENU_TARGET_CONTEXT_MENU => UiEvent::ContextMenuItem(e.itemId),
                sys::MIMI_MENU_TARGET_SIDEBAR_ITEM => UiEvent::SidebarItemMenuItem(e.itemId),
                _ => UiEvent::MenuItem(e.itemId),
            }
        }
        sys::MIMI_TYPE_EVENT_DATA_ROW_SELECTION_CHANGED => {
            let e = as_!(sys::MimiEventDataRowSelectionChanged);
            let rows = if e.rows.is_null() {
                Vec::new()
            } else {
                unsafe { std::slice::from_raw_parts(e.rows, e.rowCount as usize) }.iter().map(|k| RowKey(*k)).collect()
            };
            UiEvent::Changed(EventValue::Rows(rows))
        }
        sys::MIMI_TYPE_EVENT_DATA_ROW_ACTIVATED => {
            UiEvent::RowActivated(RowKey(as_!(sys::MimiEventDataRowActivated).row))
        }
        sys::MIMI_TYPE_EVENT_DATA_WINDOW_RESIZED => {
            let size = as_!(sys::MimiEventDataWindowResized).size;
            UiEvent::WindowResized(Size::new(size.width, size.height))
        }
        sys::MIMI_TYPE_EVENT_DATA_WINDOW_FRAME_CHANGED => {
            let e = as_!(sys::MimiEventDataWindowFrameChanged);
            UiEvent::FrameChanged(mitsuami_model::geometry::WindowFrame {
                position: (e.hasPosition != sys::MIMI_FALSE).then(|| Point::new(e.frame.offset.x, e.frame.offset.y)),
                size: Size::new(e.frame.extent.width, e.frame.extent.height),
            })
        }
        sys::MIMI_TYPE_EVENT_DATA_WINDOW_ACTIVE_CHANGED => {
            UiEvent::WindowActiveChanged(as_!(sys::MimiEventDataWindowActiveChanged).active != sys::MIMI_FALSE)
        }
        sys::MIMI_TYPE_EVENT_DATA_SURFACE_RESIZED => {
            let s = as_!(sys::MimiEventDataSurfaceResized).size;
            UiEvent::SurfaceResized(SurfaceSize { width: s.width, height: s.height, scale: s.scale })
        }
        sys::MIMI_TYPE_EVENT_DATA_POINTER_LOCK_ENDED => UiEvent::PointerLockEnded,
        sys::MIMI_TYPE_EVENT_DATA_KEYBOARD_GRAB_ENDED => UiEvent::KeyboardGrabEnded,
        sys::MIMI_TYPE_EVENT_DATA_SURFACE_KEY => {
            let k = as_!(sys::MimiEventDataSurfaceKey);
            UiEvent::SurfaceInput(SurfaceInput::Key {
                code: table::key_code(k.keyCode).unwrap_or(KeyCode::Unidentified),
                native: k.nativeCode,
                pressed: k.pressed != sys::MIMI_FALSE,
                repeat: k.repeat != sys::MIMI_FALSE,
                modifiers: modifiers(k.modifiers),
                text: (!k.text.is_null()).then(|| text(k.text)),
                unmodified: char::from_u32(k.unmodified).filter(|c| *c != '\0'),
            })
        }
        sys::MIMI_TYPE_EVENT_DATA_SURFACE_TEXT => {
            UiEvent::SurfaceInput(SurfaceInput::Text(text(as_!(sys::MimiEventDataSurfaceText).text)))
        }
        sys::MIMI_TYPE_EVENT_DATA_SURFACE_PREEDIT => {
            let p = as_!(sys::MimiEventDataSurfacePreedit);
            UiEvent::SurfaceInput(SurfaceInput::Preedit { text: text(p.text), cursor: usize::try_from(p.cursor).ok() })
        }
        sys::MIMI_TYPE_EVENT_DATA_SURFACE_DELETE_SURROUNDING => {
            let d = as_!(sys::MimiEventDataSurfaceDeleteSurrounding);
            UiEvent::SurfaceInput(SurfaceInput::DeleteSurrounding {
                before: d.before as usize,
                after: d.after as usize,
            })
        }
        sys::MIMI_TYPE_EVENT_DATA_SURFACE_POINTER_MOVED => {
            let m = as_!(sys::MimiEventDataSurfacePointerMoved);
            UiEvent::SurfaceInput(SurfaceInput::PointerMoved {
                position: Point::new(m.position.x, m.position.y),
                modifiers: modifiers(m.modifiers),
            })
        }
        sys::MIMI_TYPE_EVENT_DATA_SURFACE_POINTER_LEFT => UiEvent::SurfaceInput(SurfaceInput::PointerLeft),
        sys::MIMI_TYPE_EVENT_DATA_SURFACE_BUTTON => {
            let b = as_!(sys::MimiEventDataSurfaceButton);
            let button = match b.button {
                sys::MIMI_MOUSE_BUTTON_OTHER => MouseButton::Other(u16::try_from(b.otherButton).unwrap_or(u16::MAX)),
                other => table::mouse_button(other)?,
            };
            UiEvent::SurfaceInput(SurfaceInput::Button {
                button,
                pressed: b.pressed != sys::MIMI_FALSE,
                position: Point::new(b.position.x, b.position.y),
                modifiers: modifiers(b.modifiers),
            })
        }
        sys::MIMI_TYPE_EVENT_DATA_SURFACE_SCROLL => {
            let s = as_!(sys::MimiEventDataSurfaceScroll);
            let (x, y) = (s.delta.x, s.delta.y);
            let delta = if s.unit == sys::MIMI_SCROLL_UNIT_LINES {
                ScrollDelta::Lines { x, y }
            } else {
                ScrollDelta::Points { x, y }
            };
            UiEvent::SurfaceInput(SurfaceInput::Scroll { delta, modifiers: modifiers(s.modifiers) })
        }
        sys::MIMI_TYPE_EVENT_DATA_SURFACE_MOTION => {
            let m = as_!(sys::MimiEventDataSurfaceMotion);
            UiEvent::SurfaceInput(SurfaceInput::Motion { dx: m.delta.x, dy: m.delta.y })
        }
        sys::MIMI_TYPE_EVENT_DATA_SURFACE_RAW_MOTION => {
            let m = as_!(sys::MimiEventDataSurfaceRawMotion);
            UiEvent::SurfaceInput(SurfaceInput::RawMotion { dx: m.delta.x, dy: m.delta.y })
        }
        _ => return None,
    }))
}

/// The keys held, as the model has them.
fn modifiers(flags: sys::MimiKeyModifierFlags) -> Modifiers {
    Modifiers {
        shift: flags & sys::MIMI_KEY_MODIFIER_SHIFT_BIT != 0,
        control: flags & sys::MIMI_KEY_MODIFIER_CONTROL_BIT != 0,
        alt: flags & sys::MIMI_KEY_MODIFIER_ALT_BIT != 0,
        meta: flags & sys::MIMI_KEY_MODIFIER_META_BIT != 0,
    }
}

unsafe extern "C" fn listen(event: *const sys::MimiEventDataBaseHeader, user_data: *mut c_void) {
    guard("listen", || unsafe { listen_unguarded(event, user_data) });
}

unsafe fn listen_unguarded(event: *const sys::MimiEventDataBaseHeader, user_data: *mut c_void) {
    let Some(event) = (unsafe { event.as_ref() }) else { return };
    let listener = user_data as *mut Listener;
    // A menu built as it opens: built now, as the core builds it.
    if event.r#type == sys::MIMI_TYPE_EVENT_DATA_MENU_OPENING {
        let opening = unsafe { &*(event as *const _ as *const sys::MimiEventDataMenuOpening) };
        let listener = unsafe { &*listener };
        let Some(calls) = listener.calls.upgrade() else { return };
        let builder = calls.menus_on_open.borrow().get(&(listener.id, opening.menu)).cloned();
        if let Some(builder) = builder {
            let ui = calls.ui();
            let entries = mitsuami_model::task::with_current(&ui, || builder.build());
            let items = crate::menus::Items::new(&entries);
            calls
                .ok(unsafe { (calls.api.mimiSetMenu)(node(listener.id), opening.menu, items.count(), items.as_ptr()) });
        }
        return;
    }
    // A surface is ready: acquired through the calls, with its handles.
    if event.r#type == sys::MIMI_TYPE_EVENT_DATA_SURFACE_READY {
        let ready = unsafe { &*(event as *const _ as *const sys::MimiEventDataSurfaceReady) };
        let listener = unsafe { &*listener };
        let Some(calls) = listener.calls.upgrade() else { return };
        let Some(surface) = crate::surface::acquire(calls.api, calls.instance, node(listener.id)) else {
            calls.gap("a GPU surface's handles, which the instance's surface extension gives");
            return;
        };
        let s = ready.size;
        surface.set_size(SurfaceSize { width: s.width, height: s.height, scale: s.scale });
        calls.dispatch(listener.id, &UiEvent::SurfaceReady(surface));
        return;
    }
    if event.r#type == sys::MIMI_TYPE_EVENT_DATA_NODE_RESIZED {
        let resized = unsafe { &*(event as *const _ as *const sys::MimiEventDataNodeResized) };
        let listener = unsafe { &*listener };
        if let Some(calls) = listener.calls.upgrade() {
            calls.resized(listener.id, Size::new(resized.size.width, resized.size.height));
        }
        return;
    }
    match unsafe { decode(event) } {
        // The node is gone, and its handler with it.
        Some(None) => {
            let listener = unsafe { Box::from_raw(listener) };
            if let Some(calls) = listener.calls.upgrade() {
                calls.forget(listener.id);
            }
        }
        Some(Some(event)) => {
            let listener = unsafe { &*listener };
            if let Some(calls) = listener.calls.upgrade() {
                calls.dispatch(listener.id, &event);
            }
        }
        // An extension's own events (numbered from 1000000000, §10) are
        // its to hear: only the core's are the calls' to decode.
        None if event.r#type >= 1_000_000_000 => {}
        None => {
            let listener = unsafe { &*listener };
            if let Some(calls) = listener.calls.upgrade() {
                calls.gap(format!("a node's event of type {}", event.r#type));
            }
        }
    }
}

impl Calls {
    fn set(&self, id: NodeId, prop: Prop) {
        let n = node(id);
        let api = self.api;
        match table::carried(&prop) {
            Carried::Text(property, value) => {
                let value = c(&value);
                self.ok(unsafe { (api.mimiSetTextProperty)(n, property, value.as_ptr()) });
            }
            Carried::Path(property, path) => {
                let value = path_bytes(&path);
                self.ok(unsafe { (api.mimiSetTextProperty)(n, property, value.as_ptr()) });
            }
            Carried::Bool(property, value) => self.ok(unsafe { (api.mimiSetBoolProperty)(n, property, flag(value)) }),
            Carried::Number(property, value) => self.ok(unsafe { (api.mimiSetNumberProperty)(n, property, value) }),
            Carried::Enum(property, value) => self.ok(unsafe { (api.mimiSetEnumProperty)(n, property, value) }),
            Carried::Color(property, value) => {
                self.ok(unsafe { (api.mimiSetColorProperty)(n, property, color_value(value)) });
            }
            Carried::Strings(property, values) => {
                let values: Vec<CString> = values.iter().map(|v| c(v)).collect();
                let pointers: Vec<_> = values.iter().map(|v| v.as_ptr()).collect();
                let count = u32::try_from(pointers.len()).unwrap_or(u32::MAX);
                self.ok(unsafe { (api.mimiSetStringsProperty)(n, property, count, pointers.as_ptr()) });
            }
            Carried::Index(property, index) => self.ok(unsafe { (api.mimiSetIndexProperty)(n, property, index) }),
            Carried::Call(_) if matches!(prop, Prop::Range { .. } | Prop::Step(_)) => {
                // One call takes both: the other half is the one set last.
                let held = self.props.borrow().get(&id).cloned().unwrap_or_default();
                let (mut min, mut max, mut step) = (0.0, 100.0, 0.0);
                for p in held.iter().chain([&prop]) {
                    match p {
                        Prop::Range { min: lo, max: hi } => (min, max) = (*lo, *hi),
                        Prop::Step(s) => step = s.unwrap_or(0.0),
                        _ => {}
                    }
                }
                self.ok(unsafe { (api.mimiSetNumberRange)(n, min, max, step) });
            }
            Carried::Call(_) if matches!(prop, Prop::Rows(_)) => {
                let Prop::Rows(keys) = &prop else { unreachable!() };
                self.rows.borrow_mut().insert(id, keys.clone());
                let keys: Vec<u64> = keys.iter().map(|k| k.0).collect();
                let count = u32::try_from(keys.len()).unwrap_or(u32::MAX);
                self.ok(unsafe { (api.mimiSetRows)(n, count, keys.as_ptr()) });
            }
            Carried::Call(_) if matches!(prop, Prop::Selected(_)) => {
                let Prop::Selected(keys) = &prop else { unreachable!() };
                let keys: Vec<u64> = keys.iter().map(|k| k.0).collect();
                let count = u32::try_from(keys.len()).unwrap_or(u32::MAX);
                self.ok(unsafe { (api.mimiSetRowSelection)(n, count, keys.as_ptr()) });
            }
            // Given with the list as it's made.
            Carried::Made(_) if matches!(prop, Prop::EstimatedRowHeight(_)) => {}
            Carried::Call(_) if matches!(prop, Prop::ContextMenu(_) | Prop::Menu(_)) => {
                let (target, entries) = match &prop {
                    Prop::ContextMenu(entries) => (sys::MIMI_MENU_TARGET_CONTEXT_MENU, entries),
                    Prop::Menu(entries) => (sys::MIMI_MENU_TARGET_BUTTON_MENU, entries),
                    _ => unreachable!(),
                };
                let items = crate::menus::Items::new(entries);
                self.ok(unsafe { (api.mimiSetMenu)(n, target, items.count(), items.as_ptr()) });
            }
            Carried::Call(_) if matches!(prop, Prop::ContextMenuOnOpen(_) | Prop::MenuOnOpen(_)) => {
                let (target, flag_property, builder) = match &prop {
                    Prop::ContextMenuOnOpen(b) => {
                        (sys::MIMI_MENU_TARGET_CONTEXT_MENU, sys::MIMI_BOOL_PROPERTY_BUILDS_CONTEXT_MENU, b.clone())
                    }
                    Prop::MenuOnOpen(b) => {
                        (sys::MIMI_MENU_TARGET_BUTTON_MENU, sys::MIMI_BOOL_PROPERTY_BUILDS_BUTTON_MENU, b.clone())
                    }
                    _ => unreachable!(),
                };
                let on = builder.is_some();
                match builder {
                    Some(builder) => self.menus_on_open.borrow_mut().insert((id, target), builder),
                    None => self.menus_on_open.borrow_mut().remove(&(id, target)),
                };
                self.ok(unsafe { (api.mimiSetBoolProperty)(n, flag_property, flag(on)) });
            }
            Carried::Made(_) if matches!(prop, Prop::Columns(_)) => {
                // Made with the table; after, only titles change.
                let Prop::Columns(columns) = &prop else { unreachable!() };
                for (i, column) in columns.iter().enumerate() {
                    let title = c(&column.title);
                    let i = u32::try_from(i).unwrap_or(u32::MAX);
                    self.ok(unsafe { (api.mimiSetTableColumnTitle)(n, i, title.as_ptr()) });
                }
            }
            Carried::Call(_) if matches!(prop, Prop::Sort(_)) => {
                if let Prop::Sort(None) = &prop {
                    self.gap("a table's sort taken away (C sets one, and can't clear it)");
                }
                if let Prop::Sort(Some(sort)) = &prop {
                    let order = match sort.order {
                        mitsuami_model::widget::SortOrder::Ascending => sys::MIMI_SORT_ORDER_ASCENDING,
                        mitsuami_model::widget::SortOrder::Descending => sys::MIMI_SORT_ORDER_DESCENDING,
                    };
                    let column = u32::try_from(sort.column).unwrap_or(u32::MAX);
                    self.ok(unsafe { (api.mimiSetTableSort)(n, column, order) });
                }
            }
            Carried::Call(_) if matches!(prop, Prop::TextCursor(_)) => {
                let Prop::TextCursor(rect) = &prop else { unreachable!() };
                let rect = rect.map(|r| sys::MimiRect2Df {
                    offset: sys::MimiOffset2Df { x: r.origin.x, y: r.origin.y },
                    extent: sys::MimiExtent2Df { width: r.size.width, height: r.size.height },
                });
                let at = rect.as_ref().map_or(std::ptr::null(), |r| r as *const _);
                self.ok(unsafe { (api.mimiSetTextCursor)(n, at) });
            }
            Carried::Call(call) if self.first_gap(&prop) => self.gap(format!("{} by {call}", prop_name(&prop))),
            Carried::Made(how) if self.first_gap(&prop) => self.gap(format!("{} as {how} sets it", prop_name(&prop))),
            Carried::Elsewhere(why) if self.first_gap(&prop) => self.gap(format!("{}: {why}", prop_name(&prop))),
            Carried::Gap(what) if self.first_gap(&prop) => self.gap(what),
            // Said once already, for this kind of prop.
            Carried::Call(_) | Carried::Made(_) | Carried::Elsewhere(_) | Carried::Gap(_) => {}
        }
        self.track(id);
        let mut props = self.props.borrow_mut();
        let held = props.entry(id).or_default();
        held.retain(|p| p.key() != prop.key());
        held.push(prop);
    }
}

impl Calls {
    /// A list, by `mimiCreateList`: the library builds each row as it
    /// shows it, through `build_row`.
    fn create_list(&self, props: Vec<Prop>) -> NodeId {
        let estimate = props.iter().find_map(|p| match p {
            Prop::EstimatedRowHeight(h) => Some(*h),
            _ => None,
        });
        let info = sys::MimiListCreateInfo {
            r#type: sys::MIMI_TYPE_LIST_CREATE_INFO,
            estimatedRowHeight: estimate.unwrap_or(0.0),
            pfnBuildRow: Some(build_row),
            ..Default::default()
        };
        let mut list = sys::MimiNode::NULL;
        self.ok(unsafe { (self.api.mimiCreateList)(self.instance, &info, &mut list) });
        let id = id(list);
        LISTS.with(|l| l.borrow_mut().insert(list.0, self.me.clone()));
        self.rows.borrow_mut().insert(id, Vec::new());
        for prop in props {
            self.set(id, prop);
        }
        id
    }

    /// The library builds a row of `list`: the model's `List` mounts into it.
    fn build(&self, list: NodeId, row: NodeId, key: RowKey) {
        // The library built this key's row again, before its old row's end
        // is heard: the list lets the old one go first, or it'd keep the
        // key mounted and leave the new row empty.
        let stale = self.row_of_key.borrow_mut().insert((list, key), row).filter(|old| *old != row);
        if let Some(old) = stale {
            self.row_nodes.borrow_mut().remove(&old);
            self.dispatch(list, &UiEvent::RowHidden(key));
        }
        self.row_nodes.borrow_mut().insert(row, (list, key));
        // Heard so its end tells the list the row went.
        self.add_handler(row, Rc::new(|_: &UiEvent| {}));
        let handlers = self.handlers.borrow().get(&list).cloned().unwrap_or_default();
        let ui = self.ui();
        let was = self.building.replace(Some((key, row)));
        let event = UiEvent::RowShown(key);
        mitsuami_model::task::with_current(&ui, || {
            mitsuami_reactive::batch(|| handlers.iter().for_each(|h| h(&event)));
        });
        *self.building.borrow_mut() = was;
    }
}

impl Calls {
    /// A table, by `mimiCreateTable`, its columns as it's made: the
    /// library builds each cell as it shows its row, through `build_cell`.
    fn create_table(&self, props: Vec<Prop>) -> NodeId {
        let estimate = props.iter().find_map(|p| match p {
            Prop::EstimatedRowHeight(h) => Some(*h),
            _ => None,
        });
        let columns: Vec<mitsuami_model::widget::ColumnData> = props
            .iter()
            .find_map(|p| match p {
                Prop::Columns(c) => Some(c.clone()),
                _ => None,
            })
            .unwrap_or_default();
        let titles: Vec<CString> = columns.iter().map(|column| c(&column.title)).collect();
        let c_columns: Vec<sys::MimiTableColumn> = columns
            .iter()
            .zip(&titles)
            .map(|(column, title)| {
                let mut flags = 0;
                if column.expand {
                    flags |= sys::MIMI_TABLE_COLUMN_EXPAND_BIT;
                }
                if column.sortable {
                    flags |= sys::MIMI_TABLE_COLUMN_SORTABLE_BIT;
                }
                if column.fills_row {
                    flags |= sys::MIMI_TABLE_COLUMN_FILLS_ROW_BIT;
                }
                sys::MimiTableColumn {
                    r#type: sys::MIMI_TYPE_TABLE_COLUMN,
                    title: title.as_ptr(),
                    width: column.width.unwrap_or(0.0),
                    flags,
                    ..Default::default()
                }
            })
            .collect();
        let info = sys::MimiTableCreateInfo {
            r#type: sys::MIMI_TYPE_TABLE_CREATE_INFO,
            estimatedRowHeight: estimate.unwrap_or(0.0),
            columnCount: u32::try_from(c_columns.len()).unwrap_or(u32::MAX),
            columns: c_columns.as_ptr(),
            pfnBuildCell: Some(build_cell),
            ..Default::default()
        };
        let mut table = sys::MimiNode::NULL;
        self.ok(unsafe { (self.api.mimiCreateTable)(self.instance, &info, &mut table) });
        let id = id(table);
        LISTS.with(|l| l.borrow_mut().insert(table.0, self.me.clone()));
        self.rows.borrow_mut().insert(id, Vec::new());
        for prop in props {
            if !matches!(prop, Prop::Columns(_) | Prop::EstimatedRowHeight(_)) {
                self.set(id, prop);
            }
        }
        id
    }

    /// The library builds a cell of `table`: the row's first mounts the
    /// model's row, and each cell gets its host.
    fn build_cell(&self, table: NodeId, cell: NodeId, key: RowKey, column: usize) {
        // The library built a cell again for a row the list has mounted:
        // the row's mounted again, from its first cell built.
        let rebuilt = self.cell_of_key.borrow_mut().insert((table, key, column), cell).is_some_and(|old| old != cell);
        if rebuilt {
            self.cell_nodes.borrow_mut().retain(|_, (t, k, _)| !(*t == table && *k == key));
            self.cell_of_key.borrow_mut().retain(|(t, k, _), _| !(*t == table && *k == key));
            self.cell_of_key.borrow_mut().insert((table, key, column), cell);
            self.live_cells.borrow_mut().remove(&(table, key));
            self.dispatch(table, &UiEvent::RowHidden(key));
        }
        self.cell_nodes.borrow_mut().insert(cell, (table, key, column));
        *self.live_cells.borrow_mut().entry((table, key)).or_default() += 1;
        self.add_handler(cell, Rc::new(|_: &UiEvent| {}));
        // A host the model already made for this cell goes into it.
        let host = self.cell_hosts.borrow_mut().remove(&(table, key, column));
        if let Some(host) = host {
            self.append_child(cell, host);
            return;
        }
        let shown = self.live_cells.borrow().get(&(table, key)) == Some(&1);
        if !shown {
            return;
        }
        let handlers = self.handlers.borrow().get(&table).cloned().unwrap_or_default();
        let ui = self.ui();
        let built = HashMap::from([(column, cell)]);
        let was = self.building_cells.replace(Some((table, key, built)));
        let event = UiEvent::RowShown(key);
        mitsuami_model::task::with_current(&ui, || {
            mitsuami_reactive::batch(|| handlers.iter().for_each(|h| h(&event)));
        });
        *self.building_cells.borrow_mut() = was;
    }
}

unsafe extern "C" fn build_cell(
    table: sys::MimiNode,
    cell: sys::MimiNode,
    key: sys::MimiRowKey,
    column: u32,
    unused: *mut c_void,
) {
    guard("build_cell", || unsafe { build_cell_unguarded(table, cell, key, column, unused) });
}

unsafe fn build_cell_unguarded(
    table: sys::MimiNode,
    cell: sys::MimiNode,
    key: sys::MimiRowKey,
    column: u32,
    _: *mut c_void,
) {
    if let Some(calls) = LISTS.with(|l| l.borrow().get(&table.0).and_then(Weak::upgrade)) {
        calls.build_cell(id(table), id(cell), RowKey(key), column as usize);
    }
}

thread_local! {
    /// The lists the calls made, by handle, for `build_row`, whose
    /// `userData` is the app's.
    static LISTS: RefCell<HashMap<u64, Weak<Calls>>> = RefCell::default();
}

unsafe extern "C" fn build_row(list: sys::MimiNode, row: sys::MimiNode, key: sys::MimiRowKey, unused: *mut c_void) {
    guard("build_row", || unsafe { build_row_unguarded(list, row, key, unused) });
}

unsafe fn build_row_unguarded(list: sys::MimiNode, row: sys::MimiNode, key: sys::MimiRowKey, _: *mut c_void) {
    if let Some(calls) = LISTS.with(|l| l.borrow().get(&list.0).and_then(Weak::upgrade)) {
        calls.build(id(list), id(row), RowKey(key));
    }
}

/// What waits for a request's answer.
enum Answered {
    Clipboard(Reply<Option<String>>),
    Open(Reply<Option<Vec<std::path::PathBuf>>>),
    Save(Reply<Option<std::path::PathBuf>>),
    Alert(Reply<usize>),
    Done(Reply<Result<(), ServiceError>>),
}

impl Answered {
    /// The answer when the request couldn't be made, or was cancelled.
    fn none(self) {
        match self {
            Answered::Clipboard(reply) => reply(None),
            Answered::Open(reply) => reply(None),
            Answered::Save(reply) => reply(None),
            // An alert not shown has no button: the app's future waits, as
            // the core's does for an alert that never answers.
            Answered::Alert(_) => {}
            Answered::Done(reply) => reply(Err(ServiceError::Unavailable)),
        }
    }
}

impl Calls {
    /// Waits for `request`'s answer, which goes to `answered`; made
    /// `false`, it's answered now, with nothing.
    fn answered_by(&self, made: sys::MimiResult, request: sys::MimiRequest, answered: Answered) {
        if made != sys::MIMI_SUCCESS {
            return answered.none();
        }
        let data = Box::into_raw(Box::new(answered)) as *mut c_void;
        if unsafe { (self.api.mimiSetRequestListener)(request, Some(answer), data) } != sys::MIMI_SUCCESS {
            unsafe { Box::from_raw(data as *mut Answered) }.none();
        }
    }
}

/// A request's answer: once, after which its listener's data goes.
unsafe extern "C" fn answer(event: *const sys::MimiEventDataBaseHeader, data: *mut c_void) {
    guard("answer", || unsafe { answer_unguarded(event, data) });
}

unsafe fn answer_unguarded(event: *const sys::MimiEventDataBaseHeader, data: *mut c_void) {
    let Some(event) = (unsafe { event.as_ref() }) else { return };
    let answered = unsafe { Box::from_raw(data as *mut Answered) };
    let text = |p: *const std::ffi::c_char| {
        (!p.is_null()).then(|| unsafe { std::ffi::CStr::from_ptr(p) }.to_string_lossy().into_owned())
    };
    match (event.r#type, *answered) {
        (sys::MIMI_TYPE_EVENT_DATA_CLIPBOARD_TEXT_RECEIVED, Answered::Clipboard(reply)) => {
            let e = unsafe { &*(event as *const _ as *const sys::MimiEventDataClipboardTextReceived) };
            reply((e.outcome == sys::MIMI_REQUEST_OUTCOME_COMPLETED).then(|| text(e.text)).flatten());
        }
        (sys::MIMI_TYPE_EVENT_DATA_FILE_DIALOG_ANSWERED, answered) => {
            let e = unsafe { &*(event as *const _ as *const sys::MimiEventDataFileDialogAnswered) };
            let paths: Vec<std::path::PathBuf> =
                if e.outcome == sys::MIMI_REQUEST_OUTCOME_COMPLETED && !e.paths.is_null() {
                    (0..e.pathCount as usize).filter_map(|i| path(unsafe { *e.paths.add(i) })).collect()
                } else {
                    Vec::new()
                };
            match answered {
                Answered::Open(reply) => reply((!paths.is_empty()).then_some(paths)),
                Answered::Save(reply) => reply(paths.into_iter().next()),
                other => other.none(),
            }
        }
        (sys::MIMI_TYPE_EVENT_DATA_ALERT_ANSWERED, Answered::Alert(reply)) => {
            let e = unsafe { &*(event as *const _ as *const sys::MimiEventDataAlertAnswered) };
            // Only the user's choice answers: an alert cancelled (its window
            // gone, the app ending) chose nothing, and its first button
            // (maybe the destructive one) mustn't run. Its future waits, as
            // the core's does for an alert that never answers.
            if e.outcome == sys::MIMI_REQUEST_OUTCOME_COMPLETED {
                reply(e.buttonIndex as usize);
            }
        }
        (sys::MIMI_TYPE_EVENT_DATA_REQUEST_FINISHED, Answered::Done(reply)) => {
            let e = unsafe { &*(event as *const _ as *const sys::MimiEventDataRequestFinished) };
            reply(match e.outcome {
                sys::MIMI_REQUEST_OUTCOME_COMPLETED => Ok(()),
                sys::MIMI_REQUEST_OUTCOME_CANCELLED => Err(ServiceError::Cancelled),
                sys::MIMI_REQUEST_OUTCOME_UNAVAILABLE => Err(ServiceError::Unavailable),
                _ => Err(ServiceError::Failed(text(e.message).unwrap_or_default())),
            });
        }
        (_, answered) => answered.none(),
    }
}

/// A path as the C API takes it: its bytes.
fn path_bytes(path: &std::path::Path) -> CString {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        CString::new(path.as_os_str().as_bytes().to_vec()).unwrap_or_default()
    }
    #[cfg(not(unix))]
    {
        c(&path.to_string_lossy())
    }
}

/// A path's bytes, as the C API gives them.
fn path(bytes: *const std::ffi::c_char) -> Option<std::path::PathBuf> {
    if bytes.is_null() {
        return None;
    }
    let bytes = unsafe { std::ffi::CStr::from_ptr(bytes) }.to_bytes();
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        Some(std::path::PathBuf::from(std::ffi::OsStr::from_bytes(bytes)))
    }
    #[cfg(not(unix))]
    {
        Some(std::path::PathBuf::from(String::from_utf8_lossy(bytes).into_owned()))
    }
}

/// A dialog's filters as the C API takes them, alive as long as this is.
struct Filters {
    _names: Vec<CString>,
    _extensions: Vec<Vec<CString>>,
    _pointers: Vec<Vec<*const std::ffi::c_char>>,
    filters: Vec<sys::MimiFileFilter>,
}

impl Filters {
    fn new(filters: &[mitsuami_model::services::FileFilter]) -> Filters {
        let names: Vec<CString> = filters.iter().map(|f| c(&f.name)).collect();
        let extensions: Vec<Vec<CString>> =
            filters.iter().map(|f| f.extensions.iter().map(|e| c(e)).collect()).collect();
        let pointers: Vec<Vec<*const std::ffi::c_char>> =
            extensions.iter().map(|e| e.iter().map(|e| e.as_ptr()).collect()).collect();
        let filters = names
            .iter()
            .zip(&pointers)
            .map(|(name, extensions)| sys::MimiFileFilter {
                r#type: sys::MIMI_TYPE_FILE_FILTER,
                name: name.as_ptr(),
                extensionCount: u32::try_from(extensions.len()).unwrap_or(u32::MAX),
                extensions: extensions.as_ptr(),
                ..Default::default()
            })
            .collect();
        Filters { _names: names, _extensions: extensions, _pointers: pointers, filters }
    }

    fn count(&self) -> u32 {
        u32::try_from(self.filters.len()).unwrap_or(u32::MAX)
    }

    fn as_ptr(&self) -> *const sys::MimiFileFilter {
        if self.filters.is_empty() { std::ptr::null() } else { self.filters.as_ptr() }
    }
}

impl Calls {
    /// Whether this kind of prop's gap is still to be said: checked before
    /// any of it is formatted, which for a list's rows is megabytes.
    fn first_gap(&self, prop: &Prop) -> bool {
        self.gapped.borrow_mut().insert(std::mem::discriminant(prop))
    }
}

/// A prop's name, for a gap.
fn prop_name(prop: &Prop) -> String {
    let debug = format!("{prop:?}");
    debug.split(['(', ' ', '{']).next().unwrap_or("a prop").to_owned()
}

impl Operations for Calls {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn create(&self, kind: WidgetKind, props: Vec<Prop>) -> NodeId {
        // A list's row host, as the model makes it while the library builds
        // that row: the library's row node is it.
        if kind == WidgetKind::Container
            && let [Prop::Row(key)] = props.as_slice()
            && let Some((building, row)) = *self.building.borrow()
            && building == *key
        {
            return row;
        }
        if kind == WidgetKind::List {
            return self.create_list(props);
        }
        if kind == WidgetKind::Table {
            return self.create_table(props);
        }
        // A table's cell host, as the model makes a row's cells: the
        // library's cell node where it built it, else a container that
        // goes into the cell when the library builds it.
        if kind == WidgetKind::Container
            && let [Prop::Cell(cell)] = props.as_slice()
        {
            let built =
                self.building_cells.borrow().as_ref().and_then(|(table, row, built)| {
                    (*row == cell.row).then(|| (*table, built.get(&cell.column).copied()))
                });
            if let Some((table, built)) = built {
                if let Some(node) = built {
                    return node;
                }
                let host = self.create(WidgetKind::Container, Vec::new());
                self.cell_hosts.borrow_mut().insert((table, cell.row, cell.column), host);
                return host;
            }
        }
        let Some(c_kind) = table::node_kind(kind) else {
            self.gap(format!("a node of kind {kind:?}"));
            return self.create(WidgetKind::Container, props);
        };
        if !matches!(
            kind,
            WidgetKind::Window | WidgetKind::ScrollView | WidgetKind::Table | WidgetKind::Tree | WidgetKind::Native
        ) {
            let info =
                sys::MimiNodeCreateInfo { r#type: sys::MIMI_TYPE_NODE_CREATE_INFO, kind: c_kind, ..Default::default() };
            let mut made = sys::MimiNode::NULL;
            self.ok(unsafe { (self.api.mimiCreateNode)(self.instance, &info, &mut made) });
            let id = id(made);
            for prop in props {
                self.set(id, prop);
            }
            return id;
        }
        self.gap(format!("a {kind:?} made by its own create call"));
        self.create(WidgetKind::Container, props)
    }

    fn create_window(&self, title: String, size: WindowSize) -> NodeId {
        let title = c(&title);
        let (width, height) = match size {
            WindowSize::Fixed(s) => (s.width, s.height),
            other => {
                self.gap(format!("a window sized {other:?}"));
                (800.0, 600.0)
            }
        };
        let info = sys::MimiWindowCreateInfo {
            r#type: sys::MIMI_TYPE_WINDOW_CREATE_INFO,
            title: title.as_ptr(),
            size: sys::MimiExtent2Df { width, height },
            ..Default::default()
        };
        let mut window = sys::MimiNode::NULL;
        self.ok(unsafe { (self.api.mimiCreateWindow)(self.instance, &info, &mut window) });
        id(window)
    }

    fn set_prop(&self, id: NodeId, prop: Prop) {
        self.set(id, prop);
    }

    fn set_style(&self, id: NodeId, style: Style) {
        // A new node's style is the default one already, as C makes it.
        if !self.styles.borrow().contains_key(&id) && style == Style::default() {
            return;
        }
        let laid = crate::layout::laid(&style);
        for gap in &laid.gaps {
            self.gap(*gap);
        }
        let info = laid.info();
        self.ok(unsafe { (self.api.mimiSetLayout)(node(id), &info) });
        // Text alignment and direction are enum properties in C. None is
        // the start, C's default: sent when it goes back to none.
        let was_align = self.styles.borrow().get(&id).and_then(|s| s.text_align);
        if style.text_align.is_some() || was_align.is_some() {
            let value = match style.text_align {
                Some(mitsuami_model::widget::TextAlign::Center) => sys::MIMI_TEXT_ALIGN_CENTER,
                Some(mitsuami_model::widget::TextAlign::End) => sys::MIMI_TEXT_ALIGN_END,
                Some(mitsuami_model::widget::TextAlign::Start) | None => sys::MIMI_TEXT_ALIGN_START,
            };
            self.ok(unsafe { (self.api.mimiSetEnumProperty)(node(id), sys::MIMI_ENUM_PROPERTY_TEXT_ALIGN, value) });
        }
        let direction = match style.direction {
            mitsuami_model::style::TextDirection::Inherit => sys::MIMI_TEXT_DIRECTION_INHERIT,
            mitsuami_model::style::TextDirection::Ltr => sys::MIMI_TEXT_DIRECTION_LTR,
            mitsuami_model::style::TextDirection::Rtl => sys::MIMI_TEXT_DIRECTION_RTL,
        };
        let was = self.styles.borrow().get(&id).map(|s| s.direction);
        if was.is_some_and(|w| w != style.direction) || (was.is_none() && direction != sys::MIMI_TEXT_DIRECTION_INHERIT)
        {
            self.ok(unsafe {
                (self.api.mimiSetEnumProperty)(node(id), sys::MIMI_ENUM_PROPERTY_TEXT_DIRECTION, direction)
            });
        }
        self.track(id);
        self.styles.borrow_mut().insert(id, style);
    }

    fn set_a11y(&self, id: NodeId, a11y: A11yProps) {
        let n = node(id);
        let text = |property, value: &Option<String>| {
            let value = c(value.as_deref().unwrap_or(""));
            self.ok(unsafe { (self.api.mimiSetTextProperty)(n, property, value.as_ptr()) });
        };
        text(sys::MIMI_TEXT_PROPERTY_A11Y_LABEL, &a11y.label);
        text(sys::MIMI_TEXT_PROPERTY_A11Y_DESCRIPTION, &a11y.description);
        text(sys::MIMI_TEXT_PROPERTY_A11Y_VALUE, &a11y.value);
        self.ok(unsafe { (self.api.mimiSetBoolProperty)(n, sys::MIMI_BOOL_PROPERTY_A11Y_HIDDEN, flag(a11y.hidden)) });
        if a11y.role.is_some() || a11y.labelled_by.is_some() {
            self.gap("an accessibility role or label node from Rust's A11yProps");
        }
        self.track(id);
        self.a11y.borrow_mut().insert(id, a11y);
    }

    fn set_test_id(&self, id: NodeId, test_id: String) {
        let value = c(&test_id);
        self.ok(unsafe { (self.api.mimiSetTextProperty)(node(id), sys::MIMI_TEXT_PROPERTY_TEST_ID, value.as_ptr()) });
        self.track(id);
        self.test_ids.borrow_mut().insert(id, test_id);
    }

    fn add_handler(&self, id: NodeId, handler: Handler) {
        let first = {
            let mut handlers = self.handlers.borrow_mut();
            let held = handlers.entry(id).or_default();
            held.push(handler);
            held.len() == 1
        };
        if !first {
            return;
        }
        // A GPU surface hears its window too, once it's in one.
        if self.kind(id) == Some(WidgetKind::GpuSurface) {
            self.surfaces.borrow_mut().push(id);
            self.surfaces_waiting.borrow_mut().push(id);
            self.post();
        }
        let listener = Box::into_raw(Box::new(Listener { calls: self.me.clone(), id })) as *mut c_void;
        let result = unsafe { (self.api.mimiAddNodeListener)(node(id), Some(listen), listener) };
        if result != sys::MIMI_SUCCESS {
            drop(unsafe { Box::from_raw(listener as *mut Listener) });
            self.handlers.borrow_mut().remove(&id);
        }
    }

    fn emit(&self, id: NodeId, event: UiEvent) {
        // To the node's handlers on this side, in the next turn, as the
        // core sends it: a Rust value, which no C event carries.
        self.emitted.borrow_mut().push((id, event));
        self.post();
    }

    fn insert_child(&self, parent: NodeId, child: NodeId, index: Option<usize>) {
        match index {
            Some(index) => {
                let index = u32::try_from(index).unwrap_or(u32::MAX);
                self.ok(unsafe { (self.api.mimiInsertChild)(node(parent), node(child), index) });
            }
            None => self.append_child(parent, child),
        }
    }

    fn append_child(&self, parent: NodeId, child: NodeId) {
        let child = node(child);
        self.ok(unsafe { (self.api.mimiAppendChildren)(node(parent), 1, &child) });
    }

    fn set_children(&self, parent: NodeId, children: Vec<NodeId>) {
        // A list's rows are the library's to place.
        if self.rows.borrow().contains_key(&parent) {
            return;
        }
        // C has no call for a whole list: each child not already in its
        // place moves there, then the rest are taken out and kept, as the
        // core keeps them for the caller to destroy or put elsewhere (`For`
        // destroys its own). Appending one moves only it.
        let mut now = self.children(parent);
        if now == children {
            return;
        }
        let staying: std::collections::HashSet<NodeId> = children.iter().copied().collect();
        for (i, child) in children.iter().enumerate() {
            if now.get(i) == Some(child) {
                continue;
            }
            self.insert_child(parent, *child, Some(i));
            now.retain(|c| c != child);
            now.insert(i.min(now.len()), *child);
        }
        for gone in now.into_iter().filter(|c| !staying.contains(c)) {
            self.ok(unsafe { (self.api.mimiDetachNode)(node(gone)) });
        }
    }

    fn destroy(&self, id: NodeId) {
        // A row is the library's, and goes as it lets it go.
        if self.row_nodes.borrow().contains_key(&id) || self.cell_nodes.borrow().contains_key(&id) || !self.exists(id) {
            return;
        }
        self.ok(unsafe { (self.api.mimiDestroyNode)(node(id)) });
        self.styles.borrow_mut().remove(&id);
        self.a11y.borrow_mut().remove(&id);
        self.props.borrow_mut().remove(&id);
        self.test_ids.borrow_mut().remove(&id);
    }

    fn exists(&self, id: NodeId) -> bool {
        unsafe { (self.api.mimiIsNodeValid)(node(id)) != sys::MIMI_FALSE }
    }

    fn kind(&self, id: NodeId) -> Option<WidgetKind> {
        let mut kind = 0;
        (unsafe { (self.api.mimiGetNodeKind)(node(id), &mut kind) } == sys::MIMI_SUCCESS)
            .then(|| table::widget_kind(kind))
            .flatten()
    }

    fn props(&self, id: NodeId) -> Vec<Prop> {
        self.props.borrow().get(&id).cloned().unwrap_or_default()
    }

    fn style(&self, id: NodeId) -> Option<Style> {
        self.exists(id).then(|| self.styles.borrow().get(&id).cloned().unwrap_or_default())
    }

    fn a11y(&self, id: NodeId) -> Option<A11yProps> {
        self.exists(id).then(|| self.a11y.borrow().get(&id).cloned().unwrap_or_default())
    }

    fn test_id(&self, id: NodeId) -> Option<String> {
        self.test_ids.borrow().get(&id).cloned()
    }

    fn parent(&self, id: NodeId) -> Option<NodeId> {
        let mut parent = sys::MimiNode::NULL;
        let ok = unsafe { (self.api.mimiGetParent)(node(id), &mut parent) } == sys::MIMI_SUCCESS;
        (ok && parent.0 != 0).then(|| self::id(parent))
    }

    fn children(&self, id: NodeId) -> Vec<NodeId> {
        let mut count = 0;
        if unsafe { (self.api.mimiEnumerateChildren)(node(id), 0, &mut count, std::ptr::null_mut()) }
            != sys::MIMI_SUCCESS
        {
            return Vec::new();
        }
        let mut children = vec![sys::MimiNode::NULL; count as usize];
        unsafe { (self.api.mimiEnumerateChildren)(node(id), count, &mut count, children.as_mut_ptr()) };
        children.truncate(count as usize);
        children.into_iter().map(self::id).collect()
    }

    fn frame(&self, id: NodeId) -> Option<Rect> {
        let mut r = sys::MimiRect2Df::default();
        (unsafe { (self.api.mimiGetNodeFrame)(node(id), &mut r) } == sys::MIMI_SUCCESS)
            .then(|| Rect::new(r.offset.x, r.offset.y, r.extent.width, r.extent.height))
    }

    fn visible_rect(&self, id: NodeId) -> Option<Rect> {
        let mut r = sys::MimiRect2Df::default();
        (unsafe { (self.api.mimiGetVisibleRect)(node(id), &mut r) } == sys::MIMI_SUCCESS)
            .then(|| Rect::new(r.offset.x, r.offset.y, r.extent.width, r.extent.height))
    }

    fn window_of(&self, id: NodeId) -> Option<NodeId> {
        let mut at = id;
        loop {
            if self.kind(at) == Some(WidgetKind::Window) {
                return Some(at);
            }
            at = self.parent(at)?;
        }
    }

    fn metrics(&self) -> PlatformMetrics {
        let mut m = sys::MimiPlatformMetrics { r#type: sys::MIMI_TYPE_PLATFORM_METRICS, ..Default::default() };
        self.ok(unsafe { (self.api.mimiGetPlatformMetrics)(self.instance, &mut m) });
        let insets = |i: sys::MimiInsets| Insets { top: i.top, right: i.end, bottom: i.bottom, left: i.start };
        PlatformMetrics {
            scale_factor: m.scaleFactor,
            spacing: SpacingScale {
                xs: m.spacingXs,
                sm: m.spacingSm,
                md: m.spacingMd,
                lg: m.spacingLg,
                xl: m.spacingXl,
                indent: m.spacingIndent,
            },
            font_sizes: FontSizes {
                large_title: m.largeTitleSize,
                title: m.titleSize,
                headline: m.headlineSize,
                body: m.bodySize,
                callout: m.calloutSize,
                caption: m.captionSize,
                monospace: m.monospaceSize,
            },
            dark_mode: m.darkMode != sys::MIMI_FALSE,
            high_contrast: m.highContrast != sys::MIMI_FALSE,
            reduced_motion: m.reducedMotion != sys::MIMI_FALSE,
            tab_insets: insets(m.tabInsets),
            group_insets: insets(m.groupInsets),
            titled_group_insets: insets(m.titledGroupInsets),
            split_divider: m.splitDivider,
            text_area_insets: insets(m.textAreaInsets),
        }
    }

    fn toolkit(&self) -> Toolkit {
        match unsafe { (self.api.mimiGetToolkit)() } {
            sys::MIMI_TOOLKIT_APPKIT => Toolkit::AppKit,
            sys::MIMI_TOOLKIT_WINUI => Toolkit::WinUi,
            sys::MIMI_TOOLKIT_QT => Toolkit::Qt,
            _ => Toolkit::Gtk,
        }
    }

    fn focus(&self, id: NodeId) {
        self.ok(unsafe { (self.api.mimiFocusNode)(node(id)) });
    }

    fn focused(&self, window: NodeId) -> Option<NodeId> {
        let mut focused = sys::MimiNode::NULL;
        let ok = unsafe { (self.api.mimiGetFocusedNode)(node(window), &mut focused) } == sys::MIMI_SUCCESS;
        (ok && focused.0 != 0).then(|| id(focused))
    }

    fn set_tab_index(&self, id: NodeId, index: Option<u32>) {
        let index = index.map_or(-1, |i| i32::try_from(i).unwrap_or(i32::MAX));
        self.ok(unsafe { (self.api.mimiSetTabIndex)(node(id), index) });
    }

    fn select_text(&self, id: NodeId, range: std::ops::Range<usize>) {
        let at = |i: usize| u32::try_from(i).unwrap_or(u32::MAX);
        self.ok(unsafe { (self.api.mimiSelectText)(node(id), at(range.start), at(range.end)) });
    }

    fn present(&self, id: NodeId) {
        self.ok(unsafe { (self.api.mimiPresentWindow)(node(id)) });
    }

    fn scroll_to(&self, id: NodeId, offset: Point) {
        let offset = sys::MimiOffset2Df { x: offset.x, y: offset.y };
        self.ok(unsafe { (self.api.mimiScrollTo)(node(id), offset) });
    }

    fn scroll_into_view(&self, id: NodeId) {
        self.ok(unsafe { (self.api.mimiScrollIntoView)(node(id)) });
    }

    fn scroll_to_row(&self, id: NodeId, row: RowKey) {
        self.ok(unsafe { (self.api.mimiScrollToRow)(node(id), row.0) });
    }

    fn splice_rows(&self, id: NodeId, at: usize, remove: usize, insert: Vec<RowKey>) {
        let removed: Vec<u64> = {
            let mut rows = self.rows.borrow_mut();
            let rows = rows.entry(id).or_default();
            let end = (at + remove).min(rows.len());
            let start = at.min(end);
            let removed: Vec<u64> = rows.splice(start..end, insert.iter().copied()).map(|k| k.0).collect();
            removed
        };
        let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
        if !removed.is_empty() {
            self.ok(unsafe { (self.api.mimiRemoveRows)(node(id), count(removed.len()), removed.as_ptr()) });
        }
        if !insert.is_empty() {
            let keys: Vec<u64> = insert.iter().map(|k| k.0).collect();
            self.ok(unsafe { (self.api.mimiInsertRows)(node(id), count(at), count(keys.len()), keys.as_ptr()) });
        }
    }

    fn measured_size(&self, id: Option<NodeId>) -> Size {
        let Some(id) = id else { return Size::ZERO };
        if let Some(size) = self.sizes.borrow().get(&id) {
            return *size;
        }
        self.frame(id).map_or(Size::ZERO, |r| r.size)
    }

    fn observe_size(&self, target: Box<dyn Fn() -> Option<NodeId>>, size: mitsuami_reactive::Signal<Size>) -> u64 {
        let key = self.next_observer.get();
        self.next_observer.set(key + 1);
        self.observers.borrow_mut().insert(key, Observer { target: Rc::from(target), size, node: None });
        // Its target may be built after this: looked at again each turn.
        self.post();
        key
    }

    fn unobserve_size(&self, id: u64) {
        self.observers.borrow_mut().remove(&id);
    }

    fn set_menu(&self, _menu: MenuBar) {
        self.gap("the app's menus from Rust's MenuBar");
    }

    fn set_window_menu(&self, _window: NodeId, _menu: MenuBar) {
        self.gap("a window's menus from Rust's MenuBar");
    }

    fn set_tray(&self, _tray: TrayIcon) {
        self.gap("the tray icon from Rust's TrayIcon");
    }

    fn spawn(&self, future: LocalFuture, owner: Option<mitsuami_reactive::Owner>) -> TaskHandle {
        let task = self.executor.spawn(future, owner);
        // Polled once the call that spawned it returns, on the instance's
        // thread.
        self.post();
        TaskHandle::new(task, self.ui().downgrade())
    }

    fn cancel_task(&self, task: u64) {
        self.executor.cancel(task);
    }

    fn now(&self) -> Duration {
        self.executor.now()
    }

    fn sleep_until(&self, deadline: Duration) -> Sleep {
        Sleep::until(self.ui(), deadline)
    }

    fn add_timer(&self, deadline: Duration, waker: std::task::Waker) -> u64 {
        let timer = self.executor.add_timer(deadline, waker);
        self.arm_timer();
        timer
    }

    fn remove_timer(&self, deadline: Duration, timer: u64) {
        self.executor.remove_timer(deadline, timer);
    }

    fn clipboard_text(&self) -> Answer<Option<String>> {
        let (reply, answer) = reply_future::<Option<String>>();
        let mut request = sys::MimiRequest::NULL;
        let made = unsafe { (self.api.mimiRequestClipboardText)(self.instance, std::ptr::null_mut(), &mut request) };
        self.answered_by(made, request, Answered::Clipboard(reply));
        Box::pin(answer)
    }

    fn set_clipboard_text(&self, text: &str) -> Answer<Result<(), ServiceError>> {
        let (reply, answer) = reply_future();
        let text = c(text);
        let mut request = sys::MimiRequest::NULL;
        let made = unsafe {
            (self.api.mimiSetClipboardText)(self.instance, text.as_ptr(), std::ptr::null_mut(), &mut request)
        };
        self.answered_by(made, request, Answered::Done(reply));
        Box::pin(answer)
    }

    fn alert(&self, parent: Option<NodeId>, alert: Alert) -> Answer<usize> {
        let (reply, answer) = reply_future();
        let (title, message) = (c(&alert.title), alert.message.as_deref().map(c));
        let titles: Vec<CString> = alert.buttons.iter().map(|b| c(b)).collect();
        let buttons: Vec<sys::MimiAlertButton> = titles
            .iter()
            .enumerate()
            .map(|(i, t)| sys::MimiAlertButton {
                r#type: sys::MIMI_TYPE_ALERT_BUTTON,
                title: t.as_ptr(),
                destructive: flag(alert.destructive == Some(i)),
                ..Default::default()
            })
            .collect();
        let info = sys::MimiAlertInfo {
            r#type: sys::MIMI_TYPE_ALERT_INFO,
            window: parent.and_then(|p| self.window_of(p)).map_or(sys::MimiNode::NULL, node),
            title: title.as_ptr(),
            message: message.as_ref().map_or(std::ptr::null(), |m| m.as_ptr()),
            style: match alert.style {
                mitsuami_model::services::AlertStyle::Info => sys::MIMI_ALERT_STYLE_INFO,
                mitsuami_model::services::AlertStyle::Warning => sys::MIMI_ALERT_STYLE_WARNING,
                mitsuami_model::services::AlertStyle::Critical => sys::MIMI_ALERT_STYLE_CRITICAL,
            },
            buttonCount: u32::try_from(buttons.len()).unwrap_or(u32::MAX),
            buttons: if buttons.is_empty() { std::ptr::null() } else { buttons.as_ptr() },
            ..Default::default()
        };
        let mut request = sys::MimiRequest::NULL;
        let made = unsafe { (self.api.mimiShowAlert)(self.instance, &info, &mut request) };
        self.answered_by(made, request, Answered::Alert(reply));
        Box::pin(answer)
    }

    fn open_file(&self, parent: Option<NodeId>, request: OpenFile) -> Answer<Option<Vec<std::path::PathBuf>>> {
        let (reply, answer) = reply_future::<Option<Vec<std::path::PathBuf>>>();
        let filters = Filters::new(&request.filters);
        let (title, start) =
            (request.title.as_deref().map(c), request.start_folder.as_ref().map(|p| c(&p.to_string_lossy())));
        let mut flags = 0;
        if request.multiple {
            flags |= sys::MIMI_OPEN_FILE_DIALOG_MULTIPLE_BIT;
        }
        if request.directories {
            flags |= sys::MIMI_OPEN_FILE_DIALOG_FOLDERS_BIT;
        }
        let info = sys::MimiOpenFileDialogInfo {
            r#type: sys::MIMI_TYPE_OPEN_FILE_DIALOG_INFO,
            window: parent.and_then(|p| self.window_of(p)).map_or(sys::MimiNode::NULL, node),
            flags,
            title: title.as_ref().map_or(std::ptr::null(), |t| t.as_ptr()),
            startFolder: start.as_ref().map_or(std::ptr::null(), |t| t.as_ptr()),
            filterCount: filters.count(),
            filters: filters.as_ptr(),
            ..Default::default()
        };
        let mut handle = sys::MimiRequest::NULL;
        let made = unsafe { (self.api.mimiShowOpenFileDialog)(self.instance, &info, &mut handle) };
        self.answered_by(made, handle, Answered::Open(reply));
        Box::pin(answer)
    }

    fn save_file(&self, parent: Option<NodeId>, request: SaveFile) -> Answer<Option<std::path::PathBuf>> {
        let (reply, answer) = reply_future::<Option<std::path::PathBuf>>();
        let filters = Filters::new(&request.filters);
        let title = request.title.as_deref().map(c);
        let name = request.default_name.as_deref().map(c);
        let start = request.start_folder.as_deref().map(path_bytes);
        let info = sys::MimiSaveFileDialogInfo {
            r#type: sys::MIMI_TYPE_SAVE_FILE_DIALOG_INFO,
            window: parent.and_then(|p| self.window_of(p)).map_or(sys::MimiNode::NULL, node),
            title: title.as_ref().map_or(std::ptr::null(), |t| t.as_ptr()),
            name: name.as_ref().map_or(std::ptr::null(), |t| t.as_ptr()),
            startFolder: start.as_ref().map_or(std::ptr::null(), |t| t.as_ptr()),
            filterCount: filters.count(),
            filters: filters.as_ptr(),
            ..Default::default()
        };
        let mut handle = sys::MimiRequest::NULL;
        let made = unsafe { (self.api.mimiShowSaveFileDialog)(self.instance, &info, &mut handle) };
        self.answered_by(made, handle, Answered::Save(reply));
        Box::pin(answer)
    }

    fn trash(&self, parent: Option<NodeId>, paths: Vec<std::path::PathBuf>) -> Answer<Result<(), ServiceError>> {
        let (reply, answer) = reply_future();
        let paths: Vec<CString> = paths.iter().map(|p| path_bytes(p)).collect();
        let pointers: Vec<_> = paths.iter().map(|p| p.as_ptr()).collect();
        let info = sys::MimiTrashInfo {
            r#type: sys::MIMI_TYPE_TRASH_INFO,
            window: parent.and_then(|p| self.window_of(p)).map_or(sys::MimiNode::NULL, node),
            pathCount: u32::try_from(pointers.len()).unwrap_or(u32::MAX),
            paths: pointers.as_ptr(),
            ..Default::default()
        };
        let mut request = sys::MimiRequest::NULL;
        let made = unsafe { (self.api.mimiMoveToTrash)(self.instance, &info, &mut request) };
        self.answered_by(made, request, Answered::Done(reply));
        Box::pin(answer)
    }

    fn launch(&self, parent: Option<NodeId>, target: Launch) -> Answer<Result<(), ServiceError>> {
        let (reply, answer) = reply_future();
        let (kind, target) = match &target {
            Launch::Path(path) => (sys::MIMI_LAUNCH_TARGET_PATH, path_bytes(path)),
            Launch::Url(url) => (sys::MIMI_LAUNCH_TARGET_URL, c(url)),
        };
        let info = sys::MimiLaunchInfo {
            r#type: sys::MIMI_TYPE_LAUNCH_INFO,
            window: parent.and_then(|p| self.window_of(p)).map_or(sys::MimiNode::NULL, node),
            targetType: kind,
            target: target.as_ptr(),
            ..Default::default()
        };
        let mut request = sys::MimiRequest::NULL;
        let made = unsafe { (self.api.mimiLaunch)(self.instance, &info, &mut request) };
        self.answered_by(made, request, Answered::Done(reply));
        Box::pin(answer)
    }

    fn notify(&self, notification: Notification) -> Answer<Result<(), ServiceError>> {
        let (reply, answer) = reply_future();
        let id = notification.id.as_deref().map(c);
        let (title, body) = (c(&notification.title), notification.body.as_deref().map(c));
        let info = sys::MimiNotificationInfo {
            r#type: sys::MIMI_TYPE_NOTIFICATION_INFO,
            id: id.as_ref().map_or(std::ptr::null(), |i| i.as_ptr()),
            title: title.as_ptr(),
            body: body.as_ref().map_or(std::ptr::null(), |b| b.as_ptr()),
            ..Default::default()
        };
        let mut request = sys::MimiRequest::NULL;
        let made = unsafe { (self.api.mimiShowNotification)(self.instance, &info, &mut request) };
        self.answered_by(made, request, Answered::Done(reply));
        Box::pin(answer)
    }

    fn withdraw_notification(&self, id: &str) {
        let id = c(id);
        self.ok(unsafe { (self.api.mimiWithdrawNotification)(self.instance, id.as_ptr()) });
    }

    fn on_notification_activated(&self, _handler: Rc<dyn Fn(&str)>) {
        self.gap("hearing a notification clicked");
    }

    fn on_reopen(&self, _handler: Rc<dyn Fn(&Reopen)>) {
        self.gap("hearing the app launched again");
    }

    fn tray_shown(&self) -> mitsuami_reactive::Signal<bool> {
        self.gap("whether the tray icon shows");
        mitsuami_reactive::signal(false)
    }

    fn quit(&self) {
        self.ok(unsafe { (self.api.mimiRequestExit)(self.instance) });
    }
}
