//! `MIMI_ROP_xlib_surface`: a GPU surface's Xlib handles, for a GPU API
//! to make its surface on (Vulkan's `VK_KHR_xlib_surface`).

use std::ffi::c_void;

use mitsuami::raw_window_handle::{RawDisplayHandle, RawWindowHandle};
use mitsuami_ffi::extend::{self, Extension};
use mitsuami_ffi::{MimiResult, MimiStructureType, MimiSurface};

pub static EXTENSION: Extension = Extension {
    name: "MIMI_ROP_xlib_surface",
    version: 1,
    number: 7,
    requires: &[],
    functions: &[mitsuami_ffi::function!(mimiGetXlibSurfaceROP)],
    kinds: &[],
};

pub const MIMI_TYPE_XLIB_SURFACE_ROP: MimiStructureType = 1000006001;

/// A surface's Xlib handles: valid while the `MimiSurface` is acquired.
///
/// @returnedonly
#[repr(C)]
pub struct MimiXlibSurfaceROP {
    pub r#type: MimiStructureType,
    pub next: *mut c_void,
    /// The `Display *`.
    pub display: *mut c_void,
    /// The `Window`.
    pub window: u64,
}

/// A surface's Xlib handles, from any thread:
/// `MIMI_ERROR_FEATURE_UNSUPPORTED` if it isn't an Xlib surface.
///
/// # Safety
/// `handles` points to a `MimiXlibSurfaceROP`, its `type` set.
///
/// @thread any
/// @errors VALIDATION_FAILURE HANDLE_INVALID FEATURE_UNSUPPORTED FUNCTION_UNSUPPORTED RUNTIME_FAILURE
#[unsafe(no_mangle)]
#[allow(clippy::useless_conversion, reason = "an Xlib window is a c_ulong, 32 bits on Windows")]
pub unsafe extern "C" fn mimiGetXlibSurfaceROP(surface: MimiSurface, handles: *mut MimiXlibSurfaceROP) -> MimiResult {
    extend::extension_api_any_thread(&EXTENSION, "mimiGetXlibSurfaceROP", &[("surface", surface.0)], || {
        let out = unsafe { crate::out_struct(handles, "handles", MIMI_TYPE_XLIB_SURFACE_ROP)? };
        match crate::handles(surface)? {
            (RawWindowHandle::Xlib(w), RawDisplayHandle::Xlib(d)) => {
                out.display = d.display.map_or(std::ptr::null_mut(), |p| p.as_ptr());
                out.window = u64::from(w.window);
                Ok(())
            }
            _ => Err(crate::other_platform("Xlib")),
        }
    })
}
