//! Extensions that aren't in the library: plug-ins, each a shared library
//! of its own, written on `mimi*` calls alone (`DESIGN.md` §10). One
//! registers itself (`mimiRegisterExtension`), and is then listed, enabled
//! by name and found by `mimiGetInstanceProcAddr` as the library's own
//! extensions are. What its functions need that only the library has is
//! here: whether the instance enabled it, the debug messenger, and its own
//! events to the app's callback. Its nodes' events come to it through
//! `mimiAddNodeListener`, and its requests are `mimiCreateRequest`'s.

use std::ffi::{c_char, c_void};
use std::path::{Path, PathBuf};

use super::*;

/// The numbers of extensions nobody reserved: one in the works, or an
/// app's own. Their tag starts with `X` (`MIMI_XBTV_editor`), which no
/// reserved tag does, and they're picked without asking: two that picked
/// the same can't both be registered.
pub const MIMI_ADHOC_EXTENSION_NUMBER_FIRST: u32 = 10000;
/// The last number of the range `MIMI_ADHOC_EXTENSION_NUMBER_FIRST`
/// starts.
pub const MIMI_ADHOC_EXTENSION_NUMBER_LAST: u32 = 20000;

/// The last number an extension can have: its thousand of values still
/// fits a `MimiStructureType`.
const LAST_NUMBER: u32 = 1_147_483;

/// `MimiExtensionRegistrationInfo`'s flags: none yet.
pub type MimiExtensionRegistrationFlags = MimiFlags64;

/// A function an extension adds, as `mimiGetInstanceProcAddr` gives it to
/// an instance that enabled the extension.
#[repr(C)]
pub struct MimiExtensionFunction {
    /// Its name, ending in the extension's tag (`"mimiCreateChartACME"`).
    pub name: *const c_char,
    pub pfnFunction: PFN_mimiVoidFunction,
}

/// What `mimiRegisterExtension` registers: an extension a plug-in holds.
#[repr(C)]
pub struct MimiExtensionRegistrationInfo {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// Reserved: 0.
    pub flags: MimiExtensionRegistrationFlags,
    /// The API version the plug-in was written against
    /// (`MIMI_CURRENT_API_VERSION`): the newest it calls.
    pub apiVersion: MimiVersion,
    /// `MIMI_<TAG>_<name>`, as the registry reserves it, or with a tag
    /// that starts with `X` for a number nobody reserved.
    pub extensionName: *const c_char,
    /// Its own version, which `mimiEnumerateInstanceExtensionProperties`
    /// gives.
    pub extensionVersion: u32,
    /// Its number: its values are `1000000000 + (number - 1) * 1000` and
    /// the 999 after. The one the registry reserved for its name, or one
    /// of `MIMI_ADHOC_EXTENSION_NUMBER_FIRST` to `…_LAST`.
    pub extensionNumber: u32,
    pub requiredExtensionCount: u32,
    /// The extensions that must be enabled with it.
    ///
    /// @len requiredExtensionCount
    pub requiredExtensionNames: *const *const c_char,
    pub functionCount: u32,
    /// @len functionCount
    pub functions: *const MimiExtensionFunction,
    pub usedExtensionCount: u32,
    /// The extensions it builds on where the library has them, which an
    /// instance that enables it enables with it: what differs by
    /// platform (a GPU surface's handles), so the app needn't know which.
    /// One the library hasn't is passed over.
    ///
    /// @len usedExtensionCount
    pub usedExtensionNames: *const *const c_char,
    /// Called as each instance that enabled it ends, by its run ending or
    /// by `mimiDestroyInstance`, once: before the library answers its
    /// waiting requests and tells its node listeners their nodes ended,
    /// so the plug-in can let go of what it keeps for that instance. Its
    /// calls still work then.
    ///
    /// @optional
    pub pfnInstanceEnding: PFN_mimiInstanceEnding,
}

/// Called as an instance that enabled a plug-in's extension ends
/// (`MimiExtensionRegistrationInfo::pfnInstanceEnding`).
pub type PFN_mimiInstanceEnding = Option<unsafe extern "C" fn(instance: MimiInstance)>;

in_structure!(
    MimiExtensionRegistrationInfo = MIMI_TYPE_EXTENSION_REGISTRATION_INFO,
    MimiDebugMessengerCallbackData = MIMI_TYPE_DEBUG_MESSENGER_CALLBACK_DATA,
);

/// The tag of an extension's name, `MIMI_<TAG>_<name>`: letters and
/// digits, starting with a letter. `None` if the name isn't one.
fn tag_of(name: &str) -> Option<&str> {
    let (tag, rest) = name.strip_prefix("MIMI_")?.split_once('_')?;
    let named = !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    let tagged = tag.as_bytes().first().is_some_and(u8::is_ascii_uppercase)
        && tag.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit());
    (named && tagged).then_some(tag)
}

