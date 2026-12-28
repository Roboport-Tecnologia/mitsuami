//! The Windows App Runtime and XAML on the current thread, without
//! `Application::Start`: we compose the `Application` and initialize XAML
//! for the thread. Apps run XAML's event loop (`app.rs`); tests pump its
//! messages themselves, so they decide when to tick.

use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use windows_core::{Array, HSTRING, Interface, PCWSTR, PWSTR, Ref, Result, implement_decl, w};

use crate::bindings::*;

/// The framework package family of Windows App SDK 2.x, and the minimum
/// version we were built against (2.4.0.0).
const FRAMEWORK_FAMILY: PCWSTR = w!("Microsoft.WindowsAppRuntime.2_8wekyb3d8bbwe");
const MIN_VERSION: u64 = 0x0002_0004_0000_0000;

/// Whether a thread of the process started XAML. Set once it's up: after a
/// failed start, another try is told its own error.
static STARTED: AtomicBool = AtomicBool::new(false);

thread_local! {
    static READY: Cell<bool> = const { Cell::new(false) };
    /// Set while the backend pumps messages from inside a `Ui` call (waiting
    /// for a window to come alive); scheduled ticks must not run then.
    static NESTED: Cell<u32> = const { Cell::new(0) };
    /// A tick came while nested, and waits for the pump to end.
    static TICK_AFTER: Cell<bool> = const { Cell::new(false) };
    /// Work for the UI thread that came while nested, and waits for the
    /// pump to end, as ticks do.
    static AFTER_NESTED: std::cell::RefCell<Vec<Box<dyn FnOnce()>>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Makes the Windows App Runtime and XAML available on this thread. Idempotent.
///
/// # Panics
/// If the Windows App Runtime 2.4 (or later 2.x) is not installed, an
/// unpackaged app runs on Windows before 11 24H2, or XAML was already
/// started differently on this thread.
pub fn init() {
    if let Err(message) = start() {
        panic!("{message}");
    }
}

/// [`init`], answering what went wrong instead of panicking: `run` tells
/// the user, who has no other way to learn why the app didn't open.
pub fn start() -> std::result::Result<(), String> {
    if READY.get() {
        return Ok(());
    }
    dpi_aware();
    // A package declares the runtime as a dependency in its manifest, and
    // Windows adds it to the package graph before we start. For any other
    // app it's one to install where it can't be had.
    if !crate::backend::packaged() {
        bootstrapped().map_err(|error| {
            // Installing the runtime wouldn't help there.
            if error.code() == OLD_WINDOWS {
                return error.message();
            }
            format!(
                "mitsuami-winui: could not start WinUI ({error}). Mitsuami needs the Windows App Runtime 2.4 or later: \
                 https://learn.microsoft.com/windows/apps/windows-app-sdk/downloads"
            )
        })?;
    }
    try_init().map_err(|error| format!("mitsuami-winui: could not start WinUI ({error})."))?;
    STARTED.store(true, Ordering::Relaxed);
    READY.set(true);
    Ok(())
}

/// Logical units everywhere; XAML scales per monitor. First, before
/// anything can show: the bootstrap's errors and `fatal_error`'s message
/// box would otherwise be bitmap-stretched, blurry, on a scaled display.
/// Windows keeps the first awareness a process sets, so calling it again
/// does nothing.
pub(crate) fn dpi_aware() {
    unsafe {
        _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

fn try_init() -> Result<()> {
    unsafe {
        let hr = CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32);
        if hr == RPC_E_CHANGED_MODE {
            return Err(windows_core::Error::new(hr, "WinUI needs a single-threaded apartment"));
        }
        hr.ok()?;
    }
    // XAML starts once a process: on a second thread it fails with an error
    // that says nothing of it.
    if STARTED.load(Ordering::Relaxed) {
        return Err(windows_core::Error::new(
            WRONG_THREAD,
            "it already started on another thread, and starts once a process: run every app on that thread",
        ));
    }
    // Order matters: the dispatcher queue, then the Application (XAML reads
    // it when it starts), then XAML itself. They live as long as the thread,
    // and are never released: XAML fails fast when torn down late.
    std::mem::forget(DispatcherQueueController::CreateOnCurrentThread()?);
    let application = Application::compose(XamlApp)?;
    std::mem::forget(WindowsXamlManager::InitializeForCurrentThread()?);
    // Control templates (Button, CheckBox, …) live in XamlControlsResources.
    let resources: ResourceDictionary = XamlControlsResources::new()?.cast()?;
    application.cast::<IApplication>()?.Resources()?.MergedDictionaries()?.Append(&resources)?;
    std::mem::forget(application);
    Ok(())
}

/// Whether the Windows App Runtime can be had: a package depends on it,
/// or it's installed and joins the process (Windows 11 24H2, unpackaged). It
/// starts nothing on the thread, so an app can choose another backend
/// when it's missing. XAML can still fail to start after it.
pub fn runtime_available() -> bool {
    crate::backend::packaged() || bootstrapped().is_ok()
}

/// [`bootstrap`], once a process: the runtime joins the package graph for
/// the process's life.
fn bootstrapped() -> Result<()> {
    static DONE: std::sync::OnceLock<std::result::Result<(), (windows_core::HRESULT, String)>> =
        std::sync::OnceLock::new();
    DONE.get_or_init(|| bootstrap().map_err(|e| (e.code(), e.message())))
        .clone()
        .map_err(|(code, message)| windows_core::Error::new(code, message))
}

/// Framework-dependent bootstrap: adds the installed runtime package to our
/// process's package graph, as `windows-reactor` does.
fn bootstrap() -> Result<()> {
    let (try_create, add) = dynamic_dependencies()?;
    let arch = match std::env::consts::ARCH {
        "x86_64" => PackageDependencyProcessorArchitectures_X64,
        "aarch64" => PackageDependencyProcessorArchitectures_Arm64,
        "x86" => PackageDependencyProcessorArchitectures_X86,
        _ => PackageDependencyProcessorArchitectures_None,
    };
    let mut id = PWSTR::null();
    unsafe {
        try_create(
            std::ptr::null_mut(),
            FRAMEWORK_FAMILY,
            PACKAGE_VERSION { Anonymous: PACKAGE_VERSION_0 { Version: MIN_VERSION } },
            arch | PackageDependencyProcessorArchitectures_Neutral,
            0, // lifetime: the process
            PCWSTR::null(),
            0,
            &mut id,
        )
        .ok()?;
        let mut context = std::ptr::null_mut();
        let mut full_name = PWSTR::null();
        let added = add(PCWSTR(id.0), 0, 0, &mut context, &mut full_name);
        _ = HeapFree(GetProcessHeap(), 0, id.0.cast());
        _ = HeapFree(GetProcessHeap(), 0, full_name.0.cast());
        added.ok()
    }
}

/// What starting WinUI on a second thread fails with: `RPC_E_WRONG_THREAD`.
const WRONG_THREAD: windows_core::HRESULT = windows_core::HRESULT(0x8001_010Eu32 as i32);

type TryCreatePackageDependency = unsafe extern "system" fn(
    PSID,
    PCWSTR,
    PACKAGE_VERSION,
    PackageDependencyProcessorArchitectures,
    PackageDependencyLifetimeKind,
    PCWSTR,
    CreatePackageDependencyOptions,
    *mut PWSTR,
) -> windows_core::HRESULT;
type AddPackageDependency = unsafe extern "system" fn(
    PCWSTR,
    i32,
    AddPackageDependencyOptions,
    *mut PACKAGEDEPENDENCY_CONTEXT,
    *mut PWSTR,
) -> windows_core::HRESULT;

/// What starting WinUI fails with where Windows can't add the runtime to
/// an unpackaged app: `ERROR_PROC_NOT_FOUND`.
const OLD_WINDOWS: windows_core::HRESULT = windows_core::HRESULT(0x8007_007Fu32 as i32);

/// Windows' dynamic dependency API, looked up rather than linked: it came
/// with Windows 11, and a link would keep the executable from loading on
/// Windows 10 even packaged, where it isn't needed.
///
/// Before 24H2 it isn't enough for WinUI: on 22H2 the runtime's input
/// thread can't activate its own `DispatcherQueueController`, and ends the
/// process with no error anyone sees (`0xC0000409` in
/// `Microsoft.InputStateManager.dll`). The Windows App SDK's bootstrapper
/// uses Windows' API only where `TryCreatePackageDependency2` exists, which
/// came with 24H2, so we refuse without it and `run` can say why.
fn dynamic_dependencies() -> Result<(TryCreatePackageDependency, AddPackageDependency)> {
    let missing = || {
        windows_core::Error::new(
            OLD_WINDOWS,
            "This app needs Windows 11 version 24H2 or later. On an older Windows it only runs installed \
             as a package (MSIX), as from the Microsoft Store.",
        )
    };
    unsafe {
        let module = GetModuleHandleW(w!("kernelbase.dll"));
        if module.is_null() {
            return Err(missing());
        }
        GetProcAddress(module, windows_core::s!("TryCreatePackageDependency2")).ok_or_else(missing)?;
        let try_create = GetProcAddress(module, windows_core::s!("TryCreatePackageDependency")).ok_or_else(missing)?;
        let add = GetProcAddress(module, windows_core::s!("AddPackageDependency")).ok_or_else(missing)?;
        Ok((
            std::mem::transmute::<unsafe extern "system" fn() -> isize, TryCreatePackageDependency>(try_create),
            std::mem::transmute::<unsafe extern "system" fn() -> isize, AddPackageDependency>(add),
        ))
    }
}

/// Dispatches every queued message (input, XAML, dispatcher queue work).
pub(crate) fn pump() {
    let mut msg = MSG::default();
    unsafe {
        while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE as u32).as_bool() {
            _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

/// Pumps from inside a `Ui` call. Scheduled ticks are held back meanwhile.
pub(crate) fn pump_nested() {
    NESTED.set(NESTED.get() + 1);
    pump();
    NESTED.set(NESTED.get() - 1);
    if NESTED.get() == 0 && TICK_AFTER.replace(false) {
        crate::app::schedule_tick();
    }
    if NESTED.get() == 0 {
        let waiting = AFTER_NESTED.with(|a| std::mem::take(&mut *a.borrow_mut()));
        if !waiting.is_empty()
            && let Ok(queue) = crate::bindings::DispatcherQueue::GetForCurrentThread()
        {
            // Back on the queue: they run once the call that pumped ends.
            let ticket = crate::later::park(waiting);
            crate::later::on_ui(&queue, move || {
                for f in crate::later::take::<Vec<Box<dyn FnOnce()>>>(ticket).unwrap_or_default() {
                    f();
                }
            });
        }
    }
}

/// Runs `f` now, or, if a nested pump is running (inside a `Ui` call,
/// with the backend's state borrowed), once it has ended: completions and
/// a later launch's activation reach the backend, which they'd find busy.
pub(crate) fn outside_nested(f: impl FnOnce() + 'static) {
    if nested() {
        AFTER_NESTED.with(|a| a.borrow_mut().push(Box::new(f)));
    } else {
        f();
    }
}

/// Holds a scheduled tick back until the nested pump ends.
pub(crate) fn tick_after_nested() {
    TICK_AFTER.set(true);
}

pub(crate) fn nested() -> bool {
    NESTED.get() > 0
}

/// Sleeps until a message arrives or `timeout` passes.
pub(crate) fn wait(timeout: Option<Duration>) {
    let ms = timeout.map_or(INFINITE, |t| t.as_millis().min(u128::from(INFINITE - 1)) as u32);
    unsafe {
        MsgWaitForMultipleObjectsEx(0, std::ptr::null(), ms, QS_ALLINPUT as u32, MWMO_INPUTAVAILABLE as u32);
    }
}

// ------------------------------------------------------------ application

/// The composed `Application`: no launch logic (we never call `Start`), and
/// the XAML type information of the stock controls.
pub struct XamlApp;

implement_decl! {
    impl XamlApp as pub XamlApp_Impl: [IApplicationOverrides, IXamlMetadataProvider]
}

thread_local! {
    static PROVIDER: XamlControlsXamlMetaDataProvider =
        XamlControlsXamlMetaDataProvider::new().expect("XAML controls metadata");
}

impl IApplicationOverrides_Impl for XamlApp_Impl {
    fn OnLaunched(&self, _args: Ref<LaunchActivatedEventArgs>) -> Result<()> {
        Ok(())
    }
}

impl IXamlMetadataProvider_Impl for XamlApp_Impl {
    fn GetXamlType(&self, r#type: &TypeName) -> Result<IXamlType> {
        PROVIDER.with(|p| p.GetXamlType(r#type))
    }

    fn GetXamlTypeByFullName(&self, full_name: &HSTRING) -> Result<IXamlType> {
        PROVIDER.with(|p| p.GetXamlTypeByFullName(&full_name.to_string_lossy()))
    }

    fn GetXmlnsDefinitions(&self) -> Result<Array<XmlnsDefinition>> {
        PROVIDER.with(|p| p.GetXmlnsDefinitions())
    }
}
