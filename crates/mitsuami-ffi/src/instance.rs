//! The instance: the app, its platform and its loop.

use std::sync::atomic::{AtomicU64, Ordering};

use mitsuami::App;

use super::*;

/// How the instance starts.
pub type MimiInstanceCreateFlags = MimiFlags64;
/// One process per app id and user session: launching it again hands the
/// launch to the running one, and the new one ends.
pub const MIMI_INSTANCE_CREATE_SINGLE_INSTANCE_BIT: MimiInstanceCreateFlags = 0x1;
/// It keeps running while no window is open, until `mimiRequestExit`.
pub const MIMI_INSTANCE_CREATE_RUNS_WITHOUT_WINDOWS_BIT: MimiInstanceCreateFlags = 0x2;
/// The host owns the loop: the platform starts as the instance is made,
/// and the host's loop turns it, the platform's own (a GTK, Qt or AppKit
/// app hosting the windows) or its code through `mimiPumpEvents`.
/// `mimiRunInstance` isn't called. Not with
/// `MIMI_INSTANCE_CREATE_SINGLE_INSTANCE_BIT`: the host's app is the
/// instance. As a run does, it ends when its last window goes, and at
/// once if it has none when `INSTANCE_READY`'s callback returns: a host
/// that makes its windows later, or only shows dialogs or a tray, adds
/// `MIMI_INSTANCE_CREATE_RUNS_WITHOUT_WINDOWS_BIT` and ends it with
/// `mimiRequestExit` or `mimiDestroyInstance`.
pub const MIMI_INSTANCE_CREATE_EMBEDDED_BIT: MimiInstanceCreateFlags = 0x4;

/// The app, as the platform knows it.
#[repr(C)]
pub struct MimiApplicationInfo {
    /// Its id, reverse-DNS (`com.example.App`); NULL: none.
    pub id: *const c_char,
    /// Its name, as the platform shows it; NULL: the executable's.
    pub name: *const c_char,
    /// The API version the app was written for: `MIMI_CURRENT_API_VERSION`.
    pub apiVersion: MimiVersion,
}

/// Called with each event, on the instance's thread: see
/// `MimiEventDataBaseHeader`. The event and what it points to live until
/// it returns.
pub type PFN_mimiEventCallback =
    Option<unsafe extern "C" fn(event: *const MimiEventDataBaseHeader, userData: *mut c_void)>;

/// What `mimiCreateInstance` makes. Chain a `MimiDebugMessengerCreateInfo`
/// on `next` to hear about errors, creating the instance's own included.
#[repr(C)]
pub struct MimiInstanceCreateInfo {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub flags: MimiInstanceCreateFlags,
    pub applicationInfo: MimiApplicationInfo,
    /// Its icon in the user's icon theme, by name, as Linux apps give
    /// theirs; `iconFile` where there's no theme. NULL: none.
    pub iconName: *const c_char,
    /// Its icon, an image file. NULL: none.
    ///
    /// @path
    pub iconFile: *const c_char,
    pub enabledExtensionCount: u32,
    /// @len enabledExtensionCount
    pub enabledExtensionNames: *const *const c_char,
    /// Hears every event, as it happens: required. Events reach the app
    /// only this way, in every mode.
    pub pfnEventCallback: PFN_mimiEventCallback,
    /// Passed to `pfnEventCallback`.
    pub userData: *mut c_void,
}

/// How serious a message is; as flags, which ones the messenger hears.
pub type MimiDebugMessageSeverityFlags = MimiFlags64;
pub const MIMI_DEBUG_MESSAGE_SEVERITY_VERBOSE_BIT: MimiDebugMessageSeverityFlags = 0x1;
pub const MIMI_DEBUG_MESSAGE_SEVERITY_INFO_BIT: MimiDebugMessageSeverityFlags = 0x10;
pub const MIMI_DEBUG_MESSAGE_SEVERITY_WARNING_BIT: MimiDebugMessageSeverityFlags = 0x100;
/// A call failed.
pub const MIMI_DEBUG_MESSAGE_SEVERITY_ERROR_BIT: MimiDebugMessageSeverityFlags = 0x1000;

/// A message, for the messenger's callback. It and its strings live until
/// the callback returns.
///
/// @returnedonly
#[repr(C)]
pub struct MimiDebugMessengerCallbackData {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// What was found, which never changes meaning while the words of
    /// `message` may: `"MIMI-SetTextProperty-kind"`. Silence a message, or
    /// assert on one in a test, by its id.
    pub messageId: *const c_char,
    /// The function the message is about (`"mimiCreateNode"`).
    pub functionName: *const c_char,
    pub message: *const c_char,
    /// What the function returned: `MIMI_SUCCESS` for a warning.
    pub result: MimiResult,
    /// The node the message is about; `MIMI_NULL_HANDLE`: none.
    pub node: MimiNode,
    /// That node's name, from `mimiSetNodeDebugName`; NULL: none.
    pub nodeName: *const c_char,
}

/// Called with each message, on whichever thread the call it's about was
/// made: it must make no `mimi*` calls.
pub type PFN_mimiDebugMessengerCallback = Option<
    unsafe extern "C" fn(
        messageSeverity: MimiDebugMessageSeverityFlags,
        callbackData: *const MimiDebugMessengerCallbackData,
        userData: *mut c_void,
    ),
>;

/// Where the library's messages go, for the instance's life; chained on
/// `MimiInstanceCreateInfo`. Without one, warnings and errors go to stderr.
///
/// @extends MimiInstanceCreateInfo
#[repr(C)]
pub struct MimiDebugMessengerCreateInfo {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// Which severities it hears; 0: warnings and errors.
    pub messageSeverities: MimiDebugMessageSeverityFlags,
    pub pfnUserCallback: PFN_mimiDebugMessengerCallback,
    pub userData: *mut c_void,
}

