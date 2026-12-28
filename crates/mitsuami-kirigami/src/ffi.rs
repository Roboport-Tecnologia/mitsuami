//! The C++ layer (`cpp/shim.h`) and safe wrappers around it.
//!
//! Qt objects are [`QmlObject`] handles. Qt calls back into Rust through one
//! function, with a key naming a closure registered here; a connection's
//! closure is forgotten when its object is destroyed.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char, c_void};
use std::fmt;
use std::ptr::NonNull;
use std::rc::Rc;

use mitsuami_core::{Cursor, Point, PointerKind, Rect, SystemCursor};

type Raw = *mut c_void;

/// The C++ layer's functions: an `extern` block where it's linked in, and
/// otherwise (`dlopen`) a table filled from the library `shim` loads,
/// behind functions of the same names, so the code calling them is one.
macro_rules! shim {
    ($($(#[$attr:meta])* fn $name:ident($($arg:ident: $ty:ty),* $(,)?) $(-> $ret:ty)?;)*) => {
        #[cfg(not(feature = "dlopen"))]
        unsafe extern "C" {
            $($(#[$attr])* fn $name($($arg: $ty),*) $(-> $ret)?;)*
        }

        /// The layer's functions, from its library.
        #[cfg(feature = "dlopen")]
        pub(crate) struct Shim {
            $($name: unsafe extern "C" fn($($ty),*) $(-> $ret)?,)*
        }

        #[cfg(feature = "dlopen")]
        impl Shim {
            /// Each function from `library`, a handle `dlopen` gave.
            unsafe fn resolve(library: *mut c_void) -> Result<Shim, String> {
                Ok(Shim {
                    // SAFETY: the symbol is the C++ layer's function of
                    // this name, declared as it is here (shim.h).
                    $($name: unsafe {
                        std::mem::transmute::<*mut c_void, unsafe extern "C" fn($($ty),*) $(-> $ret)?>(
                            crate::shim::symbol(library, concat!(stringify!($name), "\0"))?,
                        )
                    },)*
                })
            }
        }

        $(
            // As many arguments as the C function, which clippy doesn't count.
            #[cfg(feature = "dlopen")]
            #[allow(clippy::too_many_arguments)]
            $(#[$attr])*
            unsafe fn $name($($arg: $ty),*) $(-> $ret)? {
                unsafe { (shim().$name)($($arg),*) }
            }
        )*
    };
}

/// The layer's functions, its library loaded the first time they're asked
/// for.
///
/// # Panics
///
/// If it can't load: Kirigami was chosen where `available` said it can't run.
#[cfg(feature = "dlopen")]
fn shim() -> &'static Shim {
    loaded().unwrap_or_else(|why| panic!("mitsuami: Kirigami can't run here: {why}"))
}

/// [`shim`], or why its library can't load.
#[cfg(feature = "dlopen")]
pub(crate) fn loaded() -> Result<&'static Shim, &'static str> {
    static SHIM: std::sync::OnceLock<Result<Shim, String>> = std::sync::OnceLock::new();
    // SAFETY: `open` gives a handle that stays open for the process.
    SHIM.get_or_init(|| unsafe { Shim::resolve(crate::shim::open()?) }).as_ref().map_err(String::as_str)
}

shim! {
    fn mq_probe(missing: *mut *mut c_char) -> i32;
    fn mq_init(callback: extern "C" fn(u64, i32, f64, f64));
    fn mq_is_initialized() -> i32;
    fn mq_is_exiting() -> i32;
    fn mq_process_events();
    fn mq_exec();
    fn mq_pump(timeout_ms: i32) -> i32;
    fn mq_quit();
    fn mq_fatal_error(title: *const c_char, message: *const c_char);
    fn mq_test_accept_next_fatal_error();
    fn mq_test_accepted_fatal_error(title: *mut *mut c_char, message: *mut *mut c_char) -> i32;
    fn mq_watch_loop(key: u64);
    fn mq_watch_session_end(key: u64);
    fn mq_keep_session();
    fn mq_wake();
    fn mq_timer_new(key: u64) -> Raw;
    fn mq_timer_start(timer: Raw, ms: i32);
    fn mq_timer_stop(timer: Raw);
    fn mq_set_app_font(family: *const c_char, point_size: f64);
    fn mq_set_color_scheme(path: *const c_char);
    fn mq_device_pixel_ratio() -> f64;

    fn mq_load_in(qml: *const c_char, parent: Raw, cache: bool, error: *mut *mut c_char) -> Raw;
    fn mq_destroy(object: Raw);
    fn mq_delete_later(object: Raw);
    fn mq_find_child(object: Raw, name: *const c_char) -> Raw;
    fn mq_find_by_str(object: Raw, property: *const c_char, value: *const c_char) -> Raw;
    fn mq_named_children(object: Raw, visit: extern "C" fn(*mut c_void, *const c_char, Raw), context: *mut c_void);
    fn mq_set_parent_item(item: Raw, parent: Raw, index: i32);
    fn mq_child_count(item: Raw) -> i32;
    fn mq_child_at(item: Raw, index: i32) -> Raw;
    fn mq_has_context(object: Raw) -> bool;
    fn mq_set_geometry(item: Raw, x: f64, y: f64, w: f64, h: f64);
    fn mq_polish_items(window: Raw);
    fn mq_map_to_scene(item: Raw, x: *mut f64, y: *mut f64);
    fn mq_invoke(object: Raw, method: *const c_char) -> i32;
    fn mq_select_text(object: Raw, start: i32, end: i32);
    fn mq_set_node(object: Raw, node: u64);
    fn mq_node_of(object: Raw) -> u64;

    fn mq_set_str(o: Raw, name: *const c_char, value: *const c_char);
    fn mq_get_str(o: Raw, name: *const c_char) -> *mut c_char;
    fn mq_free(s: *mut c_char);
    fn mq_set_bool(o: Raw, name: *const c_char, value: i32);
    fn mq_get_bool(o: Raw, name: *const c_char) -> i32;
    fn mq_set_real(o: Raw, name: *const c_char, value: f64);
    fn mq_get_real(o: Raw, name: *const c_char) -> f64;
    fn mq_set_int(o: Raw, name: *const c_char, value: i32);
    fn mq_get_int(o: Raw, name: *const c_char) -> i32;
    fn mq_set_object(o: Raw, name: *const c_char, value: Raw);
    fn mq_get_object(o: Raw, name: *const c_char) -> Raw;
    fn mq_set_str_list(o: Raw, name: *const c_char, items: *const *const c_char, count: i32);
    fn mq_get_str_list(o: Raw, name: *const c_char) -> *mut c_char;
    fn mq_set_url(o: Raw, name: *const c_char, url: *const c_char);
    fn mq_get_paths(o: Raw, name: *const c_char) -> *mut c_char;
    fn mq_font_px(o: Raw, name: *const c_char) -> f64;

    fn mq_connect(object: Raw, signal: *const c_char, key: u64) -> i32;
    fn mq_connect_once(object: Raw, signal: *const c_char, key: u64) -> i32;
    fn mq_connect_receiver(object: Raw, signal: *const c_char, key: u64) -> Raw;
    fn mq_disconnect(receiver: Raw);
    fn mq_watch_close(window: Raw, key: u64);
    fn mq_focus_item(window: Raw) -> Raw;
    fn mq_force_focus(item: Raw);
    fn mq_set_tab_order(window: Raw, items: *const Raw, count: i32);
    fn mq_a11y_action(item: Raw, action: *const c_char) -> i32;
    fn mq_key(window: Raw, key: i32, modifiers: i32, text: *const c_char) -> i32;
    fn mq_key_filter_new(item: Raw, key: u64) -> Raw;
    fn mq_key_filter_set(filter: Raw, keys: *const i32, modifiers: *const i32, count: i32);
    fn mq_click(window: Raw, x: f64, y: f64);

    fn mq_drawn_new(key: u64) -> Raw;
    fn mq_drawn_set_ops(item: Raw, ops: *const f32, count: i32);
    fn mq_grab(
        window: Raw,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        rgba: *mut *mut u8,
        width: *mut i32,
        height: *mut i32,
        scale: *mut f64,
    ) -> i32;
    fn mq_free_pixels(rgba: *mut u8);
    fn mq_pixels_set(key: u64, rgba: *const u8, width: i32, height: i32);
    fn mq_pixels_remove(key: u64);
    fn mq_set_url_str(o: Raw, name: *const c_char, url: *const c_char);

    fn mq_clipboard_text() -> *mut c_char;
    fn mq_set_clipboard_text(text: *const c_char);
    fn mq_trash(path: *const c_char) -> *mut c_char;
    fn mq_open_url(url: *const c_char) -> i32;
    fn mq_drag_files(area: Raw, uris: *const c_char, drop: i32);
    fn mq_drag_leave(area: Raw);
    fn mq_set_notify_callback(callback: extern "C" fn(u64, i32, u32, u32, *const c_char));
    fn mq_watch_notifications(key: u64) -> i32;
    fn mq_notify(key: u64, replaces: u32, title: *const c_char, body: *const c_char);
    fn mq_close_notification(id: u32);
    fn mq_raise_app(token: *const c_char);
    fn mq_set_activation_token(token: *const c_char);
    fn mq_loop_runs_glib() -> i32;
    fn mq_set_reopen_callback(
        callback: extern "C" fn(*const *const c_char, i32, *const c_char, *const *const c_char, i32),
    );
    fn mq_claim_instance(
        id: *const c_char,
        token: *const c_char,
        startup_id: *const c_char,
        args: *const *const c_char,
        nargs: i32,
        cwd: *const c_char,
        error: *mut *mut c_char,
    ) -> i32;
    fn mq_file_icon(icon: Raw, path: *const c_char);
    fn mq_file_icon_by_name(icon: Raw, path: *const c_char, folder: i32);
    fn mq_file_icon_loads() -> i32;
    fn mq_add_icon_fallback_path(path: *const c_char);

    fn mq_ui_languages(locale: *const c_char) -> *mut c_char;
    fn mq_format_number(
        locale: *const c_char,
        value: f64,
        decimals: i32,
        grouping: i32,
        integer_digits: i32,
        currency: *const c_char,
    ) -> *mut c_char;
    fn mq_format_date_time(locale: *const c_char, msecs: i64, date: i32, time: i32, utc: i32) -> *mut c_char;
    fn mq_set_app_locale(language: *const c_char, rtl: i32);
    fn mq_set_mirrored(item: Raw, on: i32) -> i32;
    fn mq_mirrored(item: Raw) -> i32;

    fn mq_platform_has_surfaces() -> i32;
    fn mq_wayland_display() -> Raw;
    fn mq_window_wl_surface(window: Raw) -> Raw;
    fn mq_item_window(item: Raw) -> Raw;
    fn mq_window_dpr(window: Raw) -> f64;
    fn mq_window_margins(window: Raw, left: *mut i32, top: *mut i32);
    fn mq_window_xid(window: Raw) -> u64;
    fn mq_window_keyboard_grab(window: Raw, on: i32) -> i32;
    fn mq_window_active(window: Raw) -> i32;

    fn mq_rows_new(parent: Raw, columns: i32) -> Raw;
    fn mq_rows_insert(model: Raw, at: i32, keys: *const u64, count: i32);
    fn mq_rows_remove(model: Raw, at: i32, count: i32);
    fn mq_rows_move(model: Raw, from: i32, count: i32, to: i32);
    fn mq_rows_reset(model: Raw, keys: *const u64, count: i32);
    fn mq_rows_set_columns(model: Raw, count: i32);

    fn mq_tree_new(parent: Raw) -> Raw;
    fn mq_tree_insert(model: Raw, parent: u64, at: i32, keys: *const u64, expandable: *const u8, count: i32);
    fn mq_tree_remove(model: Raw, parent: u64, at: i32, count: i32);
    fn mq_tree_move(model: Raw, parent: u64, from: i32, count: i32, to: i32);

    fn mq_set_input_callback(callback: extern "C" fn(u64, i32, i32, i32, f64, f64, *const c_char, u32));
    fn mq_set_gone_callback(callback: extern "C" fn(Raw));
    fn mq_watch_gone(object: Raw);
    fn mq_surface_input_new(parent: Raw, key: u64) -> Raw;
    fn mq_surface_input_configure(item: Raw, takes: i32, grabbed: i32, locked: i32);
    fn mq_surface_key(window: Raw, key: i32, scan_code: u32, text: *const c_char);
    fn mq_surface_input_text(item: Raw, on: i32);
    fn mq_surface_input_method(item: Raw, on: i32);
    fn mq_surface_input_caret(item: Raw, has: i32, x: f64, y: f64, width: f64, height: f64);
    fn mq_surface_commit(item: Raw, text: *const c_char);
    fn mq_surface_compose(item: Raw, text: *const c_char);
    #[allow(clippy::too_many_arguments)]
    fn mq_surface_input_cursor(
        item: Raw,
        kind: i32,
        rgba: *const u8,
        width: i32,
        height: i32,
        scale: f64,
        hot_x: i32,
        hot_y: i32,
    );
    fn mq_set_app_info(id: *const c_char, name: *const c_char, icon: *const u8, icon_len: i32);
    fn mq_app_id() -> *mut c_char;
    fn mq_app_name() -> *mut c_char;
    fn mq_window_icon(window: Raw, name: *mut *mut c_char, width: *mut i32, height: *mut i32) -> i32;
    fn mq_window_states(window: Raw) -> i32;
    fn mq_window_set_states(window: Raw, states: i32);
    fn mq_window_available_size(window: Raw, width: *mut f64, height: *mut f64) -> i32;
    fn mq_screen_available_at(
        window: Raw,
        x: i32,
        y: i32,
        left: *mut i32,
        top: *mut i32,
        width: *mut i32,
        height: *mut i32,
    ) -> i32;
}

// ------------------------------------------------------------- callbacks

/// What Qt reports to a registered closure.
#[derive(Clone, Debug)]
pub(crate) enum Callback {
    Signal,
    Pointer(PointerKind, Point),
    Close,
    BeforeWait,
    Timer,
    /// Input on a GPU surface's input item (`MQ_KEY_DOWN`…).
    Input(SurfaceEvent),
    /// A node took the key at this index of its keys.
    Key(usize),
    /// What the notification server answered or says.
    Notification(NotificationEvent),
}

/// What the notification server answers a request (the first three), or
/// says of a notification by its id: see `mq_notify_callback`.
#[derive(Clone, Debug)]
pub(crate) enum NotificationEvent {
    Shown(u32),
    Unavailable,
    Failed(String),
    /// The activation token for the action that follows.
    Token(u32, String),
    /// The user invoked an action (`default`: clicked it).
    Action(u32, String),
    /// It went, for this reason (the freedesktop.org spec's numbers).
    Closed(u32, u32),
}

/// What a GPU surface's input item reports: see `mq_input_callback`.
#[derive(Clone, Debug)]
pub(crate) struct SurfaceEvent {
    pub kind: i32,
    pub code: i32,
    pub flags: i32,
    pub x: f64,
    pub y: f64,
    /// What a key typed, or an input method committed.
    pub text: Option<String>,
    /// The character a key types unmodified.
    pub unmodified: Option<char>,
}

type Handler = Rc<dyn Fn(Callback)>;

thread_local! {
    static HANDLERS: RefCell<HashMap<u64, Handler>> = RefCell::new(HashMap::new());
    static NEXT_KEY: Cell<u64> = const { Cell::new(1) };
}

pub(crate) fn register(handler: impl Fn(Callback) + 'static) -> u64 {
    let key = NEXT_KEY.with(|k| k.replace(k.get() + 1));
    HANDLERS.with(|h| h.borrow_mut().insert(key, Rc::new(handler)));
    key
}

pub(crate) fn unregister(key: u64) {
    let _ = HANDLERS.try_with(|h| h.borrow_mut().remove(&key));
}

extern "C" fn dispatch(key: u64, kind: i32, x: f64, y: f64) {
    let point = Point::new(x as f32, y as f32);
    let callback = match kind {
        0 => Callback::Signal,
        1 => return unregister(key),
        2 => Callback::Pointer(PointerKind::Down, point),
        3 => Callback::Pointer(PointerKind::Up, point),
        4 => Callback::Close,
        5 => Callback::BeforeWait,
        6 => Callback::Timer,
        7 => Callback::Key(x as usize),
        _ => return,
    };
    // Qt may call back while the process tears down, after thread-locals.
    let Ok(Some(handler)) = HANDLERS.try_with(|h| h.borrow().get(&key).cloned()) else { return };
    // Not borrowed while it runs: handlers may connect or disconnect.
    handler(callback);
}

extern "C" fn dispatch_input(
    key: u64,
    kind: i32,
    code: i32,
    flags: i32,
    x: f64,
    y: f64,
    text: *const c_char,
    character: u32,
) {
    let Ok(Some(handler)) = HANDLERS.try_with(|h| h.borrow().get(&key).cloned()) else { return };
    // SAFETY: the shim's UTF-8, alive for the call.
    let text = (!text.is_null()).then(|| unsafe { CStr::from_ptr(text) }.to_string_lossy().into_owned());
    let unmodified = char::from_u32(character).filter(|c| *c != '\0');
    handler(Callback::Input(SurfaceEvent { kind, code, flags, x, y, text, unmodified }));
}

extern "C" fn dispatch_notify(key: u64, kind: i32, id: u32, reason: u32, text: *const c_char) {
    // SAFETY: the shim's UTF-8, alive for the call.
    let text =
        if text.is_null() { String::new() } else { unsafe { CStr::from_ptr(text) }.to_string_lossy().into_owned() };
    let (event, answer) = match kind {
        0 => (NotificationEvent::Shown(id), true),
        1 => (NotificationEvent::Unavailable, true),
        2 => (NotificationEvent::Failed(text), true),
        3 => (NotificationEvent::Token(id, text), false),
        4 => (NotificationEvent::Action(id, text), false),
        5 => (NotificationEvent::Closed(id, reason), false),
        _ => return,
    };
    let Ok(Some(handler)) = HANDLERS.try_with(|h| h.borrow().get(&key).cloned()) else { return };
    // A request's key is answered once.
    if answer {
        unregister(key);
    }
    handler(Callback::Notification(event));
}

// ------------------------------------------------------------ application

/// Whether Kirigami's QML modules and KDE's style are installed, or what's
/// missing (`mq_probe`).
pub(crate) fn probe() -> Result<(), String> {
    let mut missing = std::ptr::null_mut();
    if unsafe { mq_probe(&mut missing) } != 0 {
        return Ok(());
    }
    Err(owned(missing))
}

pub(crate) fn init() {
    unsafe {
        mq_init(dispatch);
        mq_set_input_callback(dispatch_input);
        mq_set_gone_callback(gone);
        mq_set_notify_callback(dispatch_notify);
    }
}

pub(crate) fn is_initialized() -> bool {
    unsafe { mq_is_initialized() != 0 }
}

/// The process is exiting: Qt is being torn down, and must not be touched.
pub(crate) fn is_exiting() -> bool {
    unsafe { mq_is_exiting() != 0 }
}

pub(crate) fn process_events() {
    unsafe { mq_process_events() }
}

pub(crate) fn exec() {
    unsafe { mq_exec() }
}

/// Turns Qt's loop from outside, waiting up to `wait` first (`None`: as
/// long as it takes); whether anything was handled.
pub(crate) fn pump(wait: Option<std::time::Duration>) -> bool {
    let ms = match wait {
        None => -1,
        Some(wait) => wait.as_nanos().div_ceil(1_000_000).min(i32::MAX as u128) as i32,
    };
    unsafe { mq_pump(ms) != 0 }
}

pub(crate) fn quit() {
    unsafe { mq_quit() }
}

pub(crate) fn fatal_error(title: &str, message: &str) {
    let (title, message) = (c(title), c(message));
    unsafe { mq_fatal_error(title.as_ptr(), message.as_ptr()) }
}

pub(crate) fn test_accept_next_fatal_error() {
    unsafe { mq_test_accept_next_fatal_error() }
}

/// What the fatal error accepted after `test_accept_next_fatal_error`
/// showed, or `None` if none was.
pub(crate) fn test_accepted_fatal_error() -> Option<(String, String)> {
    let (mut title, mut message) = (std::ptr::null_mut(), std::ptr::null_mut());
    if unsafe { mq_test_accepted_fatal_error(&mut title, &mut message) } == 0 {
        return None;
    }
    Some((owned(title), owned(message)))
}

/// Calls `f` whenever the event loop is about to sleep.
pub(crate) fn watch_loop(f: impl Fn() + 'static) {
    let key = register(move |_| f());
    unsafe { mq_watch_loop(key) }
}

/// Calls `keep` when the session ends (logging out); it returns whether
/// the app stays, which cancels the end.
pub(crate) fn watch_session_end(keep: impl Fn() -> bool + 'static) {
    let key = register(move |_| {
        if keep() {
            unsafe { mq_keep_session() }
        }
    });
    unsafe { mq_watch_session_end(key) }
}

/// Makes the event loop turn. Callable from any thread.
pub(crate) fn wake() {
    unsafe { mq_wake() }
}

/// A signal's connection to a Rust closure (its receiver, which goes with
/// the object that has the signal).
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Connection(QmlObject);

impl Connection {
    /// Ends the connection, and frees its closure; nothing if the object
    /// is gone, which ended it.
    pub(crate) fn disconnect(self) {
        let Some(raw) = self.0.live() else { return };
        unsafe { mq_disconnect(raw) }
    }
}

/// A change to a row model: keys are row keys; `to` is where a moved
/// run's first row ends up.
pub(crate) enum RowEdit<'a> {
    Insert { at: usize, keys: &'a [u64] },
    Remove { at: usize, count: usize },
    Move { from: usize, count: usize, to: usize },
    Reset { keys: &'a [u64] },
    Columns(usize),
}

/// A change to a tree model, to a parent's rows (the top rows' parent is
/// 0): as a row model's, with whether each inserted row opens. Removing a
/// row removes the rows under it.
pub(crate) enum TreeEdit<'a> {
    Insert { parent: u64, at: usize, keys: &'a [u64], expandable: &'a [u8] },
    Remove { parent: u64, at: usize, count: usize },
    Move { parent: u64, from: usize, count: usize, to: usize },
}

/// A single-shot timer. Stopped and freed when dropped.
pub(crate) struct Timer {
    timer: Raw,
    key: u64,
}

impl Timer {
    pub(crate) fn new(f: impl Fn() + 'static) -> Timer {
        let key = register(move |_| f());
        Timer { timer: unsafe { mq_timer_new(key) }, key }
    }

    pub(crate) fn start(&self, ms: i32) {
        unsafe { mq_timer_start(self.timer, ms) }
    }

    pub(crate) fn stop(&self) {
        unsafe { mq_timer_stop(self.timer) }
    }
}

impl Drop for Timer {
    fn drop(&mut self) {
        // Qt is gone at exit.
        if !is_exiting() {
            unsafe { mq_destroy(self.timer) };
        }
        unregister(self.key);
    }
}

pub(crate) fn set_app_font(family: &str, point_size: f64) {
    unsafe { mq_set_app_font(c(family).as_ptr(), point_size) }
}

pub(crate) fn set_color_scheme(path: &std::path::Path) {
    unsafe { mq_set_color_scheme(c(&path.to_string_lossy()).as_ptr()) }
}

pub(crate) fn device_pixel_ratio() -> f64 {
    unsafe { mq_device_pixel_ratio() }
}

/// Whether Qt's platform is Wayland or X11, whose windows GPU surfaces go
/// over (not the offscreen platform).
pub(crate) fn platform_has_surfaces() -> bool {
    unsafe { mq_platform_has_surfaces() != 0 }
}

/// The most a new window's client area can be: the primary screen's
/// available size, in points.
pub(crate) fn primary_available_size() -> Option<(f64, f64)> {
    let (mut width, mut height) = (0.0, 0.0);
    let found = unsafe { mq_window_available_size(std::ptr::null_mut(), &mut width, &mut height) };
    (found != 0).then_some((width, height))
}

/// Qt's `wl_display`, on Wayland.
pub(crate) fn wayland_display() -> Option<NonNull<c_void>> {
    NonNull::new(unsafe { mq_wayland_display() })
}

/// The app's id, display name and icon (encoded); `None` leaves each.
pub(crate) fn set_app_info(id: Option<&str>, name: Option<&str>, icon: Option<&[u8]>) {
    let (id, name) = (id.map(c), name.map(c));
    let icon = icon.unwrap_or_default();
    unsafe {
        mq_set_app_info(
            id.as_ref().map_or(std::ptr::null(), |id| id.as_ptr()),
            name.as_ref().map_or(std::ptr::null(), |name| name.as_ptr()),
            if icon.is_empty() { std::ptr::null() } else { icon.as_ptr() },
            icon.len().min(i32::MAX as usize) as i32,
        )
    }
}

/// The app's desktop file name and display name, empty when unset.
pub(crate) fn app_id_and_name() -> (String, String) {
    unsafe { (owned(mq_app_id()), owned(mq_app_name())) }
}

/// What a window's icon is.
pub(crate) enum WindowIcon {
    Named(String),
    Image { width: u32, height: u32 },
}

pub(crate) fn clipboard_text() -> Option<String> {
    let text = unsafe { mq_clipboard_text() };
    (!text.is_null()).then(|| owned(text))
}

pub(crate) fn set_clipboard_text(text: &str) {
    unsafe { mq_set_clipboard_text(c(text).as_ptr()) }
}

/// Moves an item to the trash; `Err` says why not.
pub(crate) fn trash(path: &str) -> Result<(), String> {
    let why = unsafe { mq_trash(c(path).as_ptr()) };
    if why.is_null() { Ok(()) } else { Err(owned(why)) }
}

/// How many file icons' loads are in progress (see
/// [`QmlObject::load_file_icon`]).
pub(crate) fn file_icon_loads() -> usize {
    unsafe { mq_file_icon_loads() }.max(0) as usize
}

/// Finds icons by name in `dir` too, after the icon theme.
pub(crate) fn add_icon_fallback_path(dir: &std::path::Path) {
    unsafe { mq_add_icon_fallback_path(c(&dir.to_string_lossy()).as_ptr()) }
}

/// Opens a URL, a file's too, in its app; `false` if nothing did.
pub(crate) fn open_url(url: &str) -> bool {
    unsafe { mq_open_url(c(url).as_ptr()) != 0 }
}

/// Calls `f` with what the notification server says of notifications;
/// `false` without a session bus.
pub(crate) fn watch_notifications(f: impl Fn(NotificationEvent) + 'static) -> bool {
    let key = register(move |callback| {
        if let Callback::Notification(event) = callback {
            f(event)
        }
    });
    let watching = unsafe { mq_watch_notifications(key) != 0 };
    if !watching {
        unregister(key);
    }
    watching
}

/// Sends a notification, replacing the server's `replaces` (0 for none),
/// and answers with the server's id for it. May answer before it returns.
pub(crate) fn notify(
    replaces: u32,
    title: &str,
    body: Option<&str>,
    answer: impl FnOnce(Result<u32, mitsuami_core::services::ServiceError>) + 'static,
) {
    use mitsuami_core::services::ServiceError;
    let answer = Cell::new(Some(answer));
    let key = register(move |callback| {
        let result = match callback {
            Callback::Notification(NotificationEvent::Shown(id)) => Ok(id),
            Callback::Notification(NotificationEvent::Unavailable) => Err(ServiceError::Unavailable),
            Callback::Notification(NotificationEvent::Failed(why)) => Err(ServiceError::Failed(why)),
            _ => return,
        };
        if let Some(answer) = answer.take() {
            answer(result);
        }
    });
    let (title, body) = (c(title), body.map(c));
    unsafe { mq_notify(key, replaces, title.as_ptr(), body.as_ref().map_or(std::ptr::null(), |b| b.as_ptr())) }
}

pub(crate) fn close_notification(id: u32) {
    unsafe { mq_close_notification(id) }
}

/// Brings the app forward after a click on its notification, with the
/// server's activation token if it gave one.
pub(crate) fn raise_app(token: Option<&str>) {
    let token = token.map(c);
    unsafe { mq_raise_app(token.as_ref().map_or(std::ptr::null(), |t| t.as_ptr())) }
}

/// Keeps a tray host's activation token for the window that next asks to
/// be active or shows, as Qt's Wayland plugin reads it.
pub(crate) fn set_activation_token(token: &str) {
    let token = c(token);
    unsafe { mq_set_activation_token(token.as_ptr()) }
}

/// Whether Qt's loop runs GLib's sources (GIO's D-Bus) too, as its GLib
/// event dispatcher does: not with `QT_NO_GLIB` set.
pub(crate) fn loop_runs_glib() -> bool {
    unsafe { mq_loop_runs_glib() != 0 }
}

/// What [`claim_instance`] found.
pub(crate) enum Instance {
    /// This process has the id now.
    Primary,
    /// Another has it, and took the launch.
    HandedOver,
    /// No session bus, or the id can't be owned: why.
    Unclaimed(String),
    /// Another has it, and didn't answer: why.
    Failed(String),
}

/// Owns the app id on the session bus, exporting
/// `org.freedesktop.Application`, or hands this launch to the process
/// that owns it.
pub(crate) fn claim_instance(
    id: &str,
    token: Option<&str>,
    startup_id: Option<&str>,
    args: &[std::ffi::OsString],
    cwd: Option<&std::ffi::OsStr>,
) -> Instance {
    let id = c(id);
    let token = token.map(c);
    let startup_id = startup_id.map(c);
    let cwd = cwd.map(c_bytes);
    let args: Vec<CString> = args.iter().map(|arg| c_bytes(arg)).collect();
    let pointers: Vec<*const c_char> = args.iter().map(|arg| arg.as_ptr()).collect();
    let mut error = std::ptr::null_mut();
    let found = unsafe {
        mq_claim_instance(
            id.as_ptr(),
            token.as_ref().map_or(std::ptr::null(), |t| t.as_ptr()),
            startup_id.as_ref().map_or(std::ptr::null(), |t| t.as_ptr()),
            pointers.as_ptr(),
            pointers.len() as i32,
            cwd.as_ref().map_or(std::ptr::null(), |c| c.as_ptr()),
            &mut error,
        )
    };
    let why = || if error.is_null() { String::new() } else { owned(error) };
    match found {
        0 => Instance::Primary,
        1 => Instance::HandedOver,
        2 => Instance::Unclaimed(why()),
        _ => Instance::Failed(why()),
    }
}

/// Where later launches go: the app's `Core::reopen`.
type Reopened = Box<dyn Fn(mitsuami_core::services::Reopen)>;

thread_local! {
    static REOPENED: RefCell<Option<Reopened>> = const { RefCell::new(None) };
}

/// Calls `f` with each later launch the shim hands over.
pub(crate) fn on_reopen(f: impl Fn(mitsuami_core::services::Reopen) + 'static) {
    REOPENED.with(|slot| *slot.borrow_mut() = Some(Box::new(f)));
    unsafe { mq_set_reopen_callback(dispatch_reopen) };
}

extern "C" fn dispatch_reopen(
    args: *const *const c_char,
    nargs: i32,
    cwd: *const c_char,
    files: *const *const c_char,
    nfiles: i32,
) {
    use std::os::unix::ffi::OsStringExt;
    // SAFETY: the shim's arrays, alive for the call: bytes as the launch
    // had them, not necessarily UTF-8.
    let os = |item: *const c_char| std::ffi::OsString::from_vec(unsafe { CStr::from_ptr(item) }.to_bytes().to_vec());
    let list = |items: *const *const c_char, count: i32| -> Vec<std::ffi::OsString> {
        (0..count.max(0) as usize).map(|i| os(unsafe { *items.add(i) })).collect()
    };
    let cwd = (!cwd.is_null()).then(|| std::path::PathBuf::from(os(cwd)));
    let files = list(files, nfiles).into_iter().map(std::path::PathBuf::from).collect();
    let reopen = mitsuami_core::services::Reopen::new(list(args, nargs), cwd, files);
    let _ = REOPENED.try_with(|slot| {
        if let Some(f) = slot.borrow().as_ref() {
            f(reopen);
        }
    });
}

/// The user's languages, from the system locale (KDE's settings) or the
/// one named.
pub(crate) fn ui_languages(locale: Option<&str>) -> Vec<String> {
    let locale = locale.map(c);
    let languages = owned(unsafe { mq_ui_languages(locale.as_ref().map_or(std::ptr::null(), |l| l.as_ptr())) });
    languages.lines().map(str::to_owned).filter(|l| !l.is_empty()).collect()
}

/// A number with this many fraction digits and at least this many integer
/// ones, as the locale writes one: an amount of `currency` (its symbol or
/// code) when there's one.
pub(crate) fn format_number(
    locale: Option<&str>,
    value: f64,
    decimals: usize,
    grouping: bool,
    integer_digits: usize,
    currency: Option<&str>,
) -> String {
    let (locale, currency) = (locale.map(c), currency.map(c));
    let ptr = |s: &Option<CString>| s.as_ref().map_or(std::ptr::null(), |s| s.as_ptr());
    owned(unsafe {
        mq_format_number(
            ptr(&locale),
            value,
            decimals as i32,
            i32::from(grouping),
            integer_digits as i32,
            ptr(&currency),
        )
    })
}

/// A date and time as the locale writes them; styles are 0 (none), 1
/// (short) and 2 (long).
pub(crate) fn format_date_time(locale: Option<&str>, msecs: i64, date: i32, time: i32, utc: bool) -> String {
    let locale = locale.map(c);
    let locale = locale.as_ref().map_or(std::ptr::null(), |l| l.as_ptr());
    owned(unsafe { mq_format_date_time(locale, msecs, date, time, i32::from(utc)) })
}

/// Qt's layout direction and its own strings' language.
pub(crate) fn set_app_locale(language: &str, rtl: bool) {
    unsafe { mq_set_app_locale(c(language).as_ptr(), i32::from(rtl)) }
}

// ---------------------------------------------------------------- objects

/// The platform's own string as the shim takes it: its bytes, cut at a
/// NUL, which none holds.
fn c_bytes(s: &std::ffi::OsStr) -> CString {
    use std::os::unix::ffi::OsStrExt;
    let bytes = s.as_bytes();
    CString::new(bytes.split(|b| *b == 0).next().unwrap_or_default()).unwrap_or_default()
}

fn c(s: &str) -> CString {
    // Qt strings may hold NULs; C strings can't. Cut there.
    CString::new(s.split('\0').next().unwrap_or_default()).unwrap_or_default()
}

fn owned(s: *mut c_char) -> String {
    let text = unsafe { CStr::from_ptr(s) }.to_string_lossy().into_owned();
    unsafe { mq_free(s) };
    text
}

/// A Qt object: a QML item, a window, an action. A handle, not an owner:
/// the backend creates and destroys the objects of its nodes. Once its
/// object is gone a handle is dead: setting does nothing, and reading gives
/// nothing (empty, zero, false, `None`). Apps keep handles (tweaks, native
/// renders), and Qt deletes objects whenever their owner goes.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct QmlObject {
    object: NonNull<c_void>,
    /// Which object at that address: one made later where a deleted one
    /// was gets another.
    serial: u64,
}

impl fmt::Debug for QmlObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "QmlObject({:p})", self.object)
    }
}

