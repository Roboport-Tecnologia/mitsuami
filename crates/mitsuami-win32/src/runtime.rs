//! The thread's Win32 set-up: per-monitor DPI, the themed common controls,
//! our window classes, and the message loop's pieces.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::Duration;

use windows_core::PCWSTR;

use crate::bindings as w;

/// Our top-level windows, and the hosts children are placed in.
pub(crate) const WINDOW_CLASS: &str = "MitsuamiWin32Window";
pub(crate) const HOST_CLASS: &str = "MitsuamiWin32Host";
const MESSAGE_CLASS: &str = "MitsuamiWin32Messages";

/// Posted to the message window: tick the UI, or run what's waiting.
const WM_TICK: u32 = w::WM_APP as u32 + 1;
const WM_LATER: u32 = w::WM_APP as u32 + 2;
/// The timer that wakes the loop for the UI's next timer, on the message
/// window, so modal loops (a window being resized) fire it too.
const DEADLINE: usize = 1;

/// Common Controls 6 (themed, with `BCM_GETIDEALSIZE`, marquee progress
/// bars, task dialogs): what an app's manifest asks for.
const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0"
        processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
    </dependentAssembly>
  </dependency>
</assembly>
"#;

type Later = Box<dyn FnOnce()>;

thread_local! {
    static READY: Cell<bool> = const { Cell::new(false) };
    /// A hidden window that holds controls out of the tree.
    static PARKING: Cell<w::HWND> = const { Cell::new(std::ptr::null_mut()) };
    /// A message-only window for ticks and deferred work, which modal loops
    /// (a window being resized, a dialog) dispatch too.
    static MESSAGES: Cell<w::HWND> = const { Cell::new(std::ptr::null_mut()) };
    /// The Common Controls 6 module, for what only it exports.
    static COMCTL: Cell<w::HMODULE> = const { Cell::new(std::ptr::null_mut()) };
    static TICK: RefCell<Option<Rc<dyn Fn()>>> = const { RefCell::new(None) };
    static TICK_POSTED: Cell<bool> = const { Cell::new(false) };
    static LATER: RefCell<VecDeque<Later>> = const { RefCell::new(VecDeque::new()) };
}

pub(crate) fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

/// A NUL-terminated UTF-16 buffer as a `PCWSTR`; the buffer must outlive it.
pub(crate) fn pcwstr(text: &[u16]) -> PCWSTR {
    PCWSTR(text.as_ptr())
}

pub(crate) fn module() -> w::HINSTANCE {
    unsafe { w::GetModuleHandleW(PCWSTR::null()) }
}

