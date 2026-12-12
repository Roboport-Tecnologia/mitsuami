//! `MIMI_ROP_winui_native`: on Windows, a node's own `UIElement` to
//! tweak, and XAML elements the app makes, as nodes.

use std::ffi::c_void;

use mitsuami_ffi::extend::{self, Extension};
use mitsuami_ffi::{MimiInstance, MimiNode, MimiResult, MimiStructureType};

pub static EXTENSION: Extension = Extension {
    name: "MIMI_ROP_winui_native",
    version: 1,
    number: 4,
    requires: &[],
    functions: &[mitsuami_ffi::function!(mimiSetWinUiTweakROP), mitsuami_ffi::function!(mimiCreateWinUiViewROP)],
    kinds: &[],
};

pub const MIMI_TYPE_WIN_UI_VIEW_CREATE_INFO_ROP: MimiStructureType = 1000003001;

/// Runs on a node's `UIElement` (`element`, its `IInspectable *`, borrowed
/// for the call). `userData` is the one it was set with.
///
/// It may make no mimi calls: the platform runs it while it changes the
/// tree, and they fail with `MIMI_ERROR_CALL_ORDER_INVALID`.
pub type PFN_mimiWinUiTweakCallbackROP =
    Option<unsafe extern "C" fn(node: MimiNode, element: *mut c_void, userData: *mut c_void)>;

/// Makes the `UIElement` (its `IInspectable *`) a view hosts, once, when the
/// platform makes its node, with a reference the node takes; NULL: an empty
/// grid. `userData` is the view's.
///
/// It may make no mimi calls: the platform runs it while it changes the
/// tree, and they fail with `MIMI_ERROR_CALL_ORDER_INVALID`.
pub type PFN_mimiCreateWinUiViewCallbackROP = Option<unsafe extern "C" fn(userData: *mut c_void) -> *mut c_void>;

/// What `mimiCreateWinUiViewROP` makes.
#[repr(C)]
pub struct MimiWinUiViewCreateInfoROP {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// @optional
    pub parent: MimiNode,
    /// Given back in its events and to `pfnCreate`.
    pub userData: *mut c_void,
    /// Required.
    pub pfnCreate: PFN_mimiCreateWinUiViewCallbackROP,
}

mitsuami_ffi::mimi_structure!(MimiWinUiViewCreateInfoROP = MIMI_TYPE_WIN_UI_VIEW_CREATE_INFO_ROP);

/// Runs `pfnTweak` on a node's `WinUiWidget` after its other properties are
/// set, and again whenever they change, so what it sets wins: keep it
/// idempotent. A later call replaces it; NULL takes it away. Not for drawn
/// widgets and native views, which have none of mitsuami's widgets.
///
/// @errors node FUNCTION_UNSUPPORTED
/// @param node kinds=all
/// @param pfnTweak optional
/// @param userData optional
#[unsafe(no_mangle)]
pub extern "C" fn mimiSetWinUiTweakROP(
    node: MimiNode,
    pfnTweak: PFN_mimiWinUiTweakCallbackROP,
    userData: *mut c_void,
) -> MimiResult {
    let user = userData as usize;
    extend::extension_api(&EXTENSION, "mimiSetWinUiTweakROP", &[("node", node.0)], || {
        use mitsuami::winui::windows_core::Interface;
        let instance = extend::current_instance();
        let tweak = mitsuami::winui::tweak_any(move |element| {
            if let Some(tweak) = pfnTweak
                && extend::is_live(instance)
            {
                extend::mid_turn(|| unsafe { tweak(node, element.as_raw(), user as *mut c_void) });
            }
            Ok(())
        });
        crate::set_tweak(node, tweak)
    })
}

/// Makes a node that hosts a XAML element of the app's, for what no node
/// covers: `pfnCreate` makes it when the platform makes the node, which
/// then owns it. It's as large as WinUI measures it; a layout changes that.
///
/// # Safety
/// `createInfo` points to a valid `MimiWinUiViewCreateInfoROP`; `view` is
/// valid for a write.
///
/// @errors node FUNCTION_UNSUPPORTED
/// @param view kind=MIMI_NODE_KIND_NATIVE_VIEW
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiCreateWinUiViewROP(
    instance: MimiInstance,
    createInfo: *const MimiWinUiViewCreateInfoROP,
    view: *mut MimiNode,
) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiCreateWinUiViewROP", &[("instance", instance.0)], || {
        let out = unsafe { extend::out_ref(view, "view")? };
        let (info, _) = unsafe { extend::input(createInfo, "createInfo", &[])? };
        let create = info
            .pfnCreate
            .ok_or_else(|| extend::Error::of("createInfo.pfnCreate", "null", "createInfo.pfnCreate is NULL"))?;
        let user = info.userData as usize;
        let native = mitsuami::winui::NativeView::xaml(move |_| {
            use mitsuami::winui::bindings as w;
            use mitsuami::winui::windows_core::Interface;
            match crate::created(instance, || unsafe { create(user as *mut c_void) }) {
                p if p.is_null() => w::Grid::new()?.cast::<w::UIElement>(),
                // Asked for, not assumed: an object's IInspectable isn't
                // always its IUIElement.
                p => unsafe { mitsuami::winui::windows_core::IInspectable::from_raw(p) }.cast::<w::UIElement>(),
            }
        });
        *out = crate::create_view(instance, info.parent, info.userData, native)?;
        Ok(())
    })
}
