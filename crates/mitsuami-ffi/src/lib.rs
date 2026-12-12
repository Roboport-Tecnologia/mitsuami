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
use std::task::Waker;
use std::thread::ThreadId;

use mitsuami::core::{NodeId, Ui, WeakUi};

mod events;
mod instance;
mod l10n;
mod layout;
mod menus;
mod nodes;
mod props;
mod queries;
mod requests;
mod result;
mod timers;
mod types;
mod windows;

pub use events::*;
pub use instance::*;
pub use l10n::*;
pub use layout::*;
pub use menus::*;
pub use nodes::*;
pub use props::*;
pub use queries::*;
pub use requests::*;
pub use result::*;
pub use timers::*;
pub use types::*;
pub use windows::*;

/// Why a call failed: its result code and, for the messenger, a sentence.
#[derive(Debug)]
pub(crate) struct Error {
    pub code: MimiResult,
    pub message: String,
}

impl Error {
    pub fn new(code: MimiResult, message: impl Into<String>) -> Error {
        Error { code, message: message.into() }
    }

    /// An argument the call can't take: `MIMI_ERROR_VALIDATION_FAILURE`.
    pub fn invalid(message: impl Into<String>) -> Error {
        Error::new(MIMI_ERROR_VALIDATION_FAILURE, message)
    }
}

impl From<String> for Error {
    fn from(message: String) -> Error {
        Error::invalid(message)
    }
}

impl From<&str> for Error {
    fn from(message: &str) -> Error {
        Error::invalid(message)
    }
}

pub(crate) type Result<T> = std::result::Result<T, Error>;

/// What any thread may read: which instance there is, the thread it's
/// used on, and where its messages go.
pub(crate) struct Shared {
    pub instance: u64,
    pub thread: ThreadId,
    pub messenger: Option<Messenger>,
}

pub(crate) static SHARED: Mutex<Option<Shared>> = Mutex::new(None);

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
    /// `NODE_DESTROYED` events waiting for the core's turn to end, and the
    /// task that delivers them.
    pub destroyed: VecDeque<u64>,
    pub waker: Option<Waker>,
    /// Tab views' titles as the app gave them: the core's follow the pages.
    pub tab_titles: HashMap<u64, Vec<String>>,
    pub ran: bool,
    /// Requests not answered yet, by id.
    pub requests: HashMap<u64, requests::Pending>,
    pub timers: HashMap<u64, mitsuami::core::task::TaskHandle>,
    /// What hears the platform for the instance: the language, notifications
    /// clicked, relaunches.
    pub observers: Vec<mitsuami::reactive::Owner>,
    pub tray: Option<mitsuami::reactive::Owner>,
    /// Nodes that report their size, and what watches it.
    pub sizes: HashMap<u64, mitsuami::reactive::Owner>,
}

