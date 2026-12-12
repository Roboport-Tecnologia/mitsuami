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
    /// Whether a drawn widget's draw callback is running.
    pub(crate) static DRAWING: Cell<bool> = const { Cell::new(false) };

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
    UI.with(|u| u.borrow().as_ref().and_then(WeakUi::upgrade)).ok_or_else(|| {
        "no Ui on this thread: call from the UI thread (mitsuami_run's setup, an event, a timer or a \
             posted callback), or post with mitsuami_post"
            .to_string()
    })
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
    let free = Free(id.raw32(), owner);
    ui.on_event(id, move |_| {
        let _ = &free;
    });
}

/// Runs `f`, turning an error or a panic into `None` and the last error.
fn guard<T>(f: impl FnOnce() -> Result<T, String>) -> Option<T> {
    // A drawn widget's draw callback runs while the core lays out and the
    // platform draws: a call that reached the core from there would panic
    // inside its reactive runtime, which doesn't come back from that.
    if DRAWING.with(Cell::get) {
        LAST_ERROR.with(|e| {
            *e.borrow_mut() =
                b"called from a draw callback, which calls only mitsuami_canvas_* functions: change the tree after it returns"
                    .to_vec()
        });
        return None;
    }
    canvas_guard(f)
}

/// [`guard`] for the canvas functions, which a draw callback calls.
fn canvas_guard<T>(f: impl FnOnce() -> Result<T, String>) -> Option<T> {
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
    NodeId::from_raw(id.into())
}

/// A node's id as the `mitsuami_*` functions give it. The core's ids are 64
/// bits; these functions keep 32 until the `mimi*` API replaces them, and
/// fail (the panic becomes their error) rather than give another node's id.
trait Raw32 {
    fn raw32(self) -> u32;
}

impl Raw32 for NodeId {
    fn raw32(self) -> u32 {
        u32::try_from(self.raw()).expect("a node id past 32 bits: use the mimi API")
    }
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

// The C ABI by area: each module's items are this crate's, as before.
mod dialogs;
mod drawn;
mod events;
mod l10n;
mod lists;
mod native;
mod nodes;
mod notifications;
mod post;
mod props;
mod queries;
mod sidebars;
mod sizes;
mod style;
mod surfaces;
mod tables;
mod timers;
mod trees;
pub use dialogs::*;
pub use drawn::*;
pub use events::*;
pub use l10n::*;
pub use lists::*;
pub use native::*;
pub use nodes::*;
pub use notifications::*;
pub use post::*;
pub use props::*;
pub use queries::*;
pub use sidebars::*;
pub use sizes::*;
pub use style::*;
pub use surfaces::*;
pub use tables::*;
pub use timers::*;
pub use trees::*;
