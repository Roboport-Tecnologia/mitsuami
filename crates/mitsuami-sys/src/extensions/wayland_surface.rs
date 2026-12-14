//! The MIMI_ROP_wayland_surface extension to mitsuami's C API, declared for Rust: for a plug-in that
//! builds on it. Generated from the crate's Rust source by mitsuami-ffi-gen: don't edit.

#![allow(unused_imports)]

use core::ffi::{CStr, c_char, c_void};

use crate::*;

/// The extension's name: what an instance enables it by.
pub const EXTENSION_NAME: &CStr = c"MIMI_ROP_wayland_surface";

pub const MIMI_TYPE_WAYLAND_SURFACE_ROP: MimiStructureType = 1000005001;

/// A surface's Wayland handles: valid while the `MimiSurface` is acquired.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiWaylandSurfaceROP {
    pub r#type: MimiStructureType,
    pub next: *mut c_void,
    /// The `wl_display *`.
    pub display: *mut c_void,
    /// The `wl_surface *`.
    pub surface: *mut c_void,
}

impl Default for MimiWaylandSurfaceROP {
    fn default() -> MimiWaylandSurfaceROP {
        MimiWaylandSurfaceROP { r#type: MIMI_TYPE_WAYLAND_SURFACE_ROP, ..unsafe { core::mem::zeroed() } }
    }
}

/// The extension's functions, as an instance that enabled it has them.
#[derive(Clone, Copy)]
pub struct Functions {
    /// A surface's Wayland handles, from any thread:
    /// `MIMI_ERROR_FEATURE_UNSUPPORTED` if it isn't a Wayland surface (an X11
    /// session's: try `MIMI_ROP_xlib_surface`).
    ///
    /// `handles` points to a `MimiWaylandSurfaceROP`, its `type` set.
    pub mimiGetWaylandSurfaceROP:
        unsafe extern "C" fn(surface: MimiSurface, handles: *mut MimiWaylandSurfaceROP) -> MimiResult,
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
            mimiGetWaylandSurfaceROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(surface: MimiSurface, handles: *mut MimiWaylandSurfaceROP) -> MimiResult,
                >(find(c"mimiGetWaylandSurfaceROP")?)
            },
        })
    }
}
