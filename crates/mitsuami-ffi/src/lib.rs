//! mitsuami over a C ABI, for bindings to other languages. It drives the
//! core's [`Ui`] directly: create a node of a kind, set its props and
//! style, put it in the tree, hear its events.
//! mitsuami's builder API (generics, closures, `view!`) can't cross a C
//! ABI, and the widgets are thin wrappers over these calls anyway.
//!
//! - Every function runs on the UI thread, in `mitsuami_run`'s setup, an
//!   event or a posted callback, except `mitsuami_post`, which any thread
//!   may call.
//! - Strings are UTF-8, as a pointer and a length. Strings given to a
//!   callback live until it returns.
//! - A node is its id's number. The core never reuses one, so a stale node
//!   is never another node; calls on a destroyed one do nothing.
//! - Nothing panics across the boundary: a call that fails returns false
//!   (or a node of 0), and `mitsuami_last_error` says why.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::sync::Mutex;
use std::task::{Poll, Waker};

use mitsuami::App;
use mitsuami::core::draw::Path;
use mitsuami::core::services::{
    Alert, AlertStyle, FileFilter, Launch, Menu, MenuBar, MenuCheck, MenuData, MenuEntry, MenuItem, MenuItemData,
    MenuOnOpen, MenuRole, OpenFile, SaveFile, ServiceError, Shortcut,
};
use mitsuami::core::style::{Display, Edges, Position, TextDirection, Track};
use mitsuami::core::{
    A11yAction, A11yProps, Align, ButtonRole, ButtonStyle, Canvas, Color, Custom, CustomWidget, DocumentTabsStyle,
    Drawn, EventValue, FileDrop, FileLookup, FlexDirection, HeaderEdge, ImageFit, ImageSource, InputPurpose, Justify,
    Key, Length, List, ListHandle, ListStyle, MeasureRequest, Modality, NodeId, PathStep, Pixels, PlatformMetrics,
    Point, PointerKind, Prop, Rect, Render, Renderer, Role, RowDrop, RowMoves, ScrollAxes, SelectionMode, Shape,
    SidebarItemData, SidebarSectionData, Size, Sort, SortOrder, Spacing, Table, TableColumn, TextAlign, TextStyle,
    Tree, Truncation, Ui, UiEvent, VectorIcon, View, WeakUi, WidgetKind, WindowSize,
};
use mitsuami::reactive::{Owner, Signal, on_cleanup, signal, watch};

thread_local! {
    /// Weak: the app or host owns its `Ui`, which mustn't outlive the
    /// platform (see [`free_with_node`]).
    static UI: RefCell<Option<WeakUi>> = const { RefCell::new(None) };
    static LISTS: RefCell<HashMap<u32, ListState>> = RefCell::new(HashMap::new());
    /// Trees' nodes and open rows; their selection and scope are in `LISTS`.
    static TREES: RefCell<HashMap<u32, TreeState>> = RefCell::new(HashMap::new());
    static DRAWN: RefCell<HashMap<u32, DrawnState>> = RefCell::new(HashMap::new());
    static LAST_ERROR: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Makes `ui` the one these functions drive, and starts taking posted
/// callbacks on it. `mitsuami_run` calls it; tests and hosts that make
/// their own `Ui` call it themselves.
pub fn attach(ui: &Ui) {
    UI.with(|u| *u.borrow_mut() = Some(ui.downgrade()));
    ui.spawn_local(take_posted());
}

fn ui() -> Result<Ui, String> {
    UI.with(|u| u.borrow().as_ref().and_then(WeakUi::upgrade))
        .ok_or_else(|| "no Ui: call from mitsuami_run's setup".to_string())
}

/// Disposes `owner`, and forgets what this ABI keeps for the node, when the
/// node goes: destroyed, with its parent or with its `Ui`. Kept by a handler
/// that does nothing, as the core keeps a node's scope. A scope left over
/// would be dropped with the thread's locals, after the platform is gone,
/// which WinUI fails fast on.
fn free_with_node(ui: &Ui, id: NodeId, owner: Owner) {
    struct Free(u32, Owner);
    impl Drop for Free {
        fn drop(&mut self) {
            let id = self.0;
            let list = LISTS.try_with(|l| l.borrow_mut().remove(&id));
            let tree = TREES.try_with(|t| t.borrow_mut().remove(&id));
            let drawn = DRAWN.try_with(|d| d.borrow_mut().remove(&id));
            drop((list, tree, drawn));
            self.1.dispose();
        }
    }
    let free = Free(id.raw(), owner);
    ui.on_event(id, move |_| {
        let _ = &free;
    });
}

/// Runs `f`, turning an error or a panic into `None` and the last error.
fn guard<T>(f: impl FnOnce() -> Result<T, String>) -> Option<T> {
    let error = match catch_unwind(AssertUnwindSafe(f)) {
        Ok(Ok(value)) => return Some(value),
        Ok(Err(error)) => error,
        Err(panic) => panic
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| panic.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "panic".to_string()),
    };
    LAST_ERROR.with(|e| *e.borrow_mut() = error.into_bytes());
    None
}

/// # Safety
/// `ptr` points to `len` bytes, or is null with `len` 0.
unsafe fn string(ptr: *const u8, len: usize) -> Result<String, String> {
    if ptr.is_null() {
        return if len == 0 { Ok(String::new()) } else { Err("null string".to_string()) };
    }
    let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
    String::from_utf8(bytes.to_vec()).map_err(|_| "string isn't UTF-8".to_string())
}

fn node(id: u32) -> NodeId {
    NodeId::from_raw(id)
}

/// For crates that add widgets of their own to this C ABI, built into the
/// same library (mitsuami-extras' ABI): two copies of mitsuami in one
/// process would be two cores. They build their widgets with mitsuami's
/// builder API, in a scope this ABI disposes with the node.
pub mod extend {
    use mitsuami::core::Ui;
    use mitsuami::reactive::Owner;

    use super::MitsuamiStr;

    /// The `Ui` this ABI drives.
    pub fn ui() -> Result<Ui, String> {
        super::ui()
    }

    /// Runs `f`, turning an error or a panic into `None` and this ABI's
    /// last error.
    pub fn guard<T>(f: impl FnOnce() -> Result<T, String>) -> Option<T> {
        super::guard(f)
    }

    /// A string the caller passed.
    ///
    /// # Safety
    /// `s` points to `len` bytes, or is null with `len` 0.
    pub unsafe fn string(s: MitsuamiStr) -> Result<String, String> {
        unsafe { super::string(s.ptr, s.len) }
    }

    /// Keeps `owner` until the node `id` is destroyed (with its parent
    /// too), then disposes it.
    pub fn keep(id: u32, owner: Owner) {
        match super::ui() {
            Ok(ui) => super::free_with_node(&ui, super::node(id), owner),
            Err(_) => owner.dispose(),
        }
    }
}

/// mitsuami-ffi's version, as a NUL-terminated string that lives as long as
/// the library: for an app to check the library it runs with.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_version() -> *const std::ffi::c_char {
    concat!(env!("CARGO_PKG_VERSION"), "\0").as_ptr().cast()
}

/// The last error on this thread, as UTF-8: its length, with `*ptr` set to
/// its bytes, valid until the next call that fails.
///
/// # Safety
/// `ptr` is valid for a write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_last_error(ptr: *mut *const u8) -> usize {
    LAST_ERROR.with(|e| {
        let e = e.borrow();
        unsafe { *ptr = e.as_ptr() };
        e.len()
    })
}

/// Runs the app until its last window closes, calling `setup(user)` once
/// it has started, to open its windows. Call it on the main thread: AppKit
/// runs only there.
///
/// # Safety
/// The strings are as [`string`] says; `setup` is a valid function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_run(
    id: *const u8,
    id_len: usize,
    name: *const u8,
    name_len: usize,
    setup: extern "C" fn(*mut c_void),
    user: *mut c_void,
) -> bool {
    let empty = MitsuamiStr { ptr: std::ptr::null(), len: 0 };
    let options = MitsuamiAppOptions {
        id: MitsuamiStr { ptr: id, len: id_len },
        name: MitsuamiStr { ptr: name, len: name_len },
        icon_name: empty,
        icon_file: empty,
        single_instance: false,
        runs_without_windows: false,
    };
    unsafe { mitsuami_run_app(&options, setup, user) }
}

/// How the app runs, for `mitsuami_run_app`. Empty strings are unset.
#[repr(C)]
pub struct MitsuamiAppOptions {
    /// Its id, reverse-DNS (`com.example.App`).
    pub id: MitsuamiStr,
    /// Its name, as the platform shows it.
    pub name: MitsuamiStr,
    /// Its icon in the user's icon theme, by name, as Linux apps give
    /// theirs; `icon_file` where there's no theme.
    pub icon_name: MitsuamiStr,
    /// Its icon, an image file.
    pub icon_file: MitsuamiStr,
    /// One process per id and user session: launching it again hands the
    /// launch to the running one (`mitsuami_on_reopen`), and the new one
    /// ends.
    pub single_instance: bool,
    /// It keeps running while no window is open, until `mitsuami_quit`.
    pub runs_without_windows: bool,
}

/// As [`mitsuami_run`], with the app's other options.
///
/// # Safety
/// `options` points to options whose strings are as [`string`] says;
/// `setup` is a valid function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_run_app(
    options: *const MitsuamiAppOptions,
    setup: extern "C" fn(*mut c_void),
    user: *mut c_void,
) -> bool {
    let user = user as usize;
    guard(|| {
        let options = unsafe { options.as_ref() }.ok_or("no options")?;
        let text = |s: MitsuamiStr| unsafe { string(s.ptr, s.len) };
        let (id, name) = (text(options.id)?, text(options.name)?);
        let (icon_name, icon_file) = (text(options.icon_name)?, text(options.icon_file)?);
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
        if options.single_instance {
            app = app.single_instance();
        }
        if options.runs_without_windows {
            app = app.runs_without_windows();
        }
        app.setup(move |ui| {
            attach(ui);
            setup(user as *mut c_void);
        })
        .run();
        Ok(())
    })
    .is_some()
}

/// Ends the app once this turn is done, windows open or not.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_quit() -> bool {
    guard(|| {
        ui()?.quit();
        Ok(())
    })
    .is_some()
}

/// Where WinUI's windows show the app's menus: 0 a bar on its own row
/// under the title bar (the default), 1 a bar in the title bar after the
/// title, 2 a bar at the title bar's start, 3 a button at the title bar's
/// start that opens them, beside document tabs there. Only WinUI has the
/// choice; the others ignore it. Call it before `mitsuami_run`, on the
/// thread that calls that.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_menu_bar_place(place: u32) -> bool {
    guard(|| {
        if place > 3 {
            return Err(format!("unknown menu bar place {place}"));
        }
        #[cfg(windows)]
        mitsuami::winui::set_menu_bar_place(match place {
            0 => mitsuami::winui::MenuBarPlace::BelowTitleBar,
            1 => mitsuami::winui::MenuBarPlace::InTitleBar,
            2 => mitsuami::winui::MenuBarPlace::InTitleBarStart,
            _ => mitsuami::winui::MenuBarPlace::ButtonInTitleBar,
        });
        Ok(())
    })
    .is_some()
}

// Posting from other threads.

type Posted = (extern "C" fn(*mut c_void), usize);

static POSTED: Mutex<VecDeque<Posted>> = Mutex::new(VecDeque::new());
static WAKER: Mutex<Option<Waker>> = Mutex::new(None);

/// Calls `callback(user)` on the UI thread soon. Any thread may call it.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_post(callback: extern "C" fn(*mut c_void), user: *mut c_void) {
    POSTED.lock().unwrap().push_back((callback, user as usize));
    if let Some(waker) = WAKER.lock().unwrap().as_ref() {
        waker.wake_by_ref();
    }
}

/// A task on the UI thread that runs what other threads post. Its waker is
/// `Send`, so posting wakes the platform's run loop as finished background
/// work does. It never ends: tests shouldn't wait for every task.
async fn take_posted() {
    std::future::poll_fn(|cx| {
        *WAKER.lock().unwrap() = Some(cx.waker().clone());
        loop {
            let Some((callback, user)) = POSTED.lock().unwrap().pop_front() else { break };
            if guard(|| {
                callback(user as *mut c_void);
                Ok(())
            })
            .is_none()
            {
                eprintln!("mitsuami: a posted callback panicked");
            }
        }
        Poll::<()>::Pending
    })
    .await
}

// Timers.

thread_local! {
    static TIMERS: RefCell<HashMap<u64, mitsuami::core::task::TaskHandle>> = RefCell::new(HashMap::new());
    static NEXT_TIMER: Cell<u64> = const { Cell::new(1) };
}

/// Calls `callback(user)` on the UI thread after `ms` milliseconds, and
/// again every `ms` while `repeat`, until `mitsuami_cancel_timer`: what a
/// C app has in place of mitsuami's `sleep` in a task. Returns the timer,
/// never 0; 0 if it fails.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_timer(
    ms: u32,
    repeat: bool,
    callback: extern "C" fn(*mut c_void),
    user: *mut c_void,
) -> u64 {
    let user = user as usize;
    guard(|| {
        let ui = ui()?;
        let id = NEXT_TIMER.with(|n| n.replace(n.get() + 1));
        let (clock, every) = (ui.clone(), std::time::Duration::from_millis(u64::from(ms)));
        // Made now, so the interval starts now and not when the task first
        // runs.
        let mut next = ui.sleep(every);
        let handle = ui.spawn_local(async move {
            loop {
                next.await;
                next = clock.sleep(every);
                if !repeat {
                    // Gone before the call, so the callback can't cancel it.
                    TIMERS.with(|t| t.borrow_mut().remove(&id));
                }
                if guard(|| {
                    callback(user as *mut c_void);
                    Ok(())
                })
                .is_none()
                {
                    eprintln!("mitsuami: a timer's callback panicked");
                }
                if !repeat {
                    return;
                }
            }
        });
        TIMERS.with(|t| t.borrow_mut().insert(id, handle));
        Ok(id)
    })
    .unwrap_or(0)
}

/// Stops a timer: its callback isn't called again. False if it has
/// already fired (one that doesn't repeat) or was cancelled.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_cancel_timer(timer: u64) -> bool {
    guard(|| match TIMERS.with(|t| t.borrow_mut().remove(&timer)) {
        Some(handle) => {
            handle.cancel();
            Ok(())
        }
        None => Err(format!("no timer {timer}")),
    })
    .is_some()
}

// Sizes.

thread_local! {
    static OBSERVERS: RefCell<HashMap<u64, Owner>> = RefCell::new(HashMap::new());
    static NEXT_OBSERVER: Cell<u64> = const { Cell::new(1) };
}

/// Calls `callback(user, id, width, height)` with a node's size after each
/// layout that changes it, and now: a container query, as `use_size` is.
/// For a window, its content's size, as `use_viewport` is. Zero until its
/// first layout. Returns the observer, never 0, which goes with the node or
/// with `mitsuami_unobserve`; 0 if it fails.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_observe_size(
    id: u32,
    callback: extern "C" fn(*mut c_void, u32, f32, f32),
    user: *mut c_void,
) -> u64 {
    let user = user as usize;
    guard(|| {
        let ui = ui()?;
        if ui.kind(node(id)).is_none() {
            return Err(format!("no node {id}"));
        }
        let observer = NEXT_OBSERVER.with(|n| n.replace(n.get() + 1));
        let owner = Owner::new_root();
        owner.with(|| {
            mitsuami::reactive::provide(ui.clone());
            let target = mitsuami::core::node_ref();
            target.attach(&ui, node(id));
            let size = mitsuami::core::use_size(target);
            watch(
                move || size.get(),
                move |now, _| {
                    if guard(|| {
                        callback(user as *mut c_void, id, now.width, now.height);
                        Ok(())
                    })
                    .is_none()
                    {
                        eprintln!("mitsuami: a size callback panicked");
                    }
                },
            );
        });
        // Now, as `use_size` starts from the size the node has.
        let now = ui.frame(node(id)).map(|f| f.size).unwrap_or(Size::ZERO);
        callback(user as *mut c_void, id, now.width, now.height);
        OBSERVERS.with(|o| o.borrow_mut().insert(observer, owner));
        // Gone with the node too; disposing twice does nothing.
        free_with_node(&ui, node(id), owner);
        Ok(observer)
    })
    .unwrap_or(0)
}

/// Stops an observer (`mitsuami_observe_size`,
/// `mitsuami_on_language_changed`): its callback isn't called again. False
/// if it's gone already.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_unobserve(observer: u64) -> bool {
    guard(|| match OBSERVERS.with(|o| o.borrow_mut().remove(&observer)) {
        Some(owner) if owner.is_alive() => {
            owner.dispose();
            Ok(())
        }
        _ => Err(format!("no observer {observer}")),
    })
    .is_some()
}

// GPU surfaces.

/// The surfaces handed out, by handle: any thread reads them.
static SURFACES: Mutex<Option<HashMap<u64, mitsuami::core::SurfaceHandle>>> = Mutex::new(None);
static NEXT_SURFACE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

fn keep_surface(handle: mitsuami::core::SurfaceHandle) -> u64 {
    let id = NEXT_SURFACE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    SURFACES.lock().unwrap().get_or_insert_with(HashMap::new).insert(id, handle);
    id
}

fn surface<T>(id: u64, f: impl FnOnce(&mitsuami::core::SurfaceHandle) -> T) -> Result<T, String> {
    SURFACES.lock().unwrap().as_ref().and_then(|s| s.get(&id)).map(f).ok_or_else(|| format!("no surface {id}"))
}

/// A GPU surface's native handles, as `raw-window-handle` describes them,
/// for a GPU API to make its surface on: `platform` is `None`, `Wayland`
/// (`display` the `wl_display`, `window` the `wl_surface`), `Xlib`
/// (`display` the `Display`, `window_id` the window), `Xcb` (`display` the
/// connection, `window_id` the window), `AppKit` (`window` the `NSView`,
/// layer-backed), `Win32` (`window` the `HWND`, `display` the
/// `HINSTANCE`), 0 to 5.
#[repr(C)]
pub struct MitsuamiSurfaceHandles {
    pub platform: u32,
    pub display: *mut c_void,
    pub window: *mut c_void,
    pub window_id: u64,
}

/// A GPU surface's native handles, from any thread; they stay valid until
/// `mitsuami_surface_release`, even after the widget is gone. False if the
/// handle is unknown or the platform's is none of these (a headless one).
///
/// # Safety
/// `out` is valid for a write.
#[unsafe(no_mangle)]
#[allow(clippy::useless_conversion, reason = "an Xlib window is a c_ulong, 32 bits on Windows")]
pub unsafe extern "C" fn mitsuami_surface_handles(id: u64, out: *mut MitsuamiSurfaceHandles) -> bool {
    use mitsuami::raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
    guard(|| {
        let handles = surface(id, |s| {
            let window = s.window_handle().map(|w| w.as_raw()).map_err(|e| e.to_string())?;
            let display = s.display_handle().map(|d| d.as_raw()).map_err(|e| e.to_string())?;
            let null = std::ptr::null_mut::<c_void>();
            let opt = |p: Option<std::ptr::NonNull<c_void>>| p.map_or(null, |p| p.as_ptr());
            Ok::<_, String>(match (window, display) {
                (RawWindowHandle::Wayland(w), RawDisplayHandle::Wayland(d)) => MitsuamiSurfaceHandles {
                    platform: 1,
                    display: d.display.as_ptr(),
                    window: w.surface.as_ptr(),
                    window_id: 0,
                },
                (RawWindowHandle::Xlib(w), RawDisplayHandle::Xlib(d)) => MitsuamiSurfaceHandles {
                    platform: 2,
                    display: opt(d.display),
                    window: null,
                    window_id: u64::from(w.window),
                },
                (RawWindowHandle::Xcb(w), RawDisplayHandle::Xcb(d)) => MitsuamiSurfaceHandles {
                    platform: 3,
                    display: opt(d.connection),
                    window: null,
                    window_id: u64::from(w.window.get()),
                },
                (RawWindowHandle::AppKit(w), _) => {
                    MitsuamiSurfaceHandles { platform: 4, display: null, window: w.ns_view.as_ptr(), window_id: 0 }
                }
                (RawWindowHandle::Win32(w), _) => MitsuamiSurfaceHandles {
                    platform: 5,
                    display: w.hinstance.map_or(null, |h| h.get() as *mut c_void),
                    window: w.hwnd.get() as *mut c_void,
                    window_id: 0,
                },
                _ => return Err("the platform's surface isn't one the C ABI describes".to_string()),
            })
        })??;
        unsafe { out.write(handles) };
        Ok(())
    })
    .is_some()
}

