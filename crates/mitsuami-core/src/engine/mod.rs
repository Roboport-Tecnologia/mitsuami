//! The retained node tree and the update pipeline.
//!
//! The core tree is the source of truth. Backends mirror its *native* part:
//! every node except fragments, which are spliced into their nearest native
//! ancestor. Changes queue [`Command`]s; [`Core::commit`] resolves styles, syncs
//! native children, applies the batch, runs layout and sends the new frames.

mod accessibility;
mod build;
mod focus;
mod layout;
mod ops;
mod pipeline;
mod queries;
mod scroll;
mod services;
mod styles;
mod taffy_style;
mod tree;

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::{Rc, Weak};

use taffy::TaffyTree;

use crate::a11y::A11yProps;
use crate::app_info::AppInfo;
use crate::backend::{Backend, EventSink, PlatformMetrics};
use crate::command::{Command, UiEvent};
use crate::custom::CustomProps;
use crate::geometry::{Insets, Point, Rect, Size};
use crate::services::Services;
use crate::style::Style;
use crate::task::{Clock, Executor, Sleep, TaskHandle};
use crate::widget::{NodeId, Prop, RowKey, WidgetKind};

pub use mitsuami_model::ui::{Operations, Ui, WeakUi};
pub use ops::UiCore;

/// A window's toolbar items and sidebar, and popovers, are the platform's
/// to place, around its content or by their parent: they aren't in their
/// parent's layout box.
fn in_chrome(kind: WidgetKind) -> bool {
    matches!(kind, WidgetKind::ToolbarItem | WidgetKind::Sidebar | WidgetKind::Popover)
}

pub(crate) type Handler = Rc<dyn Fn(&UiEvent)>;
type Handler0 = Rc<dyn Fn()>;
/// Runs with the id of a notification the user clicked.
type NotificationHandler = Rc<dyn Fn(&str)>;
/// Runs with a later launch of a single-instance app.
type ReopenHandler = Rc<dyn Fn(&crate::services::Reopen)>;

struct Node {
    kind: WidgetKind,
    parent: Option<NodeId>,
    children: Vec<NodeId>,
    /// Native nodes only: the flattened children last sent to the backend.
    native_children: Vec<NodeId>,
    native_parent: Option<NodeId>,
    props: Vec<Prop>,
    style: Style,
    a11y: A11yProps,
    test_id: Option<String>,
    tab_index: Option<u32>,
    handlers: Vec<Handler>,
    taffy: Option<taffy::NodeId>,
    /// Relative to the native parent.
    frame: Rect,
    /// Whether the backend has been sent a frame: a node laid out at zero
    /// (hidden from the start) still gets one, so the backend hides it.
    framed: bool,
    /// Windows only: content size.
    window_size: Size,
    /// Windows only: how the height follows the content.
    fit: Fit,
    /// Windows following their content only: the heights the core gave the
    /// window, oldest first: the last the platform reported, and the ones
    /// since that it hasn't yet.
    heights: Vec<f32>,
    /// ScrollViews, Lists and Tables only: how far the content is scrolled.
    scroll_offset: Point,
    /// Lists only: the width the platform gives their rows, if not their own.
    row_width: Option<f32>,
    /// Trees only: how far the platform indents their rows' content.
    tree_indent: crate::TreeIndent,
    /// ScrollViews only: where the platform's viewport is in the frame.
    viewport_insets: Insets,
    /// ScrollViews only: where it would be with every scroll bar it may
    /// show shown, which its natural size counts whether they show or not.
    bar_room: Insets,
    /// Tables only: the widths the platform gives their columns' cells.
    column_widths: Option<Vec<f32>>,
    /// Tables only: their rows' heights without their cells that fill
    /// them, as the platform reported them.
    row_heights: BTreeMap<RowKey, f32>,
    /// Tabs and groups only: the size of their tab strip, or heading, and
    /// border, with no content.
    strip: Size,
    /// Groups only: where the backend puts their content, if not where
    /// the metrics say.
    insets: Option<crate::Insets>,
    /// Drawn custom widgets only: the size their drawing was made at, until
    /// their props or the metrics change.
    drawn_at: Option<Size>,
}

