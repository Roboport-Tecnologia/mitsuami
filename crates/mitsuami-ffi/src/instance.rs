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
    pub iconFile: *const c_char,
    pub enabledExtensionCount: u32,
    /// @len enabledExtensionCount
    pub enabledExtensionNames: *const *const c_char,
    /// Hears every event while `mimiRunInstance` runs. Required for now:
    /// without one the instance would be in embedding mode, which isn't
    /// available yet (`MIMI_ERROR_FEATURE_UNSUPPORTED`).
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
    /// The function the message is about (`"mimiCreateNode"`).
    pub functionName: *const c_char,
    /// What it returned.
    pub result: MimiResult,
    pub message: *const c_char,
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
);

static NEXT_INSTANCE: AtomicU64 = AtomicU64::new(1);

/// The API version this library has: any thread may ask, with or without
/// an instance.
///
/// @thread any
#[unsafe(no_mangle)]
pub extern "C" fn mimiGetApiVersion() -> MimiVersion {
    API_VERSION
}

/// The extensions this library has, by the two-call idiom: none yet.
///
/// # Safety
/// `propertyCountOutput` is valid for a write; `properties` holds
/// `propertyCapacityInput` structs, their `type` set.
///
/// @thread any
/// @errors VALIDATION_FAILURE SIZE_INSUFFICIENT RUNTIME_FAILURE
/// @param properties optional len=propertyCapacityInput
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiEnumerateInstanceExtensionProperties(
    propertyCapacityInput: u32,
    propertyCountOutput: *mut u32,
    properties: *mut MimiExtensionProperties,
) -> MimiResult {
    api("mimiEnumerateInstanceExtensionProperties", || {
        let none: [MimiExtensionProperties; 0] = [];
        let count = unsafe { out_ref(propertyCountOutput, "propertyCountOutput")? };
        *count = none.len() as u32;
        let _ = (propertyCapacityInput, properties);
        Ok(())
    })
}

/// Makes the instance: checks the app's API version and the extensions it
/// enables, and keeps how it runs. It doesn't start the platform:
/// `mimiRunInstance` does. One instance at a time; the thread that makes
/// it is the one every other call is made on (the main thread, as macOS
/// requires).
///
/// # Safety
/// `createInfo` points to a valid `MimiInstanceCreateInfo`; `instance` is
/// valid for a write.
///
/// @thread any
/// @errors VALIDATION_FAILURE API_VERSION_UNSUPPORTED EXTENSION_NOT_PRESENT FEATURE_UNSUPPORTED LIMIT_REACHED RUNTIME_FAILURE
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiCreateInstance(
    createInfo: *const MimiInstanceCreateInfo,
    instance: *mut MimiInstance,
) -> MimiResult {
    // The messenger in the create info hears this call's own errors.
    let messenger = unsafe { chained_messenger(createInfo) };
    api_to(messenger, "mimiCreateInstance", || {
        let out = unsafe { out_ref(instance, "instance")? };
        let (info, chain) = unsafe { input(createInfo, "createInfo", &[MIMI_TYPE_DEBUG_MESSENGER_CREATE_INFO])? };
        for (_, ptr) in &chain {
            let m = unsafe { &*(*ptr as *const MimiDebugMessengerCreateInfo) };
            if m.pfnUserCallback.is_none() {
                return Err(Error::invalid("the chained MimiDebugMessengerCreateInfo's pfnUserCallback is NULL"));
            }
        }
        let known = MIMI_INSTANCE_CREATE_SINGLE_INSTANCE_BIT | MIMI_INSTANCE_CREATE_RUNS_WITHOUT_WINDOWS_BIT;
        if info.flags & !known != 0 {
            return Err(Error::invalid(format!("createInfo.flags has unknown bits {:#x}", info.flags & !known)));
        }
        let app = &info.applicationInfo;
        let (major, minor, _) = version_parts(app.apiVersion);
        let (ours, our_minor, _) = version_parts(API_VERSION);
        if app.apiVersion == 0 {
            return Err(Error::invalid("applicationInfo.apiVersion is 0: set it to MIMI_CURRENT_API_VERSION"));
        }
        if major != ours || minor > our_minor {
            return Err(Error::new(
                MIMI_ERROR_API_VERSION_UNSUPPORTED,
                format!("the app is for API {major}.{minor}, and this library has {ours}.{our_minor}"),
            ));
        }
        let names = unsafe { array(info.enabledExtensionNames, info.enabledExtensionCount, "enabledExtensionNames")? };
        // No extensions yet: any name is one this library doesn't have.
        if let Some(&name) = names.first() {
            let name = unsafe { text(name, "an enabled extension's name")? };
            return Err(Error::new(MIMI_ERROR_EXTENSION_NOT_PRESENT, format!("there's no extension {name}")));
        }
        if info.pfnEventCallback.is_none() {
            return Err(Error::new(
                MIMI_ERROR_FEATURE_UNSUPPORTED,
                "pfnEventCallback is NULL, which would be embedding mode: that isn't available yet",
            ));
        }
        let mut shared = SHARED.lock().map_err(|_| Error::new(MIMI_ERROR_RUNTIME_FAILURE, "poisoned"))?;
        if shared.is_some() {
            return Err(Error::new(MIMI_ERROR_LIMIT_REACHED, "there's an instance already: one at a time"));
        }
        keep_settings(info)?;
        let handle = NEXT_INSTANCE.fetch_add(1, Ordering::Relaxed);
        *shared = Some(Shared { instance: handle, thread: std::thread::current().id(), messenger });
        drop(shared);
        STATE.with(|s| {
            *s.borrow_mut() = Some(State {
                ui: None,
                callback: info.pfnEventCallback,
                user: info.userData as usize,
                nodes: HashMap::new(),
                destroyed: VecDeque::new(),
                waker: None,
                tab_titles: HashMap::new(),
                ran: false,
                requests: HashMap::new(),
                next_request: 0,
                timers: HashMap::new(),
                next_timer: 0,
                observers: Vec::new(),
                tray: None,
                sizes: HashMap::new(),
            })
        });
        *out = MimiInstance(handle);
        Ok(())
    })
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
    let chain = unsafe { chain(info.next, "createInfo", &[MIMI_TYPE_DEBUG_MESSENGER_CREATE_INFO]) }.ok()?;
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
    let shared = SHARED.lock().map_err(|_| Error::new(MIMI_ERROR_RUNTIME_FAILURE, "poisoned"))?;
    match &*shared {
        Some(s) if s.instance == instance.0 && instance.0 != 0 => {
            if s.thread != std::thread::current().id() {
                return Err(Error::new(MIMI_ERROR_WRONG_THREAD, "called on another thread than the instance's"));
            }
            Ok(())
        }
        _ => Err(Error::new(MIMI_ERROR_HANDLE_INVALID, format!("instance {} doesn't exist", instance.0))),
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
    api("mimiRunInstance", || {
        check(instance)?;
        let already = STATE.with(|s| s.borrow().as_ref().is_some_and(|s| s.ran));
        if already {
            return Err(Error::new(MIMI_ERROR_CALL_ORDER_INVALID, "the instance has run already: it runs once"));
        }
        let (flags, id, name, icon_name, icon_file) = SETTINGS.with(|s| s.borrow_mut().take()).unwrap_or_default();
        STATE.with(|s| {
            if let Some(s) = s.borrow_mut().as_mut() {
                s.ran = true;
            }
        });
        let mut app = App::new();
        if !id.is_empty() {
            app = app.id(id);
        }
        if !name.is_empty() {
            app = app.name(name);
        }
        let file = (!icon_file.is_empty()).then(|| mitsuami::core::AppIcon::file(icon_file));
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
        })
        .run();
        Ok(())
    })
}

