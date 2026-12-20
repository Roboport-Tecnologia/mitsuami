//! mitsuami's C API extensions for each platform (mitsuami-ffi's
//! `DESIGN.md` §10): a node's native view to tweak, native views the app
//! makes with the platform's own toolkit, and a GPU surface's native
//! handles. Each module is an extension of its own, with its header and
//! registry fragment; `EXTENSIONS` is this platform's, for a library to
//! list:
//!
//! ```ignore
//! mitsuami_ffi::extensions![; mitsuami_ffi_platform::EXTENSIONS];
//! ```

// The C names: mimiSetGtkTweakROP, userData.
#![allow(non_snake_case, non_camel_case_types)]

use std::ffi::c_void;

use mitsuami::core::{NodeId, Prop, View, WidgetKind};
use mitsuami::raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
use mitsuami::reactive::Owner;
use mitsuami_ffi::extend::{self, Error, Extension, Result};
use mitsuami_ffi::{MIMI_ERROR_FEATURE_UNSUPPORTED, MimiInstance, MimiNode, MimiStructureType, MimiSurface};

/// An error unless the app runs on `toolkit`: a toolkit's native views
/// and tweaks are its own, and where the app picks its toolkit as it
/// starts (`gtk-kde`, `win32-fallback`) the other's extension is there
/// too, but has nothing to tweak.
#[allow(dead_code)]
pub(crate) fn running(toolkit: mitsuami::Toolkit) -> Result<()> {
    let runs = mitsuami::toolkit();
    if runs == toolkit {
        return Ok(());
    }
    Err(Error::new(
        MIMI_ERROR_FEATURE_UNSUPPORTED,
        "toolkit",
        format!(
            "the app runs on {runs:?}, not {toolkit:?}: this extension is {toolkit:?}'s (mimiGetToolkit says which runs)"
        ),
    ))
}

#[cfg(target_os = "macos")]
pub mod appkit_native;
pub mod appkit_surface;
#[cfg(all(target_os = "linux", not(feature = "kde")))]
pub mod gtk_native;
#[cfg(all(target_os = "linux", any(feature = "kde", feature = "gtk-kde")))]
pub mod qt_native;
pub mod testing;
pub mod wayland_surface;
#[cfg(all(windows, any(feature = "win32", feature = "win32-fallback")))]
pub mod win32_native;
pub mod win32_surface;
#[cfg(all(windows, not(feature = "win32")))]
pub mod winui_native;
pub mod xcb_surface;
pub mod xlib_surface;

/// This platform's extensions, for a library to list.
#[cfg(all(target_os = "linux", not(feature = "kde"), not(feature = "gtk-kde")))]
pub static EXTENSIONS: &[&Extension] = &[
    &gtk_native::EXTENSION,
    &wayland_surface::EXTENSION,
    &xlib_surface::EXTENSION,
    &xcb_surface::EXTENSION,
    &testing::EXTENSION,
];
#[cfg(all(target_os = "linux", feature = "kde"))]
pub static EXTENSIONS: &[&Extension] = &[
    &qt_native::EXTENSION,
    &wayland_surface::EXTENSION,
    &xlib_surface::EXTENSION,
    &xcb_surface::EXTENSION,
    &testing::EXTENSION,
];
/// Both Linux toolkits, the one running chosen as the app starts: each's
/// native extension is listed, and refuses its calls on the other
/// (`mimiGetToolkit` says which runs).
#[cfg(all(target_os = "linux", feature = "gtk-kde", not(feature = "kde")))]
pub static EXTENSIONS: &[&Extension] = &[
    &gtk_native::EXTENSION,
    &qt_native::EXTENSION,
    &wayland_surface::EXTENSION,
    &xlib_surface::EXTENSION,
    &xcb_surface::EXTENSION,
    &testing::EXTENSION,
];
#[cfg(target_os = "macos")]
pub static EXTENSIONS: &[&Extension] = &[&appkit_native::EXTENSION, &appkit_surface::EXTENSION, &testing::EXTENSION];
#[cfg(all(windows, not(feature = "win32"), not(feature = "win32-fallback")))]
pub static EXTENSIONS: &[&Extension] = &[&winui_native::EXTENSION, &win32_surface::EXTENSION, &testing::EXTENSION];
#[cfg(all(windows, feature = "win32"))]
pub static EXTENSIONS: &[&Extension] = &[&win32_native::EXTENSION, &win32_surface::EXTENSION, &testing::EXTENSION];
/// Both Windows toolkits, the one running chosen as the app starts: each's
/// native extension is listed, and refuses its calls on the other.
#[cfg(all(windows, feature = "win32-fallback", not(feature = "win32")))]
pub static EXTENSIONS: &[&Extension] =
    &[&winui_native::EXTENSION, &win32_native::EXTENSION, &win32_surface::EXTENSION, &testing::EXTENSION];