/// How a window's height follows its content (`WindowSize`).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Fit {
    None,
    /// At the first layout.
    Once,
    Follow {
        until_resized: bool,
    },
}

impl Node {
    fn in_full_screen(&self) -> bool {
        crate::find_prop!(self.props, FullScreen).unwrap_or(false)
    }

    fn prop(&self, key: &Prop) -> Option<&Prop> {
        self.props.iter().find(|p| p.key() == key.key())
    }

    fn custom(&self) -> Option<&CustomProps> {
        self.props.iter().find_map(|p| match p {
            Prop::Custom(custom) => Some(custom),
            _ => None,
        })
    }

    /// Drawn custom widgets are measured and drawn by the core.
    fn drawn(&self) -> Option<&CustomProps> {
        self.custom().filter(|c| c.is_drawn())
    }
}

struct Inner {
    backend: Box<dyn Backend>,
    events: EventSink,
    metrics: PlatformMetrics,
    nodes: BTreeMap<NodeId, Node>,
    taffy: TaffyTree<NodeId>,
    pending: Vec<Command>,
    /// The nodes whose `Create` is in `pending`, so props set on the others
    /// don't look for theirs.
    created: std::collections::HashSet<NodeId>,
    /// Focus requests, sent after the structure of the batch: a node focused
    /// right after it's built isn't in a window yet.
    pending_focus: Vec<NodeId>,
    /// Nodes whose windows code asked to bring forward.
    pending_present: Vec<NodeId>,
    /// Text selections asked for, sent after the focus requests.
    pending_selections: Vec<(NodeId, std::ops::Range<usize>)>,
    windows: Vec<NodeId>,
    /// Windows destroyed since the last commit, whose dialogs the services
    /// close before the batch goes out.
    destroyed_windows: Vec<NodeId>,
    styles_dirty: bool,
    resync: BTreeSet<NodeId>,
    /// Each menu bar's item handlers: the app's (`None`) and windows'.
    menu_handlers: BTreeMap<Option<NodeId>, std::collections::HashMap<u32, Handler0>>,
    /// The effect keeping each menu bar up to date.
    menu_effects: BTreeMap<Option<NodeId>, mitsuami_reactive::Effect>,
    /// How many menus each target has had installed: a scope that ends
    /// takes its menus away only if none came after them.
    menu_installs: BTreeMap<Option<NodeId>, u64>,
    /// Menu item ids are unique across every bar.
    next_menu_id: u32,
    /// Menu items chosen, waiting for their handlers. In a cell of its
    /// own: the platform may choose one while the tree is borrowed (GTK
    /// runs a menu's action at once when a test presses its shortcut).
    menu_queue: Rc<RefCell<std::collections::VecDeque<u32>>>,
    /// The app's Quit item in each menu bar (the app's, `None`, or a
    /// window's), if it has one that's enabled.
    quit_items: BTreeMap<Option<NodeId>, u32>,
    /// What runs when the user clicks a notification, by the token
    /// `on_notification_activated` removes it with when its scope ends.
    notification_handlers: BTreeMap<u64, NotificationHandler>,
    next_notification_handler: u64,
    /// The ids of the notifications clicked, for the next dispatch.
    notification_queue: std::collections::VecDeque<String>,
    /// For the ids the core gives notifications the app didn't name.
    next_notification: u64,
    /// What runs when a single-instance app is launched again, by the
    /// token `on_reopen` removes it with when its scope ends.
    reopen_handlers: BTreeMap<u64, ReopenHandler>,
    next_reopen_handler: u64,
    /// Later launches the backend handed over, for the next dispatch.
    reopen_queue: std::collections::VecDeque<crate::services::Reopen>,
    /// The effect keeping the tray icon up to date, by the token its
    /// scope's cleanup checks it's still the one shown.
    tray_effect: Option<(u64, mitsuami_reactive::Effect)>,
    next_tray: u64,
    /// The tray menu's item handlers; ids are the menu bars'.
    tray_handlers: std::collections::HashMap<u32, Handler0>,
    /// Whether the tray icon is showing, as the backend says.
    tray_shown: mitsuami_reactive::Signal<bool>,
    /// Bumped by `set_app_info`: the tray shows the app's icon when it
    /// gives none, so it's sent again.
    app_info_changes: mitsuami_reactive::Signal<u64>,
    /// The root the Ui's own signals live in, disposed with it.
    _signals: SignalRoot,
    /// Last focus order sent, per window.
    focus_orders: BTreeMap<NodeId, Vec<NodeId>>,
    /// Whether a tab index, or what a page shown or a surface taking input
    /// changed since. The Tab order changes only with them, the tree and
    /// styles, so other commits don't walk every window for it.
    focus_dirty: bool,
    /// The focused control of each window, as reported by the backend.
    focused: BTreeMap<NodeId, NodeId>,
    /// The app keeps running while no window is open (until `quit`).
    runs_without_windows: bool,
    /// `quit` was called: the run loop ends after this turn.
    quit_requested: bool,
    /// What hears the app is about to end ([`Core::on_ending`]), and
    /// whether it has.
    ending_handlers: Vec<Rc<dyn Fn()>>,
    ending_told: bool,
    commit_scheduler: Option<Rc<dyn Fn()>>,
    commit_scheduled: bool,
    /// The backend is lent out (`Core::synthesize`, `Core::perform`):
    /// commits wait until it's back.
    lent: bool,
    /// The app's language last given to the backend.
    language: Option<crate::l10n::LanguageIdentifier>,
    /// Its direction, which windows' content inherits.
    rtl: bool,
    /// Sizes views watch (`use_size`, `use_viewport`).
    observers: BTreeMap<u64, Observer>,
    next_observer: u64,
}