/// Toolkits, as flags: which an app may run on.
pub type MimiToolkitFlags = MimiFlags64;
pub const MIMI_TOOLKIT_APPKIT_BIT: MimiToolkitFlags = 0x1;
pub const MIMI_TOOLKIT_WINUI_BIT: MimiToolkitFlags = 0x2;
pub const MIMI_TOOLKIT_GTK_BIT: MimiToolkitFlags = 0x4;
pub const MIMI_TOOLKIT_QT_BIT: MimiToolkitFlags = 0x8;
pub const MIMI_TOOLKIT_WIN32_BIT: MimiToolkitFlags = 0x10;

/// The toolkits the app may run on, chained on `MimiInstanceCreateInfo`:
/// for a library built with both of a platform's (`gtk-kde`,
/// `win32-fallback`) whose app doesn't work well on one. The toolkit is
/// chosen among them as the instance is made, and `MITSUAMI_BACKEND`
/// naming another is ignored, with a warning. A platform's only toolkit,
/// macOS's or a build's, must be among them too: list every platform's
/// the app ships on. Without it, or with none set, any.
///
/// @extends MimiInstanceCreateInfo
#[repr(C)]
pub struct MimiToolkitSelectionInfo {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub allowedToolkits: MimiToolkitFlags,
}

/// The size of `MimiExtensionProperties.extensionName`.
pub const MIMI_MAX_EXTENSION_NAME_SIZE: usize = 128;

/// An extension this library has.
///
/// @returnedonly
#[repr(C)]
pub struct MimiExtensionProperties {
    pub r#type: MimiStructureType,
    pub next: *mut c_void,
    pub extensionName: [c_char; MIMI_MAX_EXTENSION_NAME_SIZE],
    pub extensionVersion: u32,
}

in_structure!(
    MimiInstanceCreateInfo = MIMI_TYPE_INSTANCE_CREATE_INFO,
    MimiDebugMessengerCreateInfo = MIMI_TYPE_DEBUG_MESSENGER_CREATE_INFO,
    MimiToolkitSelectionInfo = MIMI_TYPE_TOOLKIT_SELECTION_INFO,
);

/// The toolkits `flags` names, as mitsuami's; none: any.
fn allowed_toolkits(flags: MimiToolkitFlags) -> Result<Vec<mitsuami::Toolkit>> {
    use mitsuami::Toolkit;
    let bits = [
        (MIMI_TOOLKIT_APPKIT_BIT, Toolkit::AppKit),
        (MIMI_TOOLKIT_WINUI_BIT, Toolkit::WinUI),
        (MIMI_TOOLKIT_GTK_BIT, Toolkit::Gtk),
        (MIMI_TOOLKIT_QT_BIT, Toolkit::Kirigami),
        (MIMI_TOOLKIT_WIN32_BIT, Toolkit::Win32),
    ];
    let known = bits.iter().fold(0, |all, (bit, _)| all | bit);
    if flags & !known != 0 {
        return Err(Error::of(
            "MimiToolkitSelectionInfo.allowedToolkits",
            "bits",
            format!("allowedToolkits has unknown bits {:#x}", flags & !known),
        ));
    }
    Ok(bits.iter().filter(|(bit, _)| flags & bit != 0).map(|(_, toolkit)| *toolkit).collect())
}

static NEXT_INSTANCE: AtomicU64 = AtomicU64::new(1);

/// The API version this library has: any thread may ask, with or without
/// an instance.
///
/// @thread any
/// @global
#[unsafe(no_mangle)]
pub extern "C" fn mimiGetApiVersion() -> MimiVersion {
    API_VERSION
}

/// The toolkit a library shows its UI with: what an app picks the
/// platform's own strings by, such as icons' names (an SF Symbol, a
/// symbolic theme icon, a Breeze icon, a Segoe Fluent Icons glyph). Fixed
/// as the library was built, or, for a library built with both of a
/// platform's toolkits (mitsuami's `gtk-kde`, `win32-fallback`), chosen as
/// the app starts, as Rust's `toolkit()` says and `platform!`'s toolkit
/// arms follow.
pub type MimiToolkit = i32;
/// AppKit, on macOS.
pub const MIMI_TOOLKIT_APPKIT: MimiToolkit = 1;
/// WinUI 3, on Windows.
pub const MIMI_TOOLKIT_WINUI: MimiToolkit = 2;
/// GTK 4 and libadwaita, on Linux.
pub const MIMI_TOOLKIT_GTK: MimiToolkit = 3;
/// Qt Quick and Kirigami, on Linux: a build with mitsuami's `kde` feature,
/// or `gtk-kde` in a KDE Plasma session.
pub const MIMI_TOOLKIT_QT: MimiToolkit = 4;
/// The classic Win32 controls, on Windows: a build with mitsuami's `win32`
/// feature, or `win32-fallback` where the Windows App Runtime can't join
/// the process. Its native extension is `MIMI_ROP_win32_native`.
pub const MIMI_TOOLKIT_WIN32: MimiToolkit = 5;

/// The toolkit the app runs on: the one this library was built for, or of
/// the two it was built with, the one chosen as the instance is made
/// (`MimiToolkitSelectionInfo`); before that, the one that would be with
/// every toolkit allowed. Any
/// thread may ask, with or without an instance. Each platform's extension
/// (`MIMI_ROP_appkit_native`, `…_winui_native`, `…_win32_native`,
/// `…_gtk_native`, `…_qt_native`) is its toolkit's, and refuses its
/// calls on another.
///
/// @thread any
/// @global
#[unsafe(no_mangle)]
pub extern "C" fn mimiGetToolkit() -> MimiToolkit {
    use mitsuami::Toolkit;
    // The app's own choice, made once: asking it can't panic.
    match std::panic::catch_unwind(mitsuami::toolkit) {
        Ok(Toolkit::AppKit) => MIMI_TOOLKIT_APPKIT,
        Ok(Toolkit::WinUI) => MIMI_TOOLKIT_WINUI,
        Ok(Toolkit::Win32) => MIMI_TOOLKIT_WIN32,
        Ok(Toolkit::Gtk) => MIMI_TOOLKIT_GTK,
        Ok(Toolkit::Kirigami) => MIMI_TOOLKIT_QT,
        // A toolkit a later mitsuami adds, or none: not one the app knows.
        _ => 0,
    }
}

