//! `MIMI_ROP_appkit_native`: on macOS, a node's own `NSView` to tweak,
//! and views the app makes with AppKit, as nodes.

use std::ffi::c_void;

use mitsuami_ffi::extend::{self, Extension};
use mitsuami_ffi::{MimiFlags64, MimiInstance, MimiNode, MimiResult, MimiStructureType};

pub static EXTENSION: Extension = Extension {
    name: "MIMI_ROP_appkit_native",
    version: 1,
    number: 3,
    requires: &[],
    functions: &[mitsuami_ffi::function!(mimiSetAppKitTweakROP), mitsuami_ffi::function!(mimiCreateAppKitViewROP)],
    kinds: &[],
};

pub const MIMI_TYPE_APP_KIT_VIEW_CREATE_INFO_ROP: MimiStructureType = 1000002001;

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

/// `MimiAppKitViewCreateInfoROP`'s flags: none yet.
pub type MimiAppKitViewCreateFlagsROP = MimiFlags64;

/// What `mimiCreateAppKitViewROP` makes.
#[repr(C)]
pub struct MimiAppKitViewCreateInfoROP {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// Reserved: 0.
    pub flags: MimiAppKitViewCreateFlagsROP,
    /// @optional
    pub parent: MimiNode,
    /// Given back in its events and to `pfnCreate`.
    pub userData: *mut c_void,
    /// Required.
    pub pfnCreate: PFN_mimiCreateAppKitViewCallbackROP,
}

mitsuami_ffi::mimi_structure!(MimiAppKitViewCreateInfoROP = MIMI_TYPE_APP_KIT_VIEW_CREATE_INFO_ROP);

/// Runs `pfnTweak` on a node's `AppKitWidget` after its other properties are
/// set, and again whenever they change, so what it sets wins: keep it
/// idempotent. A later call replaces it; NULL takes it away. Not for drawn
/// widgets and native views, which have none of mitsuami's widgets.
///
/// @errors node FUNCTION_UNSUPPORTED
/// @param node kinds=all
/// @param pfnTweak optional
/// @param userData optional
#[unsafe(no_mangle)]
pub extern "C" fn mimiSetAppKitTweakROP(
    node: MimiNode,
    pfnTweak: PFN_mimiAppKitTweakCallbackROP,
    userData: *mut c_void,
) -> MimiResult {
    let user = userData as usize;
    extend::extension_api(&EXTENSION, "mimiSetAppKitTweakROP", &[("node", node.0)], || {
        let instance = extend::current_instance();
        let tweak = mitsuami::appkit::tweak_any(move |view| {
            if let Some(tweak) = pfnTweak
                && extend::is_live(instance)
            {
                extend::mid_turn(|| unsafe {
                    tweak(node, std::ptr::from_ref(view).cast_mut().cast(), user as *mut c_void)
                });
            }
        });
        crate::set_tweak(node, tweak)
    })
}

/// Makes a node that hosts a view of the app's, for what no node
/// covers: `pfnCreate` makes it when the platform makes the node, which
/// then owns it. It's as large as AppKit measures it; a layout changes that.
///
/// # Safety
/// `createInfo` points to a valid `MimiAppKitViewCreateInfoROP`; `view` is
/// valid for a write.
///
/// @errors node FUNCTION_UNSUPPORTED
/// @param view kind=MIMI_NODE_KIND_NATIVE_VIEW
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiCreateAppKitViewROP(
    instance: MimiInstance,
    createInfo: *const MimiAppKitViewCreateInfoROP,
    view: *mut MimiNode,
) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiCreateAppKitViewROP", &[("instance", instance.0)], || {
        let out = unsafe { extend::out_ref(view, "view")? };
        *out = MimiNode::NULL;
        let (info, _) = unsafe { extend::input(createInfo, "createInfo", &[])? };
        extend::reserved_flags(info.flags, "createInfo.flags")?;
        let create = info
            .pfnCreate
            .ok_or_else(|| extend::Error::of("createInfo.pfnCreate", "null", "createInfo.pfnCreate is NULL"))?;
        let user = info.userData as usize;
        let native = mitsuami::appkit::NativeView::appkit(move |_| {
            use mitsuami::appkit::objc2::rc::Retained;
            use mitsuami::appkit::objc2::runtime::NSObject;
            use mitsuami::appkit::objc2_app_kit::NSView;
            let empty = || NSView::new(mitsuami::appkit::objc2::MainThreadMarker::new().expect("the UI thread"));
            let made = crate::created(instance, || unsafe { create(user as *mut c_void) }).cast::<NSObject>();
            // A view, checked: taken unchecked, any other object would get
            // views' messages, and throw.
            match unsafe { Retained::from_raw(made) }.map(Retained::downcast::<NSView>) {
                None => empty(),
                Some(Ok(view)) => view,
                Some(Err(_)) => {
                    extend::warn(
                        "mimiCreateAppKitViewROP",
                        "not-view",
                        None,
                        "pfnCreate returned an object that isn't an NSView: the view is empty",
                    );
                    empty()
                }
            }
        });
        *out = crate::create_view(instance, info.parent, info.userData, native)?;
        Ok(())
    })
}