/// Hashes an object's address: `LIVE` is looked up on every call.
#[derive(Default)]
struct AddressHasher(u64);

impl std::hash::Hasher for AddressHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 = self.0.rotate_left(8) ^ u64::from(*byte);
        }
    }

    fn write_usize(&mut self, address: usize) {
        // Objects are at least 8-byte aligned.
        self.0 = ((address as u64) >> 3).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    }
}

type Live = HashMap<usize, u64, std::hash::BuildHasherDefault<AddressHasher>>;

thread_local! {
    /// The objects there are handles to, while they live, by address, and
    /// the serial their handles carry. Qt reports each one's `destroyed`
    /// (see `mq_watch_gone`).
    static LIVE: RefCell<Live> = RefCell::default();
    static NEXT_SERIAL: Cell<u64> = const { Cell::new(1) };
}

/// An object is being destroyed: its handles are dead from now on.
/// The named descendants of an object ([`QmlObject::named_children`]),
/// for use before Qt runs again: what they name may go then.
pub(crate) struct Named(HashMap<String, Raw>);

impl Named {
    /// The descendant named `name`; where names repeat, the first found.
    pub(crate) fn get(&self, name: &str) -> Option<QmlObject> {
        self.0.get(name).and_then(|raw| QmlObject::from_raw(*raw))
    }
}