/// A size a view watches: the node's it targets now, and the last reported.
struct Observer {
    target: Box<dyn Fn() -> Option<NodeId>>,
    size: mitsuami_reactive::Signal<Size>,
    last: Size,
}

/// The core: the node tree, layout and the backend, which carries out a
/// [`Ui`]'s operations for real. Shared behind the `Ui` handles that point
/// to it; a `Ui` reaches it with `Deref`.
pub struct Core {
    /// Itself, for the handles it hands out (a task's, a timer's).
    me: Weak<Core>,
    inner: RefCell<Inner>,
    executor: Executor,
    services: RefCell<Box<dyn Services>>,
    /// Kept apart from `inner`: messages are formatted while the tree is
    /// borrowed (backends title menus in `apply`).
    l10n: Rc<crate::l10n::Localization>,
}

/// Snapshot of one native node, for inspection tools and tests.
#[derive(Clone, Debug, PartialEq)]
pub struct NodeInfo {
    pub id: NodeId,
    pub kind: WidgetKind,
    pub props: Vec<Prop>,
    pub test_id: Option<String>,
    /// In window coordinates.
    pub frame: Rect,
    pub children: Vec<NodeInfo>,
}

/// The Ui's own signals' root, disposed when the Ui goes (each `Ui` made
/// one root per signal before, kept until the thread ended, as tests make
/// many). Disposing does nothing once the thread's runtime is gone.
struct SignalRoot(mitsuami_reactive::Owner);

impl Drop for SignalRoot {
    fn drop(&mut self) {
        self.0.dispose();
    }
}