/// A GPU surface's size in pixels, and its scale (pixels to a point), into
/// `out` (width, height, scale), from any thread: a render thread reads it
/// before each frame. False if the handle is unknown.
///
/// # Safety
/// `out` holds three floats.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_surface_size(id: u64, out: *mut f32) -> bool {
    guard(|| {
        let size = surface(id, |s| s.size())?;
        let values = [size.width as f32, size.height as f32, size.scale];
        unsafe { std::ptr::copy_nonoverlapping(values.as_ptr(), out, 3) };
        Ok(())
    })
    .is_some()
}

/// Lets a GPU surface's handle go, once the app's GPU surface on it is
/// gone: the native surface lives until then. Any thread.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_surface_release(id: u64) -> bool {
    guard(|| match SURFACES.lock().unwrap().as_mut().and_then(|s| s.remove(&id)) {
        Some(_) => Ok(()),
        None => Err(format!("no surface {id}")),
    })
    .is_some()
}

// Notifications and relaunches.

/// Shows a notification outside the app's windows, as the platform shows
/// its apps': `title`, and `body` and `id` unless empty. A notification
/// with the id of one still there replaces it. `done(user, outcome,
/// message, len)` as for [`mitsuami_launch_then`], once the platform has it
/// (2: the platform shows none, or the user turned them off).
///
/// # Safety
/// The strings are as [`string`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_notify(
    id: MitsuamiStr,
    title: MitsuamiStr,
    body: MitsuamiStr,
    done: extern "C" fn(*mut c_void, u32, *const u8, usize),
    user: *mut c_void,
) -> bool {
    let user = user as usize;
    guard(|| {
        let ui = ui()?;
        let text = |s: MitsuamiStr| unsafe { string(s.ptr, s.len) };
        let (id, title, body) = (text(id)?, text(title)?, text(body)?);
        let mut notification = mitsuami::core::services::Notification::new(title);
        if !body.is_empty() {
            notification = notification.body(body);
        }
        if !id.is_empty() {
            notification.id = Some(id);
        }
        ui.spawn_local(report_service(ui.notify(notification), done, user, "notification"));
        Ok(())
    })
    .is_some()
}

/// Takes away the notification with this id, if it's still there.
///
/// # Safety
/// The id is as [`string`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_withdraw_notification(id: MitsuamiStr) -> bool {
    guard(|| {
        let id = unsafe { string(id.ptr, id.len)? };
        ui()?.withdraw_notification(&id);
        Ok(())
    })
    .is_some()
}

/// Calls `callback(user, id, len)` with a notification's id when the user
/// clicks it; the platform has brought the app forward. Returns the
/// observer, stopped with `mitsuami_unobserve`; 0 if it fails.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_on_notification_activated(
    callback: extern "C" fn(*mut c_void, *const u8, usize),
    user: *mut c_void,
) -> u64 {
    let user = user as usize;
    guard(|| {
        let ui = ui()?;
        let owner = Owner::new_root();
        owner.with(|| {
            ui.on_notification_activated(move |id| {
                if guard(|| {
                    callback(user as *mut c_void, id.as_ptr(), id.len());
                    Ok(())
                })
                .is_none()
                {
                    eprintln!("mitsuami: a notification callback panicked");
                }
            })
        });
        Ok(keep_observer(owner))
    })
    .unwrap_or(0)
}

/// Calls `callback(user, args, count, files, file_count)` in a
/// single-instance app each time it's launched again: the launch's
/// arguments, and the files the platform opened it with. Returns the
/// observer, stopped with `mitsuami_unobserve`; 0 if it fails.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_on_reopen(
    callback: extern "C" fn(*mut c_void, *const MitsuamiStr, usize, *const MitsuamiStr, usize),
    user: *mut c_void,
) -> u64 {
    let user = user as usize;
    guard(|| {
        let ui = ui()?;
        let owner = Owner::new_root();
        owner.with(|| {
            ui.on_reopen(move |reopen| {
                let files: Vec<String> = reopen.files().iter().map(|f| f.to_string_lossy().into_owned()).collect();
                let strs = |all: &[String]| -> Vec<MitsuamiStr> {
                    all.iter().map(|a| MitsuamiStr { ptr: a.as_ptr(), len: a.len() }).collect()
                };
                let (args, files) = (strs(reopen.args()), strs(&files));
                if guard(|| {
                    callback(user as *mut c_void, args.as_ptr(), args.len(), files.as_ptr(), files.len());
                    Ok(())
                })
                .is_none()
                {
                    eprintln!("mitsuami: a reopen callback panicked");
                }
            })
        });
        Ok(keep_observer(owner))
    })
    .unwrap_or(0)
}

fn keep_observer(owner: Owner) -> u64 {
    let observer = NEXT_OBSERVER.with(|n| n.replace(n.get() + 1));
    OBSERVERS.with(|o| o.borrow_mut().insert(observer, owner));
    observer
}

// Localization.

/// One language's translations: its tag (`pt-BR`) and a Fluent file's text.
/// A language can come more than once, a file each.
#[repr(C)]
pub struct MitsuamiLocale {
    pub language: MitsuamiStr,
    pub source: MitsuamiStr,
}

/// The app's translations, and the language shown when none of the user's
/// is there (empty: the first one given). The app's language is chosen
/// from them: the first of the user's they have, or the one
/// `mitsuami_set_language` asked for. mitsuami's own strings (the app
/// menu, an alert's OK) follow it. False, with nothing changed, if a tag
/// isn't a language or a text isn't Fluent.
///
/// # Safety
/// `locales` points to `count` locales, their strings as [`string`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_set_locales(
    locales: *const MitsuamiLocale,
    count: usize,
    fallback: MitsuamiStr,
) -> bool {
    guard(|| {
        ui()?;
        let locales = if count == 0 { &[][..] } else { unsafe { std::slice::from_raw_parts(locales, count) } };
        let mut all = mitsuami::core::l10n::Locales::new();
        for locale in locales {
            let (language, source) = unsafe {
                (string(locale.language.ptr, locale.language.len)?, string(locale.source.ptr, locale.source.len)?)
            };
            if mitsuami::core::l10n::parse_tag(&language).is_none() {
                return Err(format!("{language:?} isn't a language tag"));
            }
            all = all.add(&language, source);
        }
        let fallback = unsafe { string(fallback.ptr, fallback.len)? };
        if !fallback.is_empty() {
            all = all.fallback(&fallback);
        }
        mitsuami::core::l10n::set_locales(all);
        Ok(())
    })
    .is_some()
}

/// Shows the app in this language (the one of its languages that best
/// matches it), in place of the user's, as an in-app language setting
/// does; empty goes back to the user's. Every message, the layout's
/// direction and mitsuami's own strings follow right away.
///
/// # Safety
/// The tag is as [`string`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_set_language(language: MitsuamiStr) -> bool {
    guard(|| {
        ui()?;
        let language = unsafe { string(language.ptr, language.len)? };
        mitsuami::core::l10n::set_language((!language.is_empty()).then_some(language.as_str()));
        Ok(())
    })
    .is_some()
}

thread_local! {
    /// What `mitsuami_tr` and `mitsuami_language` last gave.
    static TRANSLATED: RefCell<String> = const { RefCell::new(String::new()) };
}

fn hand_out(text: String, ptr: *mut *const u8) -> usize {
    TRANSLATED.with(|t| {
        *t.borrow_mut() = text;
        let t = t.borrow();
        unsafe { *ptr = t.as_ptr() };
        t.len()
    })
}

/// The app's language, as a tag: its length, with `*ptr` set to its bytes,
/// valid until the next call to this or `mitsuami_tr`.
///
/// # Safety
/// `ptr` is valid for a write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_language(ptr: *mut *const u8) -> usize {
    hand_out(mitsuami::core::l10n::language().to_string(), ptr)
}

/// A value passed to a message: `Text` (`text`), `Number` (`number`, which
/// selects plural forms, and which the platform writes) or `Date`
/// (`number` seconds since 1970), 0 to 2.
#[repr(C)]
pub struct MitsuamiArg {
    pub name: MitsuamiStr,
    pub kind: u32,
    pub text: MitsuamiStr,
    pub number: f64,
}

/// A message in the app's language (`id.attribute` for an attribute), with
/// its arguments: its length, with `*ptr` set to its UTF-8, valid until the
/// next call to this or `mitsuami_language`. A message missing from every
/// language is its id. Set texts again when the language changes
/// (`mitsuami_on_language_changed`).
///
/// # Safety
/// The strings are as [`string`] says, `args` points to `count` arguments,
/// and `ptr` is valid for a write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_tr(
    id: MitsuamiStr,
    args: *const MitsuamiArg,
    count: usize,
    ptr: *mut *const u8,
) -> usize {
    use mitsuami::core::l10n::ToArg;
    let text = guard(|| {
        let id = unsafe { string(id.ptr, id.len)? };
        let args = if count == 0 { &[][..] } else { unsafe { std::slice::from_raw_parts(args, count) } };
        let mut values = Vec::with_capacity(args.len());
        for arg in args {
            let name = unsafe { string(arg.name.ptr, arg.name.len)? };
            let value = match arg.kind {
                0 => unsafe { string(arg.text.ptr, arg.text.len)? }.to_arg(),
                1 => arg.number.to_arg(),
                2 if arg.number.is_finite() && arg.number >= 0.0 => {
                    (std::time::UNIX_EPOCH + std::time::Duration::from_secs_f64(arg.number)).to_arg()
                }
                kind => return Err(format!("bad argument kind {kind}")),
            };
            values.push((name, value));
        }
        let pairs: Vec<(&str, mitsuami::core::l10n::Arg)> =
            values.iter().map(|(name, value)| (name.as_str(), value.clone())).collect();
        Ok(mitsuami::core::l10n::tr(&id, &pairs))
    });
    hand_out(text.unwrap_or_default(), ptr)
}

/// Calls `callback(user, language, len)` with the app's language now and
/// whenever it changes (the user's settings, `mitsuami_set_language`, new
/// translations): for the app to set its texts again. Returns the
/// observer, stopped with `mitsuami_unobserve`; 0 if it fails.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_on_language_changed(
    callback: extern "C" fn(*mut c_void, *const u8, usize),
    user: *mut c_void,
) -> u64 {
    let user = user as usize;
    guard(|| {
        ui()?;
        let observer = NEXT_OBSERVER.with(|n| n.replace(n.get() + 1));
        let owner = Owner::new_root();
        let call = move |language: &str| {
            if guard(|| {
                callback(user as *mut c_void, language.as_ptr(), language.len());
                Ok(())
            })
            .is_none()
            {
                eprintln!("mitsuami: a language callback panicked");
            }
        };
        // An effect, not a watch: it runs again for new translations in the
        // same language too, as `language()` tracks every change of them.
        owner.with(|| mitsuami::reactive::effect(move || call(&mitsuami::core::l10n::language().to_string())));
        OBSERVERS.with(|o| o.borrow_mut().insert(observer, owner));
        Ok(observer)
    })
    .unwrap_or(0)
}

// Nodes.

/// The widgets the C ABI makes so far.
#[repr(u32)]
#[derive(Clone, Copy)]
pub enum MitsuamiKind {
    Container = 0,
    Text = 1,
    Button = 2,
    ToggleButton = 3,
    Checkbox = 4,
    Switch = 5,
    TextInput = 6,
    PasswordInput = 7,
    SearchInput = 8,
    TextArea = 9,
    Separator = 10,
    Spinner = 11,
    Progress = 12,
    /// Tabs for the documents an app has open, as data: the app shows the
    /// chosen one itself.
    DocumentTabs = 13,
    /// The platform's drop-down: one of its options is always chosen.
    Select = 14,
    /// An icon: a name in the platform's own set, or the app's own.
    Icon = 15,
    /// Two panes, its two children, with a divider the user drags: the
    /// first pane's length is its `Number`, reported as `Changed` when the
    /// user moves it; a pane's least width (or height) stops it.
    Split = 16,
    /// The platform's tab view: its children are its pages, titled by its
    /// `TabTitles`, the shown one its `SelectedIndex`, reported as
    /// `Changed` when the user picks another.
    Tabs = 17,
    /// The platform's image view, showing pixels the app gives it
    /// (`mitsuami_set_image`).
    Image = 18,
    /// The platform's button that opens a menu of actions
    /// (`mitsuami_set_menu`), with a `Button`'s caption, icon and style.
    MenuButton = 19,
    /// The platform's popover, shown by its parent (a container) while
    /// its `PopoverShown`; the user dismisses it (`PopoverShownChanged`).
    Popover = 20,
    /// The platform's radio buttons, one per option: its `Options`, the
    /// chosen one its `SelectedIndex` (none when negative), reported as
    /// `Changed` when the user picks another.
    RadioGroup = 21,
    /// The platform's button with a menu of other actions beside its own
    /// (`mitsuami_set_menu`): a `Button`'s caption, icon, style and
    /// `Click`.
    SplitButton = 22,
    /// The platform's slider: its `Number` in its range
    /// (`mitsuami_set_range`), reported as `Changed` when the user moves it.
    Slider = 23,
    /// The platform's field for a whole number, with buttons that step it:
    /// its `Number` in its range, reported as `Changed`.
    NumberInput = 24,
    /// The platform's colour well: its colour (`mitsuami_set_color`'s
    /// `ColorValue`, fixed and opaque), reported as `Changed` with a
    /// `Color` value when the user picks another.
    ColorWell = 25,
    /// A file's or folder's own icon, as the platform's file manager shows
    /// it: its `File` (`mitsuami_set_text`), in a square of its
    /// `IconSize`, 16 points unless set; by name (its `FileLookup`), the
    /// icon of the name's type, or a plain folder's, with nothing read.
    FileIcon = 26,
    /// The window's sidebar, as macOS's System Settings and GNOME's
    /// Settings have: append it to the window itself
    /// (`mitsuami_append_child(window, sidebar)`), not to its content,
    /// which is what's beside it. Its items are
    /// `mitsuami_sidebar_set_sections`'s; the chosen one is its
    /// `SelectedIndex`, counting across sections (none when negative),
    /// reported as `Changed` when the user picks another. The platform
    /// draws and sizes it, and collapses it in a narrow window.
    Sidebar = 27,
    /// The platform's box around related content, under a heading if its
    /// `Title` isn't empty: a column of its children, as a container's.
    Group = 28,
    /// A host for one item of its window's toolbar, the bar across the top
    /// that shows the window's title (the unified NSToolbar, GTK's header
    /// bar, a CommandBar on WinUI, Kirigami's page toolbar): append what
    /// it shows to it, and it to the window, after the content. What's in
    /// it is laid out at its natural size; the platform places it, at the
    /// bar's trailing end. Destroy it to take it away.
    ToolbarItem = 29,
    /// A native surface the app presents to with its own GPU API (Vulkan,
    /// Metal, Direct3D, OpenGL), from any thread: it reports
    /// `SurfaceReady` once the native surface exists, then its size in
    /// pixels as `SurfaceResized`. See `mitsuami_surface_handles`.
    GpuSurface = 30,
}

fn widget_kind(kind: u32) -> Result<WidgetKind, String> {
    Ok(match kind {
        0 => WidgetKind::Container,
        1 => WidgetKind::Text,
        2 => WidgetKind::Button,
        3 => WidgetKind::ToggleButton,
        4 => WidgetKind::Checkbox,
        5 => WidgetKind::Switch,
        6 => WidgetKind::TextInput,
        7 => WidgetKind::PasswordInput,
        8 => WidgetKind::SearchInput,
        9 => WidgetKind::TextArea,
        10 => WidgetKind::Separator,
        11 => WidgetKind::Spinner,
        12 => WidgetKind::Progress,
        13 => WidgetKind::DocumentTabs,
        14 => WidgetKind::Select,
        15 => WidgetKind::Icon,
        16 => WidgetKind::Split,
        17 => WidgetKind::Tabs,
        18 => WidgetKind::Image,
        19 => WidgetKind::MenuButton,
        20 => WidgetKind::Popover,
        21 => WidgetKind::RadioGroup,
        22 => WidgetKind::SplitButton,
        23 => WidgetKind::Slider,
        24 => WidgetKind::NumberInput,
        25 => WidgetKind::ColorWell,
        26 => WidgetKind::FileIcon,
        27 => WidgetKind::Sidebar,
        28 => WidgetKind::Group,
        29 => WidgetKind::ToolbarItem,
        30 => WidgetKind::GpuSurface,
        _ => return Err(format!("unknown kind {kind}")),
    })
}

/// Makes a node of `kind` (a `MitsuamiKind`), in no tree yet; 0 if it
/// fails.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_create(kind: u32) -> u32 {
    guard(|| {
        let (ui, kind) = (ui()?, widget_kind(kind)?);
        let id = ui.create(kind, Vec::new());
        if kind == WidgetKind::Group {
            // A column, as the builder's Group is.
            ui.update_style(id, |s| {
                s.display = Display::Flex;
                s.flex_direction = FlexDirection::Column;
            });
        }
        Ok(id.raw())
    })
    .unwrap_or(0)
}

/// Makes a scroll view along `axes` (`Vertical`, `Horizontal`, `Both`: 0
/// to 2) and the container it scrolls, which `*content` is set to: the
/// caller adds to that. The content keeps its natural length along the
/// scrolling axes and stretches across the other, a column unless it
/// scrolls only sideways. 0 if it fails.
///
/// # Safety
/// `content` is valid for a write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_create_scroll_view(axes: u32, content: *mut u32) -> u32 {
    guard(|| {
        let axes = match axes {
            0 => ScrollAxes::Vertical,
            1 => ScrollAxes::Horizontal,
            2 => ScrollAxes::Both,
            _ => return Err(format!("bad scroll axes {axes}")),
        };
        let ui = ui()?;
        let direction = if axes == ScrollAxes::Horizontal { FlexDirection::Row } else { FlexDirection::Column };
        let outer = ui.create(WidgetKind::ScrollView, vec![Prop::ScrollAxes(axes)]);
        ui.update_style(outer, |s| {
            s.scroll_x = axes.horizontal();
            s.scroll_y = axes.vertical();
            s.flex_direction = direction;
        });
        let inner = ui.create(WidgetKind::Container, Vec::new());
        ui.update_style(inner, |s| {
            s.flex_shrink = 0.0;
            s.flex_direction = direction;
            s.align_self = (axes == ScrollAxes::Both).then_some(Align::Start);
        });
        ui.append_child(outer, inner);
        unsafe { *content = inner.raw() };
        Ok(outer.raw())
    })
    .unwrap_or(0)
}

/// Where a text area's first line starts on this platform, into `out` (top,
/// end, bottom, start, in points from its edges): what a hint laid over it
/// lines up with, where the platform's text area shows no placeholder.
///
/// # Safety
/// `out` holds four floats.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_text_area_insets(out: *mut f32) -> bool {
    guard(|| {
        let insets = ui()?.metrics().text_area_insets;
        let values = [insets.top, insets.right, insets.bottom, insets.left];
        unsafe { std::ptr::copy_nonoverlapping(values.as_ptr(), out, 4) };
        Ok(())
    })
    .is_some()
}

/// A slider's or number field's range, and its step (where `step` is
/// positive; else the platform's default). Set it before its `Number`,
/// which it clamps.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_range(id: u32, min: f64, max: f64, step: f64) -> bool {
    guard(|| {
        if min > max {
            return Err(format!("an empty range {min}..{max}"));
        }
        let ui = ui()?;
        ui.set_prop(node(id), Prop::Range { min, max });
        if step > 0.0 {
            ui.set_prop(node(id), Prop::Step(Some(step)));
        }
        Ok(())
    })
    .is_some()
}

/// Scrolls a scroll view to this offset of its content, in points,
/// clamped to its content as laid out: past the end is the end. Call it
/// once layout has run (`mitsuami_frame`).
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_scroll_to(id: u32, x: f32, y: f32) -> bool {
    guard(|| {
        let ui = ui()?;
        if ui.kind(node(id)) != Some(WidgetKind::ScrollView) {
            return Err(format!("node {id} isn't a scroll view"));
        }
        ui.scroll_to(node(id), Point::new(x, y));
        Ok(())
    })
    .is_some()
}

thread_local! {
    /// The windows whose app decides whether they close.
    static ASKING: std::cell::RefCell<std::collections::HashSet<u32>> = Default::default();
}