/// Adds an extension to those this library has, for the rest of the
/// process: what a plug-in does as it's loaded, before the instance that
/// enables it is made. From then on
/// `mimiEnumerateInstanceExtensionProperties` lists it, an instance
/// enables it by name, and `mimiGetInstanceProcAddr` gives that instance
/// its functions. The strings and arrays are copied.
///
/// It's refused if it was written against another major of the API or a
/// newer minor than this library's (`MIMI_ERROR_API_VERSION_UNSUPPORTED`),
/// and if its name or its number is another extension's here
/// (`MIMI_ERROR_LIMIT_REACHED`): two that picked one unreserved number,
/// or one plug-in loaded twice. A tag that starts with `X` goes with a
/// number of the unreserved range, and no other does. Any thread may call
/// it, with or without an instance.
///
/// # Safety
/// `registrationInfo` points to a valid `MimiExtensionRegistrationInfo`.
///
/// @thread any
/// @global
/// @errors VALIDATION_FAILURE API_VERSION_UNSUPPORTED LIMIT_REACHED RUNTIME_FAILURE
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiRegisterExtension(registrationInfo: *const MimiExtensionRegistrationInfo) -> MimiResult {
    api("mimiRegisterExtension", &[], || {
        let (info, _) = unsafe { input(registrationInfo, "registrationInfo", &[])? };
        reserved_flags(info.flags, "registrationInfo.flags")?;
        let (major, minor, _) = version_parts(info.apiVersion);
        let (ours, our_minor, _) = version_parts(API_VERSION);
        if info.apiVersion == 0 {
            return Err(Error::of(
                "registrationInfo.apiVersion",
                "zero",
                "registrationInfo.apiVersion is 0: set it to MIMI_CURRENT_API_VERSION",
            ));
        }
        let name = unsafe { text(info.extensionName, "registrationInfo.extensionName")? };
        if major != ours || minor > our_minor {
            return Err(Error::new(
                MIMI_ERROR_API_VERSION_UNSUPPORTED,
                "registrationInfo-apiVersion-unsupported",
                format!("{name} is for API {major}.{minor}, and this library has {ours}.{our_minor}"),
            ));
        }
        let tag = tag_of(&name).filter(|_| name.len() < MIMI_MAX_EXTENSION_NAME_SIZE).ok_or_else(|| {
            Error::of(
                "registrationInfo.extensionName",
                "form",
                format!("{name:?} isn't an extension's name: MIMI_<TAG>_<name>, shorter than 128 bytes"),
            )
        })?;
        let number = info.extensionNumber;
        if !(1..=LAST_NUMBER).contains(&number) {
            return Err(Error::of(
                "registrationInfo.extensionNumber",
                "range",
                format!("registrationInfo.extensionNumber is {number}: it's from 1 to {LAST_NUMBER}"),
            ));
        }
        let adhoc = (MIMI_ADHOC_EXTENSION_NUMBER_FIRST..=MIMI_ADHOC_EXTENSION_NUMBER_LAST).contains(&number);
        if adhoc != tag.starts_with('X') {
            return Err(Error::of(
                "registrationInfo.extensionNumber",
                "adhoc",
                if adhoc {
                    format!(
                        "{name} has the unreserved number {number}, so its tag starts with X (MIMI_X{tag}_…) until \
                         the registry reserves it one"
                    )
                } else {
                    format!(
                        "{name}'s tag starts with X, which is for unreserved numbers \
                         ({MIMI_ADHOC_EXTENSION_NUMBER_FIRST} to {MIMI_ADHOC_EXTENSION_NUMBER_LAST}), and its number \
                         is {number}"
                    )
                },
            ));
        }
        let required = unsafe {
            array(info.requiredExtensionNames, info.requiredExtensionCount, "registrationInfo.requiredExtensionNames")?
        };
        // Read and checked before anything is kept for good: a refused
        // registration leaves nothing behind.
        let named = |list: &str, i: usize, pointer: *const c_char| -> Result<String> {
            let what = format!("registrationInfo.{list}[{i}]");
            let other = unsafe { text(pointer, &what)? };
            if tag_of(&other).is_none() {
                return Err(Error::of(
                    &what,
                    "form",
                    format!("{other:?} isn't an extension's name: MIMI_<TAG>_<name>"),
                ));
            }
            Ok(other)
        };
        let mut requires: Vec<String> = Vec::new();
        for (i, required) in required.iter().enumerate() {
            requires.push(named("requiredExtensionNames", i, *required)?);
        }
        let used =
            unsafe { array(info.usedExtensionNames, info.usedExtensionCount, "registrationInfo.usedExtensionNames")? };
        let mut uses: Vec<String> = Vec::new();
        for (i, used) in used.iter().enumerate() {
            uses.push(named("usedExtensionNames", i, *used)?);
        }
        let listed = unsafe { array(info.functions, info.functionCount, "registrationInfo.functions")? };
        let mut functions = Vec::new();
        for (i, function) in listed.iter().enumerate() {
            let what = format!("registrationInfo.functions[{i}]");
            let function_name = unsafe { text(function.name, &format!("{what}.name"))? };
            // Its tag's, so it can't be taken for the core's; that it reads
            // as no other extension's is checked as it's registered.
            let whole_tag = function_name.strip_suffix(tag).is_some_and(|stem| stem.len() > "mimi".len());
            if !function_name.starts_with("mimi") || !whole_tag {
                return Err(Error::of(
                    &format!("{what}.name"),
                    "form",
                    format!("{function_name:?} isn't one of {name}'s functions: mimi…{tag}"),
                ));
            }
            if functions.iter().any(|(f, _): &(String, _)| *f == function_name) {
                return Err(Error::of(&format!("{what}.name"), "twice", format!("{function_name} is listed twice")));
            }
            let pointer = function.pfnFunction.ok_or_else(|| {
                Error::of(&format!("{what}.pfnFunction"), "null", format!("{what}.pfnFunction is NULL"))
            })?;
            functions.push((function_name, pointer));
        }
        let leak_all = |names: Vec<String>| -> &'static [&'static str] {
            Vec::leak(names.into_iter().map(String::leak).map(|n| &*n).collect())
        };
        let extension = extend::Extension {
            name: String::leak(name),
            version: info.extensionVersion,
            number,
            requires: leak_all(requires),
            functions: Vec::leak(
                functions
                    .into_iter()
                    .map(|(name, pointer)| extend::Function { name: String::leak(name), pointer })
                    .collect(),
            ),
            kinds: &[],
        };
        let uses = leak_all(uses).to_vec();
        let name = extension.name;
        let ending = info.pfnInstanceEnding;
        let functions = extension.functions;
        extend::register(extension, uses, ending).map_err(|taken| {
            Error::new(
                MIMI_ERROR_LIMIT_REACHED,
                "registrationInfo-taken",
                if taken.name == name {
                    format!("this library has {name} already: it's registered once")
                } else if taken.number == number {
                    format!("{name}'s number, {number}, is {}'s here: one of the two picks another", taken.name)
                } else if !functions.iter().any(|f| taken.functions.iter().any(|g| g.name == f.name)) {
                    format!("{name}'s functions read as {}'s, whose tag ends theirs, or its as {name}'s: one of the two picks another tag", taken.name)
                } else {
                    let shared = functions
                        .iter()
                        .find(|f| taken.functions.iter().any(|g| g.name == f.name))
                        .map_or("", |f| f.name);
                    format!("{name}'s function {shared} is {}'s here already", taken.name)
                },
            )
        })?;
        // A plug-in's main that fails takes back what it registered.
        LOADING.with(|loading| {
            if let Some(names) = loading.borrow_mut().last_mut() {
                names.push(name);
            }
        });
        Ok(())
    })
}

