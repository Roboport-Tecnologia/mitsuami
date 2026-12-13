//! `MIMI_ROP_xcb_surface`: a GPU surface's XCB handles, for a GPU API to
//! make its surface on (Vulkan's `VK_KHR_xcb_surface`).

use std::ffi::c_void;

use mitsuami::raw_window_handle::{RawDisplayHandle, RawWindowHandle};
use mitsuami_ffi::extend::{self, Extension};
use mitsuami_ffi::{MimiResult, MimiStructureType, MimiSurface};

pub static EXTENSION: Extension = Extension {
    name: "MIMI_ROP_xcb_surface",
    version: 1,
    number: 8,
    requires: &[],
    functions: &[mitsuami_ffi::function!(mimiGetXcbSurfaceROP)],
    kinds: &[],
};

pub const MIMI_TYPE_XCB_SURFACE_ROP: MimiStructureType = 1000007001;

/// A surface's XCB handles: valid while the `MimiSurface` is acquired.
///
/// @returnedonly
#[repr(C)]
pub struct MimiXcbSurfaceROP {
    pub r#type: MimiStructureType,
    pub next: *mut c_void,
    /// The `xcb_connection_t *`.
    pub connection: *mut c_void,
    /// The `xcb_window_t`.
    pub window: u32,
}

/// A surface's XCB handles, from any thread:
/// `MIMI_ERROR_FEATURE_UNSUPPORTED` if it isn't an XCB surface.
///
/// # Safety
/// `handles` points to a `MimiXcbSurfaceROP`, its `type` set.
///
/// @thread any
/// @errors VALIDATION_FAILURE HANDLE_INVALID FEATURE_UNSUPPORTED FUNCTION_UNSUPPORTED RUNTIME_FAILURE
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetXcbSurfaceROP(surface: MimiSurface, handles: *mut MimiXcbSurfaceROP) -> MimiResult {
    extend::extension_api_any_thread(&EXTENSION, "mimiGetXcbSurfaceROP", &[("surface", surface.0)], || {
        let out = unsafe { crate::out_struct(handles, "handles", MIMI_TYPE_XCB_SURFACE_ROP)? };
        match crate::handles(surface)? {
            (RawWindowHandle::Xcb(w), RawDisplayHandle::Xcb(d)) => {
                out.connection = d.connection.map_or(std::ptr::null_mut(), |p| p.as_ptr());
                out.window = w.window.get();
                Ok(())
            }
            _ => Err(crate::other_platform("XCB")),
        }
    })
}