/// The extensions this library has, by the two-call idiom: those its
/// crate lists, each with its version. Any thread may call it, with or
/// without an instance. `MIMI_ERROR_INITIALIZATION_FAILED`: the library
/// lists two extensions with one name or number.
///
/// # Safety
/// `propertyCountOutput` is valid for a write; `properties` holds
/// `propertyCapacityInput` structs, their `type` set.
///
/// @thread any
/// @global
/// @errors VALIDATION_FAILURE SIZE_INSUFFICIENT INITIALIZATION_FAILED RUNTIME_FAILURE
/// @param properties optional len=propertyCapacityInput
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiEnumerateInstanceExtensionProperties(
    propertyCapacityInput: u32,
    propertyCountOutput: *mut u32,
    properties: *mut MimiExtensionProperties,
) -> MimiResult {
    api("mimiEnumerateInstanceExtensionProperties", &[], || {
        plugins::discover();
        extend::check_listed()?;
        let all = extend::all();
        let count = unsafe { out_ref(propertyCountOutput, "propertyCountOutput")? };
        *count = all.len() as u32;
        if propertyCapacityInput == 0 {
            return Ok(());
        }
        if (propertyCapacityInput as usize) < all.len() {
            return Err(Error::new(
                MIMI_ERROR_SIZE_INSUFFICIENT,
                "capacity",
                format!("propertyCapacityInput is {propertyCapacityInput}, and {} are needed", all.len()),
            ));
        }
        if properties.is_null() {
            return Err(Error::of("properties", "null", "properties is NULL with a capacity"));
        }
        let out = unsafe { std::slice::from_raw_parts_mut(properties, all.len()) };
        if let Some(i) = out.iter().position(|slot| slot.r#type != MIMI_TYPE_EXTENSION_PROPERTIES) {
            return Err(Error::of(
                "properties",
                "type",
                format!("properties[{i}].type is {}, not MIMI_TYPE_EXTENSION_PROPERTIES", out[i].r#type),
            ));
        }
        for (slot, extension) in out.iter_mut().zip(all) {
            let name = extension.name.as_bytes();
            let len = name.len().min(MIMI_MAX_EXTENSION_NAME_SIZE - 1);
            slot.extensionName = [0; MIMI_MAX_EXTENSION_NAME_SIZE];
            for (to, from) in slot.extensionName.iter_mut().zip(&name[..len]) {
                *to = *from as c_char;
            }
            slot.extensionVersion = extension.version;
        }
        Ok(())
    })
}

/// Any function, type-erased, as `mimiGetInstanceProcAddr` gives it: cast
/// it to the function's own `PFN_`.
pub type PFN_mimiVoidFunction = Option<unsafe extern "C" fn()>;

/// The core function `name`, and whether it needs no instance, found in a
/// map made once.
fn core_function(name: &str) -> Option<(bool, extend::VoidFunction)> {
    static BY_NAME: std::sync::OnceLock<std::collections::HashMap<&'static str, (bool, extend::VoidFunction)>> =
        std::sync::OnceLock::new();
    BY_NAME
        .get_or_init(|| commands::COMMANDS.iter().map(|(global, f)| (f.name, (*global, f.pointer))).collect())
        .get(name)
        .copied()
}

/// A function by name (`"mimiCreateNode"`, `"mimiCreateChartACME"`), for
/// bindings that load the library at run time, and for extensions'
/// functions, which a library may not have: cast it to the function's own
/// type. With `MIMI_NULL_HANDLE`, only the functions that need no instance
/// (`mimiCreateInstance`, `mimiGetApiVersion`,
/// `mimiEnumerateInstanceExtensionProperties`, `mimiResultToString`,
/// `mimiShowFatalError` and this one); with the instance, every core
/// function and those of the extensions it enabled. Any other is
/// `MIMI_ERROR_FUNCTION_UNSUPPORTED`, and `*function` is NULL. Any thread
/// may call it.
///
/// # Safety
/// `name` is a NUL-terminated string; `function` is valid for a write.
///
/// @thread any
/// @global
/// @errors VALIDATION_FAILURE HANDLE_INVALID FUNCTION_UNSUPPORTED RUNTIME_FAILURE
/// @param instance optional
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetInstanceProcAddr(
    instance: MimiInstance,
    name: *const c_char,
    function: *mut PFN_mimiVoidFunction,
) -> MimiResult {
    api("mimiGetInstanceProcAddr", &[("instance", instance.0)], || {
        let out = unsafe { out_ref(function, "function")? };
        *out = None;
        // Read in place: wrappers look a function up on every call.
        let name =
            std::str::from_utf8(unsafe { bytes(name) }).map_err(|_| Error::of("name", "utf8", "name isn't UTF-8"))?;
        let core = core_function(name).filter(|(global, _)| *global || instance.0 != 0).map(|(_, f)| f);
        // The instance is checked even for a core function; its extensions
        // are searched only for a name the core hasn't.
        let mut theirs = None;
        if instance.0 != 0 {
            let shared = SHARED.lock().map_err(|_| Error::new(MIMI_ERROR_RUNTIME_FAILURE, "internal", "poisoned"))?;
            match &*shared {
                Some(s) if s.instance == instance.0 => {
                    if core.is_none() {
                        theirs = extend::function(&s.enabled, name);
                    }
                }
                _ => {
                    return Err(Error::new(
                        MIMI_ERROR_HANDLE_INVALID,
                        "instance",
                        format!("instance {} doesn't exist", instance.0),
                    ));
                }
            }
        }
        let found = core.or(theirs).ok_or_else(|| {
            Error::new(
                MIMI_ERROR_FUNCTION_UNSUPPORTED,
                "unsupported",
                if instance.0 == 0 {
                    format!("{name} isn't a function that needs no instance")
                } else {
                    format!("{name} isn't a function of this library or of an extension the instance enabled")
                },
            )
        })?;
        *out = Some(found);
        Ok(())
    })
}

/// Makes the instance: checks the app's API version and the extensions it
/// enables, and keeps how it runs. It doesn't start the platform:
/// `mimiRunInstance` does. One instance at a time; the thread that makes
/// it is the one every other call is made on (the main thread, as macOS
/// requires). `MIMI_ERROR_INITIALIZATION_FAILED`: the library lists two
/// extensions with one name or number. It settles the toolkit the app runs
/// on, among those a chained `MimiToolkitSelectionInfo` allows:
/// `MIMI_ERROR_FEATURE_UNSUPPORTED` where none of them can run (only WinUI
/// allowed, and no Windows App Runtime) or the library has none of them,
/// and where the platform's loop can't be a host's (embedded on WinUI).
///
/// # Safety
/// `createInfo` points to a valid `MimiInstanceCreateInfo`; `instance` is
/// valid for a write.
///
/// @thread any
/// @errors VALIDATION_FAILURE API_VERSION_UNSUPPORTED EXTENSION_NOT_PRESENT LIMIT_REACHED FEATURE_UNSUPPORTED INITIALIZATION_FAILED RUNTIME_FAILURE
/// @global
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiCreateInstance(
    createInfo: *const MimiInstanceCreateInfo,
    instance: *mut MimiInstance,
) -> MimiResult {
    // The messenger in the create info hears this call's own errors.
    let messenger = unsafe { chained_messenger(createInfo) };
    api_to(messenger, "mimiCreateInstance", &[], || {
        let out = unsafe { out_ref(instance, "instance")? };
        plugins::discover();
        extend::check_listed()?;
        let (info, chain) = unsafe {
            input(createInfo, "createInfo", &[MIMI_TYPE_DEBUG_MESSENGER_CREATE_INFO, MIMI_TYPE_TOOLKIT_SELECTION_INFO])?
        };
        let mut allowed = Vec::new();
        for (ty, ptr) in &chain {
            if *ty == MIMI_TYPE_TOOLKIT_SELECTION_INFO {
                let selection = unsafe { &*(*ptr as *const MimiToolkitSelectionInfo) };
                allowed = allowed_toolkits(selection.allowedToolkits)?;
                continue;
            }
            let m = unsafe { &*(*ptr as *const MimiDebugMessengerCreateInfo) };
            if m.pfnUserCallback.is_none() {
                return Err(Error::of(
                    "MimiDebugMessengerCreateInfo.pfnUserCallback",
                    "null",
                    "the chained MimiDebugMessengerCreateInfo's pfnUserCallback is NULL",
                ));
            }
        }
        let known = MIMI_INSTANCE_CREATE_SINGLE_INSTANCE_BIT
            | MIMI_INSTANCE_CREATE_RUNS_WITHOUT_WINDOWS_BIT
            | MIMI_INSTANCE_CREATE_EMBEDDED_BIT;
        if info.flags & !known != 0 {
            return Err(Error::of(
                "createInfo.flags",
                "bits",
                format!("createInfo.flags has unknown bits {:#x}", info.flags & !known),
            ));
        }
        let embedded = info.flags & MIMI_INSTANCE_CREATE_EMBEDDED_BIT != 0;
        if embedded && info.flags & MIMI_INSTANCE_CREATE_SINGLE_INSTANCE_BIT != 0 {
            return Err(Error::of(
                "createInfo.flags",
                "embedded-single",
                "an embedded instance can't be single instance: the host's app is the instance",
            ));
        }
        let app = &info.applicationInfo;
        let (major, minor, _) = version_parts(app.apiVersion);
        let (ours, our_minor, _) = version_parts(API_VERSION);
        if app.apiVersion == 0 {
            return Err(Error::of(
                "applicationInfo.apiVersion",
                "zero",
                "applicationInfo.apiVersion is 0: set it to MIMI_CURRENT_API_VERSION",
            ));
        }
        if major != ours || minor > our_minor {
            return Err(Error::new(
                MIMI_ERROR_API_VERSION_UNSUPPORTED,
                "applicationInfo-apiVersion-unsupported",
                format!("the app is for API {major}.{minor}, and this library has {ours}.{our_minor}"),
            ));
        }
        let enabled = unsafe { enabled_extensions(info)? };
        if info.pfnEventCallback.is_none() {
            return Err(Error::of(
                "createInfo.pfnEventCallback",
                "null",
                "createInfo.pfnEventCallback is NULL: every event comes through it",
            ));
        }
        // Chosen among the app's, before anything of it starts, for good.
        match mitsuami::settle_toolkit(&allowed) {
            Ok((_, Some(warning))) => warn("mimiCreateInstance", "toolkit-ignored", None, &warning),
            Ok(_) => {}
            Err(why) => return Err(Error::new(MIMI_ERROR_FEATURE_UNSUPPORTED, "toolkit", why)),
        }
        let mut shared = SHARED.lock().map_err(|_| Error::new(MIMI_ERROR_RUNTIME_FAILURE, "internal", "poisoned"))?;
        if shared.is_some() {
            return Err(Error::new(
                MIMI_ERROR_LIMIT_REACHED,
                "one-instance",
                "there's an instance already: one at a time",
            ));
        }
        keep_settings(info)?;
        let handle = NEXT_INSTANCE.fetch_add(1, Ordering::Relaxed);
        *shared = Some(Shared { instance: handle, thread: std::thread::current().id(), messenger, enabled });
        crate::set_live(handle, messenger);
        drop(shared);
        STATE.with(|s| {
            *s.borrow_mut() = Some(State {
                ui: None,
                callback: info.pfnEventCallback,
                user: info.userData as usize,
                nodes: HashMap::new(),
                listeners: HashMap::new(),
                request_listeners: HashMap::new(),
                timer_listeners: HashMap::new(),
                menu_listeners: HashMap::new(),
                ending_told: false,
                ending: false,
                ended: false,
                instance_listeners: Vec::new(),
                destroyed: VecDeque::new(),
                destroyed_set: std::collections::HashSet::new(),
                gone: std::collections::HashSet::new(),
                waker: None,
                tab_titles: HashMap::new(),
                tab_wanted: HashMap::new(),
                ran: false,
                attached: false,
                requests: HashMap::new(),
                timers: HashMap::new(),
                observers: Vec::new(),
                tray: None,
                tray_entries: Vec::new(),
                sizes: HashMap::new(),
                menu_bars: HashMap::new(),
                names: HashMap::new(),
                shown: std::collections::HashSet::new(),
                unnamed_check: Vec::new(),
                prune_at: 256,
            })
        });
        if embedded && let Err(error) = start_embedded(MimiInstance(handle)) {
            forget();
            return Err(error);
        }
        *out = MimiInstance(handle);
        Ok(())
    })
}

/// Starts an embedded instance's platform on the host's loop. The app is
/// ready, and says so, on the loop's first turn.
fn start_embedded(instance: MimiInstance) -> Result<()> {
    let ended = move || {
        // A destroyed instance's app can still end, its last turn queued:
        // that's no end of the instance made since.
        if !crate::is_live(instance.0) {
            return;
        }
        events::end();
        let ending = events::Ending::new();
        events::emit(&MimiEventDataInstanceEnded {
            r#type: MIMI_TYPE_EVENT_DATA_INSTANCE_ENDED,
            next: std::ptr::null(),
            instance,
        });
        drop(ending);
    };
    let app = app_of_settings().setup(move |ui| {
        // Weakly: an instance destroyed before its first turn leaves its
        // `Ui` to go, and its turn attaches nothing.
        let at_first_turn = ui.downgrade();
        ui.spawn_local(async move {
            let Some(ui) = at_first_turn.upgrade() else { return };
            if crate::is_live(instance.0) && attach(instance, &ui) != MIMI_SUCCESS {
                ui.quit();
            }
        });
    });
    let embedded = app.start(ended).ok_or_else(|| {
        Error::new(
            MIMI_ERROR_FEATURE_UNSUPPORTED,
            "embedded",
            "this platform's loop can't be a host's: run the instance with mimiRunInstance",
        )
    })?;
    EMBEDDED.with(|e| e.borrow_mut().0 = Some(std::rc::Rc::new(embedded)));
    Ok(())
}

/// The app the create info's settings describe, for the platform to start.
fn app_of_settings() -> App {
    let (flags, id, name, icon_name, icon_file) = SETTINGS.with(|s| s.borrow_mut().take()).unwrap_or_default();
    let mut app = App::new();
    if !id.is_empty() {
        app = app.id(id);
    }
    if !name.is_empty() {
        app = app.name(name);
    }
    let file = (!icon_file.as_os_str().is_empty()).then(|| mitsuami::core::AppIcon::file(icon_file));
    let icon = match (icon_name.is_empty(), file) {
        (false, Some(file)) => Some(mitsuami::core::AppIcon::named(icon_name).image(file)),
        (false, None) => Some(mitsuami::core::AppIcon::named(icon_name)),
        (true, file) => file,
    };
    if let Some(icon) = icon {
        app = app.icon(icon);
    }
    if flags & MIMI_INSTANCE_CREATE_SINGLE_INSTANCE_BIT != 0 {
        app = app.single_instance();
    }
    if flags & MIMI_INSTANCE_CREATE_RUNS_WITHOUT_WINDOWS_BIT != 0 {
        app = app.runs_without_windows();
    }
    app
}

/// Turns an embedded instance's platform loop from the host's own: what's
/// ready, after waiting up to `timeoutNs` nanoseconds for something to be
/// (0: not at all; negative: as long as it takes; in whole milliseconds,
/// rounded up), calling the event callback from inside. `MIMI_TIMEOUT_EXPIRED` if nothing came. A
/// platform's nested loop (a menu tracked, a live resize on macOS) keeps
/// it from returning until that ends, the callback called meanwhile.
/// `MIMI_ERROR_FEATURE_UNSUPPORTED` where the platform's loop can only be
/// its own app's: a host that runs that loop calls nothing.
///
/// @errors HANDLE_INVALID WRONG_THREAD CALL_ORDER_INVALID FEATURE_UNSUPPORTED RUNTIME_FAILURE
/// @successes TIMEOUT_EXPIRED
#[unsafe(no_mangle)]
pub extern "C" fn mimiPumpEvents(instance: MimiInstance, timeoutNs: i64) -> MimiResult {
    let mut handled = true;
    let result = api("mimiPumpEvents", &[("instance", instance.0)], || {
        // A build callback runs mid-turn: the row is the platform's yet.
        rows::not_building()?;
        check(instance)?;
        let embedded = EMBEDDED.with(|e| e.borrow().0.clone()).ok_or_else(|| {
            Error::new(
                MIMI_ERROR_CALL_ORDER_INVALID,
                "not-embedded",
                "the instance isn't embedded: mimiRunInstance runs its loop",
            )
        })?;
        if PUMPING.with(|p| p.replace(true)) {
            return Err(Error::new(
                MIMI_ERROR_CALL_ORDER_INVALID,
                "pumping",
                "mimiPumpEvents is running already: it was called from inside itself",
            ));
        }
        struct Pumping;
        impl Drop for Pumping {
            fn drop(&mut self) {
                PUMPING.with(|p| p.set(false));
            }
        }
        let _pumping = Pumping;
        // In whole milliseconds, rounded up, and at most what a u32 of
        // them holds: GLib's timeouts take that, and a wait shorter than
        // one isn't none.
        let wait = match timeoutNs {
            ..0 => None,
            0 => Some(std::time::Duration::ZERO),
            ns => Some(std::time::Duration::from_millis((ns as u64).div_ceil(1_000_000).min(u64::from(u32::MAX)))),
        };
        handled = embedded.pump(wait).ok_or_else(|| {
            Error::new(
                MIMI_ERROR_FEATURE_UNSUPPORTED,
                "pump",
                "this platform's loop can't be turned from outside: the host runs it, and calls nothing",
            )
        })?;
        Ok(())
    });
    if result == MIMI_SUCCESS && !handled { MIMI_TIMEOUT_EXPIRED } else { result }
}

/// The extensions a create info enables, checked: each one the library
/// has, once, with those it requires.
///
/// # Safety
/// As `mimiCreateInstance`'s `createInfo`.
unsafe fn enabled_extensions(info: &MimiInstanceCreateInfo) -> Result<Vec<&'static str>> {
    let names = unsafe { array(info.enabledExtensionNames, info.enabledExtensionCount, "enabledExtensionNames")? };
    let mut enabled: Vec<&'static extend::Extension> = Vec::new();
    for (i, &name) in names.iter().enumerate() {
        let name = unsafe { text(name, &format!("enabledExtensionNames[{i}]"))? };
        let extension = extend::all().into_iter().find(|e| e.name == name).ok_or_else(|| {
            Error::new(
                MIMI_ERROR_EXTENSION_NOT_PRESENT,
                "enabledExtensionNames-missing",
                format!(
                    "this library has no extension {name}: mimiEnumerateInstanceExtensionProperties lists those it has"
                ),
            )
        })?;
        if enabled.iter().any(|e| e.name == extension.name) {
            return Err(Error::of("enabledExtensionNames", "twice", format!("{name} is enabled twice")));
        }
        enabled.push(extension);
    }
    // What a plug-in builds on where the library has it comes with it,
    // and what that builds on: the app needn't know which.
    let mut at = 0;
    while at < enabled.len() {
        for used in extend::uses(enabled[at].name) {
            if !enabled.iter().any(|e| e.name == used)
                && let Some(extension) = extend::all().into_iter().find(|e| e.name == used)
            {
                enabled.push(extension);
            }
        }
        at += 1;
    }
    for extension in &enabled {
        if let Some(missing) = extension.requires.iter().find(|r| !enabled.iter().any(|e| e.name == **r)) {
            return Err(Error::of(
                "enabledExtensionNames",
                "requires",
                format!("{} requires {missing}: enable it too", extension.name),
            ));
        }
    }
    Ok(enabled.into_iter().map(|e| e.name).collect())
}

