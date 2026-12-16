//! What a plug-in is written with: its extension, as the library hears of
//! it, and what each of its functions does before and after its own work,
//! as the library's functions do (the instance enabled it, an error is a
//! result and a message to the debug messenger, a panic isn't the app's).
//!
//! It loads in any library of its major that has what it calls: [`load`]
//! registers it as needing the major's first version, and a function of a
//! later minor is an `Option` in [`Api`], `None` in an older library. One
//! that calls such a function without asking says so with
//! [`load_requiring`] and that minor (`MIMI_API_VERSION_1_1`).
//!
//! ```ignore
//! pub static EXTENSION: Extension = Extension {
//!     name: c"MIMI_XACME_chart",
//!     version: 1,
//!     number: 12345,
//!     requires: &[],
//!     uses: &[],
//!     functions: &[mitsuami_sys::function!(mimiCreateChartXACME)],
//!     instance_ending: Some(instance_ending),
//! };
//!
//! #[unsafe(no_mangle)]
//! pub unsafe extern "C" fn mimiExtensionMain(loadInfo: *const MimiExtensionLoadInfo) -> MimiResult {
//!     unsafe { mitsuami_sys::load(loadInfo, &[&EXTENSION]) }
//! }
//!
//! // A callback the core calls is guarded as a function is: a panic in it
//! // would unwind into the host app and abort it.
//! unsafe extern "C" fn instance_ending(instance: MimiInstance) {
//!     mitsuami_sys::plugin::guard(instance, c"pfnInstanceEnding", || CHARTS.forget(instance));
//! }
//! ```

use std::ffi::{CStr, CString, c_char};
use std::sync::OnceLock;

use super::*;

/// A function an extension adds, by name. Made with
/// [`function!`](crate::function).
pub struct Function {
    pub name: &'static CStr,
    pub pointer: unsafe extern "C" fn(),
}

/// A [`Function`] from a function's name.
#[macro_export]
macro_rules! function {
    ($f:ident) => {
        $crate::Function {
            name: match ::core::ffi::CStr::from_bytes_with_nul(concat!(stringify!($f), "\0").as_bytes()) {
                Ok(name) => name,
                Err(_) => panic!("a function's name has no NUL"),
            },
            pointer: unsafe { ::core::mem::transmute::<*const (), unsafe extern "C" fn()>($f as *const ()) },
        }
    };
}

/// An extension a plug-in holds: what it registers, and what
/// mitsuami-ffi-gen reads its name, version and number from (a
/// `pub static EXTENSION`, written out as literals).
pub struct Extension {
    /// `MIMI_<TAG>_<name>`, as the registry reserves it; or, for a number
    /// nobody reserved, with a tag that starts with `X`.
    pub name: &'static CStr,
    pub version: u32,
    /// Its values are `1000000000 + (number - 1) * 1000` and the 999
    /// after.
    pub number: u32,
    /// The extensions that must be enabled with it.
    pub requires: &'static [&'static CStr],
    /// The extensions it builds on where the library has them, which an
    /// instance that enables it enables with it: what differs by platform
    /// (a GPU surface's handles), so the app needn't know which.
    pub uses: &'static [&'static CStr],
    pub functions: &'static [Function],
    /// Called as each instance that enabled it ends, before the library
    /// answers its waiting requests and its node listeners hear their
    /// nodes end: where a plug-in lets go of what it keeps per instance
    /// (`MimiExtensionRegistrationInfo::pfnInstanceEnding`).
    pub instance_ending: PFN_mimiInstanceEnding,
}

static API: OnceLock<Api> = OnceLock::new();

/// The core's functions, once [`load`] has them. [`Extension::call`],
/// [`say`] and the others here don't panic without them: they use
/// [`loaded`].
///
/// # Panics
/// Before the plug-in's `mimiExtensionMain` ran: nothing calls a plug-in's
/// functions before the library loaded it.
pub fn api() -> &'static Api {
    API.get().expect("the plug-in's mimiExtensionMain loaded the API")
}

/// The core's functions, if [`load`] has them.
pub fn loaded() -> Option<&'static Api> {
    API.get()
}

/// Runs `f`, a callback the plug-in handed the core (`pfnInstanceEnding`,
/// a listener, a row builder): a panic in it is said to `instance`'s debug
/// messenger, as [`Extension::call`] says one, and is `None`, as unwinding
/// into the library would abort the host app. `callback` names it in the
/// message; a NULL `instance` says it on stderr alone.
pub fn guard<T>(instance: MimiInstance, callback: &CStr, f: impl FnOnce() -> T) -> Option<T> {
    let panic = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(value) => return Some(value),
        Err(panic) => panic,
    };
    let why = panic
        .downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| panic.downcast_ref::<String>().cloned())
        .unwrap_or_default();
    let message = format!("{} panicked: {why}", callback.to_string_lossy());
    // Saying it mustn't unwind either.
    let said = std::panic::catch_unwind(|| {
        if instance == MimiInstance::NULL || loaded().is_none() {
            return false;
        }
        let severity = MIMI_DEBUG_MESSAGE_SEVERITY_ERROR_BIT;
        say(instance, severity, callback, "panic", MIMI_ERROR_RUNTIME_FAILURE, &message, MimiNode::NULL);
        true
    });
    if !matches!(said, Ok(true)) {
        eprintln!("mitsuami plug-in: {message}");
    }
    None
}