impl Core {
    /// A `Ui` on a new core, over `backend`.
    pub fn start(backend: impl Backend + 'static) -> Ui {
        let mut backend: Box<dyn Backend> = Box::new(backend);
        let events = EventSink::default();
        backend.init(events.clone());
        let metrics = backend.metrics();
        let services = RefCell::new(backend.services());
        let l10n = crate::l10n::Localization::new(backend.locale());
        // In a root of their own: they live as long as the Ui, whatever
        // scope makes it.
        let signals = SignalRoot(mitsuami_reactive::Owner::new_root());
        let core = Rc::new_cyclic(|me| Core {
            me: me.clone(),
            executor: Executor::default(),
            services,
            l10n,
            inner: RefCell::new(Inner {
                backend,
                events,
                metrics,
                nodes: BTreeMap::new(),
                // Frames are rounded from where nodes are in their window
                // (`collect_frames`), not each on its own.
                taffy: {
                    let mut taffy = TaffyTree::new();
                    taffy.disable_rounding();
                    taffy
                },
                pending: Vec::new(),
                created: Default::default(),
                pending_focus: Vec::new(),
                pending_present: Vec::new(),
                pending_selections: Vec::new(),
                windows: Vec::new(),
                destroyed_windows: Vec::new(),
                styles_dirty: true,
                resync: BTreeSet::new(),
                focus_orders: BTreeMap::new(),
                focus_dirty: true,
                focused: BTreeMap::new(),
                menu_handlers: BTreeMap::new(),
                menu_effects: BTreeMap::new(),
                menu_installs: BTreeMap::new(),
                next_menu_id: 1,
                menu_queue: Default::default(),
                quit_items: BTreeMap::new(),
                notification_handlers: BTreeMap::new(),
                next_notification_handler: 1,
                notification_queue: Default::default(),
                next_notification: 1,
                reopen_handlers: BTreeMap::new(),
                next_reopen_handler: 1,
                reopen_queue: Default::default(),
                tray_effect: None,
                next_tray: 1,
                tray_handlers: Default::default(),
                tray_shown: signals.0.with(|| mitsuami_reactive::signal(false)),
                app_info_changes: signals.0.with(|| mitsuami_reactive::signal(0)),
                _signals: signals,
                runs_without_windows: false,
                quit_requested: false,
                ending_handlers: Vec::new(),
                ending_told: false,
                commit_scheduler: None,
                commit_scheduled: false,
                lent: false,
                language: None,
                rtl: false,
                observers: BTreeMap::new(),
                next_observer: 1,
            }),
        });
        // The next commit gives the backend the new language.
        let weak = Rc::downgrade(&core);
        core.l10n.set_on_change(move |_, _| {
            if let Some(core) = weak.upgrade() {
                core.changed();
            }
        });
        Ui::from_operations(core)
    }

    /// A handle to this core.
    pub(crate) fn ui(&self) -> Ui {
        Ui::from_operations(self.me.upgrade().expect("mitsuami: the Ui is gone"))
    }

    pub(crate) fn downgrade(&self) -> WeakUi {
        Ui::weak_from_operations(self.me.clone())
    }

    // ---------------------------------------------------------------- tasks

    /// Runs `future` on the UI thread, polled from [`Core::tick`]. Unlike the
    /// free [`spawn_local`](crate::task::spawn_local), it is not tied to a
    /// reactive scope; cancel it with the returned handle.
    pub fn spawn_local(&self, future: impl std::future::Future<Output = ()> + 'static) -> TaskHandle {
        self.spawn_in(future, None)
    }

    /// Spawns a task that serves the `Ui` itself for as long as it runs (a C
    /// library's event delivery): it runs as any task, but
    /// [`pending_tasks`](Self::pending_tasks) leaves it out, as no app or
    /// test waits for it.
    pub fn spawn_background(&self, future: impl std::future::Future<Output = ()> + 'static) -> TaskHandle {
        let id = self.executor.spawn(Box::pin(future), None);
        self.executor.set_background(id);
        self.changed();
        TaskHandle::new(id, self.downgrade())
    }

    pub(crate) fn spawn_in(
        &self,
        future: impl std::future::Future<Output = ()> + 'static,
        owner: Option<mitsuami_reactive::Owner>,
    ) -> TaskHandle {
        let id = self.executor.spawn(Box::pin(future), owner);
        self.changed();
        TaskHandle::new(id, self.downgrade())
    }

    /// A future that completes after `duration` on this `Ui`'s clock.
    pub fn sleep(&self, duration: std::time::Duration) -> Sleep {
        Sleep::new(self.ui(), duration)
    }

    /// The time on this `Ui`'s clock, from an arbitrary start: what
    /// [`sleep_until`](Self::sleep_until) takes.
    pub fn now(&self) -> std::time::Duration {
        self.executor.now()
    }

