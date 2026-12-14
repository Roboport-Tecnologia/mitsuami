//! The MIMI_ROP_xlib_surface extension to mitsuami's C API, declared for Rust: for a plug-in that
//! builds on it. Generated from the crate's Rust source by mitsuami-ffi-gen: don't edit.

#![allow(unused_imports)]

use core::ffi::{CStr, c_char, c_void};

use crate::*;

/// The extension's name: what an instance enables it by.
pub const EXTENSION_NAME: &CStr = c"MIMI_ROP_xlib_surface";

pub const MIMI_TYPE_XLIB_SURFACE_ROP: MimiStructureType = 1000006001;

/// A surface's Xlib handles: valid while the `MimiSurface` is acquired.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiXlibSurfaceROP {
    pub r#type: MimiStructureType,
    pub next: *mut c_void,
    /// The `Display *`.
    pub display: *mut c_void,
    /// The `Window`.
    pub window: u64,
}

impl Default for MimiXlibSurfaceROP {
    fn default() -> MimiXlibSurfaceROP {
        MimiXlibSurfaceROP { r#type: MIMI_TYPE_XLIB_SURFACE_ROP, ..unsafe { core::mem::zeroed() } }
    }
}

/// The extension's functions, as an instance that enabled it has them.
#[derive(Clone, Copy)]
pub struct Functions {
    /// A surface's Xlib handles, from any thread:
    /// `MIMI_ERROR_FEATURE_UNSUPPORTED` if it isn't an Xlib surface.
    ///
    /// `handles` points to a `MimiXlibSurfaceROP`, its `type` set.
    pub mimiGetXlibSurfaceROP:
        unsafe extern "C" fn(surface: MimiSurface, handles: *mut MimiXlibSurfaceROP) -> MimiResult,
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
            mimiGetXlibSurfaceROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(surface: MimiSurface, handles: *mut MimiXlibSurfaceROP) -> MimiResult,
                >(find(c"mimiGetXlibSurfaceROP")?)
            },
        })
    }
}