/// The messenger chained on a create info, if it's well formed.
///
/// # Safety
/// As `mimiCreateInstance`'s `createInfo`.
unsafe fn chained_messenger(info: *const MimiInstanceCreateInfo) -> Option<Messenger> {
    let info = unsafe { info.as_ref() }?;
    if info.r#type != MIMI_TYPE_INSTANCE_CREATE_INFO {
        return None;
    }
    let chain = unsafe {
        chain(info.next, "createInfo", &[MIMI_TYPE_DEBUG_MESSENGER_CREATE_INFO, MIMI_TYPE_TOOLKIT_SELECTION_INFO])
    }
    .ok()?;
    let (_, ptr) = chain.into_iter().find(|(t, _)| *t == MIMI_TYPE_DEBUG_MESSENGER_CREATE_INFO)?;
    let m = unsafe { &*(ptr as *const MimiDebugMessengerCreateInfo) };
    let severities = match m.messageSeverities {
        0 => MIMI_DEBUG_MESSAGE_SEVERITY_WARNING_BIT | MIMI_DEBUG_MESSAGE_SEVERITY_ERROR_BIT,
        s => s,
    };
    Some(Messenger { severities, callback: m.pfnUserCallback?, user: m.userData as usize })
}

/// An error unless `instance` is the instance, on its thread.
pub(crate) fn check(instance: MimiInstance) -> Result<()> {
    let shared = SHARED.lock().map_err(|_| Error::new(MIMI_ERROR_RUNTIME_FAILURE, "internal", "poisoned"))?;
    match &*shared {
        Some(s) if s.instance == instance.0 && instance.0 != 0 => {
            if s.thread != std::thread::current().id() {
                return Err(Error::new(
                    MIMI_ERROR_WRONG_THREAD,
                    "thread",
                    "called on another thread than the instance's",
                ));
            }
            Ok(())
        }
        _ => Err(Error::new(MIMI_ERROR_HANDLE_INVALID, "instance", format!("instance {} doesn't exist", instance.0))),
    }
}