extern "C" fn gone(object: Raw) {
    // Qt may delete objects while the process tears down, after
    // thread-locals: there are no handles to kill then.
    let _ = LIVE.try_with(|live| live.borrow_mut().remove(&(object as usize)));
}

/// Imports every QML snippet gets: Qt Quick, its controls as `QQC2`, its
/// layouts, and Kirigami as `Kirigami`. A snippet may start with more.
pub const IMPORTS: &str =
    "import QtQuick\nimport QtQuick.Controls as QQC2\nimport QtQuick.Layouts\nimport org.kde.kirigami as Kirigami\n";

impl QmlObject {
    /// A handle to an object Qt just gave us, which lives.
    fn from_raw(raw: Raw) -> Option<QmlObject> {
        let object = NonNull::new(raw)?;
        let (serial, new) = LIVE.with(|live| {
            let mut live = live.borrow_mut();
            match live.get(&(raw as usize)) {
                Some(serial) => (*serial, false),
                None => {
                    let serial = NEXT_SERIAL.with(|n| n.replace(n.get() + 1));
                    live.insert(raw as usize, serial);
                    (serial, true)
                }
            }
        });
        if new {
            unsafe { mq_watch_gone(raw) }
        }
        Some(QmlObject { object, serial })
    }

    /// A handle that was never alive, for what can't be made on a dead one.
    fn dead() -> QmlObject {
        QmlObject { object: NonNull::dangling(), serial: 0 }
    }

