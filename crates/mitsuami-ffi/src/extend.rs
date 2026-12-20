//! The API extensions are written with: what makes a crate of controls,
//! written in Rust on mitsuami, a C API extension (`DESIGN.md` §10), the
//! way mitsuami-extras' widgets are `MIMI_ROP_extras`.
//!
//! An extension is a crate with an [`Extension`] named `EXTENSION`, and a
//! library is the set of them its crate lists:
//!
//! ```ignore
//! pub use mitsuami_ffi::*;
//! mitsuami_ffi::extensions![mitsuami_extras_ffi, acme_charts_ffi];
//! ```
//!
//! Its functions are `#[unsafe(no_mangle)] extern "C"`, suffixed with its
//! vendor tag (`mimiCreateChartACME`), and run their bodies through
//! [`extension_api`]: it checks the extension is enabled, turns errors and
//! panics into a `MimiResult` and a message, and traces the call. Its
//! values (structure types, events, node kinds, result codes) are in the
//! thousand its number reserves in `registry/reservations.toml`, its node
//! events at offsets 101 to 199, as the core's are numbered.

use std::ffi::{c_char, c_void};

use mitsuami::core::{NodeId, Prop, Ui, WidgetKind};
use mitsuami::reactive::Owner;

pub use crate::{Error, InStructure, Result};
use crate::{
    MIMI_ERROR_FUNCTION_UNSUPPORTED, MIMI_ERROR_RUNTIME_FAILURE, MimiInstance, MimiNode, MimiNodeKind, MimiRequest,
    MimiRequestOutcome, MimiResult, MimiStructureType, SHARED,
};

/// This API's version: an extension built against another major doesn't
/// build. It follows the C API's.
pub const VERSION: (u16, u16) = (1, 0);

/// A function pointer, type-erased: `PFN_mimiVoidFunction` in C, which an
/// app casts to the function's own type.
pub type VoidFunction = unsafe extern "C" fn();

/// A function an extension adds, by name, for `mimiGetInstanceProcAddr`.
/// Made with [`function!`](crate::function).
pub struct Function {
    pub name: &'static str,
    pub pointer: VoidFunction,
}

/// A node kind an extension adds: the core's `WidgetKind::Custom` name its
/// controls are made with, and the `MimiNodeKind` `mimiGetNodeKind` gives
/// for them, from the extension's range.
pub struct Kind {
    pub widget: &'static str,
    pub kind: MimiNodeKind,
}

/// An extension: what a library lists with
/// [`extensions!`](crate::extensions).
pub struct Extension {
    /// `MIMI_<TAG>_<name>`, as `registry/reservations.toml` reserves it.
    pub name: &'static str,
    /// Its own version, which `mimiEnumerateInstanceExtensionProperties`
    /// gives.
    pub version: u32,
    /// Its number, from `registry/reservations.toml`: its values are
    /// `1000000000 + (number - 1) * 1000` and the 999 after.
    pub number: u32,
    /// The extensions that must be enabled with it.
    pub requires: &'static [&'static str],
    pub functions: &'static [Function],
    pub kinds: &'static [Kind],
}

impl Extension {
    /// The first value of its range, for its constants:
    /// `MIMI_TYPE_CHART_CREATE_INFO_ACME = base + 1`.
    pub const fn base(&self) -> i32 {
        1_000_000_000 + (self.number as i32 - 1) * 1000
    }
}

/// A [`Function`] for `mimiGetInstanceProcAddr`, from a function's name.
#[macro_export]
macro_rules! function {
    ($f:path) => {
        $crate::extend::Function {
            name: stringify!($f),
            pointer: unsafe { std::mem::transmute::<*const (), $crate::extend::VoidFunction>($f as *const ()) },
        }
    };
}

/// The library's extensions: its crate names each crate (or module) whose
/// `EXTENSION` it holds, and after a `;`, lists of them, as a crate of
/// several gives (`mitsuami_ffi_platform::EXTENSIONS`, its platform's). A
/// binary that names none has none of its own: plug-ins' alone (a test
/// that builds views on the calls, say). Named twice, the lists add up.
///
/// ```ignore
/// mitsuami_ffi::extensions![mitsuami_extras_ffi; mitsuami_ffi_platform::EXTENSIONS];
/// ```
#[macro_export]
macro_rules! extensions {
    ($($krate:ident),* $(,)? $(; $($list:path),+ $(,)?)?) => {
        $crate::__inventory::submit! {
            $crate::extend::ExtensionList(&[$(&$krate::EXTENSION),*])
        }
        $($(
            $crate::__inventory::submit! { $crate::extend::ExtensionList($list) }
        )+)?
    };
}

