//! `MIMI_ROP_win32_native`: on Windows with the classic controls (the
//! Win32 backend), a node's own window to tweak.

use std::ffi::c_void;

use mitsuami_ffi::extend::{self, Extension};
use mitsuami_ffi::{MimiNode, MimiResult};

pub static EXTENSION: Extension = Extension {
    name: "MIMI_ROP_win32_native",
    version: 1,
    number: 13,
    requires: &[],
    functions: &[mitsuami_ffi::function!(mimiSetWin32TweakROP)],
    kinds: &[],
};

/// Runs on a node's window (`hwnd`, its `HWND`, borrowed for the call),
/// to send it the messages its class takes: a button's `BUTTON`, a
/// field's `EDIT`, a list's `SysListView32`, a container's host of
/// mitsuami's own. `userData` is the one it was set with.
///
/// It may make no mimi calls: the platform runs it while it changes the
/// tree, and they fail with `MIMI_ERROR_CALL_ORDER_INVALID`.
pub type PFN_mimiWin32TweakCallbackROP =
    Option<unsafe extern "C" fn(node: MimiNode, hwnd: *mut c_void, userData: *mut c_void)>;

/// Runs `pfnTweak` on a node's window after its other properties are
/// set, and again whenever they change, so what it sets wins: keep it
/// idempotent. A later call replaces it; NULL takes it away. Not for drawn
/// widgets and native views, which have none of mitsuami's widgets.
///
/// @errors node FUNCTION_UNSUPPORTED
/// @param node kinds=all
/// @param pfnTweak optional
/// @param userData optional
#[unsafe(no_mangle)]
pub extern "C" fn mimiSetWin32TweakROP(
    node: MimiNode,
    pfnTweak: PFN_mimiWin32TweakCallbackROP,
    userData: *mut c_void,
) -> MimiResult {
    let user = userData as usize;
    extend::extension_api(&EXTENSION, "mimiSetWin32TweakROP", &[("node", node.0)], || {
        crate::running(mitsuami::Toolkit::Win32)?;
        let instance = extend::current_instance();
        let tweak = mitsuami::win32::tweak_any(move |control| {
            if let Some(tweak) = pfnTweak
                && extend::is_live(instance)
            {
                extend::mid_turn(|| unsafe { tweak(node, control.hwnd().cast(), user as *mut c_void) });
            }
        });
        crate::set_tweak(node, tweak)
    })
}