/// The first version of the major these declarations are of: what a
/// plug-in needs unless it says otherwise.
const BASE_API_VERSION: MimiVersion = MIMI_CURRENT_API_VERSION >> 48 << 48;

/// What a plug-in's `mimiExtensionMain` does: gets the core's functions
/// through what it's handed, and registers `extensions` as needing the
/// API's major's first version (1.0), which every library of the major
/// has. A plug-in that calls a later minor's function only where it's
/// there (not `None`) needs no more. `MIMI_ERROR_API_VERSION_UNSUPPORTED`:
/// the library is another major, or lacks a function its version has.
///
/// # Safety
/// `info` is what the library gave `mimiExtensionMain`.
pub unsafe fn load(info: *const MimiExtensionLoadInfo, extensions: &[&Extension]) -> MimiResult {
    unsafe { load_requiring(info, extensions, BASE_API_VERSION) }
}

/// [`load`] for a plug-in that needs API `version`
/// (`MIMI_API_VERSION_1_1`): one that calls a function of that minor
/// without asking whether it's there. A library of an older minor, or of
/// another major, is `MIMI_ERROR_API_VERSION_UNSUPPORTED`.
///
/// # Safety
/// `info` is what the library gave `mimiExtensionMain`.
pub unsafe fn load_requiring(
    info: *const MimiExtensionLoadInfo,
    extensions: &[&Extension],
    version: MimiVersion,
) -> MimiResult {
    let Some(info) = (unsafe { info.as_ref() }) else { return MIMI_ERROR_VALIDATION_FAILURE };
    // The patch is no matter: a minor adds, a patch fixes.
    if info.apiVersion >> 48 != version >> 48 || info.apiVersion >> 32 < version >> 32 {
        return MIMI_ERROR_API_VERSION_UNSUPPORTED;
    }
    let api = match API.get() {
        Some(api) => api,
        None => match unsafe { Lookup::new(info.pfnGetProcAddr, info.apiVersion) }.and_then(|l| Api::from_lookup(&l)) {
            Ok(api) => API.get_or_init(|| api),
            Err(_) => return MIMI_ERROR_API_VERSION_UNSUPPORTED,
        },
    };
    for extension in extensions {
        let result = extension.register_requiring(api, version);
        if result != MIMI_SUCCESS {
            return result;
        }
    }
    MIMI_SUCCESS
}

/// A library's lookup (`MimiExtensionLoadInfo.pfnGetProcAddr`) and its API
/// version: what [`Api::from_lookup`] finds the core's functions through.
#[derive(Clone, Copy)]
pub struct Lookup {
    get: unsafe extern "C" fn(MimiInstance, *const c_char, *mut PFN_mimiVoidFunction) -> MimiResult,
    version: MimiVersion,
}

impl Lookup {
    /// `get`, of a library of API `version`
    /// (`MimiExtensionLoadInfo.apiVersion`).
    ///
    /// # Safety
    /// `get` is a library's lookup, and gives each function as these
    /// declarations have it.
    pub unsafe fn new(get: PFN_mimiGetProcAddr, version: MimiVersion) -> core::result::Result<Lookup, &'static CStr> {
        Ok(Lookup { get: get.ok_or(c"pfnGetProcAddr")?, version })
    }

    /// `get`, of the library whose version its `mimiGetApiVersion` says.
    ///
    /// # Safety
    /// As [`new`](Lookup::new)'s.
    pub unsafe fn asking(get: PFN_mimiGetProcAddr) -> core::result::Result<Lookup, &'static CStr> {
        let lookup = unsafe { Lookup::new(get, 0)? };
        let ask = lookup.required(c"mimiGetApiVersion")?;
        let ask = unsafe { core::mem::transmute::<unsafe extern "C" fn(), unsafe extern "C" fn() -> MimiVersion>(ask) };
        Ok(Lookup { version: unsafe { ask() }, ..lookup })
    }

    /// The library's API version.
    pub fn version(&self) -> MimiVersion {
        self.version
    }

    /// The function `name`, if the library has it.
    pub fn find(&self, name: &CStr) -> Option<unsafe extern "C" fn()> {
        let mut function: PFN_mimiVoidFunction = None;
        unsafe { (self.get)(MimiInstance::NULL, name.as_ptr(), &mut function) };
        function
    }

    /// A function the library has by its version; its name if it hasn't.
    pub fn required(&self, name: &'static CStr) -> core::result::Result<unsafe extern "C" fn(), &'static CStr> {
        self.find(name).ok_or(name)
    }

    /// A function that came in API `since`: `None` where the library is of
    /// an older minor and hasn't it. One that's of the library's version
    /// is required, as [`required`](Lookup::required)'s are.
    pub fn optional(
        &self,
        name: &'static CStr,
        since: MimiVersion,
    ) -> core::result::Result<Option<unsafe extern "C" fn()>, &'static CStr> {
        match self.find(name) {
            Some(function) => Ok(Some(function)),
            None if self.version >> 32 < since >> 32 => Ok(None),
            None => Err(name),
        }
    }
}