/// One list of the library's extensions, as [`extensions!`] gives it.
#[doc(hidden)]
pub struct ExtensionList(pub &'static [&'static Extension]);

inventory::collect!(ExtensionList);

/// The extensions the binary listed, in every list it gave.
fn listed() -> impl Iterator<Item = &'static Extension> {
    inventory::iter::<ExtensionList>.into_iter().flat_map(|list| list.0.iter().copied())
}

/// The extensions registered as the process ran (`mimiRegisterExtension`):
/// plug-ins', which live as long as the process.
static REGISTERED: std::sync::Mutex<Vec<&'static Extension>> = std::sync::Mutex::new(Vec::new());

/// What each plug-in's extension builds on where the library has it, by
/// the extension's name: enabled with it.
static USES: std::sync::Mutex<Vec<(&'static str, Vec<&'static str>)>> = std::sync::Mutex::new(Vec::new());

/// What each plug-in's extension asked to be told as an instance ends
/// (`pfnInstanceEnding`), by its name.
static ENDING: std::sync::Mutex<Vec<(&'static str, unsafe extern "C" fn(crate::MimiInstance))>> =
    std::sync::Mutex::new(Vec::new());

/// What tells extension `name`'s plug-in an instance is ending, if it asked.
pub(crate) fn ending(name: &str) -> Option<unsafe extern "C" fn(crate::MimiInstance)> {
    let ending = ENDING.lock().unwrap_or_else(|e| e.into_inner());
    ending.iter().find(|(of, _)| *of == name).map(|(_, f)| *f)
}

/// The extensions `name` is enabled with, if the library has them.
pub(crate) fn uses(name: &str) -> Vec<&'static str> {
    let uses = USES.lock().unwrap_or_else(|e| e.into_inner());
    uses.iter().find(|(of, _)| *of == name).map(|(_, uses)| uses.clone()).unwrap_or_default()
}

/// Adds a plug-in's extension to the library's, unless one has its name,
/// its number or one of its functions' names already: then the one that
/// has. `mimiGetInstanceProcAddr` gives the first with a name, so a name
/// two extensions share would hand one's function out as the other's.
pub(crate) fn register(
    extension: Extension,
    uses: Vec<&'static str>,
    ending: crate::PFN_mimiInstanceEnding,
) -> std::result::Result<(), &'static Extension> {
    // Held across the check, so two threads can't both take a name.
    let mut registered = REGISTERED.lock().unwrap_or_else(|e| e.into_inner());
    let shares_a_function =
        |e: &Extension| e.functions.iter().any(|f| extension.functions.iter().any(|g| g.name == f.name));
    // A function's name ends in its extension's tag, and in no other's
    // longer one: tag CME's mimiCreateChartACME would read as ACME's. Which
    // of the two registered first, the second is refused.
    let tag = |e: &Extension| e.name.strip_prefix("MIMI_").and_then(|rest| rest.split_once('_')).map(|(t, _)| t);
    let longer = |name: &str, mine: Option<&str>, theirs: Option<&str>| match (mine, theirs) {
        (Some(mine), Some(theirs)) => theirs.len() > mine.len() && theirs.ends_with(mine) && name.ends_with(theirs),
        _ => false,
    };
    let reads_as_theirs = |e: &Extension| {
        extension.functions.iter().any(|f| longer(f.name, tag(&extension), tag(e)))
            || e.functions.iter().any(|f| longer(f.name, tag(e), tag(&extension)))
    };
    if let Some(taken) = listed().chain(registered.iter().copied()).find(|e| {
        e.name == extension.name || e.number == extension.number || shares_a_function(e) || reads_as_theirs(e)
    }) {
        return Err(taken);
    }
    USES.lock().unwrap_or_else(|e| e.into_inner()).push((extension.name, uses));
    if let Some(ending) = ending {
        ENDING.lock().unwrap_or_else(|e| e.into_inner()).push((extension.name, ending));
    }
    registered.push(Box::leak(Box::new(extension)));
    Ok(())
}

/// Takes back the extensions a plug-in registered before its main failed:
/// the load failed, so none of it is the library's.
pub(crate) fn unregister(names: &[&str]) {
    REGISTERED.lock().unwrap_or_else(|e| e.into_inner()).retain(|e| !names.contains(&e.name));
    USES.lock().unwrap_or_else(|e| e.into_inner()).retain(|(of, _)| !names.contains(of));
    ENDING.lock().unwrap_or_else(|e| e.into_inner()).retain(|(of, _)| !names.contains(of));
}