/// Starts the platform and runs its loop until the last window is
/// destroyed (or, with `MIMI_INSTANCE_CREATE_RUNS_WITHOUT_WINDOWS_BIT`,
/// until `mimiRequestExit`), calling the event callback as things happen.
/// The first event is `MIMI_TYPE_EVENT_DATA_INSTANCE_READY`: make the
/// windows there. When it returns, every node is gone (their
/// `MIMI_TYPE_EVENT_DATA_NODE_DESTROYED` events delivered). It runs once
/// per instance.
///
/// @errors HANDLE_INVALID WRONG_THREAD CALL_ORDER_INVALID RUNTIME_FAILURE
#[unsafe(no_mangle)]
pub extern "C" fn mimiRunInstance(instance: MimiInstance) -> MimiResult {
    api("mimiRunInstance", &[("instance", instance.0)], || {
        // A build callback runs mid-turn: the row is the platform's yet.
        rows::not_building()?;
        check(instance)?;
        if EMBEDDED.with(|e| e.borrow().0.is_some()) {
            return Err(Error::new(
                MIMI_ERROR_CALL_ORDER_INVALID,
                "embedded",
                "the instance is embedded: the host's loop runs it, or mimiPumpEvents",
            ));
        }
        let already = STATE.with(|s| s.borrow().as_ref().is_some_and(|s| s.ran));
        if already {
            return Err(Error::new(MIMI_ERROR_CALL_ORDER_INVALID, "ran", "the instance has run already: it runs once"));
        }
        STATE.with(|s| {
            if let Some(s) = s.borrow_mut().as_mut() {
                s.ran = true;
            }
        });
        let app = app_of_settings();
        // Cleared however the run ends, a panic in the platform's loop too.
        struct Running;
        impl Drop for Running {
            fn drop(&mut self) {
                RUNNING.with(|r| r.set(false));
                events::end();
            }
        }
        RUNNING.with(|r| r.set(true));
        let _running = Running;
        app.setup(move |ui| {
            if attach(instance, ui) != MIMI_SUCCESS {
                ui.quit();
            }
            // The run ends as the app's scope goes, before the `Ui` does,
            // as a Rust app's cleanups run: what the app does as it hears
            // its nodes end still reaches them.
            mitsuami::reactive::on_cleanup(events::end);
        })
        .run();
        Ok(())
    })
}