thread_local! {
    pub(crate) static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

/// Runs `f` as the API function `name`: its error, or a panic, becomes a
/// result code and a message to the messenger.
pub(crate) fn api(name: &'static str, f: impl FnOnce() -> Result<()>) -> MimiResult {
    api_to(None, name, f)
}

/// [`api`], telling `messenger` about a failure when there's no
/// instance's to tell: `mimiCreateInstance`'s own.
pub(crate) fn api_to(messenger: Option<Messenger>, name: &'static str, f: impl FnOnce() -> Result<()>) -> MimiResult {
    let error = match catch_unwind(AssertUnwindSafe(f)) {
        Ok(Ok(())) => return MIMI_SUCCESS,
        Ok(Err(error)) => error,
        Err(panic) => {
            let text = panic
                .downcast_ref::<&str>()
                .map(|s| s.to_string())
                .or_else(|| panic.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "a panic".to_string());
            Error::new(MIMI_ERROR_RUNTIME_FAILURE, format!("internal error: {text}"))
        }
    };
    let messenger = messenger.or_else(|| SHARED.lock().ok().and_then(|s| s.as_ref().and_then(|s| s.messenger)));
    report(messenger, MIMI_DEBUG_MESSAGE_SEVERITY_ERROR_BIT, name, error.code, &error.message);
    error.code
}

/// Tells the messenger (or, without one, stderr) about a call.
pub(crate) fn report(
    messenger: Option<Messenger>,
    severity: MimiDebugMessageSeverityFlags,
    function: &str,
    result: MimiResult,
    message: &str,
) {
    match messenger {
        Some(m) if m.severities & severity != 0 => {
            let function = c_string(function);
            let message = c_string(message);
            let data = MimiDebugMessengerCallbackData {
                r#type: MIMI_TYPE_DEBUG_MESSENGER_CALLBACK_DATA,
                next: std::ptr::null(),
                functionName: function.as_ptr(),
                result,
                message: message.as_ptr(),
            };
            unsafe { (m.callback)(severity, &data, m.user as *mut c_void) };
        }
        Some(_) => {}
        None if severity >= MIMI_DEBUG_MESSAGE_SEVERITY_WARNING_BIT => eprintln!("mitsuami: {function}: {message}"),
        None => {}
    }
}

/// `text` as a C string, cut at a NUL in it.
pub(crate) fn c_string(text: &str) -> std::ffi::CString {
    let end = text.find('\0').unwrap_or(text.len());
    std::ffi::CString::new(&text[..end]).expect("no NUL left")
}

/// An error unless this thread has the instance: the one calls are made on.
pub(crate) fn on_instance_thread() -> Result<()> {
    let ours = STATE.with(|s| s.borrow().is_some());
    if ours {
        return Ok(());
    }
    let exists = SHARED.lock().map(|s| s.is_some()).unwrap_or(false);
    Err(if exists {
        Error::new(MIMI_ERROR_WRONG_THREAD, "called on another thread than the instance's")
    } else {
        Error::new(MIMI_ERROR_CALL_ORDER_INVALID, "there's no instance: create one with mimiCreateInstance")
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
    let ui = ui()?;
    if handle.0 == 0 {
        return Err(Error::new(MIMI_ERROR_HANDLE_INVALID, "a node is MIMI_NULL_HANDLE"));
    }
    let id = NodeId::from_raw(handle.0);
    if !ui.exists(id) {
        return Err(Error::new(
            MIMI_ERROR_HANDLE_INVALID,
            format!("node {} doesn't exist: it was destroyed", handle.0),
        ));
    }
    Ok((ui, id))
}

/// A string the app passed: UTF-8 and NUL-terminated; null is empty.
///
/// # Safety
/// `ptr` is null or points to a NUL-terminated string.
pub(crate) unsafe fn text(ptr: *const c_char, what: &str) -> Result<String> {
    if ptr.is_null() {
        return Ok(String::new());
    }
    let bytes = unsafe { CStr::from_ptr(ptr) }.to_bytes();
    std::str::from_utf8(bytes).map(str::to_owned).map_err(|_| Error::invalid(format!("{what} isn't UTF-8")))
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
        return Err(Error::invalid(format!("{what} is NULL with a count of {count}")));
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
        Some(v) => Err(Error::invalid(format!("{what} takes finite numbers, not {v}"))),
        None => Ok(()),
    }
}

/// A struct the app passes in, starting with `type` and `next`.
pub(crate) trait InStructure {
    const TYPE: MimiStructureType;
    const NAME: &'static str;
    fn header(&self) -> (MimiStructureType, *const c_void);
}

/// Implements [`InStructure`] for structs whose first fields are `type` and
/// `next`.
macro_rules! in_structure {
    ($($ty:ident = $tag:ident),* $(,)?) => {$(
        impl crate::InStructure for $ty {
            const TYPE: MimiStructureType = $tag;
            const NAME: &'static str = stringify!($tag);
            fn header(&self) -> (MimiStructureType, *const std::ffi::c_void) {
                (self.r#type, self.next as *const std::ffi::c_void)
            }
        }
    )*};
}
pub(crate) use in_structure;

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
    let value = unsafe { ptr.as_ref() }.ok_or_else(|| Error::invalid(format!("{what} is NULL")))?;
    let (ty, next) = value.header();
    if ty != T::TYPE {
        return Err(Error::invalid(format!("{what}.type is {ty}, not {} ({})", T::NAME, T::TYPE)));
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
            return Err(Error::invalid(format!(
                "{what} has a struct of type {} chained on it, which it doesn't take",
                header.r#type
            )));
        }
        if found.iter().any(|(t, _)| *t == header.r#type) {
            return Err(Error::invalid(format!("{what} has a struct of type {} chained twice", header.r#type)));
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
    let len = u32::try_from(items.len()).map_err(|_| Error::new(MIMI_ERROR_RUNTIME_FAILURE, "too many to count"))?;
    let count = unsafe { count.as_mut() }.ok_or_else(|| Error::invalid("countOutput is NULL"))?;
    *count = len;
    if capacity == 0 {
        return Ok(());
    }
    if capacity < len {
        return Err(Error::new(
            MIMI_ERROR_SIZE_INSUFFICIENT,
            format!("capacityInput is {capacity}, and {len} are needed"),
        ));
    }
    if buffer.is_null() {
        return Err(Error::invalid(format!("the buffer is NULL with a capacityInput of {capacity}")));
    }
    unsafe { std::ptr::copy_nonoverlapping(items.as_ptr(), buffer, items.len()) };
    Ok(())
}

/// The app's data for a node, null for nodes it didn't make.
pub(crate) fn user_data(id: NodeId) -> *mut c_void {
    STATE.with(|s| s.borrow().as_ref().and_then(|s| s.nodes.get(&id.raw()).copied()).unwrap_or(0)) as *mut c_void
}

/// An out pointer the app passed, checked before the call does anything.
///
/// # Safety
/// `ptr` is null or valid for a write.
pub(crate) unsafe fn out_ref<'a, T>(ptr: *mut T, what: &str) -> Result<&'a mut T> {
    unsafe { ptr.as_mut() }.ok_or_else(|| Error::invalid(format!("{what} is NULL")))
}

/// For the tests, and for hosts that run their own `Ui`.
#[doc(hidden)]
pub mod host {
    pub use crate::instance::{attach, detach};
}