/// The library's extensions: those its crate listed, one listed twice (in
/// two crates' lists, say) once, then those plug-ins registered.
pub(crate) fn all() -> Vec<&'static Extension> {
    let mut all: Vec<&'static Extension> = Vec::new();
    for e in listed() {
        if !all.iter().any(|a| std::ptr::eq(*a, e)) {
            all.push(e);
        }
    }
    all.extend(REGISTERED.lock().unwrap_or_else(|e| e.into_inner()).iter().copied());
    all
}

/// The function `name` of the first of the library's extensions in
/// `enabled` that has it, as [`all`] orders them, read where they're kept:
/// every extension call a wrapper makes looks one up.
pub(crate) fn function(enabled: &[&'static str], name: &str) -> Option<VoidFunction> {
    let find = |e: &Extension| {
        enabled.contains(&e.name).then(|| e.functions.iter().find(|f| f.name == name).map(|f| f.pointer)).flatten()
    };
    if let Some(found) = listed().find_map(find) {
        return Some(found);
    }
    REGISTERED.lock().unwrap_or_else(|e| e.into_inner()).iter().find_map(|e| find(e))
}

/// An error if two of the library's extensions share a name or a number:
/// the first would shadow the other's functions and kinds. The library's
/// list is wrong, so no instance is made.
pub(crate) fn check_listed() -> Result<()> {
    let all = all();
    for (i, a) in all.iter().enumerate() {
        if let Some(b) = all[..i].iter().find(|b| b.name == a.name || b.number == a.number) {
            let shared = if b.name == a.name { format!("the name {}", a.name) } else { format!("number {}", a.number) };
            return Err(Error::new(
                crate::MIMI_ERROR_INITIALIZATION_FAILED,
                "extensions-unique",
                format!(
                    "the library lists two extensions with {shared} ({} and {}): fix its extensions![…]",
                    b.name, a.name
                ),
            ));
        }
    }
    Ok(())
}

/// The native surface an acquired `MimiSurface` holds, from any thread: for
/// the platforms' surface extensions.
pub fn surface(surface: crate::MimiSurface) -> Result<mitsuami::core::SurfaceHandle> {
    crate::surfaces::acquired(surface)
}

/// The instance there is, `MIMI_NULL_HANDLE` if none: for a callback set
/// with no instance at hand (a tweak) to check with [`is_live`] when it's
/// called.
pub fn current_instance() -> MimiInstance {
    MimiInstance(SHARED.lock().ok().and_then(|s| s.as_ref().map(|s| s.instance)).unwrap_or(0))
}

/// Whether `instance` is still the live one: what calls the app back from
/// the platform checks it first, as a destroyed instance's `userData` may
/// be gone while the platform still holds what was made with it.
pub fn is_live(instance: MimiInstance) -> bool {
    crate::is_live(instance.0)
}

/// Runs `f`, a callback into the app that the platform runs while it
/// applies the turn's changes (a tweak, a native view's create callback):
/// the app's calls into the library fail meanwhile with
/// `MIMI_ERROR_CALL_ORDER_INVALID`, as the tree is being changed.
pub fn mid_turn<R>(f: impl FnOnce() -> R) -> R {
    crate::mid_turn(f)
}

/// Whether the instance enabled `extension`.
pub fn enabled(extension: &Extension) -> bool {
    SHARED.lock().ok().and_then(|s| s.as_ref().map(|s| s.enabled.contains(&extension.name))).unwrap_or(false)
}

/// Runs `f` as a core-style API function `name`, given `handles`: errors
/// and panics become a result and a message, and the call is traced.
pub fn api(name: &'static str, handles: &[(&'static str, u64)], f: impl FnOnce() -> Result<()>) -> MimiResult {
    crate::api(name, handles, f)
}