/// Whether `instance` enabled the extension named `extensionName`: what
/// an extension's functions check before they do anything, as the
/// library's own do. One this library doesn't have isn't enabled. Any
/// thread may call it.
///
/// # Safety
/// `extensionName` is a NUL-terminated string; `enabled` is valid for a
/// write.
///
/// @thread any
/// @errors VALIDATION_FAILURE HANDLE_INVALID RUNTIME_FAILURE
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiIsExtensionEnabled(
    instance: MimiInstance,
    extensionName: *const c_char,
    enabled: *mut MimiBool32,
) -> MimiResult {
    api("mimiIsExtensionEnabled", &[("instance", instance.0)], || {
        let out = unsafe { out_ref(enabled, "enabled")? };
        *out = MIMI_FALSE;
        let name = unsafe { text(extensionName, "extensionName")? };
        *out = events::flag(with_enabled(instance, |enabled| enabled.contains(&name.as_str()))?);
        Ok(())
    })
}

/// Whether this thread is `instance`'s, the one its calls are made on:
/// what an extension's functions check before they reach what they keep
/// per thread, as the library's own refuse another thread
/// (`MIMI_ERROR_WRONG_THREAD`). Any thread may call it.
///
/// # Safety
/// `isInstanceThread` is valid for a write.
///
/// @thread any
/// @errors VALIDATION_FAILURE HANDLE_INVALID RUNTIME_FAILURE
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiIsInstanceThread(instance: MimiInstance, isInstanceThread: *mut MimiBool32) -> MimiResult {
    api("mimiIsInstanceThread", &[("instance", instance.0)], || {
        let out = unsafe { out_ref(isInstanceThread, "isInstanceThread")? };
        *out = MIMI_FALSE;
        let shared = SHARED.lock().map_err(|_| Error::new(MIMI_ERROR_RUNTIME_FAILURE, "internal", "poisoned"))?;
        match &*shared {
            Some(s) if s.instance == instance.0 && instance.0 != 0 => {
                *out = events::flag(s.thread == std::thread::current().id());
                Ok(())
            }
            _ => {
                Err(Error::new(MIMI_ERROR_HANDLE_INVALID, "instance", format!("instance {} doesn't exist", instance.0)))
            }
        }
    })
}