/// Opens a window with `title` and a content size in points; a negative
/// height follows the content's height, as a dialog's does. Closing it
/// destroys it, unless `mitsuami_set_asks_before_closing` says the app decides;
/// the app ends with its last window.
///
/// # Safety
/// The title is as [`string`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_create_window(title: *const u8, title_len: usize, width: f32, height: f32) -> u32 {
    guard(|| {
        let ui = ui()?;
        let title = unsafe { string(title, title_len)? };
        let size = if height < 0.0 { WindowSize::FollowHeight(width) } else { Size::new(width, height).into() };
        let window = ui.create_window(title, size);
        let weak = ui.downgrade();
        ui.on_event(window, move |event| {
            if *event == UiEvent::WindowCloseRequested
                && !ASKING.with(|asking| asking.borrow().contains(&window.raw()))
                && let Some(ui) = weak.upgrade()
            {
                ui.destroy(window);
            }
        });
        Ok(window.raw())
    })
    .unwrap_or(0)
}

/// The smallest content size the user can make a window, in points; a
/// window smaller when it's set grows to it.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_window_min_size(window: u32, width: f32, height: f32) -> bool {
    guard(|| {
        if !(width >= 0.0 && height >= 0.0) {
            return Err(format!("bad minimum size {width}×{height}"));
        }
        ui()?.set_prop(node(window), Prop::MinSize(Size::new(width, height)));
        Ok(())
    })
    .is_some()
}

/// Whether the app decides if `window` closes. While it does, the user's asking to close it
/// (its close button, Escape on a modal one, quitting) only reports `CloseRequested`, and the
/// window stays until the app destroys it.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_asks_before_closing(window: u32, asks: bool) -> bool {
    guard(|| {
        ui()?;
        ASKING.with(|asking| {
            let mut asking = asking.borrow_mut();
            if asks {
                asking.insert(window);
            } else {
                asking.remove(&window);
            }
        });
        Ok(())
    })
    .is_some()
}

/// Makes a window just made modal, before it shows: `modality` 0 blocks
/// `owner` (a sheet on macOS), 1 the whole app. Without an owner (0), it
/// blocks the whole app.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_modal(window: u32, owner: u32, modality: u32) -> bool {
    guard(|| {
        let owner = (owner != 0).then(|| node(owner));
        let modality = match (modality, owner) {
            (0, Some(_)) => Modality::Window,
            (0 | 1, _) => Modality::Application,
            _ => return Err(format!("bad modality {modality}")),
        };
        ui()?.set_prop(node(window), Prop::Modal { owner, modality });
        Ok(())
    })
    .is_some()
}

/// The bounds of a path's shapes, in its own units, into `out` (x, y,
/// width, height): for an app that pads an icon in a view box, to size it
/// against others. False if the data doesn't parse.
///
/// # Safety
/// The path data is as [`string`] says, and `out` holds four floats.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_vector_icon_bounds(data: MitsuamiStr, out: *mut f32) -> bool {
    guard(|| {
        let data = unsafe { string(data.ptr, data.len)? };
        let bounds = VectorIcon::new(&data)?.view_box();
        let out = unsafe { std::slice::from_raw_parts_mut(out, 4) };
        out.copy_from_slice(&[bounds.origin.x, bounds.origin.y, bounds.size.width, bounds.size.height]);
        Ok(())
    })
    .is_some()
}

/// Makes an icon showing the app's own icon, from path data as for
/// [`mitsuami_set_vector_icon`]; 0 if it fails. WinUI makes an icon a
/// `FontIcon` or a `PathIcon` by its first props, so an icon that will
/// show the app's own is made so.
///
/// # Safety
/// The path data is as [`string`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_create_vector_icon(
    data: MitsuamiStr,
    view_x: f32,
    view_y: f32,
    view_width: f32,
    view_height: f32,
) -> u32 {
    guard(|| {
        let data = unsafe { string(data.ptr, data.len)? };
        let icon = match view_width > 0.0 {
            true => VectorIcon::with_view_box(&data, Rect::new(view_x, view_y, view_width, view_height))?,
            false => VectorIcon::new(&data)?,
        };
        Ok(ui()?.create(WidgetKind::Icon, vec![Prop::VectorIcon(Some(icon))]).raw())
    })
    .unwrap_or(0)
}

/// The app's own icon on an icon or a button, from path data in the SVG
/// syntax, fitted to its view box, or to its bounds if `view_width` isn't
/// positive. Empty data takes it away. False if the data doesn't parse.
///
/// # Safety
/// The path data is as [`string`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_set_vector_icon(
    id: u32,
    data: MitsuamiStr,
    view_x: f32,
    view_y: f32,
    view_width: f32,
    view_height: f32,
) -> bool {
    guard(|| {
        let data = unsafe { string(data.ptr, data.len)? };
        let icon = match data.trim() {
            "" => None,
            _ if view_width > 0.0 => {
                Some(VectorIcon::with_view_box(&data, Rect::new(view_x, view_y, view_width, view_height))?)
            }
            _ => Some(VectorIcon::new(&data)?),
        };
        ui()?.set_prop(node(id), Prop::VectorIcon(icon));
        Ok(())
    })
    .is_some()
}

/// What an image shows: `width × height` pixels of straight RGBA8, top
/// row first, `scale` pixels to a point (its natural size is the pixels'
/// over the scale).
///
/// # Safety
/// `rgba` points to `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_set_image(
    id: u32,
    width: u32,
    height: u32,
    scale: f32,
    rgba: *const u8,
    len: usize,
) -> bool {
    guard(|| {
        if rgba.is_null() || (width as usize).checked_mul(height as usize).and_then(|n| n.checked_mul(4)) != Some(len) {
            return Err(format!("{width}×{height} RGBA8 pixels take {len} bytes"));
        }
        if scale.is_nan() || scale <= 0.0 {
            return Err(format!("bad image scale {scale}"));
        }
        let bytes = unsafe { std::slice::from_raw_parts(rgba, len) };
        let pixels = Pixels::new(width, height, bytes.to_vec()).scale(scale);
        ui()?.set_prop(node(id), Prop::Image(ImageSource::Pixels(pixels)));
        Ok(())
    })
    .is_some()
}

/// What an image shows: an image file the platform decodes (PNG and JPEG
/// everywhere, other formats where the platform reads them), read now. An
/// image that can't be read shows nothing.
///
/// # Safety
/// The path is as [`string`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_set_image_file(id: u32, path: MitsuamiStr) -> bool {
    guard(|| {
        let path = unsafe { string(path.ptr, path.len)? };
        ui()?.set_prop(node(id), Prop::Image(ImageSource::File(path.into())));
        Ok(())
    })
    .is_some()
}

/// A GPU surface's cursor, an image of the app's: `width × height` pixels
/// of straight RGBA8, `scale` pixels to a point, the point that points at
/// `hotspot_x`, `hotspot_y` points from its top left.
///
/// # Safety
/// `rgba` points to `len` bytes.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn mitsuami_set_cursor_image(
    id: u32,
    width: u32,
    height: u32,
    scale: f32,
    rgba: *const u8,
    len: usize,
    hotspot_x: f32,
    hotspot_y: f32,
) -> bool {
    guard(|| {
        if rgba.is_null() || (width as usize).checked_mul(height as usize).and_then(|n| n.checked_mul(4)) != Some(len) {
            return Err(format!("{width}×{height} RGBA8 pixels take {len} bytes"));
        }
        if scale.is_nan() || scale <= 0.0 {
            return Err(format!("bad cursor scale {scale}"));
        }
        let bytes = unsafe { std::slice::from_raw_parts(rgba, len) };
        let pixels = Pixels::new(width, height, bytes.to_vec()).scale(scale);
        let cursor = mitsuami::core::Cursor::Image { pixels, hotspot: Point::new(hotspot_x, hotspot_y) };
        ui()?.set_prop(node(id), Prop::Cursor(cursor));
        Ok(())
    })
    .is_some()
}

/// Where the caret is on a GPU surface that takes text, in points from its
/// top left: the input method's candidate window opens by it. A negative
/// width: none.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_text_cursor(id: u32, x: f32, y: f32, width: f32, height: f32) -> bool {
    guard(|| {
        let caret = (width >= 0.0).then(|| Rect::new(x, y, width, height));
        ui()?.set_prop(node(id), Prop::TextCursor(caret));
        Ok(())
    })
    .is_some()
}

/// Puts `child` in `parent` at `index`, or last if `index` is past the end.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_insert_child(parent: u32, child: u32, index: usize) -> bool {
    guard(|| {
        ui()?.insert_child(node(parent), node(child), Some(index));
        Ok(())
    })
    .is_some()
}

#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_append_child(parent: u32, child: u32) -> bool {
    guard(|| {
        ui()?.append_child(node(parent), node(child));
        Ok(())
    })
    .is_some()
}

/// Destroys a node and everything in it.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_destroy(id: u32) -> bool {
    guard(|| {
        ASKING.with(|asking| asking.borrow_mut().remove(&id));
        ui()?.destroy(node(id));
        Ok(())
    })
    .is_some()
}

// Sidebars.

/// One item of a sidebar.
#[repr(C)]
pub struct MitsuamiSidebarItem {
    pub title: MitsuamiStr,
    /// The name of its icon in the platform's own set (an SF Symbol, a
    /// symbolic theme icon, a Segoe Fluent Icons glyph); empty: none.
    pub icon: MitsuamiStr,
    /// A second line under the title, in the platform's secondary style;
    /// empty: none.
    pub subtitle: MitsuamiStr,
    /// Its context menu, as `mitsuami_set_context_menu` takes one (no
    /// entries: none). Choosing an item reports `ContextMenuItem` on the
    /// sidebar, so ids are unique across its items.
    pub menu: *const MitsuamiMenuEntry,
    pub menu_count: usize,
}

/// A group of a sidebar's items, under a heading unless its title is
/// empty.
#[repr(C)]
pub struct MitsuamiSidebarSection {
    pub title: MitsuamiStr,
    pub items: *const MitsuamiSidebarItem,
    pub count: usize,
}

/// A sidebar's items, in sections, in order. Set again when they change:
/// the chosen index stays as it was, so set it too if the item moved.
///
/// # Safety
/// `sections` points to `count` sections, each to its `count` items, with
/// strings as [`string`] says and menus as `mitsuami_set_context_menu`'s.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_sidebar_set_sections(
    id: u32,
    sections: *const MitsuamiSidebarSection,
    count: usize,
) -> bool {
    guard(|| {
        let ui = ui()?;
        if ui.kind(node(id)) != Some(WidgetKind::Sidebar) {
            return Err(format!("node {id} isn't a sidebar"));
        }
        let optional = |s: MitsuamiStr| unsafe { string(s.ptr, s.len) }.map(|s| (!s.is_empty()).then_some(s));
        let sections = if count == 0 { &[][..] } else { unsafe { std::slice::from_raw_parts(sections, count) } };
        let mut data = Vec::with_capacity(sections.len());
        for section in sections {
            let items = if section.count == 0 {
                &[][..]
            } else {
                unsafe { std::slice::from_raw_parts(section.items, section.count) }
            };
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                out.push(SidebarItemData {
                    title: unsafe { string(item.title.ptr, item.title.len)? },
                    icon: optional(item.icon)?,
                    subtitle: optional(item.subtitle)?,
                    menu: unsafe { menu_entries(item.menu, item.menu_count)? },
                });
            }
            data.push(SidebarSectionData { title: optional(section.title)?, items: out });
        }
        ui.set_prop(node(id), Prop::Sections(data));
        Ok(())
    })
    .is_some()
}

// Props.

#[repr(u32)]
pub enum MitsuamiTextProp {
    /// A `Text`'s text.
    Text = 0,
    /// A button's caption, a checkbox's or a switch's label.
    Label = 1,
    /// A window's title.
    Title = 2,
    /// A text field's text.
    Value = 3,
    Placeholder = 4,
    /// The name assistive technology reads.
    A11yLabel = 5,
    /// What the platform shows by the pointer when it rests on a control.
    Tooltip = 6,
    /// An icon's name in the platform's own set: an SF Symbol, a themed
    /// icon, a Segoe Fluent Icons glyph.
    Icon = 7,
    /// What tests find the node by (`by_test_id`).
    TestId = 8,
    /// What's wrong with a text field's text; empty: nothing.
    Error = 9,
    /// The file or folder a file icon shows the icon of.
    File = 10,
}

/// # Safety
/// The value is as [`string`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_set_text(id: u32, prop: u32, value: *const u8, len: usize) -> bool {
    guard(|| {
        let ui = ui()?;
        let value = unsafe { string(value, len)? };
        let prop = match prop {
            0 => Prop::Text(value),
            1 => Prop::Label(value),
            2 => Prop::Title(value),
            3 => Prop::Value(value),
            4 => Prop::Placeholder(value),
            6 => Prop::Tooltip(value),
            7 => Prop::Icon(value),
            9 => Prop::Error((!value.is_empty()).then_some(value)),
            10 => Prop::File(value.into()),
            8 => {
                ui.set_test_id(node(id), value);
                return Ok(());
            }
            5 => {
                ui.update_a11y(node(id), |a11y| a11y.label = Some(value));
                return Ok(());
            }
            _ => return Err(format!("unknown text prop {prop}")),
        };
        ui.set_prop(node(id), prop);
        Ok(())
    })
    .is_some()
}

#[repr(u32)]
pub enum MitsuamiBoolProp {
    Enabled = 0,
    Checked = 1,
    /// Document tabs' close buttons (and the platform's close keys).
    TabsClosable = 2,
    /// Document tabs the user can drag to another place.
    TabsReorderable = 3,
    /// Document tabs' new-tab button.
    NewTabButton = 4,
    /// A button shows only its icon; its caption stays its name.
    IconOnly = 5,
    /// A container that's its window's header: on macOS a strip in the
    /// title bar, under the title, spanning the window; elsewhere the
    /// content's top, as it is.
    Header = 6,
    /// A container reports `Click` when it, or a label or icon inside it,
    /// is clicked (a control inside keeps its clicks): a header opening its
    /// section. Pointers only.
    Clickable = 7,
    /// A container that's a pane down its window's side that navigates:
    /// on WinUI under tabs in the title bar, on the chosen tab's layer.
    SidebarPane = 8,
    /// A text the user can select and copy. Set before it's in a window:
    /// a platform may not change it afterwards (Qt's is another item).
    Selectable = 9,
    /// A popover is shown by its parent.
    PopoverShown = 10,
    /// A search field searches on Return (and when cleared), not as the
    /// user types.
    SearchOnReturn = 11,
    /// A container the pointer passes through, with everything in it, to
    /// what's under it.
    ClickThrough = 12,
    /// A text field or text area shows its text, which can be selected,
    /// but not edited.
    ReadOnly = 13,
    /// A text area's lines wrap to its width (they do unless set false).
    LineWrap = 14,
    /// A text area keeps its end in view as its text is set, while it's
    /// there: a log.
    FollowsEnd = 15,
    /// A container reports the pointer coming over it, or anything inside
    /// it, and leaving (`Hover`): a row's buttons that show on hover.
    Hover = 16,
    /// A sidebar is shown beside the window's content, or hidden, as the
    /// platform hides one. The user can change it too
    /// (`SidebarShownChanged`). Where the platform's sidebar can't be
    /// hidden in a wide window (GTK), it's the page shown in a narrow one.
    SidebarShown = 17,
    /// A checkbox shows the mixed state (some of what it stands for is on),
    /// over `Checked`. A click leaves it wherever the platform lands, and
    /// reports `Changed`; the app clears it then.
    Mixed = 18,
    /// A number field goes from its maximum to its minimum when stepped
    /// past it, and back.
    WrapAround = 19,
    /// A text in italics.
    Italic = 20,
    /// A spinner spins. Stopped, it shows nothing but keeps its place.
    Running = 21,
    /// A scroll view shows its scroll bars, as the platform shows them (it
    /// does unless set false). Without them it still scrolls.
    ScrollBars = 22,
    /// A container reports `DoubleClick` when it, or a label inside it, is
    /// double-clicked (a control inside keeps its clicks): a name renamed
    /// in place. Pointers only.
    DoubleClick = 23,
    /// A file icon shows a preview of what's in the file (a picture, a
    /// PDF), where the platform makes one, and its icon elsewhere.
    Thumbnail = 24,
    /// A window fills its screen, the platform's own way (a Space of its
    /// own on macOS). The user can change it too (`FullScreenChanged`).
    FullScreen = 25,
    /// A window fills its screen's working area, as the platform's maximize
    /// (on macOS, zoom) does. The user can change it too
    /// (`MaximizedChanged`).
    Maximized = 26,
    /// The user can resize a window (they can unless set false).
    Resizable = 27,
    /// A GPU surface takes keys and the pointer (`SurfaceInput`): it takes
    /// focus from a click and from Tab.
    TakesInput = 28,
    /// A GPU surface holds the pointer, hidden, its moves reported as
    /// `Motion`, while its window is the active one (`PointerLockEnded`).
    PointerLock = 29,
    /// A GPU surface takes every key while it has focus, the system's
    /// shortcuts too where the platform lets it (`KeyboardGrabEnded`).
    KeyboardGrab = 30,
    /// A GPU surface that takes input takes text too: its keys report what
    /// they type, and input methods are on while it has focus.
    TextInput = 31,
    /// The platform's input methods are on while a GPU surface takes text
    /// (they are unless set false).
    InputMethod = 32,
    /// A GPU surface lets the window's backdrop show where what the app
    /// presents isn't opaque.
    Transparent = 33,
}

#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_bool(id: u32, prop: u32, value: bool) -> bool {
    guard(|| {
        let prop = match prop {
            0 => Prop::Enabled(value),
            1 => Prop::Checked(value),
            2 => Prop::TabsClosable(value),
            3 => Prop::TabsReorderable(value),
            4 => Prop::NewTabButton(value),
            5 => Prop::IconOnly(value),
            6 => Prop::Header(value),
            7 => Prop::Click(value),
            8 => Prop::SidebarPane(value),
            9 => Prop::Selectable(value),
            10 => Prop::PopoverShown(value),
            11 => Prop::SearchOnReturn(value),
            12 => Prop::ClickThrough(value),
            13 => Prop::ReadOnly(value),
            14 => Prop::LineWrap(value),
            15 => Prop::FollowsEnd(value),
            16 => Prop::Hover(value),
            17 => Prop::SidebarShown(value),
            18 => Prop::Mixed(value),
            19 => Prop::WrapAround(value),
            20 => Prop::Italic(value),
            21 => Prop::Running(value),
            22 => Prop::ScrollBars(value),
            23 => Prop::DoubleClick(value),
            24 => Prop::Thumbnail(value),
            25 => Prop::FullScreen(value),
            26 => Prop::Maximized(value),
            27 => Prop::Resizable(value),
            28 => Prop::TakesInput(value),
            29 => Prop::PointerLock(value),
            30 => Prop::KeyboardGrab(value),
            31 => Prop::TextInput(value),
            32 => Prop::InputMethod(value),
            33 => Prop::Transparent(value),
            _ => return Err(format!("unknown bool prop {prop}")),
        };
        ui()?.set_prop(node(id), prop);
        Ok(())
    })
    .is_some()
}

#[repr(u32)]
pub enum MitsuamiNumberProp {
    /// A progress bar's, a slider's or a number field's value; a split's
    /// first pane's length, in points.
    Number = 0,
    /// A list's guess at its rows' height, for rows not built yet.
    EstimatedRowHeight = 1,
    /// An icon's size, in points.
    IconSize = 2,
    /// A text's most lines, the last cut off with the platform's ellipsis;
    /// 0 shows them all.
    MaxLines = 3,
    /// How many lines tall a text area is at its natural size; it scrolls
    /// past them.
    Lines = 4,
    /// How far along a progress bar is, from 0 to 1 (clamped); NaN or a
    /// negative value: not known, an indeterminate bar the platform
    /// animates.
    Progress = 5,
}

#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_number(id: u32, prop: u32, value: f64) -> bool {
    guard(|| {
        let prop = match prop {
            0 => Prop::Number(value),
            1 => Prop::EstimatedRowHeight(value as f32),
            2 => Prop::IconSize(value as f32),
            3 => Prop::MaxLines((value >= 1.0).then_some(value as u32)),
            4 if value >= 1.0 => Prop::Lines(value as u32),
            5 => Prop::Progress((value >= 0.0).then(|| value.min(1.0))),
            _ => return Err(format!("unknown number prop {prop}")),
        };
        ui()?.set_prop(node(id), prop);
        Ok(())
    })
    .is_some()
}