    /// The object, while it lives. Its `destroyed` comes once its own
    /// class's destructor has run: what that emits (a window's items
    /// letting go of focus) still reaches a live handle, as it reaches Qt.
    fn live(self) -> Option<Raw> {
        let raw = self.object.as_ptr();
        let alive = LIVE.try_with(|live| live.borrow().get(&(raw as usize)) == Some(&self.serial));
        alive.unwrap_or(false).then_some(raw)
    }

    /// Whether its object still lives.
    pub fn is_alive(self) -> bool {
        self.live().is_some()
    }

    /// A handle to a `QObject*` code in another language made, for
    /// bindings; `None` for null.
    ///
    /// # Safety
    /// `raw` is null or a live `QObject*`, on the UI thread.
    pub unsafe fn from_ptr(raw: *mut c_void) -> Option<QmlObject> {
        QmlObject::from_raw(raw)
    }

    /// The `QObject*` itself, for code in other languages; null once it's
    /// gone. Only valid on the UI thread, until Qt deletes the object.
    pub fn as_ptr(self) -> *mut c_void {
        self.live().unwrap_or(std::ptr::null_mut())
    }

    /// Creates an object from QML text, with [`IMPORTS`] in front. Each
    /// distinct text is compiled once.
    ///
    /// # Panics
    ///
    /// If the QML doesn't compile or create: that's a bug in the snippet.
    pub fn load(qml: &str) -> QmlObject {
        QmlObject::create(qml, None)
    }

