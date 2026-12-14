//! The MIMI_ROP_win32_surface extension to mitsuami's C API, declared for Rust: for a plug-in that
//! builds on it. Generated from the crate's Rust source by mitsuami-ffi-gen: don't edit.

#![allow(unused_imports)]

use core::ffi::{CStr, c_char, c_void};

use crate::*;

/// The extension's name: what an instance enables it by.
pub const EXTENSION_NAME: &CStr = c"MIMI_ROP_win32_surface";

pub const MIMI_TYPE_WIN32_SURFACE_ROP: MimiStructureType = 1000009001;

/// A surface's window: valid while the `MimiSurface` is acquired.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiWin32SurfaceROP {
    pub r#type: MimiStructureType,
    pub next: *mut c_void,
    /// The `HWND`.
    pub hwnd: *mut c_void,
    /// The `HINSTANCE`; NULL if the platform gave none.
    pub hinstance: *mut c_void,
}

impl Default for MimiWin32SurfaceROP {
    fn default() -> MimiWin32SurfaceROP {
        MimiWin32SurfaceROP { r#type: MIMI_TYPE_WIN32_SURFACE_ROP, ..unsafe { core::mem::zeroed() } }
    }
}

/// The extension's functions, as an instance that enabled it has them.
#[derive(Clone, Copy)]
pub struct Functions {
    /// A surface's window, from any thread: `MIMI_ERROR_FEATURE_UNSUPPORTED` if
    /// it isn't a Win32 surface.
    ///
    /// `handles` points to a `MimiWin32SurfaceROP`, its `type` set.
    pub mimiGetWin32SurfaceROP:
        unsafe extern "C" fn(surface: MimiSurface, handles: *mut MimiWin32SurfaceROP) -> MimiResult,
}

impl Functions {
    /// The extension's functions, from `instance`: what
    /// `mimiGetInstanceProcAddr` answered for the first it doesn't have (the instance
    /// didn't enable the extension, or the library hasn't it).
    pub fn load(instance: MimiInstance) -> core::result::Result<Functions, MimiResult> {
        let find = |name: &'static CStr| {
            let mut function: PFN_mimiVoidFunction = None;
            let result = unsafe { (api().mimiGetInstanceProcAddr)(instance, name.as_ptr(), &mut function) };
            function.ok_or(if result < 0 { result } else { MIMI_ERROR_FUNCTION_UNSUPPORTED })
        };
        Ok(Functions {
            mimiGetWin32SurfaceROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(surface: MimiSurface, handles: *mut MimiWin32SurfaceROP) -> MimiResult,
                >(find(c"mimiGetWin32SurfaceROP")?)
            },
        })
    }
}
