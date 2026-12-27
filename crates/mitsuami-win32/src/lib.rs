//! Win32 (Windows) backend for mitsuami: the classic common controls, the
//! ones Windows' own control panels and dialogs are made of, with nothing
//! of the Windows App SDK, so an app needs no Windows App Runtime.
//!
//! - Every node is a window (`HWND`). Containers are child windows of our
//!   own class that do no layout; the core places every child with
//!   `SetWindowPos`, in pixels at the window's DPI (per-monitor v2).
//! - Controls are the system's classes (`BUTTON`, `EDIT`, `COMBOBOX`,
//!   `msctls_trackbar32`, `msctls_progress32`, `STATIC`, …), themed: the
//!   backend activates Common Controls 6 at run time, as an app's manifest
//!   would.
//! - Window procedures only queue events; a thread-local registry maps a
//!   control's `HWND` to its node.
//! - [`run`] owns the message loop, and ticks the UI before it sleeps.
//! - No dark mode: the classic controls have none.
//!
//! Chosen with `mitsuami`'s `win32` feature, in place of WinUI 3. It covers
//! the widgets and services its first app uses; `docs/ARCHITECTURE.md`
//! (§15, Win32) lists what isn't there yet.

#[cfg(all(windows, not(target_env = "msvc")))]
compile_error!(concat!(
    "mitsuami on Windows needs the MSVC toolchain (x86_64-pc-windows-msvc). ",
    "Make it the default once with `rustup set default-host x86_64-pc-windows-msvc`, ",
    "or build with `cargo +1.96-x86_64-pc-windows-msvc ...`."
));

#[cfg(all(windows, target_env = "msvc"))]
mod app;
#[cfg(all(windows, target_env = "msvc"))]
mod backend;
/// The generated Win32 bindings (see `bindgen/filter.txt`): the escape
/// hatch for reaching the native controls in a tweak. They cover what
/// this crate uses, not all of Win32.
#[cfg(all(windows, target_env = "msvc"))]
#[allow(
    dead_code,
    non_camel_case_types,
    non_snake_case,
    non_upper_case_globals,
    unused_qualifications,
    clippy::all,
    missing_debug_implementations,
    missing_docs
)]
pub mod bindings;
#[cfg(all(windows, target_env = "msvc"))]
mod chrome;
#[cfg(all(windows, target_env = "msvc"))]
mod dialogs;
#[cfg(all(windows, target_env = "msvc"))]
mod ime;
#[cfg(all(windows, target_env = "msvc"))]
mod keys;
#[cfg(all(windows, target_env = "msvc"))]
mod list;
#[cfg(all(windows, target_env = "msvc"))]
mod locale;
#[cfg(all(windows, target_env = "msvc"))]
mod menus;
#[cfg(all(windows, target_env = "msvc"))]
mod pointer;
#[cfg(all(windows, target_env = "msvc"))]
mod registry;
#[cfg(all(windows, target_env = "msvc"))]
mod runtime;
#[cfg(all(windows, target_env = "msvc"))]
mod services;
#[cfg(all(windows, target_env = "msvc"))]
mod surface;
#[cfg(all(windows, target_env = "msvc"))]
mod tweak;

#[cfg(all(windows, target_env = "msvc"))]
pub use app::{fatal_error, init_for_tests, pump, run, run_with};
#[cfg(all(windows, target_env = "msvc"))]
pub use backend::{BackendOptions, Win32Backend, Win32Handle};
#[cfg(all(windows, target_env = "msvc"))]
pub use tweak::{Control, Tweakable, tweak, tweak_any, tweak_with};

/// The `windows-core` the bindings are written with, for tweaks.
#[cfg(all(windows, target_env = "msvc"))]
pub use windows_core;