/// The create info's settings for `mimiRunInstance`: flags, id, name, icon
/// name and file.
type Settings = (MimiInstanceCreateFlags, String, String, String, std::path::PathBuf);

thread_local! {
    static SETTINGS: RefCell<Option<Settings>> =
        const { RefCell::new(None) };
}

/// Keeps what `mimiRunInstance` needs from the create info, which the app
/// may free once `mimiCreateInstance` returns.
fn keep_settings(info: &MimiInstanceCreateInfo) -> Result<()> {
    let app = &info.applicationInfo;
    let settings = unsafe {
        (
            info.flags,
            text(app.id, "applicationInfo.id")?,
            text(app.name, "applicationInfo.name")?,
            text(info.iconName, "iconName")?,
            paths::path(info.iconFile, "iconFile")?,
        )
    };
    SETTINGS.with(|s| *s.borrow_mut() = Some(settings));
    Ok(())
}

/// Makes `instance` drive `ui` and sends `MIMI_TYPE_EVENT_DATA_INSTANCE_READY`:
/// what `mimiRunInstance` does once the platform has started. For the tests
/// and for hosts whose own code runs the `Ui`.
pub fn attach(instance: MimiInstance, ui: &Ui) -> MimiResult {
    api("attach", &[("instance", instance.0)], || {
        check(instance)?;
        // Twice, its tasks and listeners would run twice, and the app hear
        // each event twice.
        let again = STATE.with(|s| {
            let mut s = s.borrow_mut();
            let s = s.as_mut().expect("checked");
            if s.attached {
                return true;
            }
            (s.ui, s.ran, s.attached) = (Some(ui.downgrade()), true, true);
            false
        });
        if again {
            return Err(Error::new(
                MIMI_ERROR_CALL_ORDER_INVALID,
                "attached",
                "the instance is attached already: an instance drives one Ui, once",
            ));
        }
        // What extensions asked of the `Ui` as it starts, before the app
        // hears it's ready.
        crate::extend::run_attaching(ui);
        // A run's end tells the plug-ins before the platform takes the
        // windows down (mitsuami-core's `on_ending`), so they hear it while
        // every node is whole; `events::end` would be after.
        mitsuami::core::UiCore::core(ui).on_ending(move || plugins::instance_ending(instance));
        // The instance's own, for its life: no app waits for them.
        mitsuami::core::UiCore::core(ui).spawn_background(events::destroyed_task(instance.0));
        mitsuami::core::UiCore::core(ui).spawn_background(timers::posted_task(instance.0));
        events::listen(ui);
        events::emit(&MimiEventDataInstanceReady {
            r#type: MIMI_TYPE_EVENT_DATA_INSTANCE_READY,
            next: std::ptr::null(),
            instance,
        });
        Ok(())
    })
}