/// What `read` says of the extensions `instance` enabled, from any
/// thread, read where they're kept: every plug-in call asks, so they
/// aren't copied for it.
fn with_enabled<T>(instance: MimiInstance, read: impl FnOnce(&[&'static str]) -> T) -> Result<T> {
    let shared = SHARED.lock().map_err(|_| Error::new(MIMI_ERROR_RUNTIME_FAILURE, "internal", "poisoned"))?;
    match &*shared {
        Some(s) if s.instance == instance.0 && instance.0 != 0 => Ok(read(&s.enabled)),
        _ => Err(Error::new(MIMI_ERROR_HANDLE_INVALID, "instance", format!("instance {} doesn't exist", instance.0))),
    }
}

/// Whether `instance` enabled the extension `name`, from any thread.
pub(crate) fn is_enabled(instance: MimiInstance, name: &str) -> Result<bool> {
    with_enabled(instance, |enabled| enabled.contains(&name))
}

/// The extensions `instance` enabled, from any thread.
fn enabled_names(instance: MimiInstance) -> Result<Vec<&'static str>> {
    with_enabled(instance, <[_]>::to_vec)
}

/// Tells the instance's debug messenger a message, as the library tells
/// it its own: how an extension's function says what was wrong with a
/// call, or warns about one. `messageSeverity` is one severity;
/// `callbackData` has the message's id (`"ACME-CreateChart-series"`), the
/// function it's about and its words, the result the function returns
/// (`MIMI_SUCCESS` for a warning) and the node it's about, if any, whose
/// `nodeName` the library fills in. Without a messenger, warnings and
/// errors go to stderr. Any thread may call it.
///
/// # Safety
/// `callbackData` points to a valid `MimiDebugMessengerCallbackData`.
///
/// @thread any
/// @errors VALIDATION_FAILURE HANDLE_INVALID RUNTIME_FAILURE
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiSubmitDebugMessage(
    instance: MimiInstance,
    messageSeverity: MimiDebugMessageSeverityFlags,
    callbackData: *const MimiDebugMessengerCallbackData,
) -> MimiResult {
    api("mimiSubmitDebugMessage", &[("instance", instance.0)], || {
        with_enabled(instance, |_| ())?;
        let severities = [
            MIMI_DEBUG_MESSAGE_SEVERITY_VERBOSE_BIT,
            MIMI_DEBUG_MESSAGE_SEVERITY_INFO_BIT,
            MIMI_DEBUG_MESSAGE_SEVERITY_WARNING_BIT,
            MIMI_DEBUG_MESSAGE_SEVERITY_ERROR_BIT,
        ];
        if !severities.contains(&messageSeverity) {
            return Err(Error::of(
                "messageSeverity",
                "one",
                format!("messageSeverity is {messageSeverity:#x}: it's one MIMI_DEBUG_MESSAGE_SEVERITY_…_BIT"),
            ));
        }
        let (data, _) = unsafe { input(callbackData, "callbackData", &[])? };
        for (ptr, what) in [
            (data.messageId, "callbackData.messageId"),
            (data.functionName, "callbackData.functionName"),
            (data.message, "callbackData.message"),
        ] {
            if ptr.is_null() {
                return Err(Error::of(what, "null", format!("{what} is NULL")));
            }
        }
        let id = unsafe { text(data.messageId, "callbackData.messageId")? };
        let function = unsafe { text(data.functionName, "callbackData.functionName")? };
        let message = unsafe { text(data.message, "callbackData.message")? };
        let name = node_name(data.node.0);
        match current_messenger() {
            Some(m) if m.severities & messageSeverity != 0 => {
                let (id, function, message) = (c_string(&id), c_string(&function), c_string(&message));
                let data = MimiDebugMessengerCallbackData {
                    r#type: MIMI_TYPE_DEBUG_MESSENGER_CALLBACK_DATA,
                    next: std::ptr::null(),
                    messageId: id.as_ptr(),
                    functionName: function.as_ptr(),
                    message: message.as_ptr(),
                    result: data.result,
                    node: data.node,
                    nodeName: name.as_ref().map_or(std::ptr::null(), |n| n.as_ptr()),
                };
                unsafe { (m.callback)(messageSeverity, &data, m.user as *mut c_void) };
            }
            Some(_) => {}
            None if messageSeverity >= MIMI_DEBUG_MESSAGE_SEVERITY_WARNING_BIT => {
                let node = match (data.node.0, name) {
                    (0, _) => String::new(),
                    (_, Some(name)) => format!(" (node {:?})", name.to_string_lossy()),
                    (n, None) => format!(" (node {n})"),
                };
                eprintln!("mitsuami: {function}: {message}{node} [{id}]");
            }
            None => {}
        }
        Ok(())
    })
}

/// The enabled extension whose thousand `ty` is in.
fn owner_of(instance: MimiInstance, ty: MimiStructureType) -> Result<Option<&'static extend::Extension>> {
    let enabled = enabled_names(instance)?;
    Ok(extend::all().into_iter().find(|e| enabled.contains(&e.name) && (e.base()..e.base() + 1000).contains(&ty)))
}

/// An error unless `ty` is a value of an extension `instance` enabled.
pub(crate) fn check_owned(instance: MimiInstance, ty: MimiStructureType, what: &str) -> Result<()> {
    match owner_of(instance, ty)? {
        Some(_) => Ok(()),
        None => Err(Error::of(
            what,
            "range",
            format!("{what} is {ty}, which is in the range of no extension the instance enabled"),
        )),
    }
}