    /// Like [`QmlObject::load`], with `parent` (an item) as the object's
    /// `parent` from the start. Popups (drawers, dialogs) need it: they
    /// evaluate bindings on their parent as they're created.
    pub fn load_in(qml: &str, parent: QmlObject) -> QmlObject {
        QmlObject::create(qml, Some(parent))
    }

    /// Like [`QmlObject::load`], for QML that comes from outside (another
    /// language's app): QML that doesn't compile or create is Qt's error.
    /// It's compiled each time: an app's text can be new every time, and
    /// kept, every one would stay compiled for good.
    pub fn try_load(qml: &str) -> Result<QmlObject, String> {
        QmlObject::try_create(qml, None, false)
    }

    /// Like [`QmlObject::load_in`] (`load` without a parent), compiled for
    /// this one object and let go: for text that changes with the app's
    /// data (a menu's ids, states and shortcuts), which kept would stay
    /// compiled for good.
    pub(crate) fn load_once(qml: &str, parent: Option<QmlObject>) -> QmlObject {
        QmlObject::create_with(qml, parent, false)
    }

    fn create(qml: &str, parent: Option<QmlObject>) -> QmlObject {
        QmlObject::create_with(qml, parent, true)
    }

    fn create_with(qml: &str, parent: Option<QmlObject>, cache: bool) -> QmlObject {
        QmlObject::try_create(qml, parent, cache)
            .unwrap_or_else(|error| panic!("mitsuami-kirigami: QML error: {error}\n{qml}"))
    }

    fn try_create(qml: &str, parent: Option<QmlObject>, cache: bool) -> Result<QmlObject, String> {
        let text = format!("{IMPORTS}{qml}");
        let parent = parent.and_then(QmlObject::live).unwrap_or(std::ptr::null_mut());
        let mut error = std::ptr::null_mut();
        let object = unsafe { mq_load_in(c(&text).as_ptr(), parent, cache, &mut error) };
        QmlObject::from_raw(object).ok_or_else(|| if error.is_null() { String::new() } else { owned(error) })
    }

    pub(crate) fn drawn(key: u64) -> QmlObject {
        QmlObject::from_raw(unsafe { mq_drawn_new(key) }).expect("a new drawn item")
    }

    pub(crate) fn destroy(self) {
        let Some(raw) = self.live() else { return };
        unsafe { mq_destroy(raw) }
    }

    pub(crate) fn delete_later(self) {
        let Some(raw) = self.live() else { return };
        unsafe { mq_delete_later(raw) }
    }

    /// A descendant (QObject child) by `objectName`.
    pub fn child(self, name: &str) -> Option<QmlObject> {
        let Some(raw) = self.live() else { return Default::default() };
        QmlObject::from_raw(unsafe { mq_find_child(raw, c(name).as_ptr()) })
    }

    /// Every named descendant (QObject child), found in one pass, for
    /// looking up many: [`QmlObject::child`] walks the tree each time.
    pub(crate) fn named_children(self) -> Named {
        extern "C" fn visit(context: *mut c_void, name: *const c_char, object: Raw) {
            let found = unsafe { &mut *context.cast::<HashMap<String, Raw>>() };
            let name = unsafe { CStr::from_ptr(name) }.to_string_lossy().into_owned();
            found.entry(name).or_insert(object);
        }
        let mut found = HashMap::new();
        if let Some(raw) = self.live() {
            unsafe { mq_named_children(raw, visit, (&raw mut found).cast()) };
        }
        Named(found)
    }