#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
pub static EXTENSIONS: &[&Extension] = &[&testing::EXTENSION];

/// Sets a node's tweak, the platform's own: what runs on its native view
/// after its other props, and again when they change (one that does
/// nothing takes it away).
pub(crate) fn set_tweak(node: MimiNode, tweak: mitsuami::core::Opaque) -> Result<()> {
    let (ui, id) = extend::node(node)?;
    let kind = ui.kind(id).expect("checked to exist");
    if matches!(kind, WidgetKind::Custom(_) | WidgetKind::Native) {
        return Err(Error::of("node", "kind", "a drawn widget or a native view has no built-in view to tweak"));
    }
    extend::set_prop(&ui, id, Prop::Tweak(tweak))
}

/// Makes a native view node from a platform's `view`, built in a scope
/// disposed with it, adopted with `user_data` and placed in `parent`.
// Win32's native extension has tweaks only: no native views yet.
#[cfg_attr(all(windows, feature = "win32"), allow(dead_code))]
pub(crate) fn create_view(
    instance: MimiInstance,
    parent: MimiNode,
    user_data: *mut c_void,
    view: impl View,
) -> Result<MimiNode> {
    let ui = extend::instance_ui(instance)?;
    let parent = extend::new_parent(&ui, parent, WidgetKind::Native)?;
    let owner = Owner::new_root();
    let id: NodeId = owner.with(|| view.build(&ui));
    extend::adopt(&ui, id, user_data, Some(owner), parent);
    Ok(id.into())
}

/// An out struct the app passed: valid for a write, its `type` set to
/// `expected`.
///
/// # Safety
/// `ptr` is null or valid for a read and a write of a struct starting with
/// `type`.
pub(crate) unsafe fn out_struct<'a, T>(ptr: *mut T, what: &str, expected: MimiStructureType) -> Result<&'a mut T> {
    let out = unsafe { extend::out_ref(ptr, what)? };
    let ty = unsafe { *(out as *mut T as *const MimiStructureType) };
    if ty != expected {
        return Err(Error::of(what, "type", format!("{what}.type is {ty}, not {expected}")));
    }
    Ok(out)
}

/// An acquired surface's raw handles, from any thread.
pub(crate) fn handles(surface: MimiSurface) -> Result<(RawWindowHandle, RawDisplayHandle)> {
    let handle = extend::surface(surface)?;
    let unsupported = |e: mitsuami::raw_window_handle::HandleError| {
        Error::new(MIMI_ERROR_FEATURE_UNSUPPORTED, "no-handle", format!("the platform gave no handle: {e}"))
    };
    let window = handle.window_handle().map_err(unsupported)?.as_raw();
    let display = handle.display_handle().map_err(unsupported)?.as_raw();
    Ok((window, display))
}

/// The error for a surface of another platform than the extension's.
pub(crate) fn other_platform(platform: &str) -> Error {
    Error::new(MIMI_ERROR_FEATURE_UNSUPPORTED, "other-platform", format!("the surface isn't a {platform} surface"))
}

// The unit tests' binary is a library of its own: its list is this
// platform's. MSVC's linker wants one even where nothing reads it.
#[cfg(test)]
mitsuami_ffi::extensions![; EXTENSIONS];

/// What the app's `pfnCreate` makes, unless its instance is gone: null
/// then, which makes an empty view, as a null from the app does.
// Win32's native extension has tweaks only: no native views yet.
#[cfg_attr(all(windows, feature = "win32"), allow(dead_code))]
pub(crate) fn created(
    instance: mitsuami_ffi::MimiInstance,
    create: impl FnOnce() -> *mut std::ffi::c_void,
) -> *mut std::ffi::c_void {
    if extend::is_live(instance) { extend::mid_turn(create) } else { std::ptr::null_mut() }
}