/// An entry of a context menu, in a flat list: submenus are a
/// `SubmenuStart` (its title) and the entries up to their `SubmenuEnd`.
#[repr(C)]
pub struct MitsuamiMenuEntry {
    /// `Item`, `Separator`, `SubmenuStart`, `SubmenuEnd`: 0 to 3.
    pub kind: u32,
    /// An item's, unique in the menu: what choosing it reports.
    pub id: u32,
    pub title: MitsuamiStr,
    pub enabled: bool,
    /// None, a check box's (off, on) or a radio item's (off, on): 0 to 4.
    pub check: u32,
    /// An item every app has, which a platform may move to a place of its
    /// own (macOS's app menu): `None`, `About`, `Settings`, `Quit`, 0 to 3.
    /// Menu bars only.
    pub role: u32,
    /// The item's shortcut, shown in the menu, if `has_shortcut`; in a
    /// menu bar it also chooses the item.
    pub has_shortcut: bool,
    pub shortcut: MitsuamiShortcut,
}

/// The node's context menu, shown on the platform's own gestures; no
/// entries: none. Choosing an item reports `ContextMenuItem` on the node.
///
/// # Safety
/// `entries` points to `count` entries, their titles as [`string`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_set_context_menu(id: u32, entries: *const MitsuamiMenuEntry, count: usize) -> bool {
    guard(|| {
        let menu = unsafe { menu_entries(entries, count)? };
        ui()?.set_prop(node(id), Prop::ContextMenu(menu));
        Ok(())
    })
    .is_some()
}

/// Builds the node's context menu as the platform opens it, for a menu
/// that depends on what's selected or under the pointer then (a table's
/// rows): `build(user, node)` calls `mitsuami_set_context_menu` on the
/// node, and that's the menu shown. It's called from the platform's own
/// event (a right-click), outside any other call. Null: the menu is the
/// one set, as before.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_context_menu_on_open(
    id: u32,
    build: Option<extern "C" fn(*mut c_void, u32)>,
    user: *mut c_void,
) -> bool {
    set_menu_on_open(
        id,
        build,
        user,
        "context menu",
        |props| mitsuami::core::find_prop!(props, ContextMenu),
        Prop::ContextMenuOnOpen,
    )
}

/// Builds a menu button's menu as the platform opens it, as
/// [`mitsuami_set_context_menu_on_open`] does a context menu:
/// `build(user, node)` calls `mitsuami_set_menu` on the node.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_menu_on_open(
    id: u32,
    build: Option<extern "C" fn(*mut c_void, u32)>,
    user: *mut c_void,
) -> bool {
    set_menu_on_open(
        id,
        build,
        user,
        "menu button's menu",
        |props| mitsuami::core::find_prop!(props, Menu),
        Prop::MenuOnOpen,
    )
}

fn set_menu_on_open(
    id: u32,
    build: Option<extern "C" fn(*mut c_void, u32)>,
    user: *mut c_void,
    what: &'static str,
    menu: fn(Vec<Prop>) -> Option<Vec<MenuEntry>>,
    prop: fn(Option<MenuOnOpen>) -> Prop,
) -> bool {
    let user = user as usize;
    guard(|| {
        let ui = ui()?;
        let weak = ui.downgrade();
        let on_open = build.map(|build| {
            MenuOnOpen::new(move || {
                if guard(|| {
                    build(user as *mut c_void, id);
                    Ok(())
                })
                .is_none()
                {
                    eprintln!("mitsuami: a {what}'s build callback panicked");
                }
                let props = weak.upgrade().map(|ui| ui.props(node(id))).unwrap_or_default();
                menu(props).unwrap_or_default()
            })
        });
        ui.set_prop(node(id), prop(on_open));
        Ok(())
    })
    .is_some()
}

/// A menu button's or split button's menu, as a context menu's entries. Choosing an item
/// reports `MenuItem` on the node.
///
/// # Safety
/// As [`mitsuami_set_context_menu`]'s.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_set_menu(id: u32, entries: *const MitsuamiMenuEntry, count: usize) -> bool {
    guard(|| {
        let menu = unsafe { menu_entries(entries, count)? };
        ui()?.set_prop(node(id), Prop::Menu(menu));
        Ok(())
    })
    .is_some()
}

/// # Safety
/// As [`mitsuami_set_context_menu`]'s.
unsafe fn menu_entries(entries: *const MitsuamiMenuEntry, count: usize) -> Result<Vec<MenuEntry>, String> {
    let entries = if count == 0 { &[][..] } else { unsafe { std::slice::from_raw_parts(entries, count) } };
    // Each open submenu: its title and entries so far.
    let mut stack: Vec<(String, Vec<MenuEntry>)> = vec![(String::new(), Vec::new())];
    for entry in entries {
        let title = unsafe { string(entry.title.ptr, entry.title.len)? };
        match entry.kind {
            0 => {
                let check = match entry.check {
                    0 => MenuCheck::None,
                    1 | 2 => MenuCheck::Check(entry.check == 2),
                    3 | 4 => MenuCheck::Radio(entry.check == 4),
                    other => return Err(format!("bad menu check {other}")),
                };
                let role = match entry.role {
                    0 => MenuRole::None,
                    1 => MenuRole::About,
                    2 => MenuRole::Settings,
                    3 => MenuRole::Quit,
                    other => return Err(format!("bad menu role {other}")),
                };
                let item = MenuItemData {
                    id: entry.id,
                    title,
                    shortcut: if entry.has_shortcut { Some(shortcut(&entry.shortcut)?) } else { None },
                    enabled: entry.enabled,
                    check,
                    role,
                };
                stack.last_mut().unwrap().1.push(MenuEntry::Item(item));
            }
            1 => stack.last_mut().unwrap().1.push(MenuEntry::Separator),
            2 => stack.push((title, Vec::new())),
            3 if stack.len() > 1 => {
                let (title, entries) = stack.pop().unwrap();
                stack.last_mut().unwrap().1.push(MenuEntry::Submenu(MenuData { title, entries }));
            }
            other => return Err(format!("bad menu entry kind {other}")),
        }
    }
    if stack.len() != 1 {
        return Err("a submenu isn't ended".to_string());
    }
    Ok(stack.pop().unwrap().1)
}

/// The app's menu bar: its menus are the top-level submenus of `entries`
/// (each a `SubmenuStart`, its entries, a `SubmenuEnd`). The platform
/// shows it as its menu bar (macOS's, with the roles' items in the app
/// menu) or as it shows an app's menus; `chosen(user, id)` gets the item
/// chosen, by a click or its shortcut. Set again to change it.
///
/// # Safety
/// As [`mitsuami_set_menu`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_set_menu_bar(
    entries: *const MitsuamiMenuEntry,
    count: usize,
    chosen: extern "C" fn(*mut c_void, u32),
    user: *mut c_void,
) -> bool {
    let user = user as usize;
    guard(|| {
        let bar = unsafe { menu_bar_of(entries, count, chosen, user)? };
        ui()?.set_menu(bar);
        Ok(())
    })
    .is_some()
}

/// A window's own menus, as [`mitsuami_set_menu_bar`]'s: shown with the
/// app's, and only in that window where each window has its menus
/// (Windows, GNOME, KDE); on macOS in the bar while it's the main window.
/// Set again to change them.
///
/// # Safety
/// As [`mitsuami_set_menu`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_set_window_menu_bar(
    window: u32,
    entries: *const MitsuamiMenuEntry,
    count: usize,
    chosen: extern "C" fn(*mut c_void, u32),
    user: *mut c_void,
) -> bool {
    let user = user as usize;
    guard(|| {
        let bar = unsafe { menu_bar_of(entries, count, chosen, user)? };
        ui()?.set_window_menu(node(window), bar);
        Ok(())
    })
    .is_some()
}

/// A menu bar of `entries`' top-level submenus.
///
/// # Safety
/// As [`mitsuami_set_menu`] says.
unsafe fn menu_bar_of(
    entries: *const MitsuamiMenuEntry,
    count: usize,
    chosen: extern "C" fn(*mut c_void, u32),
    user: usize,
) -> Result<MenuBar, String> {
    let mut bar = MenuBar::new();
    for entry in unsafe { menu_entries(entries, count)? } {
        let MenuEntry::Submenu(menu) = entry else {
            return Err("a menu bar holds menus".to_string());
        };
        bar = bar.menu(menu_of(menu, chosen, user));
    }
    Ok(bar)
}

/// A menu's data as the menu builder takes it, each item reporting its id.
fn menu_of(data: MenuData, chosen: extern "C" fn(*mut c_void, u32), user: usize) -> Menu {
    let mut menu = Menu::new(data.title);
    for entry in data.entries {
        menu = match entry {
            MenuEntry::Item(item) => {
                let id = item.id;
                let mut built = MenuItem::new(item.title)
                    .shortcut(item.shortcut)
                    .enabled(item.enabled)
                    .role(item.role)
                    .on_select(move || chosen(user as *mut c_void, id));
                if let MenuCheck::Check(on) | MenuCheck::Radio(on) = item.check {
                    built = built.checked(on);
                }
                menu.item(built)
            }
            MenuEntry::Separator => menu.separator(),
            MenuEntry::Submenu(sub) => menu.submenu(menu_of(sub, chosen, user)),
        };
    }
    menu
}

/// Lets a container take files and folders dropped on it from the
/// platform's file manager: `folders`, and files with these extensions
/// (without the dot), or any file if `any_file`. Nothing taken: none.
/// It reports `DropHover` and `FilesDropped`.
///
/// # Safety
/// `extensions` points to `count` strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_set_file_drop(
    id: u32,
    folders: bool,
    any_file: bool,
    extensions: *const MitsuamiStr,
    count: usize,
) -> bool {
    guard(|| {
        let extensions = unsafe { strings(extensions, count)? };
        let drop = match (folders, any_file, extensions.is_empty()) {
            (false, false, true) => None,
            (_, true, _) => Some(FileDrop { extensions: None, folders }),
            (_, false, _) => Some(FileDrop { extensions: Some(extensions), folders }),
        };
        ui()?.set_prop(node(id), Prop::FileDrop(drop));
        Ok(())
    })
    .is_some()
}

#[repr(u32)]
pub enum MitsuamiColorProp {
    /// A text's or an icon's colour; an icon in full colour keeps its own.
    TextColor = 0,
    /// A colour well's colour: fixed, its alpha ignored.
    ColorValue = 1,
}

/// Sets a colour: `semantic` is one of the platform's own, which follow
/// dark mode, high contrast and the accent (`Label`, `SecondaryLabel`,
/// `Accent`, `Separator`, `ControlBackground`, `WindowBackground`, `Error`,
/// `Warning`, `Success`: 0 to 8; `Placeholder`: 10; `OnAccent`: 11), or 9 for the fixed
/// `r`, `g`, `b`, `a`.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_color(id: u32, prop: u32, semantic: u32, r: u8, g: u8, b: u8, a: u8) -> bool {
    guard(|| {
        let color = color(MitsuamiColor { semantic, r, g, b, a })?;
        let prop = match prop {
            0 => Prop::TextColor(color),
            1 => match color {
                Color::Rgba(r, g, b, _) => Prop::ColorValue(Color::rgb(r, g, b)),
                _ => return Err("a colour well's colour is fixed (semantic 9)".into()),
            },
            _ => return Err(format!("unknown colour prop {prop}")),
        };
        ui()?.set_prop(node(id), prop);
        Ok(())
    })
    .is_some()
}

/// A colour as for [`mitsuami_set_color`]: `semantic`, or 9 for the fixed
/// `r`, `g`, `b`, `a`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MitsuamiColor {
    pub semantic: u32,
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

fn color(c: MitsuamiColor) -> Result<Color, String> {
    Ok(match c.semantic {
        0 => Color::Label,
        1 => Color::SecondaryLabel,
        2 => Color::Accent,
        3 => Color::Separator,
        4 => Color::ControlBackground,
        5 => Color::WindowBackground,
        6 => Color::Error,
        7 => Color::Warning,
        8 => Color::Success,
        9 => Color::Rgba(c.r, c.g, c.b, c.a),
        10 => Color::Placeholder,
        11 => Color::OnAccent,
        other => return Err(format!("bad colour {other}")),
    })
}

#[repr(u32)]
pub enum MitsuamiStringsProp {
    /// Tabs' or document tabs' titles, in order.
    TabTitles = 0,
    /// A drop-down's options, in order.
    Options = 1,
    /// Tabs' icons, a name in the platform's own set per tab, in order (an
    /// empty one: none), where the platform's tabs show one.
    TabIcons = 2,
}

/// # Safety
/// `values` points to `count` strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_set_strings(id: u32, prop: u32, values: *const MitsuamiStr, count: usize) -> bool {
    guard(|| {
        let values = unsafe { strings(values, count)? };
        let prop = match prop {
            0 => Prop::TabTitles(values),
            1 => Prop::Options(values),
            2 => Prop::TabIcons(values),
            _ => return Err(format!("unknown strings prop {prop}")),
        };
        ui()?.set_prop(node(id), prop);
        Ok(())
    })
    .is_some()
}

/// What a search field suggests for its text: `count` titles, and as many
/// details (an empty one is none), shown under it as its platform shows a
/// field's suggestions. None: no list. Picking one reports
/// `SuggestionChosen` with its index.
///
/// # Safety
/// `titles` and `details` each point to `count` strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_set_suggestions(
    id: u32,
    titles: *const MitsuamiStr,
    details: *const MitsuamiStr,
    count: usize,
) -> bool {
    guard(|| {
        let titles = unsafe { strings(titles, count)? };
        let details = unsafe { strings(details, count)? };
        let list = titles
            .into_iter()
            .zip(details)
            .map(|(title, detail)| mitsuami::core::Suggestion { title, detail: (!detail.is_empty()).then_some(detail) })
            .collect();
        ui()?.set_prop(node(id), Prop::Suggestions(list));
        Ok(())
    })
    .is_some()
}

#[repr(u32)]
pub enum MitsuamiIndexProp {
    /// The chosen document tab, option, item or tab.
    SelectedIndex = 0,
}

/// Sets an index; a negative one is none.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_index(id: u32, prop: u32, index: isize) -> bool {
    guard(|| {
        let index = usize::try_from(index).ok();
        let prop = match prop {
            0 => Prop::SelectedIndex(index),
            _ => return Err(format!("unknown index prop {prop}")),
        };
        ui()?.set_prop(node(id), prop);
        Ok(())
    })
    .is_some()
}

#[repr(u32)]
pub enum MitsuamiEnumProp {
    /// `LargeTitle`, `Title`, `Headline`, `Body`, `Callout`, `Caption`,
    /// `Monospace`: 0 to 6.
    TextStyle = 0,
    /// `Normal`, `Default`, `Cancel`, `Destructive`: 0 to 3.
    ButtonRole = 1,
    /// `Automatic`, `Bordered`, `Borderless`, `Prominent`: 0 to 3.
    ButtonStyle = 2,
    /// A list's: `None`, `Single`, `Multiple`, 0 to 2.
    SelectionMode = 3,
    /// A list's: `Automatic`, `Plain`, `Framed`, 0 to 2.
    ListStyle = 4,
    /// Document tabs': `Automatic`, `Strip`, `Window`, `TitleRow`, 0 to 3.
    DocumentTabsStyle = 5,
    /// How a header meets what scrolls under it: `Automatic`, `Soft`,
    /// `Hard`, 0 to 2 (macOS 26.1 and later).
    HeaderEdge = 6,
    /// A split's: `Horizontal` (side by side), `Vertical`, 0 to 1.
    Orientation = 7,
    /// A text's, over its style's: `Regular`, `Medium`, `Semibold`,
    /// `Bold`, 0 to 3.
    FontWeight = 8,
    /// Tabs', where the platform has more than one way to show them:
    /// `Automatic`, `TabBar`, `Navigation`, 0 to 2.
    TabsStyle = 9,
    /// Where a file icon gets its icon: `Disk`, `FileName`, `Folder`, 0
    /// to 2. By name, nothing is read.
    FileLookup = 10,
    /// Where a text cut off at its line limit (`MaxLines`) puts its
    /// ellipsis: `Start`, `Middle`, `End`, 0 to 2.
    Truncation = 11,
    /// Where a text's lines go across its frame: `Start`, `Center`, `End`,
    /// 0 to 2, the start and end following its direction.
    TextAlign = 12,
    /// Which way a node and what's in it run: `Inherit` (its parent's, or
    /// the app's language's), `LeftToRight`, `RightToLeft`, 0 to 2.
    Direction = 13,
    /// What a text field is for, which the platform uses to pick an
    /// on-screen keyboard and to offer autofill: `Text`, `Email`, `Url`,
    /// `Phone`, 0 to 3.
    InputPurpose = 14,
    /// How an image fills a frame of another shape: `Contain` (as large as
    /// fits, keeping its proportions), `Stretch` (the whole frame), 0 to 1.
    ImageFit = 15,
    /// The pointer's cursor over a GPU surface: `Default`, `Hidden`, then
    /// the platform's own `Text`, `Wait`, `Progress`, `Pointer`,
    /// `Crosshair`, `NotAllowed`, `Help`, `Move`, `ResizeNorthSouth`,
    /// `ResizeEastWest`, `ResizeNorthWestSouthEast`,
    /// `ResizeNorthEastSouthWest`: 0 to 13. An image of the app's is
    /// `mitsuami_set_cursor_image`.
    Cursor = 16,
}

#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_enum(id: u32, prop: u32, value: u32) -> bool {
    guard(|| {
        let bad = || format!("bad value {value} for enum prop {prop}");
        let prop = match prop {
            0 => Prop::TextStyle(match value {
                0 => TextStyle::LargeTitle,
                1 => TextStyle::Title,
                2 => TextStyle::Headline,
                3 => TextStyle::Body,
                4 => TextStyle::Callout,
                5 => TextStyle::Caption,
                6 => TextStyle::Monospace,
                _ => return Err(bad()),
            }),
            1 => Prop::ButtonRole(match value {
                0 => ButtonRole::Normal,
                1 => ButtonRole::Default,
                2 => ButtonRole::Cancel,
                3 => ButtonRole::Destructive,
                _ => return Err(bad()),
            }),
            2 => Prop::ButtonStyle(match value {
                0 => ButtonStyle::Automatic,
                1 => ButtonStyle::Bordered,
                2 => ButtonStyle::Borderless,
                3 => ButtonStyle::Prominent,
                _ => return Err(bad()),
            }),
            3 => Prop::SelectionMode(match value {
                0 => SelectionMode::None,
                1 => SelectionMode::Single,
                2 => SelectionMode::Multiple,
                _ => return Err(bad()),
            }),
            4 => Prop::ListStyle(match value {
                0 => ListStyle::Automatic,
                1 => ListStyle::Plain,
                2 => ListStyle::Framed,
                _ => return Err(bad()),
            }),
            5 => Prop::DocumentTabsStyle(match value {
                0 => DocumentTabsStyle::Automatic,
                1 => DocumentTabsStyle::Strip,
                2 => DocumentTabsStyle::Window,
                3 => DocumentTabsStyle::TitleRow,
                _ => return Err(bad()),
            }),
            6 => Prop::HeaderEdge(match value {
                0 => HeaderEdge::Automatic,
                1 => HeaderEdge::Soft,
                2 => HeaderEdge::Hard,
                _ => return Err(bad()),
            }),
            7 => Prop::Orientation(match value {
                0 => mitsuami::core::Orientation::Horizontal,
                1 => mitsuami::core::Orientation::Vertical,
                _ => return Err(bad()),
            }),
            8 => Prop::FontWeight(match value {
                0 => mitsuami::core::FontWeight::Regular,
                1 => mitsuami::core::FontWeight::Medium,
                2 => mitsuami::core::FontWeight::Semibold,
                3 => mitsuami::core::FontWeight::Bold,
                _ => return Err(bad()),
            }),
            9 => Prop::TabsStyle(match value {
                0 => mitsuami::core::TabsStyle::Automatic,
                1 => mitsuami::core::TabsStyle::TabBar,
                2 => mitsuami::core::TabsStyle::Navigation,
                _ => return Err(bad()),
            }),
            10 => Prop::FileLookup(match value {
                0 => FileLookup::Disk,
                1 => FileLookup::FileName,
                2 => FileLookup::Folder,
                _ => return Err(bad()),
            }),
            11 => Prop::Truncation(match value {
                0 => Truncation::Start,
                1 => Truncation::Middle,
                2 => Truncation::End,
                _ => return Err(bad()),
            }),
            14 => Prop::InputPurpose(match value {
                0 => InputPurpose::Text,
                1 => InputPurpose::Email,
                2 => InputPurpose::Url,
                3 => InputPurpose::Phone,
                _ => return Err(bad()),
            }),
            16 => {
                use mitsuami::core::{Cursor, SystemCursor as S};
                const SYSTEM: [S; 12] = [
                    S::Text,
                    S::Wait,
                    S::Progress,
                    S::Pointer,
                    S::Crosshair,
                    S::NotAllowed,
                    S::Help,
                    S::Move,
                    S::ResizeNorthSouth,
                    S::ResizeEastWest,
                    S::ResizeNorthWestSouthEast,
                    S::ResizeNorthEastSouthWest,
                ];
                Prop::Cursor(match value {
                    0 => Cursor::Default,
                    1 => Cursor::Hidden,
                    n => Cursor::System(*SYSTEM.get(n as usize - 2).ok_or_else(bad)?),
                })
            }
            15 => Prop::ImageFit(match value {
                0 => ImageFit::Contain,
                1 => ImageFit::Stretch,
                _ => return Err(bad()),
            }),
            // Style, which the core resolves against the direction.
            12 => {
                let align = match value {
                    0 => TextAlign::Start,
                    1 => TextAlign::Center,
                    2 => TextAlign::End,
                    _ => return Err(bad()),
                };
                ui()?.update_style(node(id), |s| s.text_align = Some(align));
                return Ok(());
            }
            13 => {
                let direction = match value {
                    0 => TextDirection::Inherit,
                    1 => TextDirection::Ltr,
                    2 => TextDirection::Rtl,
                    _ => return Err(bad()),
                };
                ui()?.update_style(node(id), |s| s.direction = direction);
                return Ok(());
            }
            _ => return Err(format!("unknown enum prop {prop}")),
        };
        ui()?.set_prop(node(id), prop);
        Ok(())
    })
    .is_some()
}