    /// A descendant (QObject child) whose property reads as `value`, e.g.
    /// the action whose `text` is `"Quit"`.
    pub fn find(self, property: &str, value: &str) -> Option<QmlObject> {
        let Some(raw) = self.live() else { return Default::default() };
        QmlObject::from_raw(unsafe { mq_find_by_str(raw, c(property).as_ptr(), c(value).as_ptr()) })
    }

    /// Calls a method, signal or slot that takes no arguments.
    pub fn invoke(self, method: &str) -> bool {
        let Some(raw) = self.live() else { return Default::default() };
        unsafe { mq_invoke(raw, c(method).as_ptr()) != 0 }
    }

    /// Selects text of a text field or edit, in UTF-16 units (Qt's
    /// positions); the cursor goes to `end`.
    pub(crate) fn select_text(self, start: i32, end: i32) {
        let Some(raw) = self.live() else { return };
        unsafe { mq_select_text(raw, start, end) }
    }

    /// Mirrors an item and what it's made of (`LayoutMirroring`); `false`
    /// for an item made without QML, which has none.
    pub fn set_mirrored(self, on: bool) -> bool {
        let Some(raw) = self.live() else { return Default::default() };
        unsafe { mq_set_mirrored(raw, i32::from(on)) != 0 }
    }

    pub fn mirrored(self) -> bool {
        let Some(raw) = self.live() else { return Default::default() };
        unsafe { mq_mirrored(raw) != 0 }
    }

    pub fn set_str(self, name: &str, value: &str) {
        let Some(raw) = self.live() else { return };
        unsafe { mq_set_str(raw, c(name).as_ptr(), c(value).as_ptr()) }
    }

    pub fn str(self, name: &str) -> String {
        let Some(raw) = self.live() else { return Default::default() };
        owned(unsafe { mq_get_str(raw, c(name).as_ptr()) })
    }

    pub fn set_bool(self, name: &str, value: bool) {
        let Some(raw) = self.live() else { return };
        unsafe { mq_set_bool(raw, c(name).as_ptr(), value as i32) }
    }

    pub fn bool(self, name: &str) -> bool {
        let Some(raw) = self.live() else { return Default::default() };
        unsafe { mq_get_bool(raw, c(name).as_ptr()) != 0 }
    }

    pub fn set_real(self, name: &str, value: f64) {
        let Some(raw) = self.live() else { return };
        unsafe { mq_set_real(raw, c(name).as_ptr(), value) }
    }

    pub fn real(self, name: &str) -> f64 {
        let Some(raw) = self.live() else { return Default::default() };
        unsafe { mq_get_real(raw, c(name).as_ptr()) }
    }

    pub fn set_int(self, name: &str, value: i32) {
        let Some(raw) = self.live() else { return };
        unsafe { mq_set_int(raw, c(name).as_ptr(), value) }
    }

    pub fn int(self, name: &str) -> i32 {
        let Some(raw) = self.live() else { return Default::default() };
        unsafe { mq_get_int(raw, c(name).as_ptr()) }
    }

    pub fn set_object(self, name: &str, value: Option<QmlObject>) {
        let Some(raw) = self.live() else { return };
        let value = value.and_then(QmlObject::live).unwrap_or(std::ptr::null_mut());
        unsafe { mq_set_object(raw, c(name).as_ptr(), value) }
    }

    pub fn object(self, name: &str) -> Option<QmlObject> {
        let Some(raw) = self.live() else { return Default::default() };
        QmlObject::from_raw(unsafe { mq_get_object(raw, c(name).as_ptr()) })
    }

    pub fn set_str_list(self, name: &str, items: &[String]) {
        let Some(raw) = self.live() else { return };
        let items: Vec<CString> = items.iter().map(|s| c(s)).collect();
        let pointers: Vec<*const c_char> = items.iter().map(|s| s.as_ptr()).collect();
        unsafe { mq_set_str_list(raw, c(name).as_ptr(), pointers.as_ptr(), pointers.len() as i32) }
    }

    pub fn str_list(self, name: &str) -> Vec<String> {
        let Some(raw) = self.live() else { return Default::default() };
        let joined = owned(unsafe { mq_get_str_list(raw, c(name).as_ptr()) });
        joined.lines().map(Into::into).collect()
    }

    pub(crate) fn set_url(self, name: &str, path: &std::path::Path) {
        let Some(raw) = self.live() else { return };
        unsafe { mq_set_url(raw, c(name).as_ptr(), c(&crate::list::absolute_url(path)).as_ptr()) }
    }

    /// Sets a url property from a url, not a path.
    pub(crate) fn set_url_str(self, name: &str, url: &str) {
        let Some(raw) = self.live() else { return };
        unsafe { mq_set_url_str(raw, c(name).as_ptr(), c(url).as_ptr()) }
    }

    /// Shows a file's icon in a `Kirigami.Icon` once its MIME type is
    /// found, off the UI thread; a later file wins.
    pub(crate) fn load_file_icon(self, path: &std::path::Path) {
        let Some(raw) = self.live() else { return };
        unsafe { mq_file_icon(raw, c(&path.to_string_lossy()).as_ptr()) }
    }

    /// Shows the icon of a file of `path`'s type by its name alone, or a
    /// plain folder's, now: nothing is read.
    pub(crate) fn file_icon_by_name(self, path: &std::path::Path, folder: bool) {
        let Some(raw) = self.live() else { return };
        unsafe { mq_file_icon_by_name(raw, c(&path.to_string_lossy()).as_ptr(), folder as i32) }
    }

    /// Drags files over a `DropArea`, or drops them on it, as Qt would tell
    /// it of a real drag, for tests.
    pub(crate) fn drag_files(self, paths: &[std::path::PathBuf], drop: bool) {
        let Some(raw) = self.live() else { return };
        let uris: String = paths.iter().map(|path| crate::list::file_url(path) + "\r\n").collect();
        unsafe { mq_drag_files(raw, c(&uris).as_ptr(), i32::from(drop)) }
    }

    /// Takes a drag off a `DropArea`, for tests.
    pub(crate) fn drag_leave(self) {
        let Some(raw) = self.live() else { return };
        unsafe { mq_drag_leave(raw) }
    }

    /// A `url` or `list<url>` property as local paths.
    pub(crate) fn paths(self, name: &str) -> Vec<std::path::PathBuf> {
        let Some(raw) = self.live() else { return Default::default() };
        let joined = owned(unsafe { mq_get_paths(raw, c(name).as_ptr()) });
        joined.lines().filter_map(crate::list::local_path).collect()
    }

    /// A `font` property's size, in logical pixels.
    pub(crate) fn font_px(self, name: &str) -> f64 {
        let Some(raw) = self.live() else { return Default::default() };
        unsafe { mq_font_px(raw, c(name).as_ptr()) }
    }

    /// Calls `f` whenever the signal fires, for as long as the object
    /// lives. `signal` is a signature: `"clicked()"`. Returns false if the
    /// object has no such signal.
    pub fn connect(self, signal: &str, f: impl Fn() + 'static) -> bool {
        let Some(raw) = self.live() else { return Default::default() };
        let key = register(move |_| f());
        let connected = unsafe { mq_connect(raw, c(signal).as_ptr(), key) != 0 };
        if !connected {
            unregister(key);
        }
        connected
    }

    /// Like [`connect`](Self::connect), until the connection returned is
    /// disconnected. `None` if the object has no such signal.
    pub(crate) fn connection(self, signal: &str, f: impl Fn() + 'static) -> Option<Connection> {
        let raw = self.live()?;
        let key = register(move |_| f());
        let receiver = QmlObject::from_raw(unsafe { mq_connect_receiver(raw, c(signal).as_ptr(), key) });
        if receiver.is_none() {
            unregister(key);
        }
        receiver.map(Connection)
    }

    /// Calls `f` the first time the signal fires; the connection goes then.
    pub(crate) fn connect_once(self, signal: &str, f: impl FnOnce() + 'static) -> bool {
        let Some(raw) = self.live() else { return Default::default() };
        let f = Cell::new(Some(f));
        let key = register(move |_| {
            if let Some(f) = f.take() {
                f()
            }
        });
        let connected = unsafe { mq_connect_once(raw, c(signal).as_ptr(), key) != 0 };
        if !connected {
            unregister(key);
        }
        connected
    }

    // Items.

    /// Makes `self` the visual child of `parent` at `index` (stacking order),
    /// or detaches it.
    pub(crate) fn set_parent_item(self, parent: Option<QmlObject>, index: usize) {
        let Some(raw) = self.live() else { return };
        let parent = parent.and_then(QmlObject::live).unwrap_or(std::ptr::null_mut());
        unsafe { mq_set_parent_item(raw, parent, index as i32) }
    }

