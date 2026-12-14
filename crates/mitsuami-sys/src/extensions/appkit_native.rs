//! The MIMI_ROP_appkit_native extension to mitsuami's C API, declared for Rust: for a plug-in that
//! builds on it. Generated from the crate's Rust source by mitsuami-ffi-gen: don't edit.

#![allow(unused_imports)]

use core::ffi::{CStr, c_char, c_void};

use crate::*;

/// The extension's name: what an instance enables it by.
pub const EXTENSION_NAME: &CStr = c"MIMI_ROP_appkit_native";

pub const MIMI_TYPE_APP_KIT_VIEW_CREATE_INFO_ROP: MimiStructureType = 1000002001;

/// `MimiAppKitViewCreateInfoROP`'s flags: none yet.
pub type MimiAppKitViewCreateFlagsROP = MimiFlags64;

/// Runs on a node's `NSView *` (`view`, borrowed for the call). `userData` is
/// the one it was set with.
///
/// It may make no mimi calls: the platform runs it while it changes the
/// tree, and they fail with `MIMI_ERROR_CALL_ORDER_INVALID`.
pub type PFN_mimiAppKitTweakCallbackROP =
    Option<unsafe extern "C" fn(node: MimiNode, view: *mut c_void, userData: *mut c_void)>;

/// Makes the `NSView *` a view hosts, once, when the platform makes its
/// node, with a reference the node takes; NULL: an empty view. `userData`
/// is the view's.
///
/// It may make no mimi calls: the platform runs it while it changes the
/// tree, and they fail with `MIMI_ERROR_CALL_ORDER_INVALID`.
pub type PFN_mimiCreateAppKitViewCallbackROP = Option<unsafe extern "C" fn(userData: *mut c_void) -> *mut c_void>;

/// What `mimiCreateAppKitViewROP` makes.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiAppKitViewCreateInfoROP {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// Reserved: 0.
    pub flags: MimiAppKitViewCreateFlagsROP,
    pub parent: MimiNode,
    /// Given back in its events and to `pfnCreate`.
    pub userData: *mut c_void,
    /// Required.
    pub pfnCreate: PFN_mimiCreateAppKitViewCallbackROP,
}

impl Default for MimiAppKitViewCreateInfoROP {
    fn default() -> MimiAppKitViewCreateInfoROP {
        MimiAppKitViewCreateInfoROP { r#type: MIMI_TYPE_APP_KIT_VIEW_CREATE_INFO_ROP, ..unsafe { core::mem::zeroed() } }
    }
}

/// The extension's functions, as an instance that enabled it has them.
#[derive(Clone, Copy)]
pub struct Functions {
    /// Makes a node that hosts a view of the app's, for what no node
    /// covers: `pfnCreate` makes it when the platform makes the node, which
    /// then owns it. It's as large as AppKit measures it; a layout changes that.
    ///
    /// `createInfo` points to a valid `MimiAppKitViewCreateInfoROP`; `view` is
    /// valid for a write.
    pub mimiCreateAppKitViewROP: unsafe extern "C" fn(
        instance: MimiInstance,
        createInfo: *const MimiAppKitViewCreateInfoROP,
        view: *mut MimiNode,
    ) -> MimiResult,
    /// Runs `pfnTweak` on a node's `AppKitWidget` after its other properties are
    /// set, and again whenever they change, so what it sets wins: keep it
    /// idempotent. A later call replaces it; NULL takes it away. Not for drawn
    /// widgets and native views, which have none of mitsuami's widgets.
    pub mimiSetAppKitTweakROP: unsafe extern "C" fn(
        node: MimiNode,
        pfnTweak: PFN_mimiAppKitTweakCallbackROP,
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
            mimiCreateAppKitViewROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        createInfo: *const MimiAppKitViewCreateInfoROP,
                        view: *mut MimiNode,
                    ) -> MimiResult,
                >(find(c"mimiCreateAppKitViewROP")?)
            },
            mimiSetAppKitTweakROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        node: MimiNode,
                        pfnTweak: PFN_mimiAppKitTweakCallbackROP,
                        userData: *mut c_void,
                    ) -> MimiResult,
                >(find(c"mimiSetAppKitTweakROP")?)
            },
        })
    }
}