impl Extension {
    /// The first value of its range, for its constants:
    /// `MIMI_TYPE_CHART_CREATE_INFO_XACME = EXTENSION.base() + 1`.
    pub const fn base(&self) -> i32 {
        1_000_000_000 + (self.number as i32 - 1) * 1000
    }

    /// Registers it with the library (`mimiRegisterExtension`), as
    /// needing the API's major's first version, as [`load`] does.
    pub fn register(&self, api: &Api) -> MimiResult {
        self.register_requiring(api, BASE_API_VERSION)
    }

    /// Registers it as needing API `version`: the library refuses it if
    /// it's of an older minor (`MIMI_ERROR_API_VERSION_UNSUPPORTED`).
    pub fn register_requiring(&self, api: &Api, version: MimiVersion) -> MimiResult {
        let requires: Vec<*const c_char> = self.requires.iter().map(|r| r.as_ptr()).collect();
        let uses: Vec<*const c_char> = self.uses.iter().map(|u| u.as_ptr()).collect();
        let functions: Vec<MimiExtensionFunction> = self
            .functions
            .iter()
            .map(|f| MimiExtensionFunction { name: f.name.as_ptr(), pfnFunction: Some(f.pointer) })
            .collect();
        let info = MimiExtensionRegistrationInfo {
            apiVersion: version,
            extensionName: self.name.as_ptr(),
            extensionVersion: self.version,
            extensionNumber: self.number,
            requiredExtensionCount: requires.len() as u32,
            requiredExtensionNames: requires.as_ptr(),
            functionCount: functions.len() as u32,
            functions: functions.as_ptr(),
            usedExtensionCount: uses.len() as u32,
            usedExtensionNames: uses.as_ptr(),
            pfnInstanceEnding: self.instance_ending,
            ..Default::default()
        };
        unsafe { (api.mimiRegisterExtension)(&info) }
    }

    /// Whether `instance` enabled it.
    pub fn enabled(&self, instance: MimiInstance) -> bool {
        let Some(api) = loaded() else { return false };
        let mut enabled = MIMI_FALSE;
        let result = unsafe { (api.mimiIsExtensionEnabled)(instance, self.name.as_ptr(), &mut enabled) };
        result == MIMI_SUCCESS && enabled != MIMI_FALSE
    }

    /// Runs `f` as the extension's function `name`, called for `instance`:
    /// unless the instance enabled the extension,
    /// `MIMI_ERROR_FUNCTION_UNSUPPORTED`; an error is its result, and a
    /// message to the debug messenger (`MIMI-<name without mimi>-<check>`);
    /// a panic is `MIMI_ERROR_RUNTIME_FAILURE`, never the app's to unwind.
    /// The thread is checked by the core's calls it makes. Before
    /// `mimiExtensionMain` loaded the API, `MIMI_ERROR_INITIALIZATION_FAILED`.
    pub fn call(&self, name: &'static CStr, instance: MimiInstance, f: impl FnOnce(&Api) -> Result<()>) -> MimiResult {
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            // No messenger to tell without the API.
            let api = loaded().ok_or(Error::quiet(MIMI_ERROR_INITIALIZATION_FAILED))?;
            if !self.enabled(instance) {
                // No instance to tell: the core's call said so.
                let mut found = MIMI_FALSE;
                if unsafe { (api.mimiIsExtensionEnabled)(instance, self.name.as_ptr(), &mut found) } != MIMI_SUCCESS {
                    return Err(Error::quiet(MIMI_ERROR_HANDLE_INVALID));
                }
                return Err(Error::new(
                    MIMI_ERROR_FUNCTION_UNSUPPORTED,
                    "not-enabled",
                    format!("{} isn't enabled: enable it in the instance's create info", self.name.to_string_lossy()),
                ));
            }
            f(api)
        }));
        let error = match outcome {
            Ok(Ok(())) => return MIMI_SUCCESS,
            Ok(Err(error)) => error,
            Err(_) => Error::new(MIMI_ERROR_RUNTIME_FAILURE, "internal", "the extension panicked"),
        };
        if let Some((check, message)) = &error.said {
            say(instance, MIMI_DEBUG_MESSAGE_SEVERITY_ERROR_BIT, name, check, error.code, message, error.node);
        }
        error.code
    }

    /// [`call`](Extension::call) for a function that's given a node and
    /// no instance: the node's.
    pub fn call_on(&self, name: &'static CStr, node: MimiNode, f: impl FnOnce(&Api) -> Result<()>) -> MimiResult {
        let Some(api) = loaded() else { return MIMI_ERROR_INITIALIZATION_FAILED };
        let mut instance = MimiInstance::NULL;
        // A node that's gone: the core's call said so.
        let result = unsafe { (api.mimiGetNodeInstance)(node, &mut instance) };
        if result != MIMI_SUCCESS {
            return result;
        }
        self.call(name, instance, f)
    }
}