/// Makes the process aware of each monitor's DPI: pixels are ours to
/// scale. Fails if something has set it already (the app's manifest),
/// which is as good.
pub(crate) fn dpi_aware() {
    unsafe {
        _ = w::SetProcessDpiAwarenessContext(w::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

/// Sets up Win32 on this thread. Idempotent.
pub(crate) fn init() {
    if READY.get() {
        return;
    }
    READY.set(true);
    dpi_aware();
    // File dialogs are COM, and drag and drop OLE, in this single-threaded
    // apartment. Another apartment kind already set is the app's choice.
    unsafe {
        _ = w::OleInitialize(std::ptr::null());
    }
    activate_common_controls();
    register_class(WINDOW_CLASS, crate::registry::window_proc, (w::COLOR_BTNFACE + 1) as usize);
    register_class(HOST_CLASS, crate::registry::window_proc, (w::COLOR_BTNFACE + 1) as usize);
    register_class(MESSAGE_CLASS, message_proc, 0);
    register_class(crate::backend::visual::IMAGE_CLASS, crate::backend::visual::image_proc, 0);
    register_class(crate::surface::SURFACE_CLASS, crate::surface::surface_proc, 0);
    PARKING.set(create(HOST_CLASS, w::WS_POPUP, std::ptr::null_mut()));
    MESSAGES.set(create(MESSAGE_CLASS, 0, w::HWND_MESSAGE));
}

/// Activates Common Controls 6 for the thread, for good, as a manifest
/// would for the process. A library can't put a manifest in the app's
/// executable (a dependency's resources don't reach the final link), so
/// the context is made from a file, as `Application.EnableVisualStyles`
/// does from its DLL's. Then asks for the classes we use.
pub(crate) fn activate_common_controls() {
    if !COMCTL.get().is_null() {
        return;
    }
    unsafe {
        let handle = common_controls_context();
        if let Some(handle) = handle {
            let mut cookie = 0;
            _ = w::ActivateActCtx(handle, &mut cookie);
        }
        // Loaded through the context: version 6, whose classes the
        // controls we create are then. Linking to it would bind the
        // system's version 5 instead.
        let name = wide("comctl32.dll");
        let module = w::LoadLibraryW(pcwstr(&name));
        COMCTL.set(module);
        type Init = unsafe extern "system" fn(*const w::INITCOMMONCONTROLSEX) -> windows_core::BOOL;
        if let Some(init) = w::GetProcAddress(module, windows_core::PCSTR(c"InitCommonControlsEx".as_ptr().cast())) {
            let init: Init = std::mem::transmute(init);
            let classes = w::INITCOMMONCONTROLSEX {
                dwSize: size_of::<w::INITCOMMONCONTROLSEX>() as u32,
                dwICC: (w::ICC_STANDARD_CLASSES
                    | w::ICC_WIN95_CLASSES
                    | w::ICC_BAR_CLASSES
                    | w::ICC_PROGRESS_CLASS
                    | w::ICC_UPDOWN_CLASS
                    | w::ICC_LISTVIEW_CLASSES
                    | w::ICC_TAB_CLASSES) as u32,
            };
            _ = init(&classes);
        }
    }
}

/// An activation context made from our manifest. Windows reads the file
/// when the context is made, so it's a new one of ours, created for this
/// (never one already there, which another program could have written),
/// and deleted right after. The context looks for assemblies in System32,
/// not in the temporary folder the file was in.
fn common_controls_context() -> Option<w::HANDLE> {
    use std::io::Write;
    static COUNT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("mitsuami-win32-{}-{n}.manifest", std::process::id()));
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&path).ok()?;
    let written = file.write_all(MANIFEST.as_bytes()).and_then(|()| file.flush());
    drop(file);
    let context = written.ok().and_then(|()| {
        let source = wide(&path.to_string_lossy());
        let mut system = [0u16; 260];
        let len =
            unsafe { w::GetSystemDirectoryW(windows_core::PWSTR(system.as_mut_ptr()), system.len() as u32) } as usize;
        let info = w::ACTCTXW {
            cbSize: size_of::<w::ACTCTXW>() as u32,
            dwFlags: if len > 0 { w::ACTCTX_FLAG_ASSEMBLY_DIRECTORY_VALID as u32 } else { 0 },
            lpSource: pcwstr(&source),
            lpAssemblyDirectory: PCWSTR(system.as_ptr()),
            ..Default::default()
        };
        let handle = unsafe { w::CreateActCtxW(&info) };
        (handle != w::INVALID_HANDLE_VALUE).then_some(handle)
    });
    _ = std::fs::remove_file(&path);
    context
}

/// A function only Common Controls 6 exports, as its address: transmute it
/// to its signature.
pub(crate) fn comctl(name: &std::ffi::CStr) -> Option<unsafe extern "system" fn() -> isize> {
    activate_common_controls();
    unsafe { w::GetProcAddress(COMCTL.get(), windows_core::PCSTR(name.as_ptr().cast())) }
}

fn register_class(
    name: &str,
    proc_: unsafe extern "system" fn(w::HWND, u32, w::WPARAM, w::LPARAM) -> w::LRESULT,
    background: usize,
) {
    let name = wide(name);
    unsafe {
        let class = w::WNDCLASSEXW {
            cbSize: size_of::<w::WNDCLASSEXW>() as u32,
            style: w::CS_DBLCLKS as u32,
            lpfnWndProc: Some(proc_),
            hInstance: module(),
            hCursor: w::LoadCursorW(std::ptr::null_mut(), w::IDC_ARROW),
            // The dialog colour, which the controls draw their own
            // backgrounds in.
            hbrBackground: background as w::HBRUSH,
            lpszClassName: pcwstr(&name),
            ..Default::default()
        };
        w::RegisterClassExW(&class);
    }
}

pub(crate) fn create(class: &str, style: u32, parent: w::HWND) -> w::HWND {
    let class = wide(class);
    unsafe {
        w::CreateWindowExW(
            0,
            pcwstr(&class),
            PCWSTR::null(),
            style,
            0,
            0,
            0,
            0,
            parent,
            std::ptr::null_mut(),
            module(),
            std::ptr::null(),
        )
    }
}

/// Where controls wait while they're in no tree.
pub(crate) fn parking() -> w::HWND {
    PARKING.get()
}

/// The message window, as a number another thread can hold.
pub(crate) fn messages() -> isize {
    MESSAGES.get() as isize
}

/// What a posted tick runs: the run loop's tick. Tests have none.
pub(crate) fn set_tick(tick: Option<Rc<dyn Fn()>>) {
    TICK.set(tick);
}

/// Ticks soon, at most one pending at a time: from our loop, or from the
/// modal loop of a window being moved or resized.
pub(crate) fn schedule_tick() {
    if !TICK_POSTED.replace(true) {
        unsafe { _ = w::PostMessageW(MESSAGES.get(), WM_TICK, 0, 0) };
    }
}

/// Wakes the UI thread from any thread, to tick.
pub(crate) fn wake(messages: isize) {
    unsafe { _ = w::PostMessageW(messages as w::HWND, WM_TICK, 0, 0) };
}

/// Arms the one timer for the UI's next one: `None` disarms it.
pub(crate) fn set_deadline(delay: Option<Duration>) {
    unsafe {
        match delay {
            Some(delay) => {
                let ms = delay.as_millis().clamp(1, u128::from(u32::MAX - 1)) as u32;
                w::SetTimer(MESSAGES.get(), DEADLINE, ms, None);
            }
            None => _ = w::KillTimer(MESSAGES.get(), DEADLINE),
        }
    }
}

/// Runs `f` from the message loop, outside whatever is running now: for
/// modal UI (a dialog runs a loop of its own, which mustn't run inside a
/// tick or `apply`).
pub(crate) fn later(f: impl FnOnce() + 'static) {
    LATER.with_borrow_mut(|later| later.push_back(Box::new(f)));
    unsafe { _ = w::PostMessageW(MESSAGES.get(), WM_LATER, 0, 0) };
}

unsafe extern "system" fn message_proc(
    hwnd: w::HWND,
    message: u32,
    wparam: w::WPARAM,
    lparam: w::LPARAM,
) -> w::LRESULT {
    match message {
        WM_TICK => {
            TICK_POSTED.set(false);
            if let Some(tick) = TICK.with_borrow(|tick| tick.clone()) {
                tick();
            }
            0
        }
        m if m == w::WM_TIMER as u32 && wparam == DEADLINE => {
            unsafe { _ = w::KillTimer(hwnd, DEADLINE) };
            if let Some(tick) = TICK.with_borrow(|tick| tick.clone()) {
                tick();
            }
            0
        }
        WM_LATER => {
            while let Some(job) = LATER.with_borrow_mut(|later| later.pop_front()) {
                job();
            }
            0
        }
        _ => unsafe { w::DefWindowProcW(hwnd, message, wparam, lparam) },
    }
}

/// Dispatches the queued messages, up to a tick. Keys go through our
/// keyboard handling first (Tab, Return, Escape, the menus' shortcuts), as
/// a dialog's go through its manager's.
///
/// It returns once it has run a tick, so the run loop asks whether to end
/// after every turn: a turn that queues more work (a layout whose windows'
/// messages schedule the next) kept the queue from ever emptying, and
/// `Ui::quit` went unheard while ticks ran on.
pub(crate) fn pump() {
    let mut msg = w::MSG::default();
    unsafe {
        while w::PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, w::PM_REMOVE as u32).as_bool() {
            crate::pointer::mouse_message(&msg);
            if crate::keys::handle(&msg) {
                continue;
            }
            _ = w::TranslateMessage(&msg);
            w::DispatchMessageW(&msg);
            let ticked = msg.hwnd == MESSAGES.get()
                && (msg.message == WM_TICK || (msg.message == w::WM_TIMER as u32 && msg.wParam == DEADLINE));
            if ticked {
                return;
            }
        }
    }
}

/// Sleeps until a message arrives or `timeout` passes.
pub(crate) fn wait(timeout: Option<Duration>) {
    let ms = timeout.map_or(w::INFINITE, |t| t.as_millis().min(u128::from(w::INFINITE - 1)) as u32);
    unsafe {
        w::MsgWaitForMultipleObjectsEx(0, std::ptr::null(), ms, w::QS_ALLINPUT as u32, w::MWMO_INPUTAVAILABLE as u32);
    }
}