// Style.

/// A length: `Auto` (unit 0, so a zeroed length is auto), points (1), a
/// platform spacing token (2: `None`, `Xs`, `Sm`, `Md`, `Lg`, `Xl`,
/// `Indent` as 0 to 6 in `value`), a percentage of the container (3), or
/// the node's (4, `em`) or the platform body's (5, `rem`) font size, or
/// the node's natural size (6, `MaxContent`: a list's least or most size,
/// as high as its rows), or a fraction of a grid's free space (7, `fr`:
/// grid tracks only, elsewhere `Auto`).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MitsuamiLength {
    pub unit: u32,
    pub value: f32,
}

fn length(l: MitsuamiLength) -> Result<Length, String> {
    Ok(match l.unit {
        0 => Length::Auto,
        1 => Length::Px(l.value),
        2 => Length::Token(match l.value as u32 {
            0 => Spacing::None,
            1 => Spacing::Xs,
            2 => Spacing::Sm,
            3 => Spacing::Md,
            4 => Spacing::Lg,
            5 => Spacing::Xl,
            6 => Spacing::Indent,
            other => return Err(format!("bad spacing token {other}")),
        }),
        3 => Length::Percent(l.value),
        4 => Length::Em(l.value),
        5 => Length::Rem(l.value),
        6 => Length::MaxContent,
        7 => Length::Fr(l.value),
        other => return Err(format!("bad length unit {other}")),
    })
}

fn align(value: u32) -> Result<Option<Align>, String> {
    Ok(Some(match value {
        0 => return Ok(None),
        1 => Align::Start,
        2 => Align::End,
        3 => Align::Center,
        4 => Align::Stretch,
        5 => Align::Baseline,
        _ => return Err(format!("bad align {value}")),
    }))
}

/// Hides a node, or shows it again: it takes no room while hidden, and
/// keeps its layout for when it's back.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_hidden(id: u32, hidden: bool) -> bool {
    guard(|| {
        ui()?.update_style(node(id), |s| s.hidden = hidden);
        Ok(())
    })
    .is_some()
}

/// A node's frame as last laid out, relative to its native parent: x, y,
/// width and height in `out`. A node not laid out yet is at zero, so
/// read it once layout has run (a posted callback, after the change that
/// made it).
///
/// # Safety
/// `out` is valid for four writes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_frame(id: u32, out: *mut f32) -> bool {
    guard(|| {
        let frame = ui()?.frame(node(id)).ok_or_else(|| format!("no node {id}"))?;
        let values = [frame.x(), frame.y(), frame.width(), frame.height()];
        unsafe { std::ptr::copy_nonoverlapping(values.as_ptr(), out, 4) };
        Ok(())
    })
    .is_some()
}

/// A container's direction: 0 a column (the default), 1 a row.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_direction(id: u32, row: bool) -> bool {
    let direction = if row { FlexDirection::Row } else { FlexDirection::Column };
    guard(|| {
        ui()?.update_style(node(id), |s| s.flex_direction = direction);
        Ok(())
    })
    .is_some()
}

/// The space between a container's children.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_gap(id: u32, gap: MitsuamiLength) -> bool {
    mitsuami_set_gaps(id, gap, gap)
}

/// The space between a grid's rows and between its columns, or a wrapping
/// row's lines and its children: CSS's `row-gap` and `column-gap`.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_gaps(id: u32, row: MitsuamiLength, column: MitsuamiLength) -> bool {
    guard(|| {
        let (row, column) = (length(row)?, length(column)?);
        ui()?.update_style(node(id), |s| {
            s.row_gap = row;
            s.column_gap = column;
        });
        Ok(())
    })
    .is_some()
}

/// Padding, with start and end following the text's direction.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_padding(
    id: u32,
    top: MitsuamiLength,
    end: MitsuamiLength,
    bottom: MitsuamiLength,
    start: MitsuamiLength,
) -> bool {
    guard(|| {
        let edges = Edges { top: length(top)?, end: length(end)?, bottom: length(bottom)?, start: length(start)? };
        ui()?.update_style(node(id), |s| s.padding = edges);
        Ok(())
    })
    .is_some()
}

/// Takes a node out of its container's flow, placed by its insets from the
/// container's edges (auto: not placed by that edge), over the nodes in it
/// (a drawn backdrop behind a label, say); `absolute` false puts it back.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_position(
    id: u32,
    absolute: bool,
    top: MitsuamiLength,
    end: MitsuamiLength,
    bottom: MitsuamiLength,
    start: MitsuamiLength,
) -> bool {
    guard(|| {
        let inset = Edges { top: length(top)?, end: length(end)?, bottom: length(bottom)?, start: length(start)? };
        let position = if absolute { Position::Absolute } else { Position::Relative };
        ui()?.update_style(node(id), |s| {
            s.position = position;
            s.inset = inset;
        });
        Ok(())
    })
    .is_some()
}

#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_margin(
    id: u32,
    top: MitsuamiLength,
    end: MitsuamiLength,
    bottom: MitsuamiLength,
    start: MitsuamiLength,
) -> bool {
    guard(|| {
        let edges = Edges { top: length(top)?, end: length(end)?, bottom: length(bottom)?, start: length(start)? };
        ui()?.update_style(node(id), |s| s.margin = edges);
        Ok(())
    })
    .is_some()
}

/// The least size the layout gives a node; auto: none.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_min_size(id: u32, width: MitsuamiLength, height: MitsuamiLength) -> bool {
    guard(|| {
        let (width, height) = (length(width)?, length(height)?);
        ui()?.update_style(node(id), |s| {
            s.min_width = width;
            s.min_height = height;
        });
        Ok(())
    })
    .is_some()
}

/// The most size the layout gives a node; auto: none.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_max_size(id: u32, width: MitsuamiLength, height: MitsuamiLength) -> bool {
    guard(|| {
        let (width, height) = (length(width)?, length(height)?);
        ui()?.update_style(node(id), |s| {
            s.max_width = width;
            s.max_height = height;
        });
        Ok(())
    })
    .is_some()
}

#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_size(id: u32, width: MitsuamiLength, height: MitsuamiLength) -> bool {
    guard(|| {
        let (width, height) = (length(width)?, length(height)?);
        ui()?.update_style(node(id), |s| {
            s.width = width;
            s.height = height;
        });
        Ok(())
    })
    .is_some()
}

#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_grow(id: u32, grow: f32) -> bool {
    guard(|| {
        ui()?.update_style(node(id), |s| s.flex_grow = grow);
        Ok(())
    })
    .is_some()
}

/// A grid track: as small as `min` and as large as `max` (CSS's
/// `minmax(min, max)`; both `Auto` is an auto track, both a length a fixed
/// one). `MaxContent` is the track's content's natural size, so a row
/// `minmax(0, max-content)` grows from nothing up to what's in it.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MitsuamiTrack {
    pub min: MitsuamiLength,
    pub max: MitsuamiLength,
}

/// The tracks of a container's grid, made a grid by them: its rows' or
/// columns', in order. Its children fill them in order, a row (or column)
/// at a time.
unsafe fn tracks(tracks: *const MitsuamiTrack, count: usize) -> Result<Vec<Track>, String> {
    if count == 0 {
        return Ok(Vec::new());
    }
    if tracks.is_null() {
        return Err("no tracks".into());
    }
    let tracks = unsafe { std::slice::from_raw_parts(tracks, count) };
    tracks
        .iter()
        .map(|t| {
            Ok(match (length(t.min)?, length(t.max)?) {
                // A fraction can't be a least size: `{fr, fr}` is CSS's
                // plain `1fr`, which starts from its content's least size.
                (Length::Fr(min), Length::Fr(max)) if min == max => Track::Size(Length::Fr(min)),
                (min, max) => Track::MinMax(min, max),
            })
        })
        .collect()
}

/// A container's grid rows (`mitsuami_set_grid_columns` for its columns),
/// which make it a grid.
///
/// # Safety
/// `rows` points to `count` tracks.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_set_grid_rows(id: u32, rows: *const MitsuamiTrack, count: usize) -> bool {
    guard(|| {
        let rows = unsafe { tracks(rows, count) }?;
        ui()?.update_style(node(id), |s| {
            s.display = Display::Grid;
            s.grid_template_rows = rows;
        });
        Ok(())
    })
    .is_some()
}

/// A container's grid columns, which make it a grid.
///
/// # Safety
/// `columns` points to `count` tracks.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_set_grid_columns(id: u32, columns: *const MitsuamiTrack, count: usize) -> bool {
    guard(|| {
        let columns = unsafe { tracks(columns, count) }?;
        ui()?.update_style(node(id), |s| {
            s.display = Display::Grid;
            s.grid_template_columns = columns;
        });
        Ok(())
    })
    .is_some()
}

/// Where a node's size starts before its container shares out the room
/// left or takes back what's missing (CSS's `flex-basis`): `Auto`, its own
/// size, by default; 0 for nodes that share the room by `grow` alone.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_basis(id: u32, basis: MitsuamiLength) -> bool {
    guard(|| {
        let basis = length(basis)?;
        ui()?.update_style(node(id), |s| s.flex_basis = basis);
        Ok(())
    })
    .is_some()
}

/// A container's children go on to another line (a row's) or column (a
/// column's) when they don't fit, as chips and tags do.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_wrap(id: u32, wrap: bool) -> bool {
    guard(|| {
        ui()?.update_style(node(id), |s| s.flex_wrap = wrap);
        Ok(())
    })
    .is_some()
}

/// How much a node gives up when its container's children don't fit,
/// against the others (weighted by their sizes, as CSS's `flex-shrink`);
/// 1 by default, 0 never.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_shrink(id: u32, shrink: f32) -> bool {
    guard(|| {
        if shrink.is_nan() || shrink < 0.0 {
            return Err(format!("bad shrink {shrink}"));
        }
        ui()?.update_style(node(id), |s| s.flex_shrink = shrink);
        Ok(())
    })
    .is_some()
}

/// How a container aligns its children across its direction: 0 unset,
/// then `Start`, `End`, `Center`, `Stretch`, `Baseline`.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_align_items(id: u32, align_items: u32) -> bool {
    guard(|| {
        let value = align(align_items)?;
        ui()?.update_style(node(id), |s| s.align_items = value);
        Ok(())
    })
    .is_some()
}

/// How a node aligns itself in its container, over the container's
/// `align_items`: as for that.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_align_self(id: u32, align_self: u32) -> bool {
    guard(|| {
        let value = align(align_self)?;
        ui()?.update_style(node(id), |s| s.align_self = value);
        Ok(())
    })
    .is_some()
}

/// How a container spreads its children along its direction: 0 unset, then
/// `Start`, `End`, `Center`, `Stretch`, `SpaceBetween`, `SpaceAround`,
/// `SpaceEvenly`.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_justify(id: u32, justify: u32) -> bool {
    guard(|| {
        let justify = match justify {
            0 => None,
            1 => Some(Justify::Start),
            2 => Some(Justify::End),
            3 => Some(Justify::Center),
            4 => Some(Justify::Stretch),
            5 => Some(Justify::SpaceBetween),
            6 => Some(Justify::SpaceAround),
            7 => Some(Justify::SpaceEvenly),
            _ => return Err(format!("bad justify {justify}")),
        };
        ui()?.update_style(node(id), |s| s.justify_content = justify);
        Ok(())
    })
    .is_some()
}

// Events.

#[repr(u32)]
pub enum MitsuamiEventKind {
    Click = 0,
    /// The user changed the value; `value` has it.
    Changed = 1,
    /// Return in a text field.
    Submit = 2,
    FocusIn = 3,
    FocusOut = 4,
    /// The user asked to close a window, which then closes.
    CloseRequested = 5,
    /// A search field searches, when its platform does: `value` has the
    /// text.
    Search = 6,
    /// The user asked to close a document tab: `index` is which. It stays
    /// until the app takes it away.
    TabCloseRequested = 7,
    /// The user moved a document tab from `index` to `to`. It's shown there
    /// already, and the titles and chosen index follow.
    TabMoved = 8,
    /// The user asked for a new document tab.
    NewTabRequested = 9,
    /// The user chose a context menu's item: `index` is its id.
    ContextMenuItem = 10,
    /// Files a node takes are over it (`flag`), or have left.
    DropHover = 11,
    /// Files were dropped on a node that takes them: `text` has their
    /// paths, each ended by a NUL.
    FilesDropped = 12,
    /// The primary button went down (`flag`) or up on a drawn widget, at
    /// `x`, `y` in its coordinates.
    Pointer = 13,
    /// Assistive technology (or a test) acted on a drawn widget: `index`
    /// is the `MitsuamiDrawnAction` bit, `text` a value it set.
    A11yAction = 14,
    /// The user chose a menu button's item: `index` is its id.
    MenuItem = 15,
    /// The user dismissed a popover (a click outside, Escape): `flag` is
    /// false.
    PopoverShownChanged = 16,
    /// The user picked a search field's suggestion: `index` is which.
    SuggestionChosen = 17,
    /// A key the node takes (`mitsuami_set_keys`) was pressed: `index` is
    /// its place in the list the app gave.
    Key = 18,
    /// The pointer came over a container that reports it (`flag`), or
    /// left.
    Hover = 19,
    /// The user showed or hid a sidebar (`flag`), the platform's way: its
    /// toggle, its divider dragged away.
    SidebarShownChanged = 20,
    /// The user activated a sidebar's item (a double-click, Return), after
    /// choosing it: `index` is which, counting across sections.
    SidebarItemActivated = 21,
    /// A scroll view's offset changed, by the user or `mitsuami_scroll_to`:
    /// `x` and `y` are where its content is scrolled to.
    Scrolled = 22,
    /// A container that reports it (`DoubleClick`) was double-clicked.
    DoubleClick = 23,
    /// A window's content was resized, by the user or the platform: `x` and
    /// `y` are its new width and height, in points.
    WindowResized = 24,
    /// A window became the active one, taking keys (`flag`), or stopped
    /// being it.
    WindowActiveChanged = 25,
    /// The user put a window in full screen (`flag`) or took it out, or the
    /// platform did; not reported for the app's own `FullScreen`.
    FullScreenChanged = 26,
    /// The user maximized a window (`flag`) or restored it, or the platform
    /// did; not reported for the app's own `Maximized`.
    MaximizedChanged = 27,
    /// A GPU surface's native surface exists: `index` is its handle, for
    /// `mitsuami_surface_handles` and `mitsuami_surface_size` from any
    /// thread, until `mitsuami_surface_release`. Reported once, before any
    /// `SurfaceResized`.
    SurfaceReady = 28,
    /// A GPU surface's size in pixels changed (`x` by `y`), or its scale
    /// (`number`, pixels to a point).
    SurfaceResized = 29,
    /// Keys or the pointer on a GPU surface that takes input:
    /// `surface_input` has them.
    SurfaceInput = 30,
    /// The platform ended a GPU surface's pointer lock, or couldn't make
    /// it.
    PointerLockEnded = 31,
    /// The platform ended a GPU surface's keyboard grab, or couldn't make
    /// it.
    KeyboardGrabEnded = 32,
}

#[repr(u32)]
pub enum MitsuamiValueKind {
    None = 0,
    Text = 1,
    Bool = 2,
    Number = 3,
    Index = 4,
    /// A colour well's colour, as `0xRRGGBB` in `index`.
    Color = 5,
}

/// An event, with the value that came with it in the field its
/// `value_kind` names.
#[repr(C)]
pub struct MitsuamiEvent {
    pub kind: u32,
    pub value_kind: u32,
    pub text: *const u8,
    pub text_len: usize,
    pub flag: bool,
    pub number: f64,
    pub index: u64,
    /// Where a moved tab went.
    pub to: u64,
    /// Where a pointer event was, in the node's coordinates.
    pub x: f32,
    pub y: f32,
    /// A `SurfaceInput` event's input; null otherwise.
    pub surface_input: *const MitsuamiSurfaceInput,
}

/// Keys or the pointer on a GPU surface that takes input (`TakesInput`).
/// `kind` says which, and which fields it fills:
/// - 0 `Key`: `code` (the W3C UI Events name of the key's place, `KeyW`,
///   whatever the layout), `native` (the platform's code), `pressed`,
///   `repeat`, `modifiers`, `text` (what it typed, on a surface that takes
///   text; empty otherwise) and `unmodified` (the character it types with
///   no modifiers, 0 for none);
/// - 1 `Text`: `text` an input method committed;
/// - 2 `Preedit`: `text`, an input method's composition in progress, and
///   `cursor` its caret in bytes (negative: none); empty when it ends;
/// - 3 `DeleteSurrounding`: `before` and `after` the caret, in characters;
/// - 4 `PointerMoved`: `x`, `y` in points from the surface's top left,
///   and `modifiers`;
/// - 5 `PointerLeft`;
/// - 6 `Button`: `button` (`Primary`, `Secondary`, `Middle`, `Back`,
///   `Forward`, 0 to 4, or 100 plus the platform's number), `pressed`,
///   `x`, `y` and `modifiers`;
/// - 7 `Scroll`: `x`, `y`, in wheel notches when `lines`, else points;
///   positive towards the end; and `modifiers`;
/// - 8 `Motion`: `x`, `y`, how far the locked pointer moved, in points;
/// - 9 `RawMotion`: `x`, `y`, the same in the mouse's own counts.
///
/// `modifiers` are bits: Shift 1, Control 2, Alt 4, Meta (Command, Super) 8.
#[repr(C)]
pub struct MitsuamiSurfaceInput {
    pub kind: u32,
    pub code: MitsuamiStr,
    pub native: u32,
    pub pressed: bool,
    pub repeat: bool,
    pub modifiers: u32,
    pub text: MitsuamiStr,
    pub unmodified: u32,
    pub cursor: isize,
    pub before: usize,
    pub after: usize,
    pub button: u32,
    pub lines: bool,
    pub x: f32,
    pub y: f32,
}

fn modifier_bits(m: &mitsuami::core::Modifiers) -> u32 {
    u32::from(m.shift) | u32::from(m.control) << 1 | u32::from(m.alt) << 2 | u32::from(m.meta) << 3
}