    /// Visual children, in stacking order.
    pub fn child_items(self) -> Vec<QmlObject> {
        let Some(raw) = self.live() else { return Default::default() };
        let count = unsafe { mq_child_count(raw) };
        (0..count).filter_map(|i| QmlObject::from_raw(unsafe { mq_child_at(raw, i) })).collect()
    }

    /// Whether it still has its QML context: a view's delegate it let go
    /// has none, until it's deleted.
    pub(crate) fn has_context(self) -> bool {
        let Some(raw) = self.live() else { return Default::default() };
        unsafe { mq_has_context(raw) }
    }

    pub(crate) fn set_geometry(self, x: f64, y: f64, width: f64, height: f64) {
        let Some(raw) = self.live() else { return };
        unsafe { mq_set_geometry(raw, x, y, width, height) }
    }

    /// An item's window, once it's in one.
    pub(crate) fn item_window(self) -> Option<QmlObject> {
        let Some(raw) = self.live() else { return Default::default() };
        QmlObject::from_raw(unsafe { mq_item_window(raw) })
    }

    /// A window's `wl_surface`, on Wayland, while it has one.
    pub(crate) fn wl_surface(self) -> Option<NonNull<c_void>> {
        let Some(raw) = self.live() else { return Default::default() };
        NonNull::new(unsafe { mq_window_wl_surface(raw) })
    }

    /// A window's scale: device pixels to a logical one.
    pub(crate) fn device_pixel_ratio(self) -> f64 {
        let Some(raw) = self.live() else { return Default::default() };
        unsafe { mq_window_dpr(raw) }
    }

    /// Where a window's content starts in its surface, past decorations
    /// Qt draws itself.
    pub(crate) fn content_origin(self) -> (i32, i32) {
        let Some(raw) = self.live() else { return Default::default() };
        let (mut left, mut top) = (0, 0);
        unsafe { mq_window_margins(raw, &mut left, &mut top) };
        (left, top)
    }

    /// A window's XID, on X11.
    pub(crate) fn xid(self) -> Option<u32> {
        let Some(raw) = self.live() else { return Default::default() };
        match unsafe { mq_window_xid(raw) } {
            0 => None,
            xid => u32::try_from(xid).ok(),
        }
    }

    /// Grabs (or lets go of) the keyboard for a window, on X11; whether it
    /// took.
    pub(crate) fn set_keyboard_grab(self, on: bool) -> bool {
        let Some(raw) = self.live() else { return Default::default() };
        unsafe { mq_window_keyboard_grab(raw, on as i32) != 0 }
    }

    /// Whether a window is the active one.
    pub(crate) fn is_active(self) -> bool {
        let Some(raw) = self.live() else { return Default::default() };
        unsafe { mq_window_active(raw) != 0 }
    }

    /// A list's or table's model, owned by `self`: see `mq_rows_new`.
    pub(crate) fn row_model(self, columns: usize) -> QmlObject {
        let Some(raw) = self.live() else { return QmlObject::dead() };
        QmlObject::from_raw(unsafe { mq_rows_new(raw, columns as i32) }).expect("a row model")
    }

    /// Changes a row model (one made with [`row_model`](Self::row_model)).
    pub(crate) fn edit_rows(self, edit: RowEdit<'_>) {
        let Some(raw) = self.live() else { return };
        unsafe {
            match edit {
                RowEdit::Insert { at, keys } => mq_rows_insert(raw, at as i32, keys.as_ptr(), keys.len() as i32),
                RowEdit::Remove { at, count } => mq_rows_remove(raw, at as i32, count as i32),
                RowEdit::Move { from, count, to } => mq_rows_move(raw, from as i32, count as i32, to as i32),
                RowEdit::Reset { keys } => mq_rows_reset(raw, keys.as_ptr(), keys.len() as i32),
                RowEdit::Columns(count) => mq_rows_set_columns(raw, count as i32),
            }
        }
    }

    /// A tree's model, owned by `self`: see `mq_tree_new`.
    pub(crate) fn tree_model(self) -> QmlObject {
        let Some(raw) = self.live() else { return QmlObject::dead() };
        QmlObject::from_raw(unsafe { mq_tree_new(raw) }).expect("a tree model")
    }

    /// Changes a tree model (one made with [`tree_model`](Self::tree_model)).
    pub(crate) fn edit_tree(self, edit: TreeEdit<'_>) {
        let Some(raw) = self.live() else { return };
        unsafe {
            match edit {
                TreeEdit::Insert { parent, at, keys, expandable } => mq_tree_insert(
                    raw,
                    parent,
                    at as i32,
                    keys.as_ptr(),
                    expandable.as_ptr(),
                    keys.len().min(expandable.len()) as i32,
                ),
                TreeEdit::Remove { parent, at, count } => mq_tree_remove(raw, parent, at as i32, count as i32),
                TreeEdit::Move { parent, from, count, to } => {
                    mq_tree_move(raw, parent, from as i32, count as i32, to as i32)
                }
            }
        }
    }

    /// A GPU surface's input item, filling `self` (a focus scope), which
    /// reports to `key`'s closure as [`Callback::Input`].
    pub(crate) fn surface_input(self, key: u64) -> QmlObject {
        let Some(raw) = self.live() else { return QmlObject::dead() };
        QmlObject::from_raw(unsafe { mq_surface_input_new(raw, key) }).expect("an input item")
    }

    pub(crate) fn configure_surface_input(self, takes: bool, grabbed: bool, locked: bool) {
        let Some(raw) = self.live() else { return };
        unsafe { mq_surface_input_configure(raw, takes as i32, grabbed as i32, locked as i32) }
    }

    /// Whether a GPU surface's input item takes text.
    pub(crate) fn set_surface_text_input(self, on: bool) {
        let Some(raw) = self.live() else { return };
        unsafe { mq_surface_input_text(raw, on as i32) }
    }

    /// Whether input methods compose in a GPU surface's input item while it
    /// takes text.
    pub(crate) fn set_surface_input_method(self, on: bool) {
        let Some(raw) = self.live() else { return };
        unsafe { mq_surface_input_method(raw, on as i32) }
    }

    /// Where the caret is on a GPU surface's input item, for input methods.
    pub(crate) fn set_surface_caret(self, caret: Option<Rect>) {
        let Some(raw) = self.live() else { return };
        let (has, r) = (caret.is_some() as i32, caret.unwrap_or_default());
        unsafe { mq_surface_input_caret(raw, has, r.x() as f64, r.y() as f64, r.width() as f64, r.height() as f64) }
    }

    /// A real input method commit, sent to a GPU surface's input item.
    pub(crate) fn surface_commit(self, text: &str) {
        let Some(raw) = self.live() else { return };
        unsafe { mq_surface_commit(raw, c(text).as_ptr()) }
    }

    /// A real input method composition, sent to a GPU surface's input item.
    pub(crate) fn surface_compose(self, text: &str) {
        let Some(raw) = self.live() else { return };
        unsafe { mq_surface_compose(raw, c(text).as_ptr()) }
    }

    /// The cursor over a GPU surface's input item.
    pub(crate) fn set_surface_cursor(self, cursor: &Cursor) {
        let Some(raw) = self.live() else { return };
        unsafe {
            match cursor {
                Cursor::Default => mq_surface_input_cursor(raw, 0, std::ptr::null(), 0, 0, 1.0, 0, 0),
                Cursor::Hidden => mq_surface_input_cursor(raw, 1, std::ptr::null(), 0, 0, 1.0, 0, 0),
                Cursor::Image { pixels, hotspot } => mq_surface_input_cursor(
                    raw,
                    2,
                    pixels.rgba().as_ptr(),
                    pixels.width() as i32,
                    pixels.height() as i32,
                    pixels.scale_factor() as f64,
                    hotspot.x.round() as i32,
                    hotspot.y.round() as i32,
                ),
                Cursor::System(shape) => {
                    mq_surface_input_cursor(raw, 3, std::ptr::null(), qt_cursor_shape(*shape), 0, 1.0, 0, 0)
                }
            }
        }
    }

    /// A window's icon, the app's unless it has its own.
    pub(crate) fn window_icon(self) -> Option<WindowIcon> {
        let Some(raw) = self.live() else { return Default::default() };
        let (mut name, mut width, mut height) = (std::ptr::null_mut(), 0, 0);
        if unsafe { mq_window_icon(raw, &mut name, &mut width, &mut height) } == 0 {
            return None;
        }
        Some(match name.is_null() {
            false => WindowIcon::Named(owned(name)),
            true => WindowIcon::Image { width: width.max(0) as u32, height: height.max(0) as u32 },
        })
    }

    /// A window's `Qt::WindowStates`.
    pub(crate) fn window_states(self) -> i32 {
        let Some(raw) = self.live() else { return Default::default() };
        unsafe { mq_window_states(raw) }
    }