/// The create info's settings for `mimiRunInstance`: flags, id, name, icon
/// name and file.
type Settings = (MimiInstanceCreateFlags, String, String, String, String);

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
            text(info.iconFile, "iconFile")?,
        )
    };
    SETTINGS.with(|s| *s.borrow_mut() = Some(settings));
    Ok(())
}

/// Makes `instance` drive `ui` and sends `MIMI_TYPE_EVENT_DATA_INSTANCE_READY`:
/// what `mimiRunInstance` does once the platform has started. For the tests
/// and for hosts whose own code runs the `Ui`.
pub fn attach(instance: MimiInstance, ui: &Ui) -> MimiResult {
    api("attach", || {
        check(instance)?;
        STATE.with(|s| {
            if let Some(s) = s.borrow_mut().as_mut() {
                s.ui = Some(ui.downgrade());
                s.ran = true;
            }
        });
        ui.spawn_local(events::destroyed_task());
        ui.spawn_local(timers::posted_task(instance.0));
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
    api("detach", || {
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
    api("mimiRequestExit", || {
        check(instance)?;
        ui()?.quit();
        Ok(())
    })
}

/// Destroys the instance, after `mimiRunInstance` has returned (or before
/// it ran); another may be made then. `MIMI_NULL_HANDLE` does nothing.
///
/// @errors HANDLE_INVALID WRONG_THREAD CALL_ORDER_INVALID RUNTIME_FAILURE
/// @param instance optional
#[unsafe(no_mangle)]
pub extern "C" fn mimiDestroyInstance(instance: MimiInstance) -> MimiResult {
    if instance.0 == 0 {
        return MIMI_SUCCESS;
    }
    api("mimiDestroyInstance", || {
        check(instance)?;
        if RUNNING.with(|r| r.get()) {
            return Err(Error::new(
                MIMI_ERROR_CALL_ORDER_INVALID,
                "the instance is running: destroy it after mimiRunInstance returns",
            ));
        }
        let state = STATE.with(|s| s.borrow_mut().take());
        if let Some(state) = state {
            for owner in state.observers.into_iter().chain(state.tray).chain(state.sizes.into_values()) {
                owner.dispose();
            }
            for task in state.timers.into_values() {
                task.cancel();
            }
        }
        SETTINGS.with(|s| *s.borrow_mut() = None);
        *SHARED.lock().map_err(|_| Error::new(MIMI_ERROR_RUNTIME_FAILURE, "poisoned"))? = None;
        Ok(())
    })
}

thread_local! {
    /// Whether `mimiRunInstance` is running the platform's loop.
    static RUNNING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
