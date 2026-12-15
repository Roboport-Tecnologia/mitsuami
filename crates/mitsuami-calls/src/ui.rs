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
use mitsuami_model::command::UiEvent;
use mitsuami_model::geometry::{Insets, Point, Rect, Size, WindowSize};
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

use crate::events::Decoded;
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
    /// Each menu bar's items' handlers, a window's, the app's or the
    /// tray's, by item id.
    menus: Rc<RefCell<HashMap<MenuKey, MenuHandlers>>>,
    /// Which install of each key's menus is the current one: an older
    /// one's effect and end leave a newer one alone, as on the core.
    menu_installs: Rc<RefCell<HashMap<MenuKey, u64>>>,
    /// Windows whose menu choices a handler forwards: one each, however
    /// often their menus are installed.
    menu_windows: RefCell<std::collections::HashSet<NodeId>>,
    /// The tray's install and its effect: a newer one replaces it, and an
    /// older scope's end leaves it alone, as on the core.
    tray: Rc<RefCell<Option<(u64, mitsuami_reactive::Effect)>>>,
    next_tray: std::cell::Cell<u64>,
    /// Whether the tray icon shows, as the library last said.
    tray_shown: mitsuami_reactive::Signal<bool>,
    /// What hears a notification clicked, and the app launched again, by
    /// a token each, while their scopes live.
    notified: RefCell<Vec<(u64, NotificationHandler)>>,
    reopened: RefCell<Vec<(u64, ReopenHandler)>>,
    /// Whether the instance listener that hears them is added.
    hears_the_app: std::cell::Cell<bool>,
    /// The next menu item's id.
    next_menu_id: Rc<std::cell::Cell<u32>>,
    /// Scroll views the library made, which scroll by their axes, not
    /// their style.
    scroll_views: RefCell<std::collections::HashSet<NodeId>>,
    a11y: RefCell<HashMap<NodeId, A11yProps>>,
    props: RefCell<HashMap<NodeId, Vec<Prop>>>,
    test_ids: RefCell<HashMap<NodeId, String>>,
    gaps: RefCell<Vec<String>>,
    /// The same, to look up: a gap said again (an event each frame) costs
    /// a hash, not a walk.
    gaps_said: RefCell<std::collections::HashSet<String>>,
    /// The node event types said as undecoded, so one that comes each
    /// frame isn't formatted each time.
    undecoded: RefCell<std::collections::HashSet<sys::MimiStructureType>>,
    /// What it warned of once, not being gaps.
    warned: RefCell<Vec<String>>,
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
    /// Each ready surface's handle, whose size is kept current as the
    /// library reports it resized, as the core's backends keep theirs.
    /// Weak: the app's last handle going releases the surface.
    surface_handles: RefCell<HashMap<NodeId, mitsuami_model::surface::WeakSurfaceHandle>>,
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
        // Its tasks wait on the host's clock, as its timers fire by it.
        if let Some(made) = calls.upgrade() {
            made.executor.set_clock(Rc::new(HostClock { api, instance }));
            // It hears the host's language change from the start.
            made.hear_the_app();
            made.follow_language(None);
        }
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
            menus: Rc::default(),
            menu_installs: Rc::default(),
            menu_windows: RefCell::default(),
            tray: Rc::default(),
            next_tray: std::cell::Cell::new(1),
            tray_shown: mitsuami_reactive::signal(false),
            notified: RefCell::default(),
            reopened: RefCell::default(),
            hears_the_app: std::cell::Cell::new(false),
            next_menu_id: Rc::new(std::cell::Cell::new(1)),
            scroll_views: RefCell::default(),
            a11y: RefCell::default(),
            props: RefCell::default(),
            test_ids: RefCell::default(),
            gaps: RefCell::default(),
            gaps_said: RefCell::default(),
            undecoded: RefCell::default(),
            warned: RefCell::default(),
            handlers: RefCell::default(),
            emitted: RefCell::default(),
            observers: RefCell::default(),
            next_observer: std::cell::Cell::new(1),
            reporting: RefCell::default(),
            sizes: RefCell::default(),
            surfaces: RefCell::default(),
            surfaces_waiting: RefCell::default(),
            surface_handles: RefCell::default(),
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
            if !posted.swap(true, std::sync::atomic::Ordering::AcqRel)
                && unsafe { post(instance, Some(poll), raw as *mut c_void) } != sys::MIMI_SUCCESS
            {
                // Refused (in a draw callback, say): the next wake posts
                // again, or the tasks would never be polled.
                posted.store(false, std::sync::atomic::Ordering::Release);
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
    /// How many of its views' tasks are still running.
    pub fn pending_tasks(&self) -> usize {
        self.executor.task_count()
    }

    pub fn gaps(&self) -> Vec<String> {
        self.gaps.borrow().clone()
    }

    fn ui(&self) -> Ui {
        Ui::from_operations(self.me.upgrade().expect("mitsuami: the plug-in's Ui is gone"))
    }

    /// Says a gap once.
    fn gap(&self, what: impl Into<String>) {
        let what = what.into();
        if !self.gaps_said.borrow_mut().insert(what.clone()) {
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

    /// Says `text` to the debug messenger as a warning, once, without it
    /// being a gap in the C API.
    fn warn(&self, id: &'static str, text: &str) {
        if self.gaps_said.borrow().contains(text) || self.warned.borrow().iter().any(|w| w == text) {
            return;
        }
        self.warned.borrow_mut().push(text.to_string());
        let (id, message) = (c(id), c(text));
        let data = sys::MimiDebugMessengerCallbackData {
            r#type: sys::MIMI_TYPE_DEBUG_MESSENGER_CALLBACK_DATA,
            messageId: id.as_ptr(),
            functionName: c"mitsuami-calls".as_ptr(),
            message: message.as_ptr(),
            result: sys::MIMI_SUCCESS,
            ..Default::default()
        };
        unsafe {
            (self.api.mimiSubmitDebugMessage)(self.instance, sys::MIMI_DEBUG_MESSAGE_SEVERITY_WARNING_BIT, &data)
        };
    }

    /// A call's result: a failure is the library's to say, to the debug
    /// messenger, as for a C app's call.
    fn ok(&self, _result: sys::MimiResult) {}

    /// Whether a create call made its node. One the library refused (a
    /// list made inside a row it's building) is a gap: nothing is kept
    /// under the null handle, and calls on it are refused.
    fn made(&self, result: sys::MimiResult, kind: WidgetKind) -> bool {
        if result == sys::MIMI_SUCCESS {
            return true;
        }
        self.gap(format!("a {kind:?} the library refused to make (result {result:?})"));
        false
    }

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
        self.arm_timer();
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
            // Nothing built: no size, as on the core.
            let size = self.measured_size(node);
            let signal = self.observers.borrow_mut().get_mut(&key).map(|observer| {
                observer.node = node;
                observer.size
            });
            if let Some(signal) = signal {
                self.set_sizes(vec![(signal, size)]);
            }
        }
    }

    /// A node was made or destroyed: a watched size's target (a ref's node)
    /// may move with it, which the next turn looks at, as the core's
    /// layout looks at every watch.
    fn sizes_may_move(&self) {
        if !self.observers.borrow().is_empty() {
            self.post();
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

    /// Hands `event` to node `id`'s handlers, in its scope, and leaves what
    /// they woke for the next turn: from inside the library's build call,
    /// which refuses the calls running tasks may make.
    fn deliver(&self, id: NodeId, event: &UiEvent) {
        let handlers = self.handlers.borrow().get(&id).cloned().unwrap_or_default();
        let ui = self.ui();
        mitsuami_model::task::with_current(&ui, || {
            mitsuami_reactive::batch(|| handlers.iter().for_each(|h| h(event)));
        });
        self.post();
    }

    /// Takes `list`'s `RowHidden(key)` from the events waiting for the next
    /// turn: whether one was.
    fn take_waiting_hidden(&self, list: NodeId, key: RowKey) -> bool {
        let mut emitted = self.emitted.borrow_mut();
        let before = emitted.len();
        emitted.retain(|(of, event)| !(*of == list && *event == UiEvent::RowHidden(key)));
        emitted.len() != before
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
        self.scroll_views.borrow_mut().remove(&id);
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
        if self.rows.borrow_mut().remove(&id).is_some() {
            LISTS.with(|l| l.borrow_mut().remove(&id.raw()));
        }
        self.surfaces.borrow_mut().retain(|s| *s != id);
        self.surfaces_waiting.borrow_mut().retain(|s| *s != id);
        self.surface_handles.borrow_mut().remove(&id);
        self.windows_heard.borrow_mut().remove(&id);
        self.menu_windows.borrow_mut().remove(&id);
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

/// What hears a notification clicked, by its id.
type NotificationHandler = Rc<dyn Fn(&str)>;
/// What hears the app launched again.
type ReopenHandler = Rc<dyn Fn(&Reopen)>;

/// The host's clock (`mimiGetInstanceTime`): what its timers fire by.
struct HostClock {
    api: &'static sys::Api,
    instance: sys::MimiInstance,
}

impl mitsuami_model::task::Clock for HostClock {
    fn now(&self) -> Duration {
        let mut micros = 0u64;
        unsafe { (self.api.mimiGetInstanceTime)(self.instance, &mut micros) };
        Duration::from_micros(micros)
    }
}

/// A menu bar's items' handlers, by item id.
type MenuHandlers = HashMap<u32, Rc<dyn Fn()>>;

/// Handlers that run in the scope their menu was installed from, while
/// it lives, as the core runs them.
fn scoped(handlers: Vec<(u32, Rc<dyn Fn()>)>, scope: Option<mitsuami_reactive::Owner>) -> MenuHandlers {
    handlers
        .into_iter()
        .map(|(id, handler)| {
            let handler: Rc<dyn Fn()> = Rc::new(move || match scope {
                Some(scope) if scope.is_alive() => scope.with(|| handler()),
                _ => handler(),
            });
            (id, handler)
        })
        .collect()
}

/// Whose menus: a window's own, the app's menu bar, or the tray's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum MenuKey {
    Window(NodeId),
    App,
    Tray,
}

thread_local! {
    /// The calls' side of each instance, which its app menus' listener
    /// finds by the instance in its `userData`.
    static APP_MENUS: RefCell<HashMap<u64, Weak<Calls>>> = RefCell::default();
}

/// An app's event about no node (`mimiAddInstanceListener`): a
/// notification clicked, or the app launched again, to the views that hear
/// them.
unsafe extern "C" fn app_event(event: *const sys::MimiEventDataBaseHeader, user: *mut c_void) {
    guard("app_event", || {
        let Some(event) = (unsafe { event.as_ref() }) else { return };
        let Some(calls) = APP_MENUS.with(|m| m.borrow().get(&(user as u64)).and_then(Weak::upgrade)) else { return };
        let text = |p: *const std::ffi::c_char| {
            if p.is_null() {
                String::new()
            } else {
                unsafe { std::ffi::CStr::from_ptr(p) }.to_string_lossy().into_owned()
            }
        };
        let list = |count: u32, items: *const *const std::ffi::c_char| -> Vec<*const std::ffi::c_char> {
            if items.is_null() {
                Vec::new()
            } else {
                unsafe { std::slice::from_raw_parts(items, count as usize) }.to_vec()
            }
        };
        let ui = calls.ui();
        match event.r#type {
            sys::MIMI_TYPE_EVENT_DATA_NOTIFICATION_ACTIVATED => {
                let e = unsafe { &*(event as *const _ as *const sys::MimiEventDataNotificationActivated) };
                let id = text(e.id);
                let handlers: Vec<_> = calls.notified.borrow().iter().map(|(_, h)| h.clone()).collect();
                mitsuami_model::task::with_current(&ui, || handlers.iter().for_each(|h| h(&id)));
            }
            sys::MIMI_TYPE_EVENT_DATA_REOPENED => {
                let e = unsafe { &*(event as *const _ as *const sys::MimiEventDataReopened) };
                let args = list(e.argumentCount, e.arguments).into_iter().map(text).collect();
                let files = list(e.fileCount, e.files).into_iter().filter_map(path).collect();
                let reopen = Reopen::new(args, path(e.workingDirectory), files);
                let handlers: Vec<_> = calls.reopened.borrow().iter().map(|(_, h)| h.clone()).collect();
                mitsuami_model::task::with_current(&ui, || handlers.iter().for_each(|h| h(&reopen)));
            }
            sys::MIMI_TYPE_EVENT_DATA_LANGUAGE_CHANGED => {
                let e = unsafe { &*(event as *const _ as *const sys::MimiEventDataLanguageChanged) };
                calls.follow_language(Some(text(e.language)));
            }
            _ => {}
        }
    });
}

/// A tray icon as `MimiTrayInfo` has it: a theme's name, an image's file
/// or bytes, and those of one for dark backgrounds.
#[derive(Default)]
struct TrayIconParts {
    name: Option<CString>,
    file: Option<CString>,
    data: Option<std::sync::Arc<[u8]>>,
    dark_file: Option<CString>,
    dark_data: Option<std::sync::Arc<[u8]>>,
    /// A file's path had a NUL, so it's left out.
    nul_path: bool,
}

impl TrayIconParts {
    fn of(icon: &mitsuami_model::app_info::AppIcon) -> TrayIconParts {
        use mitsuami_model::app_info::AppIcon;
        let mut parts = TrayIconParts::default();
        match icon {
            AppIcon::File(path) => {
                parts.file = path_bytes(path);
                parts.nul_path = parts.file.is_none();
            }
            AppIcon::Bytes(bytes) => parts.data = Some(bytes.clone()),
            AppIcon::Named { name, image } => {
                parts = image.as_deref().map(TrayIconParts::of).unwrap_or_default();
                parts.name = Some(c(name));
            }
            AppIcon::Themed { light, dark } => {
                parts = TrayIconParts::of(light);
                let dark = TrayIconParts::of(dark);
                (parts.dark_file, parts.dark_data) = (dark.file, dark.data);
                parts.nul_path |= dark.nul_path;
            }
        }
        parts
    }
}

/// The app's menu bar's or the tray's choice (`mimiSetMenuListener`): runs
/// its item's handler.
unsafe extern "C" fn app_menu_chosen(event: *const sys::MimiEventDataBaseHeader, user: *mut c_void) {
    guard("app_menu_chosen", || {
        let Some(event) = (unsafe { event.as_ref() }) else { return };
        if event.r#type != sys::MIMI_TYPE_EVENT_DATA_MENU_ITEM_CHOSEN {
            return;
        }
        let chosen = unsafe { &*(event as *const _ as *const sys::MimiEventDataMenuItemChosen) };
        let key = if chosen.menu == sys::MIMI_MENU_TARGET_TRAY { MenuKey::Tray } else { MenuKey::App };
        let Some(calls) = APP_MENUS.with(|m| m.borrow().get(&(user as u64)).and_then(Weak::upgrade)) else { return };
        let handler = calls.menus.borrow().get(&key).and_then(|h| h.get(&chosen.itemId).cloned());
        if let Some(handler) = handler {
            let ui = calls.ui();
            mitsuami_model::task::with_current(&ui, || handler());
        }
    });
}

/// The row moves a list or tree is made with, as `moveFlags`.
fn move_flags(props: &[Prop]) -> sys::MimiRowMoveFlags {
    props
        .iter()
        .find_map(|p| match p {
            Prop::RowMoves(moves) => Some(
                if moves.onto_rows { sys::MIMI_ROW_MOVE_ONTO_ROWS_BIT } else { 0 }
                    | if moves.between_rows { sys::MIMI_ROW_MOVE_BETWEEN_ROWS_BIT } else { 0 },
            ),
            _ => None,
        })
        .unwrap_or(0)
}

/// A rectangle as the C API has it.
fn rect(r: Rect) -> sys::MimiRect2Df {
    sys::MimiRect2Df {
        offset: sys::MimiOffset2Df { x: r.origin.x, y: r.origin.y },
        extent: sys::MimiExtent2Df { width: r.size.width, height: r.size.height },
    }
}

fn flag(on: bool) -> sys::MimiBool32 {
    if on { sys::MIMI_TRUE } else { sys::MIMI_FALSE }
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
        let Some((surface, has_handles)) = crate::surface::acquire(calls.api, calls.instance, node(listener.id)) else {
            return;
        };
        // The host's choice, not a gap in the C API: the surface still
        // reports its size, with nothing to present to, as on a platform
        // without one.
        if !has_handles {
            calls.warn(
                "MIMI-calls-surface-handles",
                "a GPU surface has no handles: the instance enabled none of the surface extensions",
            );
        }
        let s = ready.size;
        surface.set_size(SurfaceSize { width: s.width, height: s.height, scale: s.scale });
        calls.surface_handles.borrow_mut().insert(listener.id, surface.downgrade());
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
    let listener_ref = unsafe { &*listener };
    match unsafe { crate::events::decode(event) } {
        // The node is gone, and its handler with it.
        Decoded::Destroyed => {
            let listener = unsafe { Box::from_raw(listener) };
            if let Some(calls) = listener.calls.upgrade() {
                calls.forget(listener.id);
            }
        }
        Decoded::Event(event) => {
            if let Some(calls) = listener_ref.calls.upgrade() {
                // The handle's size first, which the handlers may read.
                if let UiEvent::SurfaceResized(size) = &event
                    && let Some(handle) = calls.surface_handles.borrow().get(&listener_ref.id)
                {
                    handle.set_size(*size);
                }
                calls.dispatch(listener_ref.id, &event);
            }
        }
        // One of the node's keys, as the view set them.
        Decoded::Key(index) => {
            if let Some(calls) = listener_ref.calls.upgrade() {
                // Only the key is cloned: the node's props may be a list's rows.
                let key = calls.props.borrow().get(&listener_ref.id).and_then(|held| {
                    held.iter().find_map(|p| match p {
                        Prop::Keys(keys) => keys.get(index).cloned(),
                        _ => None,
                    })
                });
                match key {
                    Some(key) => calls.dispatch(listener_ref.id, &UiEvent::Key(key)),
                    None => calls.gap(format!("a key the node wasn't given, at {index}")),
                }
            }
        }
        // An extension's own events (numbered from 1000000000, §10) are
        // its to hear: only the core's are the calls' to decode.
        Decoded::Other if event.r#type >= 1_000_000_000 => {}
        Decoded::Other => {
            if let Some(calls) = listener_ref.calls.upgrade()
                && calls.undecoded.borrow_mut().insert(event.r#type)
            {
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
            Carried::Path(property, path) => match path_bytes(&path) {
                Some(value) => self.ok(unsafe { (api.mimiSetTextProperty)(n, property, value.as_ptr()) }),
                None => self.gap(NUL_PATH),
            },
            Carried::Bool(property, value) => self.ok(unsafe { (api.mimiSetBoolProperty)(n, property, flag(value)) }),
            Carried::Number(property, value) => self.ok(unsafe { (api.mimiSetNumberProperty)(n, property, value) }),
            Carried::Enum(property, value) => self.ok(unsafe { (api.mimiSetEnumProperty)(n, property, value) }),
            Carried::Color(property, value) => {
                self.ok(unsafe { (api.mimiSetColorProperty)(n, property, table::color_value(value)) });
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
                let held = self.props.borrow();
                let (mut min, mut max, mut step) = (0.0, 100.0, 0.0);
                for p in held.get(&id).into_iter().flatten().chain([&prop]) {
                    match p {
                        Prop::Range { min: lo, max: hi } => (min, max) = (*lo, *hi),
                        Prop::Step(s) => step = s.unwrap_or(0.0),
                        _ => {}
                    }
                }
                // No borrow held into the library, whose events run views' code.
                drop(held);
                self.ok(unsafe { (api.mimiSetNumberRange)(n, min, max, step) });
            }
            Carried::Call(_) if matches!(prop, Prop::Rows(_)) => {
                let Prop::Rows(keys) = &prop else { unreachable!() };
                self.rows.borrow_mut().insert(id, keys.clone());
                let keys: Vec<u64> = keys.iter().map(|k| k.0).collect();
                let count = u32::try_from(keys.len()).unwrap_or(u32::MAX);
                self.ok(unsafe { (api.mimiSetRows)(n, count, keys.as_ptr()) });
            }
            Carried::Call(_) if matches!(prop, Prop::TreeRows(_)) => {
                let Prop::TreeRows(rows) = &prop else { unreachable!() };
                self.set_tree_rows(id, rows);
            }
            Carried::Call(_) if matches!(prop, Prop::TreeLoading(_)) => {
                let Prop::TreeLoading(now) = &prop else { unreachable!() };
                let was = self
                    .props
                    .borrow()
                    .get(&id)
                    .and_then(|held| {
                        held.iter().find_map(|p| match p {
                            Prop::TreeLoading(rows) => Some(rows.clone()),
                            _ => None,
                        })
                    })
                    .unwrap_or_default();
                for row in was.iter().filter(|r| !now.contains(r)) {
                    self.ok(unsafe { (api.mimiSetTreeRowLoading)(n, row.0, sys::MIMI_FALSE) });
                }
                for row in now.iter().filter(|r| !was.contains(r)) {
                    self.ok(unsafe { (api.mimiSetTreeRowLoading)(n, row.0, sys::MIMI_TRUE) });
                }
            }
            Carried::Call(_) if matches!(prop, Prop::Keys(_)) => {
                let Prop::Keys(keys) = &prop else { unreachable!() };
                let keys: Vec<sys::MimiShortcut> = keys.iter().map(crate::menus::shortcut).collect();
                self.ok(unsafe { (api.mimiSetKeys)(n, keys.len() as u32, keys.as_ptr()) });
            }
            Carried::Call(_) if matches!(prop, Prop::Selected(_)) => {
                let Prop::Selected(keys) = &prop else { unreachable!() };
                let keys: Vec<u64> = keys.iter().map(|k| k.0).collect();
                let count = u32::try_from(keys.len()).unwrap_or(u32::MAX);
                self.ok(unsafe { (api.mimiSetRowSelection)(n, count, keys.as_ptr()) });
            }
            // Given with the list as it's made.
            Carried::Made(_) if matches!(prop, Prop::EstimatedRowHeight(_) | Prop::RowMoves(_)) => {}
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
                    self.ok(unsafe { (api.mimiSetTableSort)(n, 0, sys::MIMI_SORT_ORDER_NONE) });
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
            Carried::Call(_) if matches!(prop, Prop::FileDrop(_)) => {
                let Prop::FileDrop(drop) = &prop else { unreachable!() };
                let Some(drop) = drop else {
                    self.ok(unsafe { (api.mimiSetFileDrop)(n, std::ptr::null()) });
                    return self.held(id, prop);
                };
                let extensions: Vec<CString> = drop.extensions.iter().flatten().map(|e| c(e)).collect();
                let pointers: Vec<*const std::ffi::c_char> = extensions.iter().map(|e| e.as_ptr()).collect();
                let mut flags = if drop.folders { sys::MIMI_FILE_DROP_FOLDERS_BIT } else { 0 };
                if drop.extensions.is_none() {
                    flags |= sys::MIMI_FILE_DROP_ANY_FILE_BIT;
                }
                let info = sys::MimiFileDropInfo {
                    r#type: sys::MIMI_TYPE_FILE_DROP_INFO,
                    flags,
                    extensionCount: pointers.len() as u32,
                    extensions: pointers.as_ptr(),
                    ..Default::default()
                };
                self.ok(unsafe { (api.mimiSetFileDrop)(n, &info) });
            }
            Carried::Call(_) if matches!(prop, Prop::Suggestions(_)) => {
                let Prop::Suggestions(all) = &prop else { unreachable!() };
                let titles: Vec<CString> = all.iter().map(|s| c(&s.title)).collect();
                let details: Vec<Option<CString>> = all.iter().map(|s| s.detail.as_deref().map(c)).collect();
                let title_pointers: Vec<_> = titles.iter().map(|t| t.as_ptr()).collect();
                let detail_pointers: Vec<_> =
                    details.iter().map(|d| d.as_ref().map_or(std::ptr::null(), |d| d.as_ptr())).collect();
                let count = all.len() as u32;
                self.ok(unsafe {
                    (api.mimiSetSuggestions)(n, count, title_pointers.as_ptr(), detail_pointers.as_ptr())
                });
            }
            Carried::Call(_) if matches!(prop, Prop::VectorIcon(_)) => {
                let Prop::VectorIcon(icon) = &prop else { unreachable!() };
                match icon {
                    None => self.ok(unsafe { (api.mimiSetVectorIcon)(n, std::ptr::null(), std::ptr::null()) }),
                    Some(icon) => {
                        let data = c(&icon.data());
                        let view_box = rect(icon.view_box());
                        self.ok(unsafe { (api.mimiSetVectorIcon)(n, data.as_ptr(), &view_box) });
                    }
                }
            }
            Carried::Call(_) if matches!(prop, Prop::Image(_)) => {
                let Prop::Image(mitsuami_model::widget::ImageSource::Pixels(pixels)) = &prop else {
                    unreachable!("a file is a text property")
                };
                let info = sys::MimiImagePixels {
                    r#type: sys::MIMI_TYPE_IMAGE_PIXELS,
                    width: pixels.width(),
                    height: pixels.height(),
                    rowPitch: 0,
                    scale: pixels.scale_factor(),
                    data: pixels.rgba().as_ptr(),
                    ..Default::default()
                };
                self.ok(unsafe { (api.mimiSetImagePixels)(n, &info) });
            }
            Carried::Call(_) if matches!(prop, Prop::Cursor(_)) => {
                let Prop::Cursor(mitsuami_model::widget::Cursor::Image { pixels, hotspot }) = &prop else {
                    unreachable!("the others are an enum property")
                };
                let info = sys::MimiImagePixels {
                    r#type: sys::MIMI_TYPE_IMAGE_PIXELS,
                    width: pixels.width(),
                    height: pixels.height(),
                    rowPitch: 0,
                    scale: pixels.scale_factor(),
                    data: pixels.rgba().as_ptr(),
                    ..Default::default()
                };
                let at = sys::MimiOffset2Df { x: hotspot.x, y: hotspot.y };
                self.ok(unsafe { (api.mimiSetCursorImage)(n, &info, at) });
            }
            Carried::Call(_) if matches!(prop, Prop::Frame(_)) => {
                let Prop::Frame(frame) = &prop else { unreachable!() };
                let at = frame.position.unwrap_or(Point::new(0.0, 0.0));
                let r = rect(Rect::new(at.x, at.y, frame.size.width, frame.size.height));
                self.ok(unsafe { (api.mimiSetWindowFrame)(n, r, flag(frame.position.is_some())) });
            }
            Carried::Call(_) if matches!(prop, Prop::MinSize(_)) => {
                let Prop::MinSize(size) = &prop else { unreachable!() };
                let size = sys::MimiExtent2Df { width: size.width, height: size.height };
                self.ok(unsafe { (api.mimiSetWindowMinSize)(n, size) });
            }
            Carried::Call(_) if matches!(prop, Prop::Modal { .. }) => {
                let Prop::Modal { owner, modality } = &prop else { unreachable!() };
                let modality = match modality {
                    mitsuami_model::widget::Modality::Window => sys::MIMI_MODALITY_OWNER,
                    mitsuami_model::widget::Modality::Application => sys::MIMI_MODALITY_APPLICATION,
                };
                let owner = owner.map_or(sys::MimiNode::NULL, node);
                self.ok(unsafe { (api.mimiSetWindowModal)(n, owner, modality) });
            }
            Carried::Call(_) if matches!(prop, Prop::Sections(_)) => {
                let Prop::Sections(sections) = &prop else { unreachable!() };
                let optional = |text: &Option<String>| text.as_deref().map(c);
                let ptr = |text: &Option<CString>| text.as_ref().map_or(std::ptr::null(), |t| t.as_ptr());
                // What the structs point to, kept until the call returns.
                let mut texts = Vec::new();
                let mut menus = Vec::new();
                let mut item_lists = Vec::new();
                for section in sections {
                    let mut items = Vec::new();
                    for item in &section.items {
                        let (title, icon, subtitle) =
                            (Some(c(&item.title)), optional(&item.icon), optional(&item.subtitle));
                        let menu = crate::menus::Items::new(&item.menu);
                        items.push(sys::MimiSidebarItem {
                            r#type: sys::MIMI_TYPE_SIDEBAR_ITEM,
                            title: ptr(&title),
                            icon: ptr(&icon),
                            subtitle: ptr(&subtitle),
                            menuItemCount: menu.count(),
                            menuItems: menu.as_ptr(),
                            ..Default::default()
                        });
                        texts.extend([title, icon, subtitle]);
                        menus.push(menu);
                    }
                    item_lists.push(items);
                }
                let titles: Vec<Option<CString>> = sections.iter().map(|s| optional(&s.title)).collect();
                let all: Vec<sys::MimiSidebarSection> = sections
                    .iter()
                    .zip(&item_lists)
                    .zip(&titles)
                    .map(|((_, items), title)| sys::MimiSidebarSection {
                        r#type: sys::MIMI_TYPE_SIDEBAR_SECTION,
                        title: ptr(title),
                        itemCount: items.len() as u32,
                        items: items.as_ptr(),
                        ..Default::default()
                    })
                    .collect();
                self.ok(unsafe { (api.mimiSetSidebarSections)(n, all.len() as u32, all.as_ptr()) });
                drop((texts, menus));
            }
            Carried::Call(_) if matches!(prop, Prop::RowFiles(_)) => {
                let Prop::RowFiles(files) = &prop else { unreachable!() };
                let rows: Vec<sys::MimiRowKey> = files.iter().map(|(row, _)| row.0).collect();
                let Some(paths) = files.iter().map(|(_, path)| path_bytes(path)).collect::<Option<Vec<CString>>>()
                else {
                    self.gap(NUL_PATH);
                    self.held(id, prop);
                    return;
                };
                let pointers: Vec<_> = paths.iter().map(|p| p.as_ptr()).collect();
                self.ok(unsafe { (api.mimiSetRowFiles)(n, rows.len() as u32, rows.as_ptr(), pointers.as_ptr()) });
            }
            Carried::Call(call) if self.first_gap(&prop) => self.gap(format!("{} by {call}", prop_name(&prop))),
            Carried::Made(how) if self.first_gap(&prop) => self.gap(format!("{} as {how} sets it", prop_name(&prop))),
            Carried::Elsewhere(why) if self.first_gap(&prop) => self.gap(format!("{}: {why}", prop_name(&prop))),
            Carried::Gap(what) if self.first_gap(&prop) => self.gap(what),
            // Said once already, for this kind of prop.
            Carried::Call(_) | Carried::Made(_) | Carried::Elsewhere(_) | Carried::Gap(_) => {}
        }
        self.held(id, prop);
    }

    /// Keeps `prop` as the node's, as the calls' side mirrors them.
    fn held(&self, id: NodeId, prop: Prop) {
        self.track(id);
        let mut props = self.props.borrow_mut();
        let held = props.entry(id).or_default();
        held.retain(|p| p.key() != prop.key());
        held.push(prop);
    }
}

impl Calls {
    /// Installs a menu bar, a window's or the app's: sent again when its
    /// reactive parts change, for as long as the current scope lives; a
    /// choice runs its item's handler, in that scope. It goes with the scope.
    fn install_menu_bar(&self, key: MenuKey, menu: MenuBar) {
        let install = {
            let mut installs = self.menu_installs.borrow_mut();
            let next = installs.get(&key).copied().unwrap_or(0) + 1;
            installs.insert(key, next);
            next
        };
        let current = {
            let installs = self.menu_installs.clone();
            move || installs.borrow().get(&key).copied() == Some(install)
        };
        let still = current.clone();
        let scope = mitsuami_reactive::Owner::current();
        let window = match key {
            MenuKey::Window(window) => node(window),
            _ => sys::MimiNode::NULL,
        };
        let me = self.me.clone();
        let mut ids = Vec::new();
        mitsuami_reactive::effect(move || {
            let Some(calls) = me.upgrade() else { return };
            // Replaced: what it reads changing sends nothing.
            if !still() {
                return;
            }
            let next = calls.next_menu_id.clone();
            let mut new_id = || {
                let id = next.get();
                next.set(id + 1);
                id
            };
            let (data, handlers) = menu.collect(&mut ids, &mut new_id);
            calls.menus.borrow_mut().insert(key, scoped(handlers, scope));
            let entries: Vec<_> = data.menus.into_iter().map(mitsuami_model::services::MenuEntry::Submenu).collect();
            let items = crate::menus::Items::new(&entries);
            calls.ok(unsafe { (calls.api.mimiSetMenuBar)(calls.instance, window, items.count(), items.as_ptr()) });
        });
        let (menus, me) = (self.menus.clone(), self.me.clone());
        mitsuami_reactive::on_cleanup(move || {
            // A newer install of these menus stays.
            if !current() {
                return;
            }
            menus.borrow_mut().remove(&key);
            // A destroyed window's menus went with it.
            let gone = |calls: &Calls| matches!(key, MenuKey::Window(window) if !calls.exists(window));
            if let Some(calls) = me.upgrade().filter(|calls| !gone(calls)) {
                calls.ok(unsafe { (calls.api.mimiSetMenuBar)(calls.instance, window, 0, std::ptr::null()) });
            }
        });
    }

    /// Hears the app's menu bar's or the tray's choices in the app's place:
    /// they're about no node, so only the app's callback would.
    fn listen_to_app_menus(&self, target: sys::MimiMenuTarget) {
        APP_MENUS.with(|m| m.borrow_mut().insert(self.instance.0, self.me.clone()));
        let user = self.instance.0 as usize as *mut c_void;
        self.ok(unsafe { (self.api.mimiSetMenuListener)(self.instance, target, Some(app_menu_chosen), user) });
    }

    /// Whether the plug-in's translations are in the host's language
    /// (`language`, or `mimiGetLanguage`'s). Linked into the host, they're
    /// the host's own. A plug-in built as a library of its own has its own
    /// copy of mitsuami-model, with no localization the calls could set:
    /// its language is the toolkit's, a gap until the C API's translations
    /// (`mimiTranslate`) back it.
    fn follow_language(&self, language: Option<String>) {
        let host = language.or_else(|| {
            let mut count = 0;
            let get = self.api.mimiGetLanguage;
            if unsafe { get(self.instance, 0, &mut count, std::ptr::null_mut()) } != sys::MIMI_SUCCESS {
                return None;
            }
            let mut bytes = vec![0u8; count as usize];
            let read = unsafe { get(self.instance, count, &mut count, bytes.as_mut_ptr().cast()) };
            (read == sys::MIMI_SUCCESS).then(|| {
                let end = bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len());
                String::from_utf8_lossy(&bytes[..end]).into_owned()
            })
        });
        let ours = mitsuami_reactive::untrack(|| mitsuami_model::l10n::language().to_string());
        if host.is_some_and(|host| host != ours) {
            self.gap("the host's language, which a plug-in's own copy of mitsuami-model's translations can't follow");
        }
    }

    /// Hears the app's events about no node, a notification clicked and
    /// the app launched again, as the app does (`mimiAddInstanceListener`).
    fn hear_the_app(&self) {
        if self.hears_the_app.replace(true) {
            return;
        }
        APP_MENUS.with(|m| m.borrow_mut().insert(self.instance.0, self.me.clone()));
        let user = self.instance.0 as usize as *mut c_void;
        self.ok(unsafe { (self.api.mimiAddInstanceListener)(self.instance, Some(app_event), user) });
    }

    /// Reads whether the tray icon shows.
    fn read_tray_shown(&self) {
        let mut shown = sys::MIMI_FALSE;
        if unsafe { (self.api.mimiGetTrayShown)(self.instance, &mut shown) } == sys::MIMI_SUCCESS {
            let shown = shown != sys::MIMI_FALSE;
            if self.tray_shown.get_untracked() != shown {
                self.tray_shown.set(shown);
            }
        }
    }

    /// A scroll view, by `mimiCreateScrollView`, along the axes it's made
    /// with. The library makes its content too; the model's view gives its
    /// own, as on the core, so the library's goes.
    fn create_scroll_view(&self, props: Vec<Prop>) -> NodeId {
        use mitsuami_model::widget::ScrollAxes;
        let axes = props
            .iter()
            .find_map(|p| match p {
                Prop::ScrollAxes(axes) => Some(*axes),
                _ => None,
            })
            .unwrap_or(ScrollAxes::Vertical);
        let info = sys::MimiScrollViewCreateInfo {
            r#type: sys::MIMI_TYPE_SCROLL_VIEW_CREATE_INFO,
            axes: match axes {
                ScrollAxes::Vertical => sys::MIMI_SCROLL_AXES_VERTICAL,
                ScrollAxes::Horizontal => sys::MIMI_SCROLL_AXES_HORIZONTAL,
                ScrollAxes::Both => sys::MIMI_SCROLL_AXES_BOTH,
            },
            ..Default::default()
        };
        let (mut scroll, mut content) = (sys::MimiNode::NULL, sys::MimiNode::NULL);
        let made = unsafe { (self.api.mimiCreateScrollView)(self.instance, &info, &mut scroll, &mut content) };
        if !self.made(made, WidgetKind::ScrollView) {
            return id(sys::MimiNode::NULL);
        }
        self.ok(unsafe { (self.api.mimiDestroyNode)(content) });
        let id = id(scroll);
        self.scroll_views.borrow_mut().insert(id);
        for prop in props {
            match prop {
                // Made with it.
                Prop::ScrollAxes(_) => self.held(id, prop),
                prop => self.set(id, prop),
            }
        }
        id
    }

    /// A tree, by `mimiCreateTree`: the library builds each row as it shows
    /// it, through `build_row`, as a list's.
    fn create_tree(&self, props: Vec<Prop>) -> NodeId {
        let estimate = props.iter().find_map(|p| match p {
            Prop::EstimatedRowHeight(h) => Some(*h),
            _ => None,
        });
        let info = sys::MimiTreeCreateInfo {
            r#type: sys::MIMI_TYPE_TREE_CREATE_INFO,
            estimatedRowHeight: estimate.unwrap_or(0.0),
            moveFlags: move_flags(&props),
            pfnBuildRow: Some(build_row),
            ..Default::default()
        };
        let mut tree = sys::MimiNode::NULL;
        let made = unsafe { (self.api.mimiCreateTree)(self.instance, &info, &mut tree) };
        if !self.made(made, WidgetKind::Tree) {
            return id(sys::MimiNode::NULL);
        }
        let id = id(tree);
        self.register_list(id);
        self.rows.borrow_mut().insert(id, Vec::new());
        for prop in props {
            self.set(id, prop);
        }
        id
    }

    /// A tree's rows as they show, given to the library as it has them: its
    /// top rows, each open row's children, and which are open.
    fn set_tree_rows(&self, tree: NodeId, rows: &[mitsuami_model::widget::TreeRow]) {
        let n = node(tree);
        let item = |row: &mitsuami_model::widget::TreeRow| sys::MimiTreeItem {
            r#type: sys::MIMI_TYPE_TREE_ITEM,
            key: row.row.0,
            flags: if row.expandable { sys::MIMI_TREE_ITEM_OPENS_BIT } else { 0 },
            ..Default::default()
        };
        let under = |parent: Option<RowKey>| -> Vec<sys::MimiTreeItem> {
            rows.iter().filter(|r| r.parent == parent).map(item).collect()
        };
        let roots = under(None);
        self.ok(unsafe { (self.api.mimiSetTreeRoots)(n, roots.len() as u32, roots.as_ptr()) });
        // Parents come before their children: each open row's, empty ones
        // too (a folder with nothing in it).
        for open in rows.iter().filter(|r| r.expandable && r.expanded) {
            let children = under(Some(open.row));
            self.ok(unsafe { (self.api.mimiSetTreeChildren)(n, open.row.0, children.len() as u32, children.as_ptr()) });
        }
        let open: Vec<sys::MimiRowKey> = rows.iter().filter(|r| r.expanded).map(|r| r.row.0).collect();
        self.ok(unsafe { (self.api.mimiSetTreeExpanded)(n, open.len() as u32, open.as_ptr()) });
        self.rows.borrow_mut().insert(tree, rows.iter().map(|r| r.row).collect());
    }

    /// Keeps a list, table or tree for the library's build calls, until it
    /// goes: heard, so `forget` lets it go.
    fn register_list(&self, id: NodeId) {
        LISTS.with(|l| {
            let mut lists = l.borrow_mut();
            // Another instance's calls that ended leave theirs behind.
            lists.retain(|_, calls| calls.strong_count() > 0);
            lists.insert(id.raw(), self.me.clone());
        });
        self.track(id);
    }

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
            moveFlags: move_flags(&props),
            pfnBuildRow: Some(build_row),
            ..Default::default()
        };
        let mut list = sys::MimiNode::NULL;
        let made = unsafe { (self.api.mimiCreateList)(self.instance, &info, &mut list) };
        if !self.made(made, WidgetKind::List) {
            return id(sys::MimiNode::NULL);
        }
        let id = id(list);
        self.register_list(id);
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
            self.deliver(list, &UiEvent::RowHidden(key));
        }
        // Or its old row went first, its end waiting for the next turn: the
        // list hears it now, before the new one, or it'd keep the key
        // mounted in the row that went and leave this one empty.
        if self.take_waiting_hidden(list, key) {
            self.deliver(list, &UiEvent::RowHidden(key));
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
        let made = unsafe { (self.api.mimiCreateTable)(self.instance, &info, &mut table) };
        if !self.made(made, WidgetKind::Table) {
            return id(sys::MimiNode::NULL);
        }
        let id = id(table);
        self.register_list(id);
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
            self.deliver(table, &UiEvent::RowHidden(key));
        }
        // Or the row's last cell went first, its end waiting for the next
        // turn: the table hears it now, as a list does in `build`.
        if self.take_waiting_hidden(table, key) {
            self.deliver(table, &UiEvent::RowHidden(key));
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
    /// Its reply, and its cancel button's index: what an alert closed
    /// unanswered gives, as the platforms' do.
    Alert(Reply<usize>, usize),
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
            Answered::Alert(..) => {}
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
        (sys::MIMI_TYPE_EVENT_DATA_ALERT_ANSWERED, Answered::Alert(reply, cancel)) => {
            let e = unsafe { &*(event as *const _ as *const sys::MimiEventDataAlertAnswered) };
            // An alert cancelled (its window gone, the app ending) answers its
            // cancel button, the last, as a platform's closed with its
            // window does and the core's: never its first, which may be the
            // destructive one.
            reply(if e.outcome == sys::MIMI_REQUEST_OUTCOME_COMPLETED { e.buttonIndex as usize } else { cancel });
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

/// A path as the C API takes it: its bytes on Unix, WTF-8 on Windows
/// (mitsuami-ffi's `paths`). `None` for one with a NUL, which C can't
/// carry: the call is left out, as clearing the property would be wrong.
fn path_bytes(path: &std::path::Path) -> Option<CString> {
    #[cfg(unix)]
    let bytes = {
        use std::os::unix::ffi::OsStrExt;
        path.as_os_str().as_bytes().to_vec()
    };
    #[cfg(windows)]
    let bytes = {
        use std::os::windows::ffi::OsStrExt;
        wide_to_wtf8(&path.as_os_str().encode_wide().collect::<Vec<u16>>())
    };
    #[cfg(not(any(unix, windows)))]
    let bytes = path.to_string_lossy().into_owned().into_bytes();
    CString::new(bytes).ok()
}

/// What a path with a NUL is, as a gap.
const NUL_PATH: &str = "a path with a NUL in it, which a C string can't carry";

/// A path's bytes, as the C API gives them; `None` for null, or on
/// Windows for bytes that aren't WTF-8.
pub(crate) fn path(bytes: *const std::ffi::c_char) -> Option<std::path::PathBuf> {
    if bytes.is_null() {
        return None;
    }
    let bytes = unsafe { std::ffi::CStr::from_ptr(bytes) }.to_bytes();
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        Some(std::path::PathBuf::from(std::ffi::OsStr::from_bytes(bytes)))
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStringExt;
        wtf8_to_wide(bytes).map(|wide| std::path::PathBuf::from(std::ffi::OsString::from_wide(&wide)))
    }
    #[cfg(not(any(unix, windows)))]
    {
        Some(std::path::PathBuf::from(String::from_utf8_lossy(bytes).into_owned()))
    }
}

/// UTF-16 that may hold lone surrogates, as WTF-8: each code point as
/// UTF-8 does, a lone surrogate as the three bytes its value would take.
#[cfg(windows)]
fn wide_to_wtf8(wide: &[u16]) -> Vec<u8> {
    let mut out = Vec::with_capacity(wide.len());
    for unit in char::decode_utf16(wide.iter().copied()) {
        match unit {
            Ok(c) => out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes()),
            Err(lone) => {
                let s = u32::from(lone.unpaired_surrogate());
                out.extend_from_slice(&[
                    0xE0 | (s >> 12) as u8,
                    0x80 | ((s >> 6) & 0x3F) as u8,
                    0x80 | (s & 0x3F) as u8,
                ]);
            }
        }
    }
    out
}

/// WTF-8 as UTF-16, or `None` if it isn't WTF-8: UTF-8, but for three-byte
/// surrogates, which mustn't pair (a pair is one four-byte code point).
#[cfg(windows)]
fn wtf8_to_wide(bytes: &[u8]) -> Option<Vec<u16>> {
    let mut wide = Vec::with_capacity(bytes.len());
    let mut i = 0;
    let continuation = |at: usize| bytes.get(at).filter(|b| *b & 0xC0 == 0x80).map(|b| u32::from(b & 0x3F));
    while i < bytes.len() {
        let b = u32::from(bytes[i]);
        let (point, len) = match b {
            0x00..=0x7F => (b, 1),
            0xC2..=0xDF => ((b & 0x1F) << 6 | continuation(i + 1)?, 2),
            0xE0..=0xEF => {
                let point = (b & 0x0F) << 12 | continuation(i + 1)? << 6 | continuation(i + 2)?;
                if point < 0x800 {
                    return None;
                }
                (point, 3)
            }
            0xF0..=0xF4 => {
                let point =
                    (b & 0x07) << 18 | continuation(i + 1)? << 12 | continuation(i + 2)? << 6 | continuation(i + 3)?;
                if !(0x10000..=0x10FFFF).contains(&point) {
                    return None;
                }
                (point, 4)
            }
            _ => return None,
        };
        if point >= 0x10000 {
            let v = point - 0x10000;
            wide.push(0xD800 | (v >> 10) as u16);
            wide.push(0xDC00 | (v & 0x3FF) as u16);
        } else {
            // A low surrogate right after a lone high one would be a pair,
            // which WTF-8 writes as one four-byte code point.
            let low = (0xDC00..=0xDFFF).contains(&point);
            if low && wide.last().is_some_and(|w| (0xD800..=0xDBFF).contains(w)) {
                return None;
            }
            wide.push(point as u16);
        }
        i += len;
    }
    Some(wide)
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
        self.sizes_may_move();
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
        if kind == WidgetKind::ScrollView {
            return self.create_scroll_view(props);
        }
        if kind == WidgetKind::Tree {
            return self.create_tree(props);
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
            let result = unsafe { (self.api.mimiCreateNode)(self.instance, &info, &mut made) };
            if !self.made(result, kind) {
                return id(sys::MimiNode::NULL);
            }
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
        let (sizing, size) = table::window_sizing_value(size);
        let info = sys::MimiWindowCreateInfo {
            r#type: sys::MIMI_TYPE_WINDOW_CREATE_INFO,
            title: title.as_ptr(),
            size,
            sizing,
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
        let scrolls = self.scroll_views.borrow().contains(&id);
        for gap in &laid.gaps {
            // A scroll view the library made scrolls by its axes.
            if !(scrolls && gap.starts_with("a style's scrolling")) {
                self.gap(*gap);
            }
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
        let role = a11y.role.map_or(sys::MIMI_A11Y_ROLE_DEFAULT, table::a11y_role_value);
        self.ok(unsafe { (self.api.mimiSetA11yRole)(n, role) });
        let label = a11y.labelled_by.map_or(sys::MimiNode::NULL, node);
        self.ok(unsafe { (self.api.mimiSetA11yLabelledBy)(n, label) });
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
        // destroys its own). Taken out last, so the count never dips below
        // the new one: a tab view would clamp its chosen page to it.
        // Appending or removing one moves only it: the places compared are
        // among the children staying, wherever the leaving ones are.
        let mut full = self.children(parent);
        if full == children {
            return;
        }
        let staying: std::collections::HashSet<NodeId> = children.iter().copied().collect();
        // A scroll view holds one node and a window one sidebar: the one
        // leaving such a place goes first, or the library refuses the new.
        let parent_kind = self.kind(parent);
        full.retain(|c| {
            let one_slot = match parent_kind {
                Some(WidgetKind::ScrollView) => true,
                Some(WidgetKind::Window) => self.kind(*c) == Some(WidgetKind::Sidebar),
                _ => false,
            };
            if staying.contains(c) || !one_slot {
                return true;
            }
            self.ok(unsafe { (self.api.mimiDetachNode)(node(*c)) });
            false
        });
        let mut now: Vec<NodeId> = full.iter().copied().filter(|c| staying.contains(c)).collect();
        for (i, child) in children.iter().enumerate() {
            if now.get(i) == Some(child) {
                continue;
            }
            // Right after the one before it, in the library's list without
            // it, which is how the library counts the index.
            full.retain(|c| c != child);
            let at = match i {
                0 => 0,
                _ => full.iter().position(|c| *c == children[i - 1]).map_or(full.len(), |p| p + 1),
            };
            self.insert_child(parent, *child, Some(at));
            full.insert(at, *child);
            now.retain(|c| c != child);
            now.insert(i.min(now.len()), *child);
        }
        for gone in full.into_iter().filter(|c| !staying.contains(c)) {
            self.ok(unsafe { (self.api.mimiDetachNode)(node(gone)) });
        }
    }

    fn destroy(&self, id: NodeId) {
        self.sizes_may_move();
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
        // A node brings its window forward, as on the core; one in no
        // window yet waits for it there.
        let Some(window) = self.window_of(id) else { return };
        self.ok(unsafe { (self.api.mimiPresentWindow)(node(window)) });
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

    fn delays_spinners(&self) -> bool {
        true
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

    fn set_window_menu(&self, window: NodeId, menu: MenuBar) {
        // Once per window: an install's end drops its menus, not this.
        if self.menu_windows.borrow_mut().insert(window) {
            let menus = self.menus.clone();
            self.add_handler(
                window,
                Rc::new(move |event: &UiEvent| {
                    if let UiEvent::MenuItem(id) = event {
                        let key = MenuKey::Window(window);
                        let handler = menus.borrow().get(&key).and_then(|h| h.get(id).cloned());
                        if let Some(handler) = handler {
                            handler();
                        }
                    }
                }),
            );
        }
        self.install_menu_bar(MenuKey::Window(window), menu);
    }

    fn set_menu(&self, menu: MenuBar) {
        self.listen_to_app_menus(sys::MIMI_MENU_TARGET_MENU_BAR);
        self.install_menu_bar(MenuKey::App, menu);
    }

    fn set_tray(&self, tray: TrayIcon) {
        // As the core installs it: sent again when its reactive parts
        // change, for as long as the current scope lives; it goes with it.
        self.listen_to_app_menus(sys::MIMI_MENU_TARGET_TRAY);
        let scope = mitsuami_reactive::Owner::current();
        let me = self.me.clone();
        let mut ids = Vec::new();
        let effect = mitsuami_reactive::effect(move || {
            let Some(calls) = me.upgrade() else { return };
            let next = calls.next_menu_id.clone();
            let mut new_id = || {
                let id = next.get();
                next.set(id + 1);
                id
            };
            let (entries, handlers) = tray.menu.collect_entries(&mut ids, &mut new_id);
            calls.menus.borrow_mut().insert(MenuKey::Tray, scoped(handlers, scope));
            let items = crate::menus::Items::new(&entries);
            let (title, tooltip) = (c(&tray.title.get()), c(&tray.tooltip.get()));
            let icon = tray.icon.as_ref().map(|icon| TrayIconParts::of(&icon.get())).unwrap_or_default();
            if icon.nul_path {
                calls.gap(NUL_PATH);
            }
            let pointer = |text: &Option<CString>| text.as_ref().map_or(std::ptr::null(), |t| t.as_ptr());
            let bytes = |data: &Option<std::sync::Arc<[u8]>>| {
                data.as_ref().map_or((0, std::ptr::null()), |d| (d.len() as u32, d.as_ptr()))
            };
            let ((data_size, data), (dark_size, dark_data)) = (bytes(&icon.data), bytes(&icon.dark_data));
            let info = sys::MimiTrayInfo {
                r#type: sys::MIMI_TYPE_TRAY_INFO,
                title: title.as_ptr(),
                iconName: pointer(&icon.name),
                iconFile: pointer(&icon.file),
                iconDataSize: data_size,
                iconData: data,
                darkIconFile: pointer(&icon.dark_file),
                darkIconDataSize: dark_size,
                darkIconData: dark_data,
                tooltip: tooltip.as_ptr(),
                itemCount: items.count(),
                items: items.as_ptr(),
                ..Default::default()
            };
            calls.ok(unsafe { (calls.api.mimiSetTray)(calls.instance, &info) });
            calls.read_tray_shown();
        });
        // A tray set again replaces this one: the old one's parts changing
        // send nothing more.
        let token = self.next_tray.replace(self.next_tray.get() + 1);
        let replaced = self.tray.borrow_mut().replace((token, effect));
        if let Some((_, replaced)) = replaced {
            replaced.dispose();
        }
        let (tray, menus, me) = (self.tray.clone(), self.menus.clone(), self.me.clone());
        mitsuami_reactive::on_cleanup(move || {
            // A newer tray stays.
            let effect = {
                let mut tray = tray.borrow_mut();
                if tray.as_ref().is_none_or(|(shown, _)| *shown != token) {
                    return;
                }
                tray.take().map(|(_, effect)| effect)
            };
            if let Some(effect) = effect {
                effect.dispose();
            }
            menus.borrow_mut().remove(&MenuKey::Tray);
            if let Some(calls) = me.upgrade() {
                calls.ok(unsafe { (calls.api.mimiRemoveTray)(calls.instance) });
                calls.read_tray_shown();
            }
        });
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
        let cancel = alert.effective_buttons().len().saturating_sub(1);
        self.answered_by(made, request, Answered::Alert(reply, cancel));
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
        let start = request.start_folder.as_deref().and_then(|folder| {
            let start = path_bytes(folder);
            if start.is_none() {
                self.gap(NUL_PATH);
            }
            start
        });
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
        let Some(paths) = paths.iter().map(|p| path_bytes(p)).collect::<Option<Vec<CString>>>() else {
            self.gap(NUL_PATH);
            reply(Err(ServiceError::Failed(NUL_PATH.into())));
            return Box::pin(answer);
        };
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
            Launch::Path(path) => match path_bytes(path) {
                Some(path) => (sys::MIMI_LAUNCH_TARGET_PATH, path),
                None => {
                    self.gap(NUL_PATH);
                    reply(Err(ServiceError::Failed(NUL_PATH.into())));
                    return Box::pin(answer);
                }
            },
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

    fn on_notification_activated(&self, handler: Rc<dyn Fn(&str)>) {
        self.hear_the_app();
        let token = self.next_menu_id.get() as u64;
        self.next_menu_id.set(self.next_menu_id.get() + 1);
        self.notified.borrow_mut().push((token, handler));
        let me = self.me.clone();
        mitsuami_reactive::on_cleanup(move || {
            if let Some(calls) = me.upgrade() {
                calls.notified.borrow_mut().retain(|(t, _)| *t != token);
            }
        });
    }

    fn on_reopen(&self, handler: Rc<dyn Fn(&Reopen)>) {
        self.hear_the_app();
        let token = self.next_menu_id.get() as u64;
        self.next_menu_id.set(self.next_menu_id.get() + 1);
        self.reopened.borrow_mut().push((token, handler));
        let me = self.me.clone();
        mitsuami_reactive::on_cleanup(move || {
            if let Some(calls) = me.upgrade() {
                calls.reopened.borrow_mut().retain(|(t, _)| *t != token);
            }
        });
    }

    fn tray_shown(&self) -> mitsuami_reactive::Signal<bool> {
        self.read_tray_shown();
        self.tray_shown
    }

    fn quit(&self) {
        self.ok(unsafe { (self.api.mimiRequestExit)(self.instance) });
    }
}