/// The C ABI's form of a surface's input; its strings borrow `input`.
fn surface_input(input: &mitsuami::core::SurfaceInput) -> MitsuamiSurfaceInput {
    use mitsuami::core::{MouseButton, ScrollDelta, SurfaceInput};
    let none = MitsuamiStr { ptr: std::ptr::null(), len: 0 };
    let text = |t: &str| MitsuamiStr { ptr: t.as_ptr(), len: t.len() };
    let mut out = MitsuamiSurfaceInput {
        kind: 0,
        code: none,
        native: 0,
        pressed: false,
        repeat: false,
        modifiers: 0,
        text: none,
        unmodified: 0,
        cursor: -1,
        before: 0,
        after: 0,
        button: 0,
        lines: false,
        x: 0.0,
        y: 0.0,
    };
    match input {
        SurfaceInput::Key { code, native, pressed, repeat, modifiers, text: typed, unmodified } => {
            out.code = text(code.name());
            (out.native, out.pressed, out.repeat) = (*native, *pressed, *repeat);
            out.modifiers = modifier_bits(modifiers);
            out.text = typed.as_deref().map_or(none, text);
            out.unmodified = unmodified.map_or(0, u32::from);
        }
        SurfaceInput::Text(committed) => (out.kind, out.text) = (1, text(committed)),
        SurfaceInput::Preedit { text: composing, cursor } => {
            (out.kind, out.text) = (2, text(composing));
            out.cursor = cursor.map_or(-1, |c| c as isize);
        }
        SurfaceInput::DeleteSurrounding { before, after } => (out.kind, out.before, out.after) = (3, *before, *after),
        SurfaceInput::PointerMoved { position, modifiers } => {
            (out.kind, out.x, out.y, out.modifiers) = (4, position.x, position.y, modifier_bits(modifiers));
        }
        SurfaceInput::PointerLeft => out.kind = 5,
        SurfaceInput::Button { button, pressed, position, modifiers } => {
            out.kind = 6;
            out.button = match button {
                MouseButton::Primary => 0,
                MouseButton::Secondary => 1,
                MouseButton::Middle => 2,
                MouseButton::Back => 3,
                MouseButton::Forward => 4,
                MouseButton::Other(n) => 100 + u32::from(*n),
                _ => 99,
            };
            (out.pressed, out.x, out.y, out.modifiers) = (*pressed, position.x, position.y, modifier_bits(modifiers));
        }
        SurfaceInput::Scroll { delta, modifiers } => {
            out.kind = 7;
            (out.lines, out.x, out.y) = match delta {
                ScrollDelta::Lines { x, y } => (true, *x, *y),
                ScrollDelta::Points { x, y } => (false, *x, *y),
            };
            out.modifiers = modifier_bits(modifiers);
        }
        SurfaceInput::Motion { dx, dy } => (out.kind, out.x, out.y) = (8, *dx, *dy),
        SurfaceInput::RawMotion { dx, dy } => (out.kind, out.x, out.y) = (9, *dx, *dy),
        _ => out.kind = 99,
    }
    out
}

/// Calls `callback(user, node, event)` for each event on the node that the
/// C ABI knows. `user` is the caller's, kept as long as the node.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_on_event(
    id: u32,
    callback: extern "C" fn(*mut c_void, u32, *const MitsuamiEvent),
    user: *mut c_void,
) -> bool {
    let user = user as usize;
    guard(|| {
        ui()?.on_event(node(id), move |event| {
            let kind = match event {
                UiEvent::Click => MitsuamiEventKind::Click,
                UiEvent::Changed(_) => MitsuamiEventKind::Changed,
                UiEvent::Submit => MitsuamiEventKind::Submit,
                UiEvent::FocusIn => MitsuamiEventKind::FocusIn,
                UiEvent::FocusOut => MitsuamiEventKind::FocusOut,
                UiEvent::WindowCloseRequested => MitsuamiEventKind::CloseRequested,
                UiEvent::Search(_) => MitsuamiEventKind::Search,
                UiEvent::TabCloseRequested(_) => MitsuamiEventKind::TabCloseRequested,
                UiEvent::TabMoved { .. } => MitsuamiEventKind::TabMoved,
                UiEvent::NewTabRequested => MitsuamiEventKind::NewTabRequested,
                UiEvent::ContextMenuItem(_) => MitsuamiEventKind::ContextMenuItem,
                UiEvent::MenuItem(_) => MitsuamiEventKind::MenuItem,
                UiEvent::PopoverShownChanged(_) => MitsuamiEventKind::PopoverShownChanged,
                UiEvent::SuggestionChosen(_) => MitsuamiEventKind::SuggestionChosen,
                UiEvent::Key(_) => MitsuamiEventKind::Key,
                UiEvent::DropHover(_) => MitsuamiEventKind::DropHover,
                UiEvent::Hover(_) => MitsuamiEventKind::Hover,
                UiEvent::SidebarShownChanged(_) => MitsuamiEventKind::SidebarShownChanged,
                UiEvent::SidebarItemActivated(_) => MitsuamiEventKind::SidebarItemActivated,
                UiEvent::Scrolled(_) => MitsuamiEventKind::Scrolled,
                UiEvent::DoubleClick => MitsuamiEventKind::DoubleClick,
                UiEvent::WindowResized(_) => MitsuamiEventKind::WindowResized,
                UiEvent::WindowActiveChanged(_) => MitsuamiEventKind::WindowActiveChanged,
                UiEvent::FullScreenChanged(_) => MitsuamiEventKind::FullScreenChanged,
                UiEvent::MaximizedChanged(_) => MitsuamiEventKind::MaximizedChanged,
                UiEvent::SurfaceReady(_) => MitsuamiEventKind::SurfaceReady,
                UiEvent::SurfaceResized(_) => MitsuamiEventKind::SurfaceResized,
                UiEvent::SurfaceInput(_) => MitsuamiEventKind::SurfaceInput,
                UiEvent::PointerLockEnded => MitsuamiEventKind::PointerLockEnded,
                UiEvent::KeyboardGrabEnded => MitsuamiEventKind::KeyboardGrabEnded,
                UiEvent::FilesDropped(_) => MitsuamiEventKind::FilesDropped,
                UiEvent::Pointer(_) => MitsuamiEventKind::Pointer,
                UiEvent::Custom(value) if value.downcast_ref::<DrawnAction>().is_some() => {
                    MitsuamiEventKind::A11yAction
                }
                _ => return,
            };
            let mut out = MitsuamiEvent {
                kind: kind as u32,
                value_kind: MitsuamiValueKind::None as u32,
                text: std::ptr::null(),
                text_len: 0,
                flag: false,
                number: 0.0,
                index: 0,
                to: 0,
                x: 0.0,
                y: 0.0,
                surface_input: std::ptr::null(),
            };
            // Lives until the callback returns, as `out` points to it.
            let input = match event {
                UiEvent::SurfaceInput(input) => Some(surface_input(input)),
                _ => None,
            };
            if let Some(input) = &input {
                out.surface_input = input;
            }
            // Lives until the callback returns, as `out` borrows it.
            let mut paths = String::new();
            match event {
                UiEvent::ContextMenuItem(id) | UiEvent::MenuItem(id) => {
                    out.value_kind = MitsuamiValueKind::Index as u32;
                    out.index = u64::from(*id);
                }
                UiEvent::PopoverShownChanged(shown) => {
                    out.value_kind = MitsuamiValueKind::Bool as u32;
                    out.flag = *shown;
                }
                UiEvent::DropHover(over) | UiEvent::Hover(over) | UiEvent::SidebarShownChanged(over) => {
                    out.value_kind = MitsuamiValueKind::Bool as u32;
                    out.flag = *over;
                }
                UiEvent::FilesDropped(dropped) => {
                    for path in dropped {
                        paths.push_str(&path.to_string_lossy());
                        paths.push('\0');
                    }
                    out.value_kind = MitsuamiValueKind::Text as u32;
                    out.text = paths.as_ptr();
                    out.text_len = paths.len();
                }
                UiEvent::SuggestionChosen(index) | UiEvent::SidebarItemActivated(index) => {
                    out.value_kind = MitsuamiValueKind::Index as u32;
                    out.index = *index as u64;
                }
                UiEvent::Key(shortcut) => {
                    let keys = ui().ok().and_then(|ui| {
                        ui.props(node(id)).into_iter().find_map(|p| match p {
                            Prop::Keys(keys) => Some(keys),
                            _ => None,
                        })
                    });
                    out.value_kind = MitsuamiValueKind::Index as u32;
                    out.index = keys.and_then(|k| k.iter().position(|s| s == shortcut)).unwrap_or(0) as u64;
                }
                UiEvent::TabCloseRequested(index) => {
                    out.value_kind = MitsuamiValueKind::Index as u32;
                    out.index = *index as u64;
                }
                UiEvent::TabMoved { from, to } => {
                    out.value_kind = MitsuamiValueKind::Index as u32;
                    out.index = *from as u64;
                    out.to = *to as u64;
                }
                UiEvent::Scrolled(at) => (out.x, out.y) = (at.x, at.y),
                UiEvent::WindowResized(size) => (out.x, out.y) = (size.width, size.height),
                UiEvent::SurfaceReady(handle) => {
                    out.value_kind = MitsuamiValueKind::Index as u32;
                    out.index = keep_surface(handle.clone());
                }
                UiEvent::SurfaceResized(size) => {
                    out.value_kind = MitsuamiValueKind::Number as u32;
                    (out.x, out.y, out.number) = (size.width as f32, size.height as f32, f64::from(size.scale));
                }
                UiEvent::WindowActiveChanged(on) | UiEvent::FullScreenChanged(on) | UiEvent::MaximizedChanged(on) => {
                    out.value_kind = MitsuamiValueKind::Bool as u32;
                    out.flag = *on;
                }
                UiEvent::Pointer(pointer) => {
                    out.value_kind = MitsuamiValueKind::Bool as u32;
                    out.flag = pointer.kind == PointerKind::Down;
                    (out.x, out.y) = (pointer.position.x, pointer.position.y);
                }
                UiEvent::Custom(value) => {
                    let DrawnAction(action) = value.downcast_ref::<DrawnAction>().unwrap();
                    out.value_kind = MitsuamiValueKind::Index as u32;
                    out.index = u64::from(action_bit(action));
                    if let A11yAction::SetValue(text) = action {
                        out.value_kind = MitsuamiValueKind::Text as u32;
                        out.text = text.as_ptr();
                        out.text_len = text.len();
                    }
                }
                _ => {}
            }
            if let UiEvent::Search(text) = event {
                out.value_kind = MitsuamiValueKind::Text as u32;
                out.text = text.as_ptr();
                out.text_len = text.len();
            }
            if let UiEvent::Changed(value) = event {
                match value {
                    EventValue::Text(text) => {
                        out.value_kind = MitsuamiValueKind::Text as u32;
                        out.text = text.as_ptr();
                        out.text_len = text.len();
                    }
                    EventValue::Bool(b) => {
                        out.value_kind = MitsuamiValueKind::Bool as u32;
                        out.flag = *b;
                    }
                    EventValue::Number(n) => {
                        out.value_kind = MitsuamiValueKind::Number as u32;
                        out.number = *n;
                    }
                    EventValue::Index(i) => {
                        out.value_kind = MitsuamiValueKind::Index as u32;
                        out.index = *i as u64;
                    }
                    EventValue::Color(Color::Rgba(r, g, b, _)) => {
                        out.value_kind = MitsuamiValueKind::Color as u32;
                        out.index = u64::from_be_bytes([0, 0, 0, 0, 0, *r, *g, *b]);
                    }
                    _ => {}
                }
            }
            if guard(|| {
                callback(user as *mut c_void, id, &out);
                Ok(())
            })
            .is_none()
            {
                eprintln!("mitsuami: an event callback panicked");
            }
        });
        Ok(())
    })
    .is_some()
}

// Lists.

/// A string a caller gives: UTF-8, a pointer and a length.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MitsuamiStr {
    pub ptr: *const u8,
    pub len: usize,
}

/// What a list's or tree's `moved` gets.
type Moved = extern "C" fn(*mut c_void, u32, *const MitsuamiStr, usize, u32, *const u8, usize);

/// Tells the caller rows were dragged and dropped: their keys, and where
/// (0 onto `key`, 1 before it, 2 at the end).
fn report_moved(moved: &Moved, user: *mut c_void, id: u32, keys: &[String], to: &RowDrop<String>) {
    let strs: Vec<MitsuamiStr> = keys.iter().map(|k| MitsuamiStr { ptr: k.as_ptr(), len: k.len() }).collect();
    let (kind, key) = match to {
        RowDrop::On(key) => (0, key.as_str()),
        RowDrop::Before(key) => (1, key.as_str()),
        RowDrop::End => (2, ""),
    };
    moved(user, id, strs.as_ptr(), strs.len(), kind, key.as_ptr(), key.len());
}

/// What a list asks of its caller. The list's id comes with each call.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MitsuamiListCallbacks {
    /// Builds the row for a key when the platform shows it: a node in no
    /// tree yet (0 for an empty row).
    pub build_row: extern "C" fn(*mut c_void, u32, *const u8, usize) -> u32,
    /// The platform let a row go: its node is destroyed.
    pub release_row: extern "C" fn(*mut c_void, u32, u32),
    /// The user changed the selection; `mitsuami_list_selected` has it.
    pub selection_changed: extern "C" fn(*mut c_void, u32),
    /// The user activated a row (double-click, Return): its key.
    pub activated: extern "C" fn(*mut c_void, u32, *const u8, usize),
    pub user: *mut c_void,
    /// Where rows dragged within the list can be dropped: 1 onto rows, 2
    /// between rows, both or-ed; 0, rows don't move.
    pub moves: u32,
    /// Rows were dragged and dropped (`moves`): their keys, in the list's
    /// order, and where: `to` is 0 onto the row `to_key`, 1 before it, 2
    /// at the end.
    pub moved: extern "C" fn(*mut c_void, u32, *const MitsuamiStr, usize, u32, *const u8, usize),
    /// Nonzero: rows don't animate in where the platform animates them
    /// (WinUI's list view slides and fades them in, again when they all
    /// change), for lists whose rows move or change wholesale. 0 keeps the
    /// platform's.
    pub still: u32,
}

struct ListState {
    keys: Signal<Vec<String>>,
    selected: Signal<Vec<String>>,
    /// The selection as the caller last set it, so setting it isn't
    /// reported back as the user's.
    set: Rc<RefCell<Vec<String>>>,
    sort: Option<TableSort>,
    /// Scrolls it to a row.
    handle: ListHandle<String>,
    /// What dragging a row carries out, by its key (lists and tables).
    files: Option<Signal<HashMap<String, std::path::PathBuf>>>,
}

/// A table's sort, by column index, and as the caller last set it, so
/// setting it isn't reported back as the user's.
type TableSort = (Signal<Sort<usize>>, Rc<Cell<Sort<usize>>>);

fn list<T>(id: u32, f: impl FnOnce(&ListState) -> T) -> Result<T, String> {
    LISTS.with(|l| l.borrow().get(&id).map(f)).ok_or_else(|| format!("node {id} isn't a list"))
}

/// # Safety
/// `strings` points to `count` strings, each as [`string`] says.
unsafe fn strings(strings: *const MitsuamiStr, count: usize) -> Result<Vec<String>, String> {
    if count == 0 {
        return Ok(Vec::new());
    }
    let strings = unsafe { std::slice::from_raw_parts(strings, count) };
    strings.iter().map(|s| unsafe { string(s.ptr, s.len) }).collect()
}

/// A node the caller made, as a row's content.
struct Adopt(u32);

impl View for Adopt {
    fn build(self, ui: &Ui) -> NodeId {
        if self.0 == 0 { ui.create(WidgetKind::Container, Vec::new()) } else { node(self.0) }
    }
}

/// Makes a list: the platform's own list control, which builds rows (with
/// `build_row`) only as it shows them. Rows are keyed by strings, unique
/// in the list. It selects one row at a time until its `SelectionMode`
/// says otherwise.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_create_list(callbacks: MitsuamiListCallbacks) -> u32 {
    guard(|| {
        let ui = ui()?;
        let cb = Rc::new(callbacks);
        let id = Rc::new(Cell::new(0));
        let owner = Owner::new_root();
        let set = Rc::new(RefCell::new(Vec::new()));
        let handle = ListHandle::new();
        let (keys, selected, files, list) = owner.with(|| {
            let (keys, selected) = (signal(Vec::<String>::new()), signal(Vec::<String>::new()));
            let files = signal(HashMap::<String, std::path::PathBuf>::new());
            let (row_cb, row_id) = (cb.clone(), id.clone());
            let (activate_cb, activate_id) = (cb.clone(), id.clone());
            let list = List::new(
                keys,
                |key: &String| key.clone(),
                move |key: String| {
                    let (cb, list) = (row_cb.clone(), row_id.get());
                    let row = (cb.build_row)(cb.user, list, key.as_ptr(), key.len());
                    if row != 0 {
                        on_cleanup(move || (cb.release_row)(cb.user, list, row));
                    }
                    Adopt(row)
                },
            )
            .selected(selected)
            .handle(handle.clone())
            .drag_files(move |key: &String| files.with(|f| f.get(key).cloned()))
            .on_activate(move |key: String| {
                (activate_cb.activated)(activate_cb.user, activate_id.get(), key.as_ptr(), key.len())
            });
            let list = match cb.still {
                0 => list,
                _ => list.native(mitsuami::platform! {
                    windows => mitsuami::winui::without_item_animations(),
                    _ => mitsuami::core::Tweak::none(),
                }),
            };
            let list = match cb.moves {
                0 => list,
                moves => {
                    let moves = RowMoves { onto_rows: moves & 1 != 0, between_rows: moves & 2 != 0 };
                    let (moved_cb, moved_id) = (cb.clone(), id.clone());
                    list.on_move(moves, move |keys: Vec<String>, to: RowDrop<String>| {
                        report_moved(&moved_cb.moved, moved_cb.user, moved_id.get(), &keys, &to)
                    })
                }
            };
            let (changed_cb, changed_id, set) = (cb.clone(), id.clone(), set.clone());
            watch(
                move || selected.get(),
                // What the caller set comes back once; from then on, the
                // user can pick it again.
                move |now, _| {
                    if set.replace(now.clone()) != *now {
                        (changed_cb.selection_changed)(changed_cb.user, changed_id.get());
                    }
                },
            );
            (keys, selected, files, list.build(&ui))
        });
        id.set(list.raw());
        LISTS.with(|l| {
            l.borrow_mut().insert(list.raw(), ListState { keys, selected, set, sort: None, handle, files: Some(files) })
        });
        free_with_node(&ui, list, owner);
        Ok(list.raw())
    })
    .unwrap_or(0)
}

/// The list's rows, by key, in order.
///
/// # Safety
/// `keys` points to `count` strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_list_set_keys(id: u32, keys: *const MitsuamiStr, count: usize) -> bool {
    guard(|| {
        let new = unsafe { strings(keys, count)? };
        list(id, |l| l.keys)?.set(new);
        Ok(())
    })
    .is_some()
}

/// What dragging a list's or table's rows carries out of the app: the file
/// or folder at `paths[i]` for the row `keys[i]`. Dragging a row gives a
/// copy of its file to the file manager or another app, and dragging a
/// selected row carries every selected row's, as the platform drags a
/// selection. Rows without a file don't drag. Set again to change them.
///
/// # Safety
/// `keys` and `paths` each point to `count` strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_list_set_row_files(
    id: u32,
    keys: *const MitsuamiStr,
    paths: *const MitsuamiStr,
    count: usize,
) -> bool {
    guard(|| {
        let (keys, paths) = unsafe { (strings(keys, count)?, strings(paths, count)?) };
        let (files, rows) = list(id, |l| (l.files, l.keys))?;
        let files = files.ok_or_else(|| format!("node {id}'s rows don't drag out"))?;
        files.set(keys.into_iter().zip(paths.into_iter().map(Into::into)).collect());
        // The rows are what sends their files: built again, they send these.
        rows.update(|_| {});
        Ok(())
    })
    .is_some()
}

/// Selects the rows with these keys.
///
/// # Safety
/// `keys` points to `count` strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_list_set_selected(id: u32, keys: *const MitsuamiStr, count: usize) -> bool {
    guard(|| {
        let new = unsafe { strings(keys, count)? };
        let (selected, set) = list(id, |l| (l.selected, l.set.clone()))?;
        *set.borrow_mut() = new.clone();
        selected.set(new);
        Ok(())
    })
    .is_some()
}

/// Scrolls a list or table just enough to show the row with this key,
/// shown yet or not; a key it doesn't have yet is scrolled to once it has.
///
/// # Safety
/// The key is as [`string`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_list_scroll_to(id: u32, key: MitsuamiStr) -> bool {
    guard(|| {
        let key = unsafe { string(key.ptr, key.len)? };
        list(id, |l| l.handle.clone())?.scroll_to(&key);
        Ok(())
    })
    .is_some()
}

/// How many rows are selected; `mitsuami_list_selected_key` gives each.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_list_selected_count(id: u32) -> usize {
    guard(|| list(id, |l| l.selected.with(|s| s.len()))).unwrap_or(0)
}

/// The key of the `index`th selected row: its length, with `*ptr` set to
/// its bytes, valid until the selection changes.
///
/// # Safety
/// `ptr` is valid for a write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_list_selected_key(id: u32, index: usize, ptr: *mut *const u8) -> usize {
    guard(|| {
        list(id, |l| {
            l.selected.with(|s| {
                let key = s.get(index).map(|k| (k.as_ptr(), k.len())).unwrap_or((std::ptr::null(), 0));
                unsafe { *ptr = key.0 };
                key.1
            })
        })
    })
    .unwrap_or(0)
}

// Trees.

