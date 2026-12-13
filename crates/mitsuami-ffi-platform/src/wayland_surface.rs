//! `MIMI_ROP_wayland_surface`: a GPU surface's Wayland handles, for a GPU
//! API to make its surface on (Vulkan's `VK_KHR_wayland_surface`).

use std::ffi::c_void;

use mitsuami::raw_window_handle::{RawDisplayHandle, RawWindowHandle};
use mitsuami_ffi::extend::{self, Extension};
use mitsuami_ffi::{MimiResult, MimiStructureType, MimiSurface};

pub static EXTENSION: Extension = Extension {
    name: "MIMI_ROP_wayland_surface",
    version: 1,
    number: 6,
    requires: &[],
    functions: &[mitsuami_ffi::function!(mimiGetWaylandSurfaceROP)],
    kinds: &[],
};

pub const MIMI_TYPE_WAYLAND_SURFACE_ROP: MimiStructureType = 1000005001;

/// A surface's Wayland handles: valid while the `MimiSurface` is acquired.
///
/// @returnedonly
#[repr(C)]
pub struct MimiWaylandSurfaceROP {
    pub r#type: MimiStructureType,
    pub next: *mut c_void,
    /// The `wl_display *`.
    pub display: *mut c_void,
    /// The `wl_surface *`.
    pub surface: *mut c_void,
}

/// A surface's Wayland handles, from any thread:
/// `MIMI_ERROR_FEATURE_UNSUPPORTED` if it isn't a Wayland surface (an X11
/// session's: try `MIMI_ROP_xlib_surface`).
///
/// # Safety
/// `handles` points to a `MimiWaylandSurfaceROP`, its `type` set.
///
/// @thread any
/// @errors VALIDATION_FAILURE HANDLE_INVALID FEATURE_UNSUPPORTED FUNCTION_UNSUPPORTED RUNTIME_FAILURE
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetWaylandSurfaceROP(
    surface: MimiSurface,
    handles: *mut MimiWaylandSurfaceROP,
) -> MimiResult {
    extend::extension_api_any_thread(&EXTENSION, "mimiGetWaylandSurfaceROP", &[("surface", surface.0)], || {
        let out = unsafe { crate::out_struct(handles, "handles", MIMI_TYPE_WAYLAND_SURFACE_ROP)? };
        match crate::handles(surface)? {
            (RawWindowHandle::Wayland(w), RawDisplayHandle::Wayland(d)) => {
                out.display = d.display.as_ptr();
                out.surface = w.surface.as_ptr();
                Ok(())
            }
            _ => Err(crate::other_platform("Wayland")),
        }
    })
}