/// Ends `instance`'s run as `mimiRunInstance` does when the platform's loop
/// returns: pending requests are answered cancelled, timers stop, what was
/// posted is delivered, and every node sends `NODE_DESTROYED`. For hosts
/// whose own code runs the `Ui`, and for the tests.
pub fn detach(instance: MimiInstance) -> MimiResult {
    api("detach", &[("instance", instance.0)], || {
        check(instance)?;
        events::end();
        Ok(())
    })
}

/// Asks the app to end once this turn is done, windows open or not:
/// `mimiRunInstance` then returns.
///
/// @errors HANDLE_INVALID WRONG_THREAD CALL_ORDER_INVALID RUNTIME_FAILURE
#[unsafe(no_mangle)]
pub extern "C" fn mimiRequestExit(instance: MimiInstance) -> MimiResult {
    api("mimiRequestExit", &[("instance", instance.0)], || {
        check(instance)?;
        ui()?.quit();
        Ok(())
    })
}

/// Destroys the instance, after `mimiRunInstance` has returned (or before
/// it ran); another may be made then. An embedded instance may be
/// destroyed whenever the host is done with it, but from the event
/// callback only for `MIMI_TYPE_EVENT_DATA_INSTANCE_ENDED`: what's left
/// of its app ends first, every node sending `NODE_DESTROYED`, and its
/// windows close. `MIMI_NULL_HANDLE` does nothing.
///
/// Plug-ins stay loaded for the process (§10), so the functions
/// `mimiGetInstanceProcAddr` gave stay callable, but hold no instance:
/// called after this, they're `CALL_ORDER_INVALID` until another instance
/// is made, and then this one's nodes are `HANDLE_INVALID` to them. Ask
/// the next instance for its own. An instance attached to a host's `Ui`
/// doesn't own its tree: its nodes live on in the host's, and a later
/// instance attached to the same `Ui` reaches them, so a plug-in that
/// keeps nodes per instance checks its own record of them. Its requests
/// still waiting are answered cancelled first, as a run's end answers them:
/// a plug-in's `pfnCancelled` runs, then its answer goes out; then node
/// listeners hear `NODE_DESTROYED`.
///
/// @errors HANDLE_INVALID WRONG_THREAD CALL_ORDER_INVALID RUNTIME_FAILURE
/// @param instance optional
#[unsafe(no_mangle)]
pub extern "C" fn mimiDestroyInstance(instance: MimiInstance) -> MimiResult {
    if instance.0 == 0 {
        return MIMI_SUCCESS;
    }
    api("mimiDestroyInstance", &[("instance", instance.0)], || {
        // A build callback runs mid-turn: the row is the platform's yet.
        rows::not_building()?;
        check(instance)?;
        if RUNNING.with(|r| r.get()) {
            return Err(Error::new(
                MIMI_ERROR_CALL_ORDER_INVALID,
                "running",
                "the instance is running: destroy it after mimiRunInstance returns",
            ));
        }
        if let Some(embedded) = EMBEDDED.with(|e| e.borrow().0.clone()) {
            if events::in_callback() && !events::Ending::now() {
                return Err(Error::new(
                    MIMI_ERROR_CALL_ORDER_INVALID,
                    "in-callback",
                    "an embedded instance is destroyed from the event callback only when it ended: \
                     destroy it after the callback returns",
                ));
            }
            // Ended by the host: as if by the app, but for the event.
            if STATE.with(|s| s.borrow().as_ref().is_some_and(|s| s.ui.is_some())) {
                events::end();
            }
            EMBEDDED.with(|e| e.borrow_mut().0.take());
            // Its windows close now, or once mimiPumpEvents, which holds it,
            // returns.
            drop(embedded);
        }
        forget();
        Ok(())
    })
}