/// [`api`] for a function of `extension`: unless the instance enabled it,
/// `MIMI_ERROR_FUNCTION_UNSUPPORTED`, and on another thread than the
/// instance's, `MIMI_ERROR_WRONG_THREAD`, as the core's functions are:
/// the platform's objects it reaches live on that thread.
pub fn extension_api(
    extension: &'static Extension,
    name: &'static str,
    handles: &[(&'static str, u64)],
    f: impl FnOnce() -> Result<()>,
) -> MimiResult {
    extension_api_any_thread(extension, name, handles, || {
        crate::on_instance_thread()?;
        f()
    })
}

/// [`extension_api`] for a function any thread may call (`@thread any`),
/// as a GPU surface's handles are read: it checks the instance enabled
/// `extension`, not the thread.
pub fn extension_api_any_thread(
    extension: &'static Extension,
    name: &'static str,
    handles: &[(&'static str, u64)],
    f: impl FnOnce() -> Result<()>,
) -> MimiResult {
    crate::api(name, handles, || {
        if !enabled(extension) {
            return Err(Error::new(
                MIMI_ERROR_FUNCTION_UNSUPPORTED,
                "not-enabled",
                format!("{} isn't enabled: enable it in the instance's create info", extension.name),
            ));
        }
        f()
    })
}

/// [`extension_api`] for a function that makes only the platform's own
/// objects, touching no node (`mimiLoadQmlROP`, a QML item): a native
/// view's create callback, which [`mid_turn`] refuses the rest, may call it.
pub fn extension_api_mid_turn(
    extension: &'static Extension,
    name: &'static str,
    handles: &[(&'static str, u64)],
    f: impl FnOnce() -> Result<()>,
) -> MimiResult {
    crate::mid_turn_allowed(|| extension_api(extension, name, handles, f))
}

/// An error unless a reserved `flags` field is 0.
pub fn reserved_flags(flags: crate::MimiFlags64, what: &str) -> Result<()> {
    crate::reserved_flags(flags, what)
}

/// An error once the instance has started (its loop runs, or an embedded
/// one is on the host's): for choices the platform reads as it starts.
pub fn before_run(what: &str) -> Result<()> {
    if crate::instance::started() {
        return Err(Error::new(
            crate::MIMI_ERROR_CALL_ORDER_INVALID,
            "started",
            format!("{what} is read as the instance starts: set it before mimiRunInstance"),
        ));
    }
    Ok(())
}

/// An error unless `instance` is the instance, on its thread, running or
/// not: what a choice set before the run ([`before_run`]) checks, as there
/// is no `Ui` yet to ask [`instance_ui`] for.
pub fn instance(instance: MimiInstance) -> Result<()> {
    crate::instance::check(instance)
}

/// What an extension's call asked to set on the `Ui` as it's attached.
type Attaching = Box<dyn FnOnce(&Ui)>;

thread_local! {
    static ATTACHING: std::cell::RefCell<Vec<Attaching>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Runs `f` with `instance`'s `Ui` as the instance is attached to it
/// (`mimiRunInstance`'s first turn, an embedded instance's first on the
/// host's loop), before `INSTANCE_READY` and so before any of the app's
/// own calls: for a call made before then whose choice the `Ui` takes as
/// it starts, as `MIMI_ROP_testing`'s scripted services. An error once the
/// instance is ready: `what` is read as it starts.
pub fn when_attached(instance: MimiInstance, what: &str, f: impl FnOnce(&Ui) + 'static) -> Result<()> {
    crate::instance::check(instance)?;
    if crate::instance::attached() {
        return Err(Error::new(
            crate::MIMI_ERROR_CALL_ORDER_INVALID,
            "ready",
            format!("{what} is read as the instance starts: call it before INSTANCE_READY"),
        ));
    }
    ATTACHING.with(|a| a.borrow_mut().push(Box::new(f)));
    Ok(())
}

/// Runs what [`when_attached`] kept, once.
pub(crate) fn run_attaching(ui: &Ui) {
    for f in ATTACHING.with(|a| std::mem::take(&mut *a.borrow_mut())) {
        f(ui);
    }
}

/// Lets go of what [`when_attached`] kept for an instance destroyed before
/// it was attached.
pub(crate) fn forget_attaching() {
    ATTACHING.with(|a| a.borrow_mut().clear());
}

/// The titles that lead to the item with the app's id `id` in its menu
/// bars (`MIMI_MENU_TARGET_MENU_BAR`) or the tray's menu (`…_TRAY`), as
/// the app set them: what the Rust test kit chooses an item by.
pub fn menu_item_path(target: crate::MimiMenuTarget, id: u32) -> Option<Vec<String>> {
    crate::menus::menu_item_path(target, id)
}

/// The `Ui` of `instance`, checked to be the running instance, on its
/// thread.
pub fn instance_ui(instance: MimiInstance) -> Result<Ui> {
    crate::nodes::instance_ui(instance)
}

/// The node `node` names, with its `Ui`: an error for the null handle and
/// for nodes that are gone.
pub fn node(node: MimiNode) -> Result<(Ui, NodeId)> {
    crate::node(node)
}

/// The struct at `ptr`, checked: non-null, its `type` right, and nothing
/// chained on `next` but `allowed` structs, which it returns.
///
/// # Safety
/// `ptr` is null or points to a `T`, whose chain is of valid structs.
pub unsafe fn input<'a, T: InStructure>(
    ptr: *const T,
    what: &str,
    allowed: &[MimiStructureType],
) -> Result<(&'a T, Vec<(MimiStructureType, *const c_void)>)> {
    unsafe { crate::input(ptr, what, allowed) }
}

/// A string the app passed: UTF-8 and NUL-terminated; NULL is empty.
///
/// # Safety
/// `ptr` is null or points to a NUL-terminated string.
pub unsafe fn text(ptr: *const c_char, what: &str) -> Result<String> {
    unsafe { crate::text(ptr, what) }
}

/// A path the app passed, NUL-terminated, in the platform's own encoding
/// (on Unix its bytes, on Windows WTF-8; mark it `@path`); null is empty.
///
/// # Safety
/// `ptr` is null or points to a NUL-terminated string.
pub unsafe fn path(ptr: *const c_char, what: &str) -> Result<std::path::PathBuf> {
    unsafe { crate::paths::path(ptr, what) }
}

/// `path` as an event or an answer gives it to the app: NUL-terminated, in
/// the platform's own encoding.
pub fn c_path(path: &std::path::Path) -> std::ffi::CString {
    crate::paths::c_path(path)
}

/// An error unless every one of `values` is finite: `what` names them.
pub fn finite(what: &str, values: &[f64]) -> Result<()> {
    crate::finite(what, values)
}

/// An array the app passed: `count` items at `ptr`, which may be NULL
/// only when `count` is 0.
///
/// # Safety
/// `ptr` points to `count` items, or `count` is 0.
pub unsafe fn array<'a, T>(ptr: *const T, count: u32, what: &str) -> Result<&'a [T]> {
    unsafe { crate::array(ptr, count, what) }
}

/// An out pointer the app passed, checked before the call does anything.
///
/// # Safety
/// `ptr` is null or valid for a write.
pub unsafe fn out_ref<'a, T>(ptr: *mut T, what: &str) -> Result<&'a mut T> {
    unsafe { crate::out_ref(ptr, what) }
}

/// The two-call idiom for arrays.
///
/// # Safety
/// `count` is null or valid for a write; `buffer` is null or holds
/// `capacity` items.
pub unsafe fn write_array<T: Copy>(items: &[T], capacity: u32, count: *mut u32, buffer: *mut T) -> Result<()> {
    unsafe { crate::write_array(items, capacity, count, buffer) }
}

/// The two-call idiom for strings.
///
/// # Safety
/// `count` is null or valid for a write; `buffer` is null or holds
/// `capacity` bytes.
pub unsafe fn write_string(text: &str, capacity: u32, count: *mut u32, buffer: *mut c_char) -> Result<()> {
    unsafe { crate::write_string(text, capacity, count, buffer) }
}

/// The role a `MimiA11yRole` names: `None` for `MIMI_A11Y_ROLE_DEFAULT`,
/// and an error for a value that isn't one.
pub fn a11y_role(role: crate::MimiA11yRole, what: &str) -> Result<Option<mitsuami::core::Role>> {
    match role {
        crate::MIMI_A11Y_ROLE_DEFAULT => Ok(None),
        r => crate::props::a11y_role(r)
            .map(Some)
            .ok_or_else(|| Error::of(what, "enum", format!("{what} is {r}, which isn't a MimiA11yRole"))),
    }
}

/// The `MimiA11yRole` for a role.
pub fn a11y_role_of(role: mitsuami::core::Role) -> crate::MimiA11yRole {
    crate::props::a11y_role_of(role)
}

/// The shortcut a `MimiShortcut` names, checked.
pub fn shortcut(shortcut: &crate::MimiShortcut, what: &str) -> Result<mitsuami::core::services::Shortcut> {
    crate::props::shortcut(shortcut, what)
}

/// The row a list, table or tree shows the app's `key` in, as synthesized
/// input names rows: an error when it isn't one of its rows yet.
pub fn row_key(node: MimiNode, key: crate::MimiRowKey, what: &str) -> Result<mitsuami::core::RowKey> {
    crate::rows::with_rows(node, "node", |_, _, rows| {
        rows.handle
            .row_key(&key)
            .ok_or_else(|| Error::of(what, "row", format!("{what} is {key}, which isn't one of the node's rows")))
    })
}

/// A `MimiBool32`: false when 0, true otherwise.
pub fn boolean(value: crate::MimiBool32) -> bool {
    crate::boolean(value)
}

/// Sends an event of `extension`'s to the app's callback, if the instance
/// enabled it: `event` starts with `type` and `next`, and if it's about a
/// node, with the node and its `userData` (see `MimiEventDataNodeHeader`).
pub fn emit<T>(extension: &Extension, event: &T) {
    if enabled(extension) {
        crate::events::emit(event);
    }
}

/// The app's `userData` for a node, NULL for nodes it didn't make.
pub fn user_data(id: NodeId) -> *mut c_void {
    crate::user_data(id)
}

/// The parent a node being made goes in, checked before it's made:
/// `None` for `MIMI_NULL_HANDLE`.
pub fn new_parent(ui: &Ui, parent: MimiNode, kind: WidgetKind) -> Result<Option<NodeId>> {
    crate::nodes::new_parent(ui, parent, kind)
}

/// Makes a node the extension built (with mitsuami's builders) one of the
/// API's: its events carry `userData`, it sends `NODE_DESTROYED` when it
/// goes, `owner` (what its builders' reactive parts live in) is disposed
/// with it, and it goes last in `parent` if there's one.
pub fn adopt(ui: &Ui, id: NodeId, user_data: *mut c_void, owner: Option<Owner>, parent: Option<NodeId>) {
    crate::events::watch(ui, id, user_data);
    if let Some(owner) = owner {
        crate::events::dispose_with(id, owner);
    }
    if let Some(parent) = parent {
        crate::nodes::place(ui, parent, id, None);
    }
}

/// Sets a prop on a node, if its kind takes it (the core's table).
pub fn set_prop(ui: &Ui, id: NodeId, prop: Prop) -> Result<()> {
    crate::set_prop(ui, id, prop)
}

/// Tells the debug messenger something allowed that's probably a mistake,
/// about `node` if any.
pub fn warn(function: &str, check: &str, node: Option<u64>, text: &str) {
    crate::warn(function, check, node, text)
}

/// An error for an internal failure: `MIMI_ERROR_RUNTIME_FAILURE`.
pub fn internal(message: impl Into<String>) -> Error {
    Error::new(MIMI_ERROR_RUNTIME_FAILURE, "internal", message)
}

/// How an extension's answer to a request starts, after its own `type` and
/// `next`, as `MimiEventDataRequestHeader` has it: the request, the
/// `userData` it was made with, and how it ended.
#[derive(Clone, Copy, Debug)]
pub struct Answered {
    pub request: MimiRequest,
    pub user_data: *mut c_void,
    /// `MIMI_REQUEST_OUTCOME_COMPLETED` with a value, `CANCELLED` without:
    /// the extension may say `FAILED` or `UNAVAILABLE` instead, from the
    /// value.
    pub outcome: MimiRequestOutcome,
}

/// Makes a request for an extension's call, as the core's alerts and
/// dialogs are (`DESIGN.md` §7): its handle goes to `request` if the app
/// wants it, and `waiting` runs on the instance's thread. Exactly one
/// answer comes, through `answer`, which sends the extension's own answer
/// event (numbered 200 to 299 in its thousand, and starting as
/// [`Answered`] says, the call naming it with `@answer`), with
/// [`emit`]:
///
/// - with `waiting`'s value once it's done;
/// - with none, `CANCELLED`, if the app cancels it (`mimiCancelRequest`),
///   `node` (if given) is destroyed, or the instance ends first. `waiting`
///   is dropped then, which is how it stops what it does.
///
/// After the answer, the handle is gone. `answer` is called on the
/// instance's thread, never inside this call.
pub fn request<T: 'static>(
    ui: &Ui,
    user_data: *mut c_void,
    request: Option<&mut MimiRequest>,
    node: Option<MimiNode>,
    waiting: impl std::future::Future<Output = T> + 'static,
    answer: impl FnOnce(Answered, Option<T>) + 'static,
) -> Result<()> {
    let node = node.map(|n| crate::node(n).map(|(_, id)| id)).transpose()?;
    crate::requests::extension_request(ui, user_data, request, node, waiting, move |request, user, outcome, value| {
        answer(Answered { request, user_data: user, outcome }, value)
    });
    Ok(())
}
