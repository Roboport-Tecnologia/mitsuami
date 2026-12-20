//! mitsuami's C API: `mimi*` functions, `Mimi*` types and `MIMI_*`
//! constants, designed after Vulkan's and OpenXR's (`DESIGN.md`). It drives
//! the core's [`Ui`] directly: an instance runs the app, nodes are made and
//! changed through typed handles, and what happens comes back as events
//! carrying the app's own user data.
//!
//! Every call that can fail returns a `MimiResult` and changes nothing when
//! it fails; why goes to the debug messenger. Nothing panics across the
//! boundary, and no argument the app passes is undefined behaviour: null
//! pointers, wrong struct types, destroyed handles, other threads and bad
//! enum values are all errors.

// The C names: mimiCreateNode, PFN_mimiEventCallback, userData.
#![allow(non_snake_case, non_camel_case_types)]

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::ffi::{CStr, c_char, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::task::Waker;
use std::thread::ThreadId;

use mitsuami::core::{NodeId, Ui, WeakUi};

mod commands;
mod defaults;
mod drawn;
mod events;
#[doc(hidden)]
pub use inventory as __inventory;
pub mod extend;
#[doc(hidden)]
pub mod facts;
mod getters;
mod images;
mod instance;
mod kinds;
mod l10n;
mod layout;
mod lists;
mod menus;
mod nodes;
mod paths;
mod plugins;
mod props;
mod queries;
mod requests;
mod result;
mod rows;
mod sidebars;
mod surfaces;
mod tables;
mod timers;
mod trees;
mod types;
mod windows;

pub use drawn::*;
pub use events::*;
pub use getters::*;
pub use images::*;
pub use instance::*;
pub use l10n::*;
pub use layout::*;
pub use lists::*;
pub use menus::*;
pub use nodes::*;
pub use plugins::*;
pub use props::*;
pub use queries::*;
pub use requests::*;
pub use result::*;
pub use rows::*;
pub use sidebars::*;
pub use surfaces::*;
pub use tables::*;
pub use timers::*;
pub use trees::*;
pub use types::*;
pub use windows::*;

/// Why a call failed: its result code and, for the messenger, a sentence.
/// Extensions make them too: [`extend::Error`].
#[derive(Debug)]
#[doc(hidden)]
pub struct Error {
    pub code: MimiResult,
    /// What was found, the end of the message's id: `kind` in
    /// `MIMI-SetTextProperty-kind`. It never changes meaning; the message's
    /// words may.
    pub check: String,
    pub message: String,
}

impl Error {
    pub fn new(code: MimiResult, check: impl Into<String>, message: impl Into<String>) -> Error {
        Error { code, check: check.into(), message: message.into() }
    }

    /// An argument the call can't take: `MIMI_ERROR_VALIDATION_FAILURE`.
    pub fn invalid(check: impl Into<String>, message: impl Into<String>) -> Error {
        Error::new(MIMI_ERROR_VALIDATION_FAILURE, check, message)
    }

    /// A check on one argument, its id made from the argument's path (see
    /// [`check_id`]).
    pub fn of(what: &str, check: &str, message: impl Into<String>) -> Error {
        Error::invalid(check_id(what, check), message)
    }
}

/// A check's id from the argument it's about and what was checked, as
/// Vulkan's VUIDs name theirs: `alertInfo.buttons[2].type` and `type`
/// give `alertInfo-buttons-type`. Indices go, so the id is the same for
/// every element.
pub(crate) fn check_id(what: &str, check: &str) -> String {
    let mut id = String::new();
    let mut in_index = false;
    for c in what.chars() {
        match c {
            '[' => in_index = true,
            ']' => in_index = false,
            _ if in_index => {}
            '.' | ' ' | '-' => {
                if !id.ends_with('-') && !id.is_empty() {
                    id.push('-');
                }
            }
            c if c.is_ascii_alphanumeric() => id.push(c),
            _ => {}
        }
    }
    let id = id.trim_end_matches('-');
    if id.is_empty() || id == check {
        check.to_string()
    } else if check.is_empty() {
        id.to_string()
    } else {
        format!("{id}-{check}")
    }
}

#[doc(hidden)]
pub type Result<T> = std::result::Result<T, Error>;

/// What any thread may read: which instance there is, the thread it's
/// used on, and where its messages go.
pub(crate) struct Shared {
    pub instance: u64,
    pub thread: ThreadId,
    pub messenger: Option<Messenger>,
    /// The extensions the instance enabled, by name.
    pub enabled: Vec<&'static str>,
}

pub(crate) static SHARED: Mutex<Option<Shared>> = Mutex::new(None);

/// The live instance's handle (0: none) and its messenger's severities
/// (0: none), as `SHARED` has them: read on every call, event and drawing,
/// which shouldn't take its lock to find there's no messenger.
static LIVE: AtomicU64 = AtomicU64::new(0);
static HEARS: AtomicU64 = AtomicU64::new(0);

/// Notes the live instance and what its messenger hears, as `SHARED` is
/// set; 0 when it's let go of.
pub(crate) fn set_live(instance: u64, messenger: Option<Messenger>) {
    HEARS.store(messenger.map_or(0, |m| m.severities), Ordering::Release);
    LIVE.store(instance, Ordering::Release);
}

/// The app's debug messenger.
#[derive(Clone, Copy)]
pub(crate) struct Messenger {
    pub severities: MimiDebugMessageSeverityFlags,
    pub callback:
        unsafe extern "C" fn(MimiDebugMessageSeverityFlags, *const MimiDebugMessengerCallbackData, *mut c_void),
    pub user: usize,
}

/// Ids for the handles the API makes itself (timers, requests): counted
/// for the whole process, so a handle from an instance that's gone never
/// names something of a later one.
pub(crate) static NEXT_HANDLE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

pub(crate) fn next_handle() -> u64 {
    NEXT_HANDLE.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// What the instance keeps on its thread.
pub(crate) struct State {
    /// The `Ui` it drives, once running (or attached).
    pub ui: Option<WeakUi>,
    pub callback: PFN_mimiEventCallback,
    pub user: usize,
    /// The app's data for each node made through the API.
    pub nodes: HashMap<u64, usize>,
    /// What listens to each node (`mimiAddNodeListener`), with its own
    /// data, in the order added.
    pub listeners: HashMap<u64, Vec<(events::Listener, usize)>>,
    /// What hears a request's answer in the app's place
    /// (`mimiSetRequestListener`), until it has.
    pub request_listeners: HashMap<u64, (events::Listener, usize)>,
    /// What hears a timer in the app's place (`mimiSetTimerListener`).
    pub timer_listeners: HashMap<u64, (events::Listener, usize)>,
    /// What hears the app's menu bar's or the tray's choices in the app's
    /// place, by its `MimiMenuTarget` (`mimiSetMenuListener`).
    pub menu_listeners: HashMap<MimiMenuTarget, (events::Listener, usize)>,
    /// Whether its plug-ins were told it's ending (`pfnInstanceEnding`).
    pub ending_told: bool,
    /// Whether it's ending (`events::end`, or destroyed): no request or
    /// timer starts, as none would get its answer before it's gone.
    pub ending: bool,
    /// Whether its run's end ran (`events::end`): once, from the app
    /// scope's cleanup or after the platform's loop.
    pub ended: bool,
    /// What hears the instance's events about no node with the app
    /// (`mimiAddInstanceListener`), in the order added.
    pub instance_listeners: Vec<(events::Listener, usize)>,
    /// `NODE_DESTROYED` events waiting for the core's turn to end, and the
    /// task that delivers them.
    pub destroyed: VecDeque<u64>,
    /// The nodes in `destroyed`, to ask of each event.
    pub destroyed_set: std::collections::HashSet<u64>,
    /// The nodes that heard their end as the run ended: the core keeps
    /// them until the `Ui` goes, but to the app they're gone, as a node
    /// destroyed is once its `NODE_DESTROYED` comes.
    pub gone: std::collections::HashSet<u64>,
    pub waker: Option<Waker>,
    /// Tab views' titles as the app gave them: the core's follow the pages.
    pub tab_titles: HashMap<u64, Vec<String>>,
    /// A tab view's page the app chose before it had that many pages:
    /// shown once it has, as the core keeps a choice for pages to come.
    pub tab_wanted: HashMap<u64, usize>,
    pub ran: bool,
    /// Whether it was attached to a `Ui` (`attach`): once.
    pub attached: bool,
    /// Requests not answered yet, by id.
    pub requests: HashMap<u64, requests::Pending>,
    /// Each timer's task, and the `userData` it was made with.
    pub timers: HashMap<u64, (mitsuami::core::task::TaskHandle, usize)>,
    /// What hears the platform for the instance: the language, notifications
    /// clicked, relaunches.
    pub observers: Vec<mitsuami::reactive::Owner>,
    pub tray: Option<mitsuami::reactive::Owner>,
    /// The tray menu's items, as the app gave them, with its ids.
    pub tray_entries: Vec<mitsuami::core::services::MenuEntry>,
    /// Nodes that report their size, and what watches it.
    pub sizes: HashMap<u64, mitsuami::reactive::Owner>,
    /// Each menu bar's scope, by window (0: the app's): a bar ends with
    /// it, replaced, rather than with whatever scope was current when the
    /// app set it (a list's row, during its ROW_ACTIVATED).
    pub menu_bars:
        HashMap<u64, (mitsuami::reactive::Owner, mitsuami::reactive::Signal<Vec<mitsuami::core::services::MenuData>>)>,
    /// Nodes' debug names, for messages.
    pub names: HashMap<u64, std::ffi::CString>,
    /// Nodes that have been in a window, for the warning about one
    /// destroyed without ever being in one. Kept only while warnings are
    /// heard.
    pub shown: std::collections::HashSet<u64>,
    /// Nodes just put in a window, whose accessible names are checked
    /// once the turn is over.
    pub unnamed_check: Vec<u64>,
    /// How many entries `names`, `shown` and the tab maps may hold before
    /// [`State::prune`] looks for nodes gone.
    pub prune_at: usize,
}

impl State {
    /// Lets go of what's kept for nodes gone that never sent
    /// `NODE_DESTROYED`, which takes it out for the others: nodes the app
    /// didn't make (a row's container, a Rust view's) can be named, shown
    /// and chosen in too. Only once they've doubled since, so it costs
    /// little for each entry added.
    pub(crate) fn prune(&mut self, ui: &Ui) {
        let held = self.names.len() + self.shown.len() + self.tab_titles.len() + self.tab_wanted.len();
        if held < self.prune_at {
            return;
        }
        // A node waiting for its NODE_DESTROYED keeps its name until then.
        let nodes = &self.nodes;
        let keep = |id: u64| nodes.contains_key(&id) || ui.exists(NodeId::from_raw(id));
        self.names.retain(|id, _| keep(*id));
        self.shown.retain(|id| keep(*id));
        self.tab_titles.retain(|id, _| keep(*id));
        self.tab_wanted.retain(|id, _| keep(*id));
        let held = self.names.len() + self.shown.len() + self.tab_titles.len() + self.tab_wanted.len();
        self.prune_at = (held * 2).max(256);
    }
}

thread_local! {
    pub(crate) static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

thread_local! {
    /// How deep the library is in callbacks the platform runs while it
    /// applies the turn's changes: a tweak, a native view's `pfnCreate`.
    static MID_TURN: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    /// Whether the call running may run in a [`mid_turn`] callback.
    static MID_TURN_ALLOWED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Runs `f`, a call that may run in a [`mid_turn`] callback.
pub(crate) fn mid_turn_allowed<R>(f: impl FnOnce() -> R) -> R {
    // Put back in a drop, as a panic `api` catches would skip it.
    struct Outer(bool);
    impl Drop for Outer {
        fn drop(&mut self) {
            MID_TURN_ALLOWED.set(self.0);
        }
    }
    let _outer = Outer(MID_TURN_ALLOWED.replace(true));
    f()
}

/// Runs `f`, a callback into the app the platform runs while it applies
/// the turn's changes: calls back into the library fail meanwhile, as the
/// tree is being changed under them.
pub(crate) fn mid_turn<R>(f: impl FnOnce() -> R) -> R {
    MID_TURN.set(MID_TURN.get() + 1);
    // A callback the platform runs inside an allowed call (a XAML property
    // set from a tweak running another tweak) is held to the rule too.
    let allowed = MID_TURN_ALLOWED.replace(false);
    struct Done(bool);
    impl Drop for Done {
        fn drop(&mut self) {
            MID_TURN.set(MID_TURN.get() - 1);
            MID_TURN_ALLOWED.set(self.0);
        }
    }
    let _done = Done(allowed);
    f()
}

/// An error once the instance is ending ([`State::ending`]): a request
/// or timer started then would get its answer after `INSTANCE_ENDED`, or
/// never, and a node made then would never send `NODE_DESTROYED`.
pub(crate) fn not_ending() -> Result<()> {
    if STATE.with(|s| s.borrow().as_ref().is_some_and(|s| s.ending)) {
        return Err(Error::new(
            MIMI_ERROR_CALL_ORDER_INVALID,
            "ending",
            "the instance is ending: nothing starts that would outlive it (a node, a window, a request, a timer)",
        ));
    }
    Ok(())
}

/// Notes that the instance is ending ([`not_ending`]).
pub(crate) fn start_ending() {
    STATE.with(|s| {
        if let Some(s) = s.borrow_mut().as_mut() {
            s.ending = true;
        }
    });
}

/// An error in a [`mid_turn`] callback.
fn not_mid_turn() -> Result<()> {
    if MID_TURN.get() > 0 && !MID_TURN_ALLOWED.get() {
        return Err(Error::new(
            MIMI_ERROR_CALL_ORDER_INVALID,
            "mid-turn",
            "called from a tweak or a native view's create callback, which the platform runs while it \
             changes the tree: they may make no mimi calls but those made for them (mimiLoadQmlROP)",
        ));
    }
    Ok(())
}

/// The handles a call was given, by parameter name, for the trace.
pub(crate) type Handles<'a> = &'a [(&'static str, u64)];

/// Runs `f` as the API function `name`, given `handles`: its error, or a
/// panic, becomes a result code and a message to the messenger; at
/// VERBOSE, the call and its result are traced.
pub(crate) fn api(name: &'static str, handles: Handles, f: impl FnOnce() -> Result<()>) -> MimiResult {
    api_to(None, name, handles, f)
}

/// [`api`], telling `messenger` about a failure when there's no
/// instance's to tell: `mimiCreateInstance`'s own.
pub(crate) fn api_to(
    messenger: Option<Messenger>,
    name: &'static str,
    handles: Handles,
    f: impl FnOnce() -> Result<()>,
) -> MimiResult {
    let outer = ABOUT.replace(None);
    let result = catch_unwind(AssertUnwindSafe(|| {
        // Posting only queues, under its own lock: a draw callback or a
        // tweak may post what it can't do now.
        if !matches!(name, "mimiPostEvent" | "mimiPostCallback") {
            drawn::may_call(name)?;
            not_mid_turn()?;
        }
        f()
    }));
    let about = ABOUT.replace(outer);
    let code = match &result {
        Ok(Ok(())) => MIMI_SUCCESS,
        Ok(Err(error)) => error.code,
        Err(_) => MIMI_ERROR_RUNTIME_FAILURE,
    };
    trace_call(messenger, name, handles, code, about);
    let error = match result {
        Ok(Ok(())) => return MIMI_SUCCESS,
        Ok(Err(error)) => error,
        Err(panic) => {
            let text = panic
                .downcast_ref::<&str>()
                .map(|s| s.to_string())
                .or_else(|| panic.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "a panic".to_string());
            Error::new(MIMI_ERROR_RUNTIME_FAILURE, "internal", format!("internal error: {text}"))
        }
    };
    let messenger = messenger.or_else(current_messenger);
    let message =
        Message { function: name, check: &error.check, result: error.code, text: &error.message, node: about };
    report(messenger, MIMI_DEBUG_MESSAGE_SEVERITY_ERROR_BIT, &message);
    error.code
}

thread_local! {
    /// The node the call running is about: the first one it looked up.
    static ABOUT: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
}

/// Notes the node the running call is about, if it has none yet.
pub(crate) fn about(node: u64) {
    if ABOUT.get().is_none() && node != 0 {
        ABOUT.set(Some(node));
    }
}

/// The instance's messenger, if it has one.
pub(crate) fn current_messenger() -> Option<Messenger> {
    SHARED.lock().ok().and_then(|s| s.as_ref().and_then(|s| s.messenger))
}

/// Whether anything hears messages of `severity`: the messenger, if it asked
/// for them, or stderr, which hears warnings and errors when there's none.
/// A check that only warns runs only then.
pub(crate) fn heard(severity: MimiDebugMessageSeverityFlags) -> bool {
    match HEARS.load(Ordering::Acquire) {
        0 => severity >= MIMI_DEBUG_MESSAGE_SEVERITY_WARNING_BIT,
        hears => hears & severity != 0,
    }
}

/// Whether the messenger hears VERBOSE, read without `SHARED`'s lock:
/// calls and events are traced only then.
pub(crate) fn tracing() -> bool {
    HEARS.load(Ordering::Acquire) & MIMI_DEBUG_MESSAGE_SEVERITY_VERBOSE_BIT != 0
}

/// What the library says: about a call to `function`, its id
/// `MIMI-<function without mimi>-<check>`.
pub(crate) struct Message<'a> {
    pub function: &'a str,
    pub check: &'a str,
    pub result: MimiResult,
    pub text: &'a str,
    /// The node it's about, if any.
    pub node: Option<u64>,
}

impl Message<'_> {
    pub fn id(&self) -> String {
        let function = self.function.strip_prefix("mimi").unwrap_or(self.function);
        format!("MIMI-{function}-{}", self.check)
    }
}

/// Tells the messenger (or, without one, stderr) a message.
pub(crate) fn report(messenger: Option<Messenger>, severity: MimiDebugMessageSeverityFlags, message: &Message) {
    match messenger {
        Some(m) if m.severities & severity != 0 => {
            let id = c_string(&message.id());
            let function = c_string(message.function);
            let text = c_string(message.text);
            let node = message.node.unwrap_or(0);
            let name = node_name(node);
            let data = MimiDebugMessengerCallbackData {
                r#type: MIMI_TYPE_DEBUG_MESSENGER_CALLBACK_DATA,
                next: std::ptr::null(),
                messageId: id.as_ptr(),
                functionName: function.as_ptr(),
                message: text.as_ptr(),
                result: message.result,
                node: MimiNode(node),
                nodeName: name.as_ref().map_or(std::ptr::null(), |n| n.as_ptr()),
            };
            unsafe { (m.callback)(severity, &data, m.user as *mut c_void) };
        }
        Some(_) => {}
        None if severity >= MIMI_DEBUG_MESSAGE_SEVERITY_WARNING_BIT => {
            let node = match message.node.map(|n| (n, node_name(n))) {
                Some((_, Some(name))) => format!(" (node {:?})", name.to_string_lossy()),
                Some((n, None)) => format!(" (node {n})"),
                None => String::new(),
            };
            eprintln!("mitsuami: {}: {}{node} [{}]", message.function, message.text, message.id())
        }
        None => {}
    }
}

/// At VERBOSE: a call, its handles and its result, as a binding's author
/// wants to see when a wrapper misbehaves.
fn trace_call(messenger: Option<Messenger>, name: &str, handles: Handles, code: MimiResult, about: Option<u64>) {
    if messenger.is_none() && !tracing() {
        return;
    }
    let messenger = messenger.or_else(current_messenger);
    if messenger.is_none_or(|m| m.severities & MIMI_DEBUG_MESSAGE_SEVERITY_VERBOSE_BIT == 0) {
        return;
    }
    let args: Vec<String> = handles.iter().map(|(name, value)| format!("{name} {value}")).collect();
    let text = format!("{name}({}) -> {}", args.join(", "), result::name_of(code));
    let message = Message { function: name, check: "call", result: code, text: &text, node: about };
    report(messenger, MIMI_DEBUG_MESSAGE_SEVERITY_VERBOSE_BIT, &message);
}

/// Warns the messenger, if it listens for warnings: something allowed
/// that's probably a mistake, about `node` if any. The call succeeded.
pub(crate) fn warn(function: &str, check: &str, node: Option<u64>, text: &str) {
    if heard(MIMI_DEBUG_MESSAGE_SEVERITY_WARNING_BIT) {
        let message = Message { function, check, result: MIMI_SUCCESS, text, node };
        report(current_messenger(), MIMI_DEBUG_MESSAGE_SEVERITY_WARNING_BIT, &message);
    }
}

/// The debug name the app gave a node, if any and on the instance's thread.
pub(crate) fn node_name(node: u64) -> Option<std::ffi::CString> {
    if node == 0 {
        return None;
    }
    STATE.try_with(|s| s.try_borrow().ok()?.as_ref()?.names.get(&node).cloned()).ok().flatten()
}

/// `text` as a C string, cut at a NUL in it.
pub(crate) fn c_string(text: &str) -> std::ffi::CString {
    let end = text.find('\0').unwrap_or(text.len());
    std::ffi::CString::new(&text[..end]).expect("no NUL left")
}

/// An error unless a reserved `flags` field is 0: it has no bits yet, and
/// a later version's may mean what this one can't do.
pub(crate) fn reserved_flags(flags: MimiFlags64, what: &str) -> Result<()> {
    if flags != 0 {
        return Err(Error::of(what, "reserved", format!("{what} is {flags:#x}: it's reserved, and takes 0")));
    }
    Ok(())
}

/// An error unless this thread has the instance: the one calls are made on.
pub(crate) fn on_instance_thread() -> Result<()> {
    let ours = STATE.with(|s| s.borrow().is_some());
    if ours {
        return Ok(());
    }
    let exists = SHARED.lock().map(|s| s.is_some()).unwrap_or(false);
    Err(if exists {
        Error::new(MIMI_ERROR_WRONG_THREAD, "thread", "called on another thread than the instance's")
    } else {
        Error::new(
            MIMI_ERROR_CALL_ORDER_INVALID,
            "no-instance",
            "there's no instance: create one with mimiCreateInstance",
        )
    })
}

/// The `Ui` the instance drives, on its thread, once it's running.
pub(crate) fn ui() -> Result<Ui> {
    on_instance_thread()?;
    let (ui, ran) = STATE.with(|s| {
        let s = s.borrow();
        let s = s.as_ref().expect("checked");
        (s.ui.as_ref().and_then(WeakUi::upgrade), s.ran)
    });
    ui.ok_or_else(|| {
        Error::new(
            MIMI_ERROR_CALL_ORDER_INVALID,
            if ran { "run-ended" } else { "not-running" },
            if ran {
                "the instance's run has ended"
            } else {
                "the instance isn't running: make nodes from MIMI_TYPE_EVENT_DATA_INSTANCE_READY on"
            },
        )
    })
}

/// The node `handle` names, with its `Ui`: an error for the null handle and
/// for nodes that are gone.
pub(crate) fn node(handle: MimiNode) -> Result<(Ui, NodeId)> {
    about(handle.0);
    let ui = ui()?;
    if handle.0 == 0 {
        return Err(Error::new(MIMI_ERROR_HANDLE_INVALID, "node-null", "a node is MIMI_NULL_HANDLE"));
    }
    let id = NodeId::from_raw(handle.0);
    if !ui.exists(id) || STATE.with(|s| s.borrow().as_ref().is_some_and(|s| s.gone.contains(&handle.0))) {
        return Err(Error::new(
            MIMI_ERROR_HANDLE_INVALID,
            "node-destroyed",
            format!("node {} doesn't exist: it was destroyed", handle.0),
        ));
    }
    Ok((ui, id))
}

/// Sets a prop on a node, if its kind takes it: a property set on a kind
/// that never takes it (a checkbox's `CHECKED` on a text) is a validation
/// failure, as mitsuami's Rust builders don't compile it. Which kinds take
/// which is the core's table, `Prop::applies_to`.
pub(crate) fn set_prop(ui: &Ui, id: NodeId, prop: mitsuami::core::Prop) -> Result<()> {
    check_prop(ui, id, &prop)?;
    ui.set_prop(id, prop);
    Ok(())
}

/// An error unless `id`'s kind takes `prop`.
pub(crate) fn check_prop(ui: &Ui, id: NodeId, prop: &mitsuami::core::Prop) -> Result<()> {
    let kind = ui.kind(id).expect("checked to exist");
    if prop.applies_to(kind) {
        return Ok(());
    }
    let debug = format!("{prop:?}");
    let name = debug.split(['(', ' ', '{']).next().unwrap_or_default();
    Err(Error::of("property", "kind", format!("node {} is a {kind:?}, which doesn't take {name}", id.raw())))
}

/// A string the app passed: UTF-8 and NUL-terminated; null is empty.
///
/// # Safety
/// `ptr` is null or points to a NUL-terminated string.
pub(crate) unsafe fn text(ptr: *const c_char, what: &str) -> Result<String> {
    utf8(unsafe { bytes(ptr) }, what)
}

/// The bytes of a NUL-terminated string the app passed; null is none.
///
/// # Safety
/// `ptr` is null or points to a NUL-terminated string, which outlives the
/// bytes.
pub(crate) unsafe fn bytes<'a>(ptr: *const c_char) -> &'a [u8] {
    if ptr.is_null() { &[] } else { unsafe { CStr::from_ptr(ptr) }.to_bytes() }
}

/// `bytes` as text: an error unless they're UTF-8.
pub(crate) fn utf8(bytes: &[u8], what: &str) -> Result<String> {
    std::str::from_utf8(bytes).map(str::to_owned).map_err(|_| Error::of(what, "utf8", format!("{what} isn't UTF-8")))
}

/// An array the app passed: `count` items at `ptr`, which may be null only
/// when `count` is 0.
///
/// # Safety
/// `ptr` points to `count` items, or `count` is 0.
pub(crate) unsafe fn array<'a, T>(ptr: *const T, count: u32, what: &str) -> Result<&'a [T]> {
    if count == 0 {
        return Ok(&[]);
    }
    if ptr.is_null() {
        return Err(Error::of(what, "null", format!("{what} is NULL with a count of {count}")));
    }
    Ok(unsafe { std::slice::from_raw_parts(ptr, count as usize) })
}

/// A `MimiBool32`: false when 0, true otherwise, as C's own tests are, so
/// `flags & MASK` passes as it reads.
pub(crate) fn boolean(value: MimiBool32) -> bool {
    value != MIMI_FALSE
}

/// An error if any of `values` (named `what`) is NaN or an infinity: a
/// position or size that reaches the layout or the platform must be a
/// number.
pub(crate) fn finite(what: &str, values: &[f64]) -> Result<()> {
    match values.iter().find(|v| !v.is_finite()) {
        Some(v) => Err(Error::of(what, "finite", format!("{what} takes finite numbers, not {v}"))),
        None => Ok(()),
    }
}

/// How far from 0 a length or position the app gives may be, in points:
/// past it, the layout's sums would reach infinity in f32s. No screen
/// comes near it.
pub(crate) const MAX_POINTS: f64 = 1e7;

/// [`finite`], and each within [`MAX_POINTS`] of 0: a size or position
/// in points.
pub(crate) fn points(what: &str, values: &[f64]) -> Result<()> {
    finite(what, values)?;
    match values.iter().find(|v| v.abs() > MAX_POINTS) {
        Some(v) => Err(Error::of(what, "range", format!("{what} is at most {MAX_POINTS} points either way, not {v}"))),
        None => Ok(()),
    }
}

/// A struct the app passes in, starting with `type` and `next`: what
/// [`extend::input`] checks. `mimi_structure!` implements it.
#[doc(hidden)]
pub trait InStructure {
    const TYPE: MimiStructureType;
    const NAME: &'static str;
    fn header(&self) -> (MimiStructureType, *const c_void);
}

/// Implements [`InStructure`] for structs whose first fields are `type` and
/// `next`.
#[macro_export]
macro_rules! mimi_structure {
    ($($ty:ident = $tag:ident),* $(,)?) => {$(
        impl $crate::InStructure for $ty {
            const TYPE: $crate::MimiStructureType = $tag;
            const NAME: &'static str = stringify!($tag);
            fn header(&self) -> ($crate::MimiStructureType, *const std::ffi::c_void) {
                (self.r#type, self.next as *const std::ffi::c_void)
            }
        }
    )*};
}
pub(crate) use mimi_structure as in_structure;

/// The struct at `ptr`, checked: non-null, its `type` right, and nothing
/// chained on `next` but `allowed` structs, which it returns.
///
/// # Safety
/// `ptr` is null or points to a `T`, whose chain is of valid structs.
pub(crate) unsafe fn input<'a, T: InStructure>(
    ptr: *const T,
    what: &str,
    allowed: &[MimiStructureType],
) -> Result<(&'a T, Vec<(MimiStructureType, *const c_void)>)> {
    let value = unsafe { ptr.as_ref() }.ok_or_else(|| Error::of(what, "null", format!("{what} is NULL")))?;
    let (ty, next) = value.header();
    if ty != T::TYPE {
        return Err(Error::of(what, "type", format!("{what}.type is {ty}, not {} ({})", T::NAME, T::TYPE)));
    }
    let chain = unsafe { chain(next, what, allowed)? };
    Ok((value, chain))
}

/// The structs chained on `next`: each must be one of `allowed`, once.
///
/// # Safety
/// `next` is null or points to a struct starting with `type` and `next`.
pub(crate) unsafe fn chain(
    mut next: *const c_void,
    what: &str,
    allowed: &[MimiStructureType],
) -> Result<Vec<(MimiStructureType, *const c_void)>> {
    let mut found: Vec<(MimiStructureType, *const c_void)> = Vec::new();
    while !next.is_null() {
        let header = unsafe { &*(next as *const MimiBaseInStructure) };
        if !allowed.contains(&header.r#type) {
            return Err(Error::of(
                what,
                "next",
                format!("{what} has a struct of type {} chained on it, which it doesn't take", header.r#type),
            ));
        }
        if found.iter().any(|(t, _)| *t == header.r#type) {
            return Err(Error::of(
                what,
                "next-twice",
                format!("{what} has a struct of type {} chained twice", header.r#type),
            ));
        }
        found.push((header.r#type, next));
        next = header.next as *const c_void;
    }
    Ok(found)
}

/// The two-call idiom for strings: `*count` gets the size `text` needs,
/// with its NUL; with a `capacity` (and `buffer`) that big, it's copied.
///
/// # Safety
/// `count` is null or valid for a write; `buffer` is null or holds
/// `capacity` bytes.
pub(crate) unsafe fn write_string(text: &str, capacity: u32, count: *mut u32, buffer: *mut c_char) -> Result<()> {
    let text = c_string(text);
    unsafe { write_array(text.as_bytes_with_nul(), capacity, count, buffer.cast()) }
}

/// The two-call idiom for arrays: `*count` gets how many there are; with a
/// `capacity` that big, they're copied to `buffer`.
///
/// # Safety
/// `count` is null or valid for a write; `buffer` is null or holds
/// `capacity` items.
pub(crate) unsafe fn write_array<T: Copy>(items: &[T], capacity: u32, count: *mut u32, buffer: *mut T) -> Result<()> {
    let len = u32::try_from(items.len())
        .map_err(|_| Error::new(MIMI_ERROR_RUNTIME_FAILURE, "internal", "too many to count"))?;
    let count = unsafe { count.as_mut() }.ok_or_else(|| Error::invalid("countOutput-null", "countOutput is NULL"))?;
    *count = len;
    if capacity == 0 {
        return Ok(());
    }
    if capacity < len {
        return Err(Error::new(
            MIMI_ERROR_SIZE_INSUFFICIENT,
            "capacity",
            format!("capacityInput is {capacity}, and {len} are needed"),
        ));
    }
    if buffer.is_null() {
        return Err(Error::invalid("buffer-null", format!("the buffer is NULL with a capacityInput of {capacity}")));
    }
    unsafe { std::ptr::copy_nonoverlapping(items.as_ptr(), buffer, items.len()) };
    Ok(())
}

/// [`write_array`] for text: `bytes` and the NUL after them, written
/// where the app asked without a copy made first.
///
/// # Safety
/// As [`write_array`]'s.
pub(crate) unsafe fn write_text(bytes: &[u8], capacity: u32, count: *mut u32, buffer: *mut c_char) -> Result<()> {
    let len = u32::try_from(bytes.len() + 1)
        .map_err(|_| Error::new(MIMI_ERROR_RUNTIME_FAILURE, "internal", "too many to count"))?;
    let count = unsafe { count.as_mut() }.ok_or_else(|| Error::invalid("countOutput-null", "countOutput is NULL"))?;
    *count = len;
    if capacity == 0 {
        return Ok(());
    }
    if capacity < len {
        return Err(Error::new(
            MIMI_ERROR_SIZE_INSUFFICIENT,
            "capacity",
            format!("capacityInput is {capacity}, and {len} are needed"),
        ));
    }
    if buffer.is_null() {
        return Err(Error::invalid("buffer-null", format!("the buffer is NULL with a capacityInput of {capacity}")));
    }
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), buffer.cast::<u8>(), bytes.len());
        *buffer.add(bytes.len()) = 0;
    }
    Ok(())
}

/// The app's data for a node, null for nodes it didn't make.
pub(crate) fn user_data(id: NodeId) -> *mut c_void {
    // Asked from what the platform calls back too (a drawing): never a
    // panic there.
    STATE.try_with(|s| s.try_borrow().ok()?.as_ref()?.nodes.get(&id.raw()).copied()).ok().flatten().unwrap_or(0)
        as *mut c_void
}

/// An out pointer the app passed, checked before the call does anything.
///
/// # Safety
/// `ptr` is null or valid for a write.
pub(crate) unsafe fn out_ref<'a, T>(ptr: *mut T, what: &str) -> Result<&'a mut T> {
    unsafe { ptr.as_mut() }.ok_or_else(|| Error::of(what, "null", format!("{what} is NULL")))
}

/// Whether `instance` is the live one. What calls the app back from the
/// platform (a drawing, a row built, a tweak) checks it first: whatever
/// the platform still holds of an instance after it's destroyed never
/// reaches the app, whose `userData` may be gone.
pub(crate) fn is_live(instance: u64) -> bool {
    instance != 0 && LIVE.load(Ordering::Acquire) == instance
}

/// For the tests, and for hosts that run their own `Ui`.
#[doc(hidden)]
pub mod host {
    pub use crate::instance::{attach, detach};
    /// The lookup a plug-in is handed: every core function, by name.
    pub use crate::plugins::plugin_proc_addr as proc_addr;
}

// The unit tests' binary is a library of its own, with no extensions.
// MSVC's linker wants the list even where nothing reads it.
#[cfg(test)]
crate::extensions![];
