//! `MIMI_ROP_win32_surface`: a GPU surface's window, for a GPU API to make
//! its surface on (Vulkan's `VK_KHR_win32_surface`, a DXGI swap chain).

use std::ffi::c_void;

use mitsuami::raw_window_handle::RawWindowHandle;
use mitsuami_ffi::extend::{self, Extension};
use mitsuami_ffi::{MimiResult, MimiStructureType, MimiSurface};

pub static EXTENSION: Extension = Extension {
    name: "MIMI_ROP_win32_surface",
    version: 1,
    number: 10,
    requires: &[],
    functions: &[mitsuami_ffi::function!(mimiGetWin32SurfaceROP)],
    kinds: &[],
};

pub const MIMI_TYPE_WIN32_SURFACE_ROP: MimiStructureType = 1000009001;

/// A surface's window: valid while the `MimiSurface` is acquired.
///
/// @returnedonly
#[repr(C)]
pub struct MimiWin32SurfaceROP {
    pub r#type: MimiStructureType,
    pub next: *mut c_void,
    /// The `HWND`.
    pub hwnd: *mut c_void,
    /// The `HINSTANCE`; NULL if the platform gave none.
    pub hinstance: *mut c_void,
}

/// A surface's window, from any thread: `MIMI_ERROR_FEATURE_UNSUPPORTED` if
/// it isn't a Win32 surface.
///
/// # Safety
/// `handles` points to a `MimiWin32SurfaceROP`, its `type` set.
///
/// @thread any
/// @errors VALIDATION_FAILURE HANDLE_INVALID FEATURE_UNSUPPORTED FUNCTION_UNSUPPORTED RUNTIME_FAILURE
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetWin32SurfaceROP(surface: MimiSurface, handles: *mut MimiWin32SurfaceROP) -> MimiResult {
    extend::extension_api_any_thread(&EXTENSION, "mimiGetWin32SurfaceROP", &[("surface", surface.0)], || {
        let out = unsafe { crate::out_struct(handles, "handles", MIMI_TYPE_WIN32_SURFACE_ROP)? };
        match crate::handles(surface)?.0 {
            RawWindowHandle::Win32(w) => {
                out.hwnd = w.hwnd.get() as *mut c_void;
                out.hinstance = w.hinstance.map_or(std::ptr::null_mut(), |h| h.get() as *mut c_void);
                Ok(())
            }
            _ => Err(crate::other_platform("Win32")),
        }
    })
}