/// Tells the instance's debug messenger about `function`
/// (`mimiSubmitDebugMessage`), with the id `MIMI-<function without
/// mimi>-<check>`, as the library's own messages have. Nothing before
/// `mimiExtensionMain` loaded the API.
pub fn say(
    instance: MimiInstance,
    severity: MimiDebugMessageSeverityFlags,
    function: &CStr,
    check: &str,
    result: MimiResult,
    message: &str,
    node: MimiNode,
) {
    let Some(api) = loaded() else { return };
    let name = function.to_string_lossy();
    let id = c_string(&format!("MIMI-{}-{check}", name.strip_prefix("mimi").unwrap_or(&name)));
    let message = c_string(message);
    let data = MimiDebugMessengerCallbackData {
        messageId: id.as_ptr(),
        functionName: function.as_ptr(),
        message: message.as_ptr(),
        result,
        node,
        ..Default::default()
    };
    unsafe { (api.mimiSubmitDebugMessage)(instance, severity, &data) };
}

/// What `listener` was added to `node` with (`mimiGetNodeListenerData`):
/// a control's state, from its node alone. `None` if `node` hasn't that
/// listener (it's another's node) or is gone, or the API isn't loaded.
pub fn listener_data(
    node: MimiNode,
    listener: unsafe extern "C" fn(*const MimiEventDataBaseHeader, *mut core::ffi::c_void),
) -> Option<*mut core::ffi::c_void> {
    let api = loaded()?;
    let (mut found, mut data) = (MIMI_FALSE, std::ptr::null_mut());
    let result = unsafe { (api.mimiGetNodeListenerData)(node, Some(listener), &mut found, &mut data) };
    (result == MIMI_SUCCESS && found != MIMI_FALSE).then_some(data)
}

/// `text` for C: what follows a NUL in it is cut.
pub fn c_string(text: &str) -> CString {
    CString::new(text.split('\0').next().unwrap_or_default()).unwrap_or_default()
}

/// Why an extension's function failed: its result, and what it tells the
/// debug messenger.
#[derive(Debug)]
pub struct Error {
    pub code: MimiResult,
    /// The check that failed and its message; `None`: a core call it made
    /// failed, and said why itself.
    pub said: Option<(String, String)>,
    /// The node it's about, if any.
    pub node: MimiNode,
}

/// What an extension's function's body returns.
pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub fn new(code: MimiResult, check: impl Into<String>, message: impl Into<String>) -> Error {
        Error { code, said: Some((check.into(), message.into())), node: MimiNode::NULL }
    }

    /// `MIMI_ERROR_VALIDATION_FAILURE` about the argument `what`, its id's
    /// check `<what>-<check>` with `what`'s dots as dashes.
    pub fn of(what: &str, check: &str, message: impl Into<String>) -> Error {
        Error::new(MIMI_ERROR_VALIDATION_FAILURE, format!("{}-{check}", what.replace('.', "-")), message)
    }

    /// A failure something else has told the messenger about already.
    pub fn quiet(code: MimiResult) -> Error {
        Error { code, said: None, node: MimiNode::NULL }
    }

    /// About `node`.
    pub fn about(mut self, node: MimiNode) -> Error {
        self.node = node;
        self
    }
}

/// A core call's result as the extension's own: an error it made is the
/// extension's function's, said already.
pub fn ok(result: MimiResult) -> Result<()> {
    if result < 0 { Err(Error::quiet(result)) } else { Ok(()) }
}

/// The text at `ptr`, a NUL-terminated string; empty for NULL.
///
/// # Safety
/// `ptr` is null or a NUL-terminated string.
pub unsafe fn text(ptr: *const c_char, what: &str) -> Result<String> {
    if ptr.is_null() {
        return Ok(String::new());
    }
    unsafe { CStr::from_ptr(ptr) }
        .to_str()
        .map(str::to_string)
        .map_err(|_| Error::of(what, "utf8", format!("{what} isn't UTF-8")))
}