/// What a tree asks of its caller: a list's, and the user opening and
/// closing rows. The tree's id comes with each call.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MitsuamiTreeCallbacks {
    /// Builds the row for a key when the platform shows it: a node in no
    /// tree yet (0 for an empty row).
    pub build_row: extern "C" fn(*mut c_void, u32, *const u8, usize) -> u32,
    /// The platform let a row go: its node is destroyed.
    pub release_row: extern "C" fn(*mut c_void, u32, u32),
    /// The user changed the selection; `mitsuami_list_selected` has it.
    pub selection_changed: extern "C" fn(*mut c_void, u32),
    /// The user activated a row (double-click, Return): its key. It opens
    /// nothing.
    pub activated: extern "C" fn(*mut c_void, u32, *const u8, usize),
    /// The user opened or closed rows; `mitsuami_tree_expanded_key` has
    /// the open ones. Children of a row just opened can be set then.
    pub expanded_changed: extern "C" fn(*mut c_void, u32),
    pub user: *mut c_void,
    /// As a list's `still`.
    pub still: u32,
    /// As a list's `moves`: onto a row is into it, before one at its place
    /// among its parent's rows, and a node never goes inside itself.
    pub moves: u32,
    /// As a list's `moved`.
    pub moved: extern "C" fn(*mut c_void, u32, *const MitsuamiStr, usize, u32, *const u8, usize),
}

/// A node of a tree, as the caller gives it.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MitsuamiTreeNode {
    pub key: MitsuamiStr,
    /// The key of the node it's in; empty at the top.
    pub parent: MitsuamiStr,
    /// Nonzero: it opens even without children (a folder not read yet). A
    /// node with children opens either way.
    pub opens: u32,
}

/// A tree's nodes: the top ones, in order, and the children of each that
/// opens.
#[derive(Default)]
struct TreeNodes {
    roots: Vec<String>,
    children: HashMap<String, Vec<String>>,
}

struct TreeState {
    nodes: Signal<Rc<TreeNodes>>,
    expanded: Signal<Vec<String>>,
    /// The rows whose children are being read.
    loading: Signal<Vec<String>>,
    /// The open rows as the caller last set them, so setting them isn't
    /// reported back as the user's.
    set: Rc<RefCell<Vec<String>>>,
}

fn tree<T>(id: u32, f: impl FnOnce(&TreeState) -> T) -> Result<T, String> {
    TREES.with(|t| t.borrow().get(&id).map(f)).ok_or_else(|| format!("node {id} isn't a tree"))
}

/// Makes a tree: the platform's own tree control, which builds rows (with
/// `build_row`) only as it shows them, and shows a node's children while
/// it's open. Rows are keyed by strings, unique in the tree. Selection,
/// activation and scrolling are the list functions'. It selects one row at
/// a time until its `SelectionMode` says otherwise.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_create_tree(callbacks: MitsuamiTreeCallbacks) -> u32 {
    guard(|| {
        let ui = ui()?;
        let cb = Rc::new(callbacks);
        let id = Rc::new(Cell::new(0));
        let owner = Owner::new_root();
        let (set, open_set) = (Rc::new(RefCell::new(Vec::new())), Rc::new(RefCell::new(Vec::new())));
        let handle = ListHandle::new();
        let (keys, selected, nodes, expanded, loading, tree) = owner.with(|| {
            let (keys, selected) = (signal(Vec::<String>::new()), signal(Vec::<String>::new()));
            let (nodes, expanded) = (signal(Rc::new(TreeNodes::default())), signal(Vec::<String>::new()));
            let loading = signal(Vec::<String>::new());
            let (row_cb, row_id) = (cb.clone(), id.clone());
            let (activate_cb, activate_id) = (cb.clone(), id.clone());
            let tree = Tree::new(
                move || nodes.with(|n| n.roots.clone()),
                |key: &String| key.clone(),
                move |key: &String| nodes.with(|n| n.children.get(key).cloned()),
                move |key: String| {
                    let (cb, tree) = (row_cb.clone(), row_id.get());
                    let row = (cb.build_row)(cb.user, tree, key.as_ptr(), key.len());
                    if row != 0 {
                        on_cleanup(move || (cb.release_row)(cb.user, tree, row));
                    }
                    Adopt(row)
                },
            )
            .expanded(expanded)
            .loading(move |key: &String| loading.with(|l| l.contains(key)))
            .selected(selected)
            .handle(handle.clone())
            .on_activate(move |key: String| {
                (activate_cb.activated)(activate_cb.user, activate_id.get(), key.as_ptr(), key.len())
            });
            let tree = match cb.still {
                0 => tree,
                _ => tree.native(mitsuami::platform! {
                    windows => mitsuami::winui::without_item_animations(),
                    _ => mitsuami::core::Tweak::none(),
                }),
            };
            let tree = match cb.moves {
                0 => tree,
                moves => {
                    let moves = RowMoves { onto_rows: moves & 1 != 0, between_rows: moves & 2 != 0 };
                    let (moved_cb, moved_id) = (cb.clone(), id.clone());
                    tree.on_move(moves, move |keys: Vec<String>, to: RowDrop<String>| {
                        report_moved(&moved_cb.moved, moved_cb.user, moved_id.get(), &keys, &to)
                    })
                }
            };
            let (changed_cb, changed_id, set) = (cb.clone(), id.clone(), set.clone());
            watch(
                move || selected.get(),
                move |now, _| {
                    if set.replace(now.clone()) != *now {
                        (changed_cb.selection_changed)(changed_cb.user, changed_id.get());
                    }
                },
            );
            let (open_cb, open_id, open_set) = (cb.clone(), id.clone(), open_set.clone());
            watch(
                move || expanded.get(),
                move |now, _| {
                    if open_set.replace(now.clone()) != *now {
                        (open_cb.expanded_changed)(open_cb.user, open_id.get());
                    }
                },
            );
            (keys, selected, nodes, expanded, loading, tree.build(&ui))
        });
        id.set(tree.raw());
        LISTS.with(|l| {
            l.borrow_mut().insert(tree.raw(), ListState { keys, selected, set, sort: None, handle, files: None })
        });
        TREES.with(|t| t.borrow_mut().insert(tree.raw(), TreeState { nodes, expanded, loading, set: open_set }));
        free_with_node(&ui, tree, owner);
        Ok(tree.raw())
    })
    .unwrap_or(0)
}

/// The tree's nodes: every node the caller has, each with its parent's
/// key, in order within its parent. Only the children of open nodes show.
///
/// # Safety
/// `nodes` points to `count` nodes, their strings as [`string`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_tree_set_nodes(id: u32, nodes: *const MitsuamiTreeNode, count: usize) -> bool {
    guard(|| {
        let given = if count == 0 { &[][..] } else { unsafe { std::slice::from_raw_parts(nodes, count) } };
        let mut built = TreeNodes::default();
        for node in given {
            let key = unsafe { string(node.key.ptr, node.key.len)? };
            let parent = unsafe { string(node.parent.ptr, node.parent.len)? };
            if node.opens != 0 {
                built.children.entry(key.clone()).or_default();
            }
            match parent.is_empty() {
                true => built.roots.push(key),
                false => built.children.entry(parent).or_default().push(key),
            }
        }
        tree(id, |t| t.nodes)?.set(Rc::new(built));
        Ok(())
    })
    .is_some()
}

/// Opens the rows with these keys, and closes the others. A key of a node
/// in a closed one opens it once that shows.
///
/// # Safety
/// `keys` points to `count` strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_tree_set_expanded(id: u32, keys: *const MitsuamiStr, count: usize) -> bool {
    guard(|| {
        let new = unsafe { strings(keys, count)? };
        let (expanded, set) = tree(id, |t| (t.expanded, t.set.clone()))?;
        *set.borrow_mut() = new.clone();
        expanded.set(new);
        Ok(())
    })
    .is_some()
}

/// The rows whose children are being read, as a folder on a network share
/// opening: the platform's spinner shows where their disclosure is, until
/// the caller sets them again without it.
///
/// # Safety
/// `keys` points to `count` strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_tree_set_loading(id: u32, keys: *const MitsuamiStr, count: usize) -> bool {
    guard(|| {
        let new = unsafe { strings(keys, count)? };
        tree(id, |t| t.loading)?.set(new);
        Ok(())
    })
    .is_some()
}

/// How many rows are open; `mitsuami_tree_expanded_key` gives each.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_tree_expanded_count(id: u32) -> usize {
    guard(|| tree(id, |t| t.expanded.with(|e| e.len()))).unwrap_or(0)
}

/// The key of the `index`th open row: its length, with `*ptr` set to its
/// bytes, valid until the open rows change.
///
/// # Safety
/// `ptr` is valid for a write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_tree_expanded_key(id: u32, index: usize, ptr: *mut *const u8) -> usize {
    guard(|| {
        tree(id, |t| {
            t.expanded.with(|e| {
                let key = e.get(index).map(|k| (k.as_ptr(), k.len())).unwrap_or((std::ptr::null(), 0));
                unsafe { *ptr = key.0 };
                key.1
            })
        })
    })
    .unwrap_or(0)
}

// Tables.

/// A column of a table.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MitsuamiTableColumn {
    pub title: MitsuamiStr,
    /// How wide it starts, in points; 0 or less, the platform's default.
    pub width: f32,
    /// It takes the room left past the other columns' widths.
    pub expand: bool,
    /// Pressing its header sorts the table by it.
    pub sortable: bool,
    /// Its cells fill their row, without the platform's padding (a graph
    /// whose lines join from row to row).
    pub fills_row: bool,
}

/// What a table asks of its caller. The table's id comes with each call.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MitsuamiTableCallbacks {
    /// Builds a row's cell in a column (its index) when the platform shows
    /// the row: a node in no tree yet (0 for an empty cell).
    pub build_cell: extern "C" fn(*mut c_void, u32, *const u8, usize, usize) -> u32,
    /// The platform let a cell go: its node is destroyed.
    pub release_cell: extern "C" fn(*mut c_void, u32, u32),
    /// The user changed the selection; `mitsuami_list_selected_key` has it.
    pub selection_changed: extern "C" fn(*mut c_void, u32),
    /// The user activated a row (double-click, Return): its key.
    pub activated: extern "C" fn(*mut c_void, u32, *const u8, usize),
    /// The user pressed a sortable header: the column, and true if
    /// descending. The caller sorts its rows.
    pub sorted: extern "C" fn(*mut c_void, u32, usize, bool),
    pub user: *mut c_void,
    /// As a list's.
    pub still: u32,
}

/// Makes a table: the platform's own table control, rows of cells under
/// these column headers, which builds cells (with `build_cell`) only for
/// the rows it shows. Its rows, selection and selection mode are set as a
/// list's, with the `mitsuami_list_*` functions. With sortable columns, it
/// starts sorted by the first, ascending (`mitsuami_table_set_sort`).
///
/// # Safety
/// `columns` points to `count` columns, their titles as [`string`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_create_table(
    callbacks: MitsuamiTableCallbacks,
    columns: *const MitsuamiTableColumn,
    count: usize,
) -> u32 {
    guard(|| {
        let ui = ui()?;
        let columns = match count {
            0 => &[][..],
            _ => unsafe { std::slice::from_raw_parts(columns, count) },
        };
        let titles: Vec<String> =
            columns.iter().map(|c| unsafe { string(c.title.ptr, c.title.len) }).collect::<Result<_, _>>()?;
        let cb = Rc::new(callbacks);
        let id = Rc::new(Cell::new(0));
        let owner = Owner::new_root();
        let set = Rc::new(RefCell::new(Vec::new()));
        let handle = ListHandle::new();
        let (keys, selected, sort, files, table) = owner.with(|| {
            let (keys, selected) = (signal(Vec::<String>::new()), signal(Vec::<String>::new()));
            let files = signal(HashMap::<String, std::path::PathBuf>::new());
            let first_sortable = columns.iter().position(|c| c.sortable);
            let sort = first_sortable.map(|first| {
                let sort = Sort::ascending(first);
                (signal(sort), Rc::new(Cell::new(sort)))
            });
            let mut table = Table::new(keys, |key: &String| key.clone())
                .drag_files(move |key: &String| files.with(|f| f.get(key).cloned()));
            for (index, (column, title)) in columns.iter().zip(titles).enumerate() {
                let (cell_cb, cell_id) = (cb.clone(), id.clone());
                let mut data = TableColumn::new(title, move |key: String| {
                    let (cb, table) = (cell_cb.clone(), cell_id.get());
                    let cell = (cb.build_cell)(cb.user, table, key.as_ptr(), key.len(), index);
                    if cell != 0 {
                        on_cleanup(move || (cb.release_cell)(cb.user, table, cell));
                    }
                    Adopt(cell)
                });
                if column.width > 0.0 {
                    data = data.width(column.width);
                }
                if column.expand {
                    data = data.expand();
                }
                if column.sortable {
                    data = data.sort_key(index);
                }
                if column.fills_row {
                    data = data.fills_row();
                }
                table = table.column(data);
            }
            let (activate_cb, activate_id) = (cb.clone(), id.clone());
            table = table.selected(selected).handle(handle.clone()).on_activate(move |key: String| {
                (activate_cb.activated)(activate_cb.user, activate_id.get(), key.as_ptr(), key.len())
            });
            if let Some((sort, last)) = sort.clone() {
                table = table.sort(sort);
                let (sorted_cb, sorted_id) = (cb.clone(), id.clone());
                watch(
                    move || sort.get(),
                    move |now, _| {
                        if *now != last.get() {
                            last.set(*now);
                            let descending = now.order == SortOrder::Descending;
                            (sorted_cb.sorted)(sorted_cb.user, sorted_id.get(), now.by, descending);
                        }
                    },
                );
            }
            if cb.still != 0 {
                table = table.native(mitsuami::platform! {
                    windows => mitsuami::winui::without_item_animations(),
                    _ => mitsuami::core::Tweak::none(),
                });
            }
            let (changed_cb, changed_id, set) = (cb.clone(), id.clone(), set.clone());
            watch(
                move || selected.get(),
                // What the caller set comes back once; from then on, the
                // user can pick it again.
                move |now, _| {
                    if set.replace(now.clone()) != *now {
                        (changed_cb.selection_changed)(changed_cb.user, changed_id.get());
                    }
                },
            );
            (keys, selected, sort, files, table.build(&ui))
        });
        id.set(table.raw());
        LISTS.with(|l| {
            l.borrow_mut().insert(table.raw(), ListState { keys, selected, set, sort, handle, files: Some(files) })
        });
        free_with_node(&ui, table, owner);
        Ok(table.raw())
    })
    .unwrap_or(0)
}

/// Shows the table sorted by a sortable column, descending if
/// `descending`; not reported back as the user's.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_table_set_sort(id: u32, column: usize, descending: bool) -> bool {
    guard(|| {
        let (sort, last) = list(id, |l| l.sort.clone())?.ok_or_else(|| format!("table {id} has no sortable column"))?;
        let order = if descending { SortOrder::Descending } else { SortOrder::Ascending };
        let now = Sort { by: column, order };
        last.set(now);
        sort.set(now);
        Ok(())
    })
    .is_some()
}

// Drawn widgets.

/// What a drawn widget asks of its caller.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MitsuamiDrawnCallbacks {
    /// Draws the widget, `width` by `height` points, into the canvas with
    /// the `mitsuami_canvas_*` functions, and calls nothing else: the `Ui`
    /// is laying out. It's called again on a new size, new metrics (dark
    /// mode needn't: semantic colours follow it) and after
    /// `mitsuami_drawn_redraw`.
    pub draw: extern "C" fn(*mut c_void, u32, *mut MitsuamiCanvas, f32, f32),
    pub user: *mut c_void,
}

/// Where a drawn widget draws, while its `draw` runs.
pub struct MitsuamiCanvas(Canvas<'static>);

/// The accessibility actions a drawn widget takes, or-ed: each comes as an
/// `A11yAction` event with its bit.
#[repr(u32)]
pub enum MitsuamiDrawnAction {
    Activate = 1,
    /// `text` has the value, as read out.
    SetValue = 2,
    Increment = 4,
    Decrement = 8,
}

fn action_bit(action: &A11yAction) -> u32 {
    match action {
        A11yAction::Activate => MitsuamiDrawnAction::Activate as u32,
        A11yAction::SetValue(_) => MitsuamiDrawnAction::SetValue as u32,
        A11yAction::Increment => MitsuamiDrawnAction::Increment as u32,
        A11yAction::Decrement => MitsuamiDrawnAction::Decrement as u32,
        _ => 0,
    }
}

/// A widget the caller draws. Its look is the caller's, so its props are
/// what the core needs: its size, its semantics, and a generation that
/// changes when the caller's state does, to draw it again.
#[derive(Clone)]
struct DrawnProps {
    name: Rc<str>,
    callbacks: Rc<DrawnCallbacks>,
    size: Size,
    role: Role,
    value: Option<String>,
    actions: u32,
    generation: u64,
}

struct DrawnCallbacks {
    callbacks: MitsuamiDrawnCallbacks,
    node: Cell<u32>,
}

impl PartialEq for DrawnProps {
    fn eq(&self, other: &DrawnProps) -> bool {
        Rc::ptr_eq(&self.callbacks, &other.callbacks)
            && (self.size, self.role, &self.value, self.actions, self.generation)
                == (other.size, other.role, &other.value, other.actions, other.generation)
    }
}

impl std::fmt::Debug for DrawnProps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.value {
            Some(value) => write!(f, "{} {value:?}", self.name),
            None => f.write_str(&self.name),
        }
    }
}

/// What an accessibility action means for a drawn widget: the caller says.
#[derive(Clone, Debug, PartialEq)]
struct DrawnAction(A11yAction);

struct FfiDrawn;

impl CustomWidget for FfiDrawn {
    const NAME: &'static str = "Drawn";
    type Props = DrawnProps;
    type Event = DrawnAction;

    fn a11y(props: &DrawnProps) -> A11yProps {
        A11yProps { value: props.value.clone(), ..A11yProps::new(props.role) }
    }

    fn action(props: &DrawnProps, action: &A11yAction) -> Option<DrawnAction> {
        (props.actions & action_bit(action) != 0).then(|| DrawnAction(action.clone()))
    }
}

impl Drawn for FfiDrawn {
    fn measure(props: &DrawnProps, _request: &MeasureRequest, _metrics: &PlatformMetrics) -> Size {
        props.size
    }

    fn draw(props: &DrawnProps, canvas: &mut Canvas) {
        let size = canvas.size();
        let cb = &props.callbacks;
        // The canvas only lives through the call; the caller can't keep it.
        let canvas = canvas as *mut Canvas as *mut MitsuamiCanvas;
        (cb.callbacks.draw)(cb.callbacks.user, cb.node.get(), canvas, size.width, size.height);
    }
}

impl Render for FfiDrawn {
    fn renderer() -> Renderer<Self> {
        Renderer::drawn()
    }
}

struct DrawnState {
    props: Signal<DrawnProps>,
}

fn drawn(id: u32) -> Result<Signal<DrawnProps>, String> {
    DRAWN.with(|d| d.borrow().get(&id).map(|d| d.props)).ok_or_else(|| format!("node {id} isn't drawn"))
}

/// Makes a widget the caller draws, `width` by `height` points unless its
/// style sizes it; `name` is what trees and snapshots call it. It gets
/// `Pointer` events, and is a group to assistive technology until
/// `mitsuami_drawn_set_semantics` says otherwise; 0 if it fails.
///
/// # Safety
/// The name is as [`string`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_create_drawn(
    name: MitsuamiStr,
    callbacks: MitsuamiDrawnCallbacks,
    width: f32,
    height: f32,
) -> u32 {
    guard(|| {
        let ui = ui()?;
        let name = unsafe { string(name.ptr, name.len)? };
        let callbacks = Rc::new(DrawnCallbacks { callbacks, node: Cell::new(0) });
        let owner = Owner::new_root();
        let (props, id) = owner.with(|| {
            let props = signal(DrawnProps {
                name: name.into(),
                callbacks: callbacks.clone(),
                size: Size::new(width, height),
                role: Role::Group,
                value: None,
                actions: 0,
                generation: 0,
            });
            (props, Custom::<FfiDrawn>::new(move || props.get()).build(&ui))
        });
        callbacks.node.set(id.raw());
        DRAWN.with(|d| d.borrow_mut().insert(id.raw(), DrawnState { props }));
        free_with_node(&ui, id, owner);
        Ok(id.raw())
    })
    .unwrap_or(0)
}