/// Lets go of the instance's state: another may be made.
fn forget() {
    // Its plug-ins first, while everything they made is whole, unless the
    // run's end told them.
    crate::start_ending();
    let instance = SHARED.lock().ok().and_then(|s| s.as_ref().map(|s| s.instance)).unwrap_or(0);
    plugins::instance_ending(MimiInstance(instance));
    // What waits gets its answer, cancelled, as the run's end gives it
    // (`events::end`): a plug-in's `pfnCancelled` runs, and what an alert
    // or a dialog showed goes. A run that ended answered them already.
    requests::cancel_all();
    // What was posted and taken is delivered, as the run's end does: the
    // next instance would drop it. A run that ended delivered it already.
    timers::end_posts(instance);
    requests::cancel_all();
    // A listener always hears its node's end, where what follows the node
    // is let go of. The run's end told them (`events::end`); an instance
    // destroyed without one (a host that ran the `Ui` itself and didn't
    // detach) tells them now, while its calls still work. The app isn't
    // told: its nodes are the host's `Ui`'s, and live on.
    events::end_listeners();
    // What those listeners asked for gets its answer too.
    requests::cancel_all();
    let state = STATE.with(|s| s.borrow_mut().take());
    if let Some(state) = state {
        let menu_bars = state.menu_bars.into_values().map(|(owner, _)| owner);
        for owner in state.observers.into_iter().chain(state.tray).chain(state.sizes.into_values()).chain(menu_bars) {
            owner.dispose();
        }
        for (task, _) in state.timers.into_values() {
            task.cancel();
        }
    }
    rows::forget_all();
    drawn::forget_all();
    crate::extend::forget_attaching();
    events::dispose_all_owned();
    surfaces::forget_all();
    requests::forget_all();
    // Its task's waker would take the next instance's posts.
    timers::forget_waker();
    SETTINGS.with(|s| *s.borrow_mut() = None);
    if let Ok(mut shared) = SHARED.lock() {
        *shared = None;
        crate::set_live(0, None);
    }
}

/// Whether the instance has been attached to its `Ui`: it's ready.
pub(crate) fn attached() -> bool {
    STATE.with(|s| s.borrow().as_ref().is_some_and(|s| s.attached))
}

/// Whether the instance has started: its loop runs, or an embedded one
/// is on the host's.
pub(crate) fn started() -> bool {
    RUNNING.with(|r| r.get()) || EMBEDDED.with(|e| e.borrow().0.is_some())
}

thread_local! {
    /// Whether `mimiRunInstance` is running the platform's loop.
    static RUNNING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// An embedded instance's app, started on the host's loop. A pump
    /// holds it too while it turns.
    static EMBEDDED: RefCell<Kept> = const { RefCell::new(Kept(None)) };
    /// Whether `mimiPumpEvents` is turning the loop.
    static PUMPING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// An embedded instance's app. Left alive when the thread ends (the host
/// exited without destroying the instance), it's let go of unclosed: its
/// windows' toolkit is going too, and the thread's other locals with it.
struct Kept(Option<std::rc::Rc<mitsuami::core::Embedded>>);

impl Drop for Kept {
    fn drop(&mut self) {
        std::mem::forget(self.0.take());
    }
}
