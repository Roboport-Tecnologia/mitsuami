//! `MIMI_ROP_appkit_surface`: a GPU surface's `NSView`, layer-backed, for
//! a GPU API to make its surface on (a `CAMetalLayer`, MoltenVK's
//! `VK_EXT_metal_surface`).

use std::ffi::c_void;

use mitsuami::raw_window_handle::RawWindowHandle;
use mitsuami_ffi::extend::{self, Extension};
use mitsuami_ffi::{MimiResult, MimiStructureType, MimiSurface};

pub static EXTENSION: Extension = Extension {
    name: "MIMI_ROP_appkit_surface",
    version: 1,
    number: 9,
    requires: &[],
    functions: &[mitsuami_ffi::function!(mimiGetAppKitSurfaceROP)],
    kinds: &[],
};

pub const MIMI_TYPE_APP_KIT_SURFACE_ROP: MimiStructureType = 1000008001;

/// A surface's `NSView *`: valid while the `MimiSurface` is acquired.
///
/// @returnedonly
#[repr(C)]
pub struct MimiAppKitSurfaceROP {
    pub r#type: MimiStructureType,
    pub next: *mut c_void,
    /// The `NSView *`.
    pub view: *mut c_void,
}

/// A surface's `NSView`, from any thread: `MIMI_ERROR_FEATURE_UNSUPPORTED`
/// if it isn't an AppKit surface.
///
/// # Safety
/// `handles` points to a `MimiAppKitSurfaceROP`, its `type` set.
///
/// @thread any
/// @errors VALIDATION_FAILURE HANDLE_INVALID FEATURE_UNSUPPORTED FUNCTION_UNSUPPORTED RUNTIME_FAILURE
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetAppKitSurfaceROP(
    surface: MimiSurface,
    handles: *mut MimiAppKitSurfaceROP,
) -> MimiResult {
    extend::extension_api_any_thread(&EXTENSION, "mimiGetAppKitSurfaceROP", &[("surface", surface.0)], || {
        let out = unsafe { crate::out_struct(handles, "handles", MIMI_TYPE_APP_KIT_SURFACE_ROP)? };
        match crate::handles(surface)?.0 {
            RawWindowHandle::AppKit(w) => {
                out.view = w.ns_view.as_ptr();
                Ok(())
            }
            _ => Err(crate::other_platform("AppKit")),
        }
    })
}