/// What a drawn widget is to assistive technology: `role` (`Group`,
/// `Image`, `Button`, `Slider`: 0 to 3), its value as read out (empty:
/// none), and the actions it takes (`MitsuamiDrawnAction` bits). Its name
/// is the `A11yLabel` text prop.
///
/// # Safety
/// The value is as [`string`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_drawn_set_semantics(id: u32, role: u32, value: MitsuamiStr, actions: u32) -> bool {
    guard(|| {
        let value = unsafe { string(value.ptr, value.len)? };
        let role = match role {
            0 => Role::Group,
            1 => Role::Image,
            2 => Role::Button,
            3 => Role::Slider,
            _ => return Err(format!("bad drawn role {role}")),
        };
        drawn(id)?.update(|p| {
            p.role = role;
            p.value = (!value.is_empty()).then_some(value);
            p.actions = actions;
        });
        Ok(())
    })
    .is_some()
}

/// A drawn widget's size, in points, unless its style sizes it.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_drawn_set_size(id: u32, width: f32, height: f32) -> bool {
    guard(|| {
        drawn(id)?.update(|p| p.size = Size::new(width, height));
        Ok(())
    })
    .is_some()
}

/// Draws a drawn widget again, once the caller's state has changed.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_drawn_redraw(id: u32) -> bool {
    guard(|| {
        drawn(id)?.update(|p| p.generation += 1);
        Ok(())
    })
    .is_some()
}

/// # Safety
/// `canvas` is the one `draw` was given, while it runs.
unsafe fn canvas<'a>(canvas: *mut MitsuamiCanvas) -> Result<&'a mut Canvas<'static>, String> {
    if canvas.is_null() {
        return Err("null canvas".to_string());
    }
    Ok(unsafe { &mut (*canvas).0 })
}

fn paint(canvas: &mut Canvas, shape: Shape, stroke: f32, c: MitsuamiColor) -> Result<(), String> {
    match stroke > 0.0 {
        true => canvas.stroke(shape, color(c)?, stroke),
        false => canvas.fill(shape, color(c)?),
    }
    Ok(())
}

/// Fills a rectangle, rounded by `radius`, or strokes it with lines
/// `stroke` points wide if that's positive.
///
/// # Safety
/// As [`canvas`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_canvas_rect(
    canvas_: *mut MitsuamiCanvas,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    radius: f32,
    stroke: f32,
    color: MitsuamiColor,
) -> bool {
    guard(|| {
        let rect = Rect::new(x, y, width, height);
        let shape = if radius > 0.0 { Shape::RoundedRect(rect, radius) } else { Shape::Rect(rect) };
        paint(unsafe { canvas(canvas_)? }, shape, stroke, color)
    })
    .is_some()
}

/// Fills the ellipse in a rectangle, or strokes it as for
/// [`mitsuami_canvas_rect`].
///
/// # Safety
/// As [`canvas`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_canvas_ellipse(
    canvas_: *mut MitsuamiCanvas,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    stroke: f32,
    color: MitsuamiColor,
) -> bool {
    guard(|| paint(unsafe { canvas(canvas_)? }, Shape::Ellipse(Rect::new(x, y, width, height)), stroke, color))
        .is_some()
}

/// Fills a path, or strokes it as for [`mitsuami_canvas_rect`]: path data
/// as for [`mitsuami_set_vector_icon`], its view box (or its bounds, if
/// `view_width` isn't positive) fitted in the square of `side` points at
/// `x`, `y`, as an icon of that size. The non-zero rule fills it.
///
/// # Safety
/// As [`canvas`] says; the path data is as [`string`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_canvas_path(
    canvas_: *mut MitsuamiCanvas,
    data: MitsuamiStr,
    view_x: f32,
    view_y: f32,
    view_width: f32,
    view_height: f32,
    x: f32,
    y: f32,
    side: f32,
    stroke: f32,
    color: MitsuamiColor,
) -> bool {
    guard(|| {
        let data = unsafe { string(data.ptr, data.len)? };
        let icon = match view_width > 0.0 {
            true => VectorIcon::with_view_box(&data, Rect::new(view_x, view_y, view_width, view_height))?,
            false => VectorIcon::new(&data)?,
        };
        let at = |p: Point| Point::new(x + p.x, y + p.y);
        let mut path = Path::new();
        // Where the pen is, and where its subpath started: a close goes back there.
        let (mut last, mut start) = (Point::new(x, y), Point::new(x, y));
        for step in icon.steps(side) {
            path = match step {
                PathStep::Move(p) => path.move_to(at(p).x, at(p).y),
                PathStep::Line(p) => path.line_to(at(p).x, at(p).y),
                // The canvas has no quadratic curves: this cubic one is the same.
                PathStep::Quad(c, p) => {
                    let (c, p) = (at(c), at(p));
                    let toward = |from: Point| {
                        Point::new(from.x + (c.x - from.x) * 2.0 / 3.0, from.y + (c.y - from.y) * 2.0 / 3.0)
                    };
                    path.curve_to(toward(last), toward(p), p)
                }
                PathStep::Cubic(c1, c2, p) => path.curve_to(at(c1), at(c2), at(p)),
                PathStep::Close => path.close(),
            };
            last = match step {
                PathStep::Move(p) => {
                    start = at(p);
                    start
                }
                PathStep::Line(p) | PathStep::Quad(_, p) | PathStep::Cubic(_, _, p) => at(p),
                PathStep::Close => start,
            };
        }
        paint(unsafe { canvas(canvas_)? }, Shape::Path(path), stroke, color)
    })
    .is_some()
}

// Alerts and file dialogs. They never block: the answer comes to a
// callback, on the UI thread.

/// Shows an alert on `window` (0: the focused one), its buttons in order
/// of importance, the first the default; `style` is `Info`, `Warning` or
/// `Critical`, 0 to 2; `destructive` is the index of the button that
/// destroys something (Delete), drawn so where the platform's alerts draw
/// one, or negative for none. `answer(user, index)` gets the button chosen.
///
/// # Safety
/// The strings are as [`string`] and [`strings`] say.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_alert(
    window: u32,
    title: MitsuamiStr,
    message: MitsuamiStr,
    buttons: *const MitsuamiStr,
    count: usize,
    style: u32,
    destructive: isize,
    answer: extern "C" fn(*mut c_void, usize),
    user: *mut c_void,
) -> bool {
    let user = user as usize;
    guard(|| {
        let ui = ui()?;
        let (title, message) = unsafe { (string(title.ptr, title.len)?, string(message.ptr, message.len)?) };
        let mut alert = Alert::new(title);
        if !message.is_empty() {
            alert = alert.message(message);
        }
        alert.buttons = unsafe { strings(buttons, count)? };
        alert.style = match style {
            0 => AlertStyle::Info,
            1 => AlertStyle::Warning,
            2 => AlertStyle::Critical,
            _ => return Err(format!("bad alert style {style}")),
        };
        alert.destructive = match usize::try_from(destructive) {
            Ok(i) if i < count => Some(i),
            Ok(_) => return Err(format!("no button {destructive} of {count} to be destructive")),
            Err(_) => None,
        };
        let reply = ui.alert((window != 0).then(|| node(window)), alert);
        ui.spawn_local(async move {
            let index = reply.await;
            answer(user as *mut c_void, index);
        });
        Ok(())
    })
    .is_some()
}

/// Asks for files to open, or with `folders` for folders, on `window` (0:
/// the focused one), starting in `start_folder` if it's there.
/// `answer(user, paths, count)` gets what was chosen: none if cancelled.
///
/// # Safety
/// The strings are as [`string`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_open_file(
    window: u32,
    title: MitsuamiStr,
    folders: bool,
    multiple: bool,
    start_folder: MitsuamiStr,
    answer: extern "C" fn(*mut c_void, *const MitsuamiStr, usize),
    user: *mut c_void,
) -> bool {
    unsafe {
        mitsuami_open_file_filtered(window, title, folders, multiple, start_folder, std::ptr::null(), 0, answer, user)
    }
}

/// A kind of file an open dialog offers: its name, and its extensions
/// (without the dot); none: every file, as an "All files" choice after the
/// others.
#[repr(C)]
pub struct MitsuamiFileFilter {
    pub name: MitsuamiStr,
    pub extensions: *const MitsuamiStr,
    pub count: usize,
}

/// As [`mitsuami_open_file`], with the kinds of file the dialog offers, the
/// first chosen to start with.
///
/// # Safety
/// As [`mitsuami_open_file`]'s, and `filters` points to `filter_count`
/// filters, each to its `count` extensions.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn mitsuami_open_file_filtered(
    window: u32,
    title: MitsuamiStr,
    folders: bool,
    multiple: bool,
    start_folder: MitsuamiStr,
    filters: *const MitsuamiFileFilter,
    filter_count: usize,
    answer: extern "C" fn(*mut c_void, *const MitsuamiStr, usize),
    user: *mut c_void,
) -> bool {
    let user = user as usize;
    guard(|| {
        let ui = ui()?;
        let (title, start) = unsafe { (string(title.ptr, title.len)?, string(start_folder.ptr, start_folder.len)?) };
        let mut request = OpenFile::new();
        if !title.is_empty() {
            request = request.title(title);
        }
        request.directories = folders;
        request.multiple = multiple;
        request.start_folder = (!start.is_empty()).then(|| start.into());
        let filters =
            if filter_count == 0 { &[][..] } else { unsafe { std::slice::from_raw_parts(filters, filter_count) } };
        for filter in filters {
            let name = unsafe { string(filter.name.ptr, filter.name.len)? };
            let extensions = unsafe { strings(filter.extensions, filter.count)? };
            request = request.filter(FileFilter::new(name, extensions));
        }
        let reply = ui.open_file((window != 0).then(|| node(window)), request);
        ui.spawn_local(async move {
            let paths: Vec<String> =
                reply.await.unwrap_or_default().iter().map(|p| p.to_string_lossy().into_owned()).collect();
            let strs: Vec<MitsuamiStr> = paths.iter().map(|p| MitsuamiStr { ptr: p.as_ptr(), len: p.len() }).collect();
            answer(user as *mut c_void, strs.as_ptr(), strs.len());
        });
        Ok(())
    })
    .is_some()
}

/// A key and its modifiers. `key` is a `MitsuamiKey`; `ch` is the
/// character for `Char` and the number for `F` (1 for F1).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MitsuamiShortcut {
    pub key: u32,
    pub ch: u32,
    /// ⌘ on macOS, Ctrl elsewhere.
    pub primary: bool,
    pub shift: bool,
    pub alt: bool,
}

#[repr(u32)]
pub enum MitsuamiKey {
    Char = 0,
    Enter = 1,
    Escape = 2,
    Tab = 3,
    /// The key that deletes backwards: Delete (⌫) on Apple keyboards.
    Backspace = 4,
    /// The key that deletes forwards.
    Delete = 5,
    Up = 6,
    Down = 7,
    Left = 8,
    Right = 9,
    Home = 10,
    End = 11,
    PageUp = 12,
    PageDown = 13,
    F = 14,
}

fn shortcut(s: &MitsuamiShortcut) -> Result<Shortcut, String> {
    let key = match s.key {
        0 => Key::Char(char::from_u32(s.ch).ok_or_else(|| format!("bad character {}", s.ch))?),
        1 => Key::Enter,
        2 => Key::Escape,
        3 => Key::Tab,
        4 => Key::Backspace,
        5 => Key::Delete,
        6 => Key::Up,
        7 => Key::Down,
        8 => Key::Left,
        9 => Key::Right,
        10 => Key::Home,
        11 => Key::End,
        12 => Key::PageUp,
        13 => Key::PageDown,
        14 => Key::F(u8::try_from(s.ch).map_err(|_| format!("bad function key {}", s.ch))?),
        key => return Err(format!("unknown key {key}")),
    };
    let mut shortcut = if s.primary { Shortcut::primary(key) } else { Shortcut::new(key) };
    if s.shift {
        shortcut = shortcut.shift();
    }
    if s.alt {
        shortcut = shortcut.alt();
    }
    Ok(shortcut)
}

/// The keys a container, list or table takes while it, or a control in
/// it, has keyboard focus and the focused control doesn't use them: each
/// is reported as a `Key` event with its index here. On a text input or
/// search field, the keys it takes before its own editing (the arrows,
/// Return, Escape). None: it takes none.
///
/// # Safety
/// `keys` points to `count` shortcuts.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_set_keys(id: u32, keys: *const MitsuamiShortcut, count: usize) -> bool {
    guard(|| {
        let keys = if count == 0 { &[][..] } else { unsafe { std::slice::from_raw_parts(keys, count) } };
        let keys = keys.iter().map(shortcut).collect::<Result<Vec<_>, _>>()?;
        ui()?.set_prop(node(id), Prop::Keys(keys));
        Ok(())
    })
    .is_some()
}

/// Asks where to save a file, on `window` (0: the focused one), named
/// `name` and starting in `start_folder` if they're given.
/// `answer(user, path, count)` gets the path chosen (`count` 1), or none
/// (`count` 0) if cancelled.
///
/// # Safety
/// The strings are as [`string`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_save_file(
    window: u32,
    title: MitsuamiStr,
    name: MitsuamiStr,
    start_folder: MitsuamiStr,
    answer: extern "C" fn(*mut c_void, *const MitsuamiStr, usize),
    user: *mut c_void,
) -> bool {
    let user = user as usize;
    guard(|| {
        let ui = ui()?;
        let (title, name, start) = unsafe {
            (string(title.ptr, title.len)?, string(name.ptr, name.len)?, string(start_folder.ptr, start_folder.len)?)
        };
        let mut request = SaveFile::new();
        if !title.is_empty() {
            request = request.title(title);
        }
        if !name.is_empty() {
            request = request.name(name);
        }
        request.start_folder = (!start.is_empty()).then(|| start.into());
        let reply = ui.save_file((window != 0).then(|| node(window)), request);
        ui.spawn_local(async move {
            let path = reply.await.map(|p| p.to_string_lossy().into_owned());
            let strs: Vec<MitsuamiStr> = path.iter().map(|p| MitsuamiStr { ptr: p.as_ptr(), len: p.len() }).collect();
            answer(user as *mut c_void, strs.as_ptr(), strs.len());
        });
        Ok(())
    })
    .is_some()
}

/// Puts `text` on the clipboard. The write is issued right away; one the
/// platform refuses is only logged, as there's nothing the app could do.
///
/// # Safety
/// The text is as [`string`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_set_clipboard_text(text: MitsuamiStr) -> bool {
    guard(|| {
        let ui = ui()?;
        let text = unsafe { string(text.ptr, text.len)? };
        let done = ui.set_clipboard_text(&text);
        ui.spawn_local(async move {
            if let Err(e) = done.await {
                eprintln!("mitsuami: the clipboard refused the text: {e:?}");
            }
        });
        Ok(())
    })
    .is_some()
}

/// Reads the clipboard's text: `answer(user, text, count)` gets it
/// (`count` 1), or none (`count` 0) if it holds no text.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_clipboard_text(
    answer: extern "C" fn(*mut c_void, *const MitsuamiStr, usize),
    user: *mut c_void,
) -> bool {
    let user = user as usize;
    guard(|| {
        let ui = ui()?;
        let reply = ui.clipboard_text();
        ui.spawn_local(async move {
            let text = reply.await;
            let strs: Vec<MitsuamiStr> = text.iter().map(|t| MitsuamiStr { ptr: t.as_ptr(), len: t.len() }).collect();
            answer(user as *mut c_void, strs.as_ptr(), strs.len());
        });
        Ok(())
    })
    .is_some()
}

/// Opens `target` in another app, for `window` (0: the focused one): with
/// `url`, a URL in the app set for its scheme (the browser for `https:`);
/// otherwise a path, a file in the app set for its type, a folder in the
/// file manager. A launch that fails is only logged.
///
/// # Safety
/// The target is as [`string`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_launch(window: u32, target: MitsuamiStr, url: bool) -> bool {
    guard(|| {
        let ui = ui()?;
        let target = unsafe { string(target.ptr, target.len)? };
        let target = match url {
            true => Launch::Url(target),
            false => Launch::Path(target.into()),
        };
        let done = ui.launch((window != 0).then(|| node(window)), target);
        ui.spawn_local(async move {
            if let Err(e) = done.await {
                eprintln!("mitsuami: launching failed: {e:?}");
            }
        });
        Ok(())
    })
    .is_some()
}

/// As [`mitsuami_launch`], then `done(user, outcome, message, len)` once the
/// platform has answered: `outcome` 0 opened, 1 the user cancelled (the
/// platform asked which app), 2 no app opens it, 3 it failed, `message`
/// saying why.
///
/// # Safety
/// As [`mitsuami_launch`]'s.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_launch_then(
    window: u32,
    target: MitsuamiStr,
    url: bool,
    done: extern "C" fn(*mut c_void, u32, *const u8, usize),
    user: *mut c_void,
) -> bool {
    let user = user as usize;
    guard(|| {
        let ui = ui()?;
        let target = unsafe { string(target.ptr, target.len)? };
        let target = match url {
            true => Launch::Url(target),
            false => Launch::Path(target.into()),
        };
        let opening = ui.launch((window != 0).then(|| node(window)), target);
        ui.spawn_local(report_service(opening, done, user, "launch"));
        Ok(())
    })
    .is_some()
}

/// What a service's callback gets: 0 done, 1 the user cancelled, 2 the
/// platform doesn't offer it here, 3 it failed, with a message.
async fn report_service(
    service: impl std::future::Future<Output = Result<(), ServiceError>>,
    done: extern "C" fn(*mut c_void, u32, *const u8, usize),
    user: usize,
    what: &str,
) {
    let (outcome, message) = match service.await {
        Ok(()) => (0, String::new()),
        Err(ServiceError::Cancelled) => (1, String::new()),
        Err(ServiceError::Unavailable) => (2, String::new()),
        Err(ServiceError::Failed(why)) => (3, why),
        Err(other) => (3, other.to_string()),
    };
    if guard(|| {
        done(user as *mut c_void, outcome, message.as_ptr(), message.len());
        Ok(())
    })
    .is_none()
    {
        eprintln!("mitsuami: a {what} callback panicked");
    }
}

/// Moves files and folders to the platform's trash, as its file manager
/// would (`window` 0: no window), then `done(user, outcome, message,
/// len)` as for [`mitsuami_launch_then`]: 2 when their disk has no trash,
/// those before the one that failed being in it already.
///
/// # Safety
/// `paths` points to `count` strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_trash(
    window: u32,
    paths: *const MitsuamiStr,
    count: usize,
    done: extern "C" fn(*mut c_void, u32, *const u8, usize),
    user: *mut c_void,
) -> bool {
    let user = user as usize;
    guard(|| {
        let ui = ui()?;
        let paths = unsafe { strings(paths, count)? }.into_iter().map(Into::into).collect();
        let trashing = ui.trash((window != 0).then(|| node(window)), paths);
        ui.spawn_local(report_service(trashing, done, user, "trash"));
        Ok(())
    })
    .is_some()
}

/// Gives a control keyboard focus, as a click or Tab would: a form's field
/// left empty, say. Done at the next commit.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_focus(id: u32) -> bool {
    guard(|| {
        ui()?.focus(node(id));
        Ok(())
    })
    .is_some()
}

/// Focuses a text field or text area and selects its text from `start`
/// to `end`, counted in characters as people see them (grapheme
/// clusters); past its end is cut to it, so `SIZE_MAX` selects to the end.
/// Other controls are only focused. What's typed then replaces the
/// selection. Done at the next commit, so a field just made, in a window
/// just opened, takes it once it's there.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_select_text(id: u32, start: usize, end: usize) -> bool {
    guard(|| {
        if start > end {
            return Err(format!("an empty range {start}..{end}"));
        }
        ui()?.select_text(node(id), start..end);
        Ok(())
    })
    .is_some()
}

/// Captures a window's content, offscreen, as the platform draws it, and
/// writes it to `path` as a PNG, in pixels (the window's scale); then
/// `done(user, ok)`. For tests and tools: no screen-recording permission
/// is needed.
///
/// # Safety
/// The path is as [`string`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_capture_png(
    window: u32,
    path: MitsuamiStr,
    done: extern "C" fn(*mut c_void, bool),
    user: *mut c_void,
) -> bool {
    let user = user as usize;
    guard(|| {
        let ui = ui()?;
        let path = unsafe { string(path.ptr, path.len)? };
        let image = ui.capture(node(window));
        ui.spawn_local(async move {
            let ok = match image.await {
                Ok(image) => write_png(&path, image.width, image.height, &image.rgba).is_ok(),
                Err(e) => {
                    eprintln!("mitsuami: capture failed: {e:?}");
                    false
                }
            };
            done(user as *mut c_void, ok);
        });
        Ok(())
    })
    .is_some()
}

fn write_png(path: &str, width: u32, height: u32, rgba: &[u8]) -> Result<(), png::EncodingError> {
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut encoder = png::Encoder::new(file, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(rgba)
}