    /// A future that completes once this `Ui`'s clock reaches `deadline`
    /// (see [`now`](Self::now)): a schedule that doesn't drift, as each
    /// wait doesn't start late with the wake that ended the last.
    pub fn sleep_until(&self, deadline: std::time::Duration) -> Sleep {
        Sleep::until(self.ui(), deadline)
    }

    /// Replaces the clock timers use (tests install a [`ManualClock`](crate::task::ManualClock)).
    pub fn set_clock(&self, clock: Rc<dyn Clock>) {
        self.executor.set_clock(clock);
    }

    /// How to make the UI thread's run loop turn from any thread; called
    /// when a task is woken (e.g. by background work finishing).
    pub fn set_waker(&self, wake: std::sync::Arc<dyn Fn() + Send + Sync>) {
        self.executor.set_wake_ui(wake);
    }

    /// Time until the next timer fires (zero if overdue), for run loops to
    /// schedule a wake-up.
    pub fn time_to_next_timer(&self) -> Option<std::time::Duration> {
        let now = self.executor.now();
        self.executor.next_deadline().map(|deadline| deadline.saturating_sub(now))
    }

    /// The app's id, name and icon, for the platform to show. Set it
    /// before the app's first window; `App` does.
    pub fn set_app_info(&self, info: AppInfo) {
        let changes = {
            let mut inner = self.inner.borrow_mut();
            inner.backend.set_app_info(&info);
            inner.app_info_changes
        };
        changes.update(|n| *n += 1);
    }

    /// Drops every task and timer left, for a host that goes: a task
    /// waiting on a timer holds the `Ui`, and the backend with it.
    pub(crate) fn cancel_tasks(&self) {
        self.executor.cancel_all();
    }

    /// Tasks that have not finished yet.
    pub fn pending_tasks(&self) -> usize {
        self.executor.task_count()
    }

    pub fn events(&self) -> EventSink {
        self.inner.borrow().events.clone()
    }

    pub fn metrics(&self) -> PlatformMetrics {
        self.inner.borrow().metrics.clone()
    }

    /// The toolkit the backend shows views with.
    pub fn toolkit(&self) -> crate::backend::Toolkit {
        self.inner.borrow().backend.toolkit().unwrap_or_else(crate::backend::Toolkit::of_target)
    }

    // --------------------------------------------------------- localization

    /// The app's translations (`locales!`). Set them before the app's
    /// first window; `App` does. The language is chosen from them again.
    pub fn set_locales(&self, locales: crate::l10n::Locales) {
        self.l10n.set_locales(locales);
    }

    /// The languages to choose the app's from, most wanted first, in place
    /// of the user's: an app's own language setting, or a test's. `None`:
    /// the user's, as the platform lists them.
    pub fn set_languages(&self, languages: Option<Vec<String>>) {
        self.l10n.set_requested(languages);
    }

    /// The app's language: the first of the user's it has translations
    /// for, else its fallback. Tracked.
    pub fn language(&self) -> crate::l10n::LanguageIdentifier {
        self.l10n.current()
    }

    /// Messages missing from every language, and messages that failed to
    /// format, since the last call. Tests fail on them.
    pub fn take_l10n_errors(&self) -> Vec<String> {
        self.l10n.take_errors()
    }

    /// Native backends call this to learn when a commit is needed. The
    /// callback should schedule [`Core::commit`] on the run loop (e.g. before
    /// the next frame). Without a scheduler, callers commit explicitly.
    pub fn set_commit_scheduler(&self, schedule: impl Fn() + 'static) {
        self.inner.borrow_mut().commit_scheduler = Some(Rc::new(schedule));
    }

    fn changed(&self) {
        let schedule = {
            let mut inner = self.inner.borrow_mut();
            if inner.commit_scheduled {
                return;
            }
            inner.commit_scheduled = true;
            inner.commit_scheduler.clone()
        };
        if let Some(schedule) = schedule {
            schedule();
        }
    }
}