    pub(crate) fn set_window_states(self, states: i32) {
        let Some(raw) = self.live() else { return };
        unsafe { mq_window_set_states(raw, states) }
    }

    /// The most a window's client area can be on its screen, in points.
    pub(crate) fn available_size(self) -> Option<(f64, f64)> {
        let Some(raw) = self.live() else { return Default::default() };
        let (mut width, mut height) = (0.0, 0.0);
        let found = unsafe { mq_window_available_size(raw, &mut width, &mut height) };
        (found != 0).then_some((width, height))
    }

    /// The available geometry (less panels) of the screen at `(x, y)`,
    /// else of the window's, else of the primary one, in pixels: left,
    /// top, width, height.
    pub(crate) fn screen_available_at(self, x: i32, y: i32) -> Option<(i32, i32, i32, i32)> {
        let raw = self.live()?;
        let (mut left, mut top, mut width, mut height) = (0, 0, 0, 0);
        let found = unsafe { mq_screen_available_at(raw, x, y, &mut left, &mut top, &mut width, &mut height) };
        (found != 0).then_some((left, top, width, height))
    }

    /// A real key press and release with a native scan code, delivered to
    /// the focused item.
    pub(crate) fn surface_key(self, key: i32, scan_code: u32, text: &str) {
        let Some(raw) = self.live() else { return };
        unsafe { mq_surface_key(raw, key, scan_code, c(text).as_ptr()) }
    }

    pub(crate) fn map_to_scene(self, point: Point) -> Point {
        let Some(raw) = self.live() else { return Default::default() };
        let (mut x, mut y) = (point.x as f64, point.y as f64);
        unsafe { mq_map_to_scene(raw, &mut x, &mut y) };
        Point::new(x as f32, y as f32)
    }

    pub(crate) fn set_node(self, node: u64) {
        let Some(raw) = self.live() else { return };
        unsafe { mq_set_node(raw, node) }
    }

    /// The node of the nearest item up the tree that stands for one.
    pub(crate) fn node(self) -> Option<u64> {
        let Some(raw) = self.live() else { return Default::default() };
        match unsafe { mq_node_of(raw) } {
            0 => None,
            node => Some(node),
        }
    }

    pub(crate) fn force_focus(self) {
        let Some(raw) = self.live() else { return };
        unsafe { mq_force_focus(raw) }
    }

    /// Runs one of the item's accessible actions (`"Press"`, `"Toggle"`,
    /// `"Increase"`, …), as a screen reader would. False if it has none by
    /// that name.
    pub fn accessible_action(self, action: &str) -> bool {
        let Some(raw) = self.live() else { return Default::default() };
        unsafe { mq_a11y_action(raw, c(action).as_ptr()) == 0 }
    }

    pub(crate) fn set_drawn_ops(self, ops: &[f32]) {
        let Some(raw) = self.live() else { return };
        unsafe { mq_drawn_set_ops(raw, ops.as_ptr(), ops.len() as i32) }
    }

    // Windows.

    /// Polishes every item of the window now, as Qt does before a frame:
    /// layouts (Kirigami's page stack among them) take their sizes.
    pub(crate) fn polish_items(self) {
        let Some(raw) = self.live() else { return };
        unsafe { mq_polish_items(raw) }
    }

    pub(crate) fn watch_close(self, f: impl Fn() + 'static) {
        let Some(raw) = self.live() else { return };
        let key = register(move |_| f());
        unsafe { mq_watch_close(raw, key) }
    }

    pub(crate) fn focus_item(self) -> Option<QmlObject> {
        let Some(raw) = self.live() else { return Default::default() };
        QmlObject::from_raw(unsafe { mq_focus_item(raw) })
    }

    pub(crate) fn set_tab_order(self, items: &[QmlObject]) {
        let Some(raw) = self.live() else { return };
        let items: Vec<Raw> = items.iter().filter_map(|i| i.live()).collect();
        unsafe { mq_set_tab_order(raw, items.as_ptr(), items.len() as i32) }
    }

    /// A real key press and release, delivered to the focused item, with
    /// modifiers held (`MQ_SHIFT`…): whether a shortcut or an item took it.
    pub(crate) fn key(self, key: i32, modifiers: i32, text: &str) -> bool {
        let Some(raw) = self.live() else { return false };
        unsafe { mq_key(raw, key, modifiers, c(text).as_ptr()) != 0 }
    }

    /// A filter of the key presses that come up to this item unaccepted:
    /// `f` hears the index of each that is one of its keys (see
    /// [`set_key_filter`](Self::set_key_filter)). It goes with the item.
    pub(crate) fn key_filter(self, f: impl Fn(usize) + 'static) -> QmlObject {
        let Some(raw) = self.live() else { return QmlObject::dead() };
        let key = register(move |callback| {
            if let Callback::Key(index) = callback {
                f(index)
            }
        });
        QmlObject::from_raw(unsafe { mq_key_filter_new(raw, key) }).expect("a key filter")
    }

    /// A key filter's keys: `Qt::Key` codes, and the modifiers held.
    pub(crate) fn set_key_filter(self, keys: &[(i32, i32)]) {
        let Some(raw) = self.live() else { return };
        let (codes, modifiers): (Vec<i32>, Vec<i32>) = keys.iter().copied().unzip();
        unsafe { mq_key_filter_set(raw, codes.as_ptr(), modifiers.as_ptr(), keys.len() as i32) }
    }

    /// A real primary-button click at a point of the window's scene.
    pub(crate) fn click(self, point: Point) {
        let Some(raw) = self.live() else { return };
        unsafe { mq_click(raw, point.x as f64, point.y as f64) }
    }

    /// Renders the window now; `rect` (logical, scene coordinates) crops.
    pub(crate) fn grab(self, rect: Option<mitsuami_core::Rect>) -> Option<(Vec<u8>, u32, u32, f32)> {
        let Some(raw) = self.live() else { return Default::default() };
        let (x, y, w, h) =
            rect.map_or((0.0, 0.0, -1.0, -1.0), |r| (r.x() as f64, r.y() as f64, r.width() as f64, r.height() as f64));
        let (mut pixels, mut width, mut height, mut scale) = (std::ptr::null_mut(), 0, 0, 1.0);
        let ok = unsafe { mq_grab(raw, x, y, w, h, &mut pixels, &mut width, &mut height, &mut scale) };
        if ok == 0 {
            return None;
        }
        let len = width as usize * height as usize * 4;
        let rgba = unsafe { std::slice::from_raw_parts(pixels, len) }.to_vec();
        unsafe { mq_free_pixels(pixels) };
        Some((rgba, width as u32, height as u32, scale as f32))
    }
}

/// A JavaScript string literal, for values spliced into QML text.
pub(crate) fn js_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 || c == '\u{2028}' || c == '\u{2029}' => {
                out.push_str(&format!("\\u{:04x}", c as u32))
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

// ---------------------------------------------------------------- pixels

thread_local! {
    static NEXT_PIXELS: Cell<u64> = const { Cell::new(1) };
}

/// Pixels handed to QML's image provider, shown by an `Image` whose source
/// is [`url`](Self::url). Each is stored under a key of its own, so a new
/// one is a new url, which QML loads afresh. Dropped with the handle.
pub(crate) struct ProvidedPixels {
    key: u64,
}

impl ProvidedPixels {
    pub(crate) fn new(pixels: &mitsuami_core::Pixels) -> ProvidedPixels {
        let key = NEXT_PIXELS.with(|k| k.replace(k.get() + 1));
        let (width, height) = (pixels.width() as i32, pixels.height() as i32);
        unsafe { mq_pixels_set(key, pixels.rgba().as_ptr(), width, height) };
        ProvidedPixels { key }
    }

    pub(crate) fn url(&self) -> String {
        format!("image://mitsuami/{}", self.key)
    }
}

impl Drop for ProvidedPixels {
    fn drop(&mut self) {
        // Qt is gone at exit.
        if !is_exiting() {
            unsafe { mq_pixels_remove(self.key) }
        }
    }
}

/// Qt's `Qt::CursorShape` for a platform cursor.
fn qt_cursor_shape(shape: SystemCursor) -> i32 {
    match shape {
        SystemCursor::Crosshair => 2,
        SystemCursor::Wait => 3,
        SystemCursor::Text => 4,
        SystemCursor::ResizeNorthSouth => 5,
        SystemCursor::ResizeEastWest => 6,
        SystemCursor::ResizeNorthEastSouthWest => 7,
        SystemCursor::ResizeNorthWestSouthEast => 8,
        SystemCursor::Move => 9,
        SystemCursor::Pointer => 13,
        SystemCursor::NotAllowed => 14,
        SystemCursor::Help => 15,
        SystemCursor::Progress => 16,
    }
}
