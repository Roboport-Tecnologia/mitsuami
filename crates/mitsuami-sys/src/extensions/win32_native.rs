//! The MIMI_ROP_win32_native extension to mitsuami's C API, declared for Rust: for a plug-in that
//! builds on it. Generated from the crate's Rust source by mitsuami-ffi-gen: don't edit.

#![allow(unused_imports)]

use core::ffi::{CStr, c_char, c_void};

use crate::*;

/// The extension's name: what an instance enables it by.
pub const EXTENSION_NAME: &CStr = c"MIMI_ROP_win32_native";

/// Runs on a node's window (`hwnd`, its `HWND`, borrowed for the call),
/// to send it the messages its class takes: a button's `BUTTON`, a
/// field's `EDIT`, a list's `SysListView32`, a container's host of
/// mitsuami's own. `userData` is the one it was set with.
///
/// It may make no mimi calls: the platform runs it while it changes the
/// tree, and they fail with `MIMI_ERROR_CALL_ORDER_INVALID`.
pub type PFN_mimiWin32TweakCallbackROP =
    Option<unsafe extern "C" fn(node: MimiNode, hwnd: *mut c_void, userData: *mut c_void)>;

/// The extension's functions, as an instance that enabled it has them.
#[derive(Clone, Copy)]
pub struct Functions {
    /// Runs `pfnTweak` on a node's window after its other properties are
    /// set, and again whenever they change, so what it sets wins: keep it
    /// idempotent. A later call replaces it; NULL takes it away. Not for drawn
    /// widgets and native views, which have none of mitsuami's widgets.
    pub mimiSetWin32TweakROP: unsafe extern "C" fn(
        node: MimiNode,
        pfnTweak: PFN_mimiWin32TweakCallbackROP,
        userData: *mut c_void,
    ) -> MimiResult,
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
            mimiSetWin32TweakROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        node: MimiNode,
                        pfnTweak: PFN_mimiWin32TweakCallbackROP,
                        userData: *mut c_void,
                    ) -> MimiResult,
                >(find(c"mimiSetWin32TweakROP")?)
            },
        })
    }
}