/// Sends an extension's own event to the app's callback, now: `event` is
/// a struct of the extension's, its `type` in the extension's range, and
/// it's the app's until the callback returns. One about a node (101 to
/// 199 in the range) starts as `MimiEventDataNodeHeader` does, its
/// listeners hear it first, and it's dropped if the node is gone: nothing
/// follows a node's `NODE_DESTROYED`. A request's answer (200 to 299)
/// goes with `mimiAnswerRequest` instead.
///
/// # Safety
/// `event` points to an event that starts with its `type` and `next`,
/// and, if it's about a node, the node and its `userData`.
///
/// @errors VALIDATION_FAILURE HANDLE_INVALID WRONG_THREAD CALL_ORDER_INVALID RUNTIME_FAILURE
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiEmitEvent(instance: MimiInstance, event: *const MimiEventDataBaseHeader) -> MimiResult {
    api("mimiEmitEvent", &[("instance", instance.0)], || {
        instance::check(instance)?;
        let header = unsafe { event.as_ref() }.ok_or_else(|| Error::of("event", "null", "event is NULL"))?;
        check_owned(instance, header.r#type, "event.type")?;
        if events::is_request_answer(header.r#type) {
            return Err(Error::of(
                "event.type",
                "answer",
                format!("event {} answers a request: mimiAnswerRequest sends it", header.r#type),
            ));
        }
        events::emit_raw(event);
        Ok(())
    })
}

/// A function by name, as `mimiGetInstanceProcAddr` gives one, for a
/// plug-in: with `MIMI_NULL_HANDLE` it gives every core function, not
/// only those that need no instance, as a plug-in is loaded before there
/// is one and its functions are called with nothing but a node. With an
/// instance, those and the functions of the extensions it enabled.
pub type PFN_mimiGetProcAddr = Option<
    unsafe extern "C" fn(
        instance: MimiInstance,
        name: *const c_char,
        function: *mut PFN_mimiVoidFunction,
    ) -> MimiResult,
>;

/// What a plug-in's `mimiExtensionMain` is given: the library that loads
/// it.
///
/// @returnedonly
#[repr(C)]
pub struct MimiExtensionLoadInfo {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// The library's API version (`mimiGetApiVersion`): a plug-in that
    /// needs a newer one fails its load.
    pub apiVersion: MimiVersion,
    /// How the plug-in gets the API's functions. It links no `mimi*`
    /// function: it gets each through this, so it works in any library
    /// that has the API, whatever its name.
    pub pfnGetProcAddr: PFN_mimiGetProcAddr,
}

/// `MimiExtensionLoadInfo.pfnGetProcAddr`.
#[doc(hidden)]
pub unsafe extern "C" fn plugin_proc_addr(
    instance: MimiInstance,
    name: *const c_char,
    function: *mut PFN_mimiVoidFunction,
) -> MimiResult {
    if instance.0 != 0 {
        return unsafe { mimiGetInstanceProcAddr(instance, name, function) };
    }
    api("mimiGetInstanceProcAddr", &[], || {
        let out = unsafe { out_ref(function, "function")? };
        *out = None;
        let name = unsafe { text(name, "name")? };
        let found = commands::COMMANDS.iter().find(|(_, f)| f.name == name).ok_or_else(|| {
            Error::new(MIMI_ERROR_FUNCTION_UNSUPPORTED, "unsupported", format!("{name} isn't a function of the core"))
        })?;
        *out = Some(found.1.pointer);
        Ok(())
    })
}

/// What a plug-in's library exports as `mimiExtensionMain`: called once
/// as the library is loaded. It keeps `loadInfo->pfnGetProcAddr`
/// and calls `mimiRegisterExtension` for each extension it holds. What it
/// returns but `MIMI_SUCCESS` fails the load. `loadInfo` lives until it
/// returns.
pub type PFN_mimiExtensionMain = Option<unsafe extern "C" fn(loadInfo: *const MimiExtensionLoadInfo) -> MimiResult>;

/// Where a plug-in's load is.
#[derive(PartialEq)]
enum Load {
    /// Its main is running, on this thread.
    Running(std::thread::ThreadId),
    Done,
}

/// The plug-ins loaded or loading, by their canonical paths: one is
/// loaded once.
static LOADED: std::sync::Mutex<Vec<(PathBuf, Load)>> = std::sync::Mutex::new(Vec::new());

/// Told each time a load ends, for another thread loading the same file.
static LOAD_ENDED: std::sync::Condvar = std::sync::Condvar::new();

/// Which file each thread waiting on another's load waits for.
static WAITING: std::sync::Mutex<Vec<(std::thread::ThreadId, PathBuf)>> = std::sync::Mutex::new(Vec::new());

/// Whether `owner`, the thread loading a file, waits (through the loads
/// it waits on) for `me`: then `me` waiting for it would wait for good.
/// Called with `LOADED` locked; `WAITING` is only ever locked after it.
fn waits_on(loaded: &[(PathBuf, Load)], owner: std::thread::ThreadId, me: std::thread::ThreadId) -> bool {
    let waiting = WAITING.lock().unwrap_or_else(|e| e.into_inner());
    let mut at = owner;
    for _ in 0..=waiting.len() {
        if at == me {
            return true;
        }
        let Some((_, file)) = waiting.iter().find(|(t, _)| *t == at) else { return false };
        match loaded.iter().find(|(p, _)| p == file) {
            Some((_, Load::Running(next))) => at = *next,
            _ => return false,
        }
    }
    false
}

/// A thread is running the discovery: another that's inside a plug-in's
/// main returns from it rather than wait on it, as the discovering thread
/// may be waiting on that main's load.
static DISCOVERY_RUNNING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

thread_local! {
    /// This thread is discovering: a plug-in's main that lists the
    /// extensions would call `discover` again, inside its `call_once`.
    static DISCOVERING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };

    /// The extensions registered by each main running on this thread (a
    /// main may load a plug-in of its own): taken back if it fails.
    static LOADING: std::cell::RefCell<Vec<Vec<&'static str>>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Loads the plug-in at `path` and calls its `mimiExtensionMain`, which
/// registers its extensions: before the instance that enables them is
/// made. It stays loaded for the rest of the process, and loading it
/// again does nothing. `MIMI_ERROR_FILE_ACCESS_ERROR`: the platform
/// couldn't load it, or it has no `mimiExtensionMain`;
/// `MIMI_ERROR_INITIALIZATION_FAILED`: its `mimiExtensionMain` failed.
/// The library loads those in the folders of `MIMI_EXTENSION_PATH` itself
/// (`mimiEnumerateInstanceExtensionProperties`). Any thread may call it,
/// with or without an instance.
///
/// # Safety
/// `path` is a NUL-terminated path, and the library there is a plug-in
/// for this API: its code runs.
///
/// @thread any
/// @global
/// @errors VALIDATION_FAILURE FILE_ACCESS_ERROR INITIALIZATION_FAILED RUNTIME_FAILURE
/// @param path path
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiLoadExtensionLibrary(path: *const c_char) -> MimiResult {
    api("mimiLoadExtensionLibrary", &[], || {
        let path = unsafe { paths::path(path, "path")? };
        // A bare name would be looked for where the system looks for
        // libraries (and an empty one is the program), not where the app
        // meant: the path names the file.
        if !path.is_absolute() {
            return Err(Error::of(
                "path",
                "absolute",
                format!("{:?} isn't an absolute path: give the plug-in's file", path.display()),
            ));
        }
        load(&path)
    })
}

/// Why a library isn't a plug-in when it has no entry point.
const NO_MAIN: &str = "it has no mimiExtensionMain";

/// The file `path` names, links followed: what's checked and loaded.
/// Windows can't canonicalize on some volumes (RAM disks, some network
/// shares), where the path is taken as given, and writes what it can as
/// `\\?\` paths, which the loader is given without that prefix.
fn real(path: &Path) -> std::io::Result<PathBuf> {
    match std::fs::canonicalize(path) {
        #[cfg(windows)]
        Ok(real) => {
            let Some(text) = real.to_str() else { return Ok(real) };
            let plain = match text.strip_prefix(r"\\?\UNC\") {
                Some(share) => PathBuf::from(format!(r"\\{share}")),
                None => text.strip_prefix(r"\\?\").map_or_else(|| real.clone(), PathBuf::from),
            };
            // A path past MAX_PATH loads only as `\\?\`, unless the app opted
            // into long paths: it keeps the prefix.
            Ok(if plain.as_os_str().len() < 260 { plain } else { real })
        }
        #[cfg(not(windows))]
        Ok(real) => Ok(real),
        Err(_) if cfg!(windows) && path.is_absolute() => Ok(path.to_path_buf()),
        Err(why) => Err(why),
    }
}

/// Loads the plug-in at `path`, once: the file it names, whatever links
/// lead to it, is what's loaded.
fn load(path: &Path) -> Result<()> {
    let known = real(path).map_err(|why| {
        Error::new(MIMI_ERROR_FILE_ACCESS_ERROR, "path-load", format!("{} can't be loaded: {why}", path.display()))
    })?;
    // Marked as loading before its main runs, and the lock let go: a main
    // that loads a plug-in of its own (or lists the extensions) would
    // otherwise wait on this thread's own lock for good. Another thread
    // loading the same file waits for this load's end, so it isn't told
    // the plug-in is there before its main has registered it.
    let me = std::thread::current().id();
    {
        let mut loaded = LOADED.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            match loaded.iter().find(|(p, _)| *p == known).map(|(_, load)| load) {
                Some(Load::Done) => return Ok(()),
                // This thread's own main, loading it again.
                Some(Load::Running(thread)) if *thread == me => return Ok(()),
                // Waiting would close a cycle (the thread loading it waits,
                // through other loads, on this one: two mains loading each
                // other): this thread's own main goes on, and so does the
                // other's once it has.
                Some(Load::Running(owner)) if waits_on(&loaded, *owner, me) => return Ok(()),
                Some(Load::Running(_)) => {
                    WAITING.lock().unwrap_or_else(|e| e.into_inner()).push((me, known.clone()));
                    loaded = LOAD_ENDED.wait(loaded).unwrap_or_else(|e| e.into_inner());
                    WAITING.lock().unwrap_or_else(|e| e.into_inner()).retain(|(t, _)| *t != me);
                }
                None => break,
            }
        }
        loaded.push((known.clone(), Load::Running(me)));
    }
    let end = |done: bool| {
        let mut loaded = LOADED.lock().unwrap_or_else(|e| e.into_inner());
        if done {
            loaded.iter_mut().filter(|(p, _)| *p == known).for_each(|(_, load)| *load = Load::Done);
        } else {
            loaded.retain(|(p, _)| *p != known);
        }
        LOAD_ENDED.notify_all();
    };
    let main = platform::main_of(&known).map_err(|why| {
        end(false);
        Error::new(MIMI_ERROR_FILE_ACCESS_ERROR, "path-load", format!("{} isn't a plug-in: {why}", path.display()))
    })?;
    // Its own calls (mimiRegisterExtension) report what they refuse.
    let info = MimiExtensionLoadInfo {
        r#type: MIMI_TYPE_EXTENSION_LOAD_INFO,
        next: std::ptr::null(),
        apiVersion: API_VERSION,
        pfnGetProcAddr: Some(plugin_proc_addr),
    };
    LOADING.with(|loading| loading.borrow_mut().push(Vec::new()));
    let result = unsafe { main(&info) };
    let registered = LOADING.with(|loading| loading.borrow_mut().pop()).unwrap_or_default();
    if result != MIMI_SUCCESS {
        // What it registered before it failed goes with it, but for what
        // an instance made meanwhile on another thread already enabled:
        // its functions stay found.
        let enabled = SHARED.lock().ok().and_then(|s| s.as_ref().map(|s| s.enabled.clone())).unwrap_or_default();
        let registered: Vec<&str> = registered.into_iter().filter(|name| !enabled.contains(name)).collect();
        extend::unregister(&registered);
        end(false);
        return Err(Error::new(
            MIMI_ERROR_INITIALIZATION_FAILED,
            "path-main",
            format!("{}'s mimiExtensionMain returned {}", path.display(), result::name_of(result)),
        ));
    }
    end(true);
    Ok(())
}

/// Loads the plug-ins there are, once, before the library first says
/// which extensions it has: those in `MIMI_EXTENSION_PATH`'s folders, then
/// those in `mitsuami/extensions` beside the library (or the program, if
/// the API is linked into it), where an installed plug-in goes. Only
/// absolute folders, never one that depends on the current folder; and on
/// Unix only folders and libraries that are the user's or root's and that
/// no one else can write. One that
/// doesn't load is said on stderr (there's no messenger yet) and left out,
/// as is one whose extension an earlier one registered.
pub(crate) fn discover() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    if DISCOVERING.with(|d| d.get()) {
        return;
    }
    let in_a_main = LOADING.with(|l| !l.borrow().is_empty());
    if in_a_main && DISCOVERY_RUNNING.load(std::sync::atomic::Ordering::Acquire) {
        return;
    }
    ONCE.call_once(|| {
        DISCOVERY_RUNNING.store(true, std::sync::atomic::Ordering::Release);
        DISCOVERING.with(|d| d.set(true));
        // A process running with more rights than who started it (setuid,
        // setgid) takes no folders from its environment, as the dynamic
        // linker takes no LD_LIBRARY_PATH there.
        let mut folders: Vec<PathBuf> = if platform::privileged() {
            // Said, as the other folders passed over are: an elevated user
            // would otherwise wonder where their plug-ins went.
            if std::env::var_os("MIMI_EXTENSION_PATH").is_some() {
                eprintln!(
                    "mitsuami: MIMI_EXTENSION_PATH: passed over in a process with more rights than who \
                     started it; only the plug-ins beside the library load"
                );
            }
            Vec::new()
        } else {
            std::env::var_os("MIMI_EXTENSION_PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default()
        };
        if let Some(beside) = platform::library().as_deref().and_then(Path::parent) {
            folders.push(beside.join("mitsuami").join("extensions"));
        }
        for folder in folders {
            // A plug-in's code runs: a folder that depends on where the
            // app was started (a relative one, an empty entry) is none.
            if !folder.is_absolute() {
                if !folder.as_os_str().is_empty() {
                    eprintln!(
                        "mitsuami: MIMI_EXTENSION_PATH: {} isn't an absolute path: passed over",
                        folder.display()
                    );
                }
                continue;
            }
            let Ok(entries) = std::fs::read_dir(&folder) else { continue };
            // Nor one that others can put a library in.
            if let Err(why) = platform::only_ours(&folder) {
                eprintln!("mitsuami: {}: {why}: its plug-ins aren't loaded", folder.display());
                continue;
            }
            let mut files: Vec<PathBuf> = entries
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.extension().is_some_and(|e| e == std::env::consts::DLL_EXTENSION))
                .collect();
            files.sort();
            for file in files {
                // A link is followed to the file it names, whose folder
                // must be as safe as this one: another account that can
                // write there could swap the file once it's been checked.
                let real = self::real(&file).map_err(|e| e.to_string()).and_then(|real| {
                    platform::only_ours(&real)?;
                    match real.parent() {
                        Some(parent) if Some(parent) != self::real(&folder).ok().as_deref() => {
                            platform::only_ours(parent)?
                        }
                        _ => {}
                    }
                    Ok(real)
                });
                let file = match real {
                    Ok(real) => real,
                    Err(why) => {
                        eprintln!("mitsuami: {}: {why}: it isn't loaded", file.display());
                        continue;
                    }
                };
                if let Err(error) = load(&file) {
                    // A folder of plug-ins may hold libraries that aren't
                    // (a plug-in's own dependencies, a build's other
                    // outputs): passed over quietly. One asked for by
                    // path, or one that fails to load, still says why.
                    if !error.message.ends_with(NO_MAIN) {
                        eprintln!("mitsuami: {}: {}", folder.display(), error.message);
                    }
                }
            }
        }
        DISCOVERING.with(|d| d.set(false));
        DISCOVERY_RUNNING.store(false, std::sync::atomic::Ordering::Release);
    });
}

type Main = unsafe extern "C" fn(*const MimiExtensionLoadInfo) -> MimiResult;

#[cfg(unix)]
mod platform {
    use super::*;

    /// The file this code is in: the library, or the program.
    pub fn library() -> Option<PathBuf> {
        use std::os::unix::ffi::OsStrExt;
        let mut info: libc::Dl_info = unsafe { std::mem::zeroed() };
        let here = library as *const c_void;
        if unsafe { libc::dladdr(here, &mut info) } == 0 || info.dli_fname.is_null() {
            return None;
        }
        let name = unsafe { std::ffi::CStr::from_ptr(info.dli_fname) };
        let path = PathBuf::from(std::ffi::OsStr::from_bytes(name.to_bytes()));
        if path.is_absolute() {
            return std::fs::canonicalize(&path).ok();
        }
        // A program's name may be as it was run, relative: where it is
        // comes from the system then, never from the current folder,
        // which would have plug-ins loaded from wherever the app was
        // started. A library named so can't be placed, and has no folder.
        let program = std::env::current_exe().ok()?;
        (program.is_absolute() && program.file_name() == path.file_name()).then_some(program)
    }

    /// Whether the process runs with more rights than who started it: set
    /// user or group ids, or what the system marks as such for its own
    /// loader (file capabilities, a security module's transition), for
    /// which it ignores `LD_LIBRARY_PATH` too.
    pub fn privileged() -> bool {
        #[cfg(any(target_os = "linux", target_os = "android"))]
        if unsafe { libc::getauxval(libc::AT_SECURE) } != 0 {
            return true;
        }
        #[cfg(any(
            target_os = "macos",
            target_os = "ios",
            target_os = "freebsd",
            target_os = "openbsd",
            target_os = "netbsd",
            target_os = "dragonfly"
        ))]
        if unsafe { libc::issetugid() } != 0 {
            return true;
        }
        unsafe { libc::getuid() != libc::geteuid() || libc::getgid() != libc::getegid() }
    }

    /// An error unless `path` (a folder of plug-ins, or one) is the
    /// user's or root's, and only its owner can write it: what the
    /// library loads on its own is what the user or the system put there,
    /// not what another account could.
    pub fn only_ours(path: &Path) -> std::result::Result<(), String> {
        use std::os::unix::fs::MetadataExt;
        let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
        let user = unsafe { libc::geteuid() };
        if meta.uid() != 0 && meta.uid() != user {
            return Err(format!("it's another user's (uid {})", meta.uid()));
        }
        if meta.mode() & 0o022 != 0 {
            return Err(format!("others can write it (mode {:o})", meta.mode() & 0o7777));
        }
        Ok(())
    }

    /// The `mimiExtensionMain` of the library at `path`, loaded for good.
    pub fn main_of(path: &Path) -> std::result::Result<Main, String> {
        use std::os::unix::ffi::OsStrExt;
        let path = std::ffi::CString::new(path.as_os_str().as_bytes()).map_err(|_| "its path has a NUL".to_string())?;
        // SAFETY: the caller's word that it's a plug-in. RTLD_LOCAL: its
        // symbols are its own, and it gets ours through its main.
        let library = unsafe { libc::dlopen(path.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
        if library.is_null() {
            let why = unsafe { libc::dlerror() };
            return Err(if why.is_null() {
                "dlopen failed".into()
            } else {
                unsafe { std::ffi::CStr::from_ptr(why) }.to_string_lossy().into()
            });
        }
        let main = unsafe { libc::dlsym(library, c"mimiExtensionMain".as_ptr()) };
        if main.is_null() {
            return Err(NO_MAIN.into());
        }
        Ok(unsafe { std::mem::transmute::<*mut c_void, Main>(main) })
    }
}

#[cfg(windows)]
mod platform {
    use super::*;

    /// The file this code is in: the library, or the program.
    pub fn library() -> Option<PathBuf> {
        use std::os::windows::ffi::OsStringExt;
        const FROM_ADDRESS: u32 = 0x4;
        const UNCHANGED_REFCOUNT: u32 = 0x2;
        let mut module = std::ptr::null_mut();
        let here = library as *const c_void;
        if unsafe { GetModuleHandleExW(FROM_ADDRESS | UNCHANGED_REFCOUNT, here.cast(), &mut module) } == 0 {
            return None;
        }
        let mut name = vec![0u16; 32768];
        let len = unsafe { GetModuleFileNameW(module, name.as_mut_ptr(), name.len() as u32) } as usize;
        let path = (len > 0 && len < name.len()).then(|| PathBuf::from(std::ffi::OsString::from_wide(&name[..len])))?;
        path.is_absolute().then_some(path)
    }

    unsafe extern "system" {
        fn LoadLibraryExW(name: *const u16, file: *mut c_void, flags: u32) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *mut c_void;
        fn GetModuleHandleExW(flags: u32, address: *const u16, module: *mut *mut c_void) -> i32;
        fn GetModuleFileNameW(module: *mut c_void, name: *mut u16, size: u32) -> u32;
        fn GetCurrentProcess() -> *mut c_void;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }

    // A process's token is advapi32's, which nothing else links.
    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn OpenProcessToken(process: *mut c_void, access: u32, token: *mut *mut c_void) -> i32;
        fn GetTokenInformation(token: *mut c_void, class: u32, info: *mut c_void, size: u32, len: *mut u32) -> i32;
    }

    /// Whether the process is elevated: it takes no folders from its
    /// environment, which a user's own (unelevated) settings can write
    /// (`HKCU\Environment`), so a DLL there would run with an
    /// administrator's rights.
    pub fn privileged() -> bool {
        const TOKEN_QUERY: u32 = 0x8;
        const TOKEN_ELEVATION: u32 = 20;
        let mut token = std::ptr::null_mut();
        if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } == 0 {
            // Unknown: as if elevated, the safe side.
            return true;
        }
        let (mut elevated, mut len) = (0u32, 0u32);
        let asked = unsafe { GetTokenInformation(token, TOKEN_ELEVATION, (&raw mut elevated).cast(), 4, &mut len) };
        unsafe { CloseHandle(token) };
        asked == 0 || elevated != 0
    }

    /// Windows' folders are guarded by their access lists, which aren't
    /// read here: where the library is installed is the installer's to
    /// protect, as it is for the DLLs beside it.
    pub fn only_ours(_: &Path) -> std::result::Result<(), String> {
        Ok(())
    }

    /// The `mimiExtensionMain` of the library at `path`, loaded for good.
    pub fn main_of(path: &Path) -> std::result::Result<Main, String> {
        use std::os::windows::ffi::OsStrExt;
        // Its own imports come from its folder, the app's and System32,
        // never the current folder or PATH, which LoadLibraryW searches:
        // where the app was started can't stand in a DLL it imports.
        const SEARCH_DLL_LOAD_DIR: u32 = 0x100;
        const SEARCH_DEFAULT_DIRS: u32 = 0x1000;
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        let library =
            unsafe { LoadLibraryExW(wide.as_ptr(), std::ptr::null_mut(), SEARCH_DLL_LOAD_DIR | SEARCH_DEFAULT_DIRS) };
        if library.is_null() {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let main = unsafe { GetProcAddress(library, c"mimiExtensionMain".as_ptr()) };
        if main.is_null() {
            return Err(NO_MAIN.into());
        }
        Ok(unsafe { std::mem::transmute::<*mut c_void, Main>(main) })
    }
}

/// Tells each plug-in whose extension `instance` enabled that it's ending
/// (`pfnInstanceEnding`), once.
pub(crate) fn instance_ending(instance: MimiInstance) {
    // A host's core keeps the hook of every instance attached to it: one
    // destroyed since must not take the current one's turn, nor hand its
    // plug-ins a dead handle.
    let current = SHARED.lock().ok().and_then(|s| s.as_ref().map(|s| s.instance));
    if current != Some(instance.0) {
        return;
    }
    let told = STATE.with(|s| s.borrow_mut().as_mut().map(|s| std::mem::replace(&mut s.ending_told, true)));
    if told != Some(false) {
        return;
    }
    let enabled = SHARED.lock().ok().and_then(|s| s.as_ref().map(|s| s.enabled.clone())).unwrap_or_default();
    for callback in enabled.iter().filter_map(|name| extend::ending(name)) {
        events::in_callback_do(|| unsafe { callback(instance) });
    }
}
