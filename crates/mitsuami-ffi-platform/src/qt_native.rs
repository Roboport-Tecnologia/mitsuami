//! `MIMI_ROP_qt_native`: on Qt Quick and Kirigami, a node's own
//! `QQuickItem` to tweak, QML items the app makes, as nodes, and QML text
//! loaded into one.

use std::ffi::c_void;

use mitsuami_ffi::extend::{self, Extension};
use mitsuami_ffi::{MimiInstance, MimiNode, MimiResult, MimiStructureType};

pub static EXTENSION: Extension = Extension {
    name: "MIMI_ROP_qt_native",
    version: 1,
    number: 5,
    requires: &[],
    functions: &[
        mitsuami_ffi::function!(mimiSetQtTweakROP),
        mitsuami_ffi::function!(mimiCreateQtViewROP),
        mitsuami_ffi::function!(mimiLoadQmlROP),
    ],
    kinds: &[],
};

pub const MIMI_TYPE_QT_VIEW_CREATE_INFO_ROP: MimiStructureType = 1000004001;

/// Runs on a node's `QObject *` (`item`, its `QQuickItem`, borrowed for the
/// call). `userData` is the one it was set with.
///
/// It may make no mimi calls: the platform runs it while it changes the
/// tree, and they fail with `MIMI_ERROR_CALL_ORDER_INVALID`.
pub type PFN_mimiQtTweakCallbackROP =
    Option<unsafe extern "C" fn(node: MimiNode, item: *mut c_void, userData: *mut c_void)>;

/// Makes the `QObject *` (a `QQuickItem`) a view hosts, once, when the
/// platform makes its node, which then owns it: `mimiLoadQmlROP` makes one
/// from QML. NULL: an empty item. `userData` is the view's.
///
/// It may make no mimi calls but `mimiLoadQmlROP`: the platform runs it
/// while it changes the tree, and they fail with
/// `MIMI_ERROR_CALL_ORDER_INVALID`.
pub type PFN_mimiCreateQtViewCallbackROP = Option<unsafe extern "C" fn(userData: *mut c_void) -> *mut c_void>;

/// What `mimiCreateQtViewROP` makes.
#[repr(C)]
pub struct MimiQtViewCreateInfoROP {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// @optional
    pub parent: MimiNode,
    /// Given back in its events and to `pfnCreate`.
    pub userData: *mut c_void,
    /// Required.
    pub pfnCreate: PFN_mimiCreateQtViewCallbackROP,
}

mitsuami_ffi::mimi_structure!(MimiQtViewCreateInfoROP = MIMI_TYPE_QT_VIEW_CREATE_INFO_ROP);

/// Runs `pfnTweak` on a node's `QtWidget` after its other properties are
/// set, and again whenever they change, so what it sets wins: keep it
/// idempotent. A later call replaces it; NULL takes it away. Not for drawn
/// widgets and native views, which have none of mitsuami's widgets.
///
/// @errors node FUNCTION_UNSUPPORTED
/// @param node kinds=all
/// @param pfnTweak optional
/// @param userData optional
#[unsafe(no_mangle)]
pub extern "C" fn mimiSetQtTweakROP(
    node: MimiNode,
    pfnTweak: PFN_mimiQtTweakCallbackROP,
    userData: *mut c_void,
) -> MimiResult {
    let user = userData as usize;
    extend::extension_api(&EXTENSION, "mimiSetQtTweakROP", &[("node", node.0)], || {
        let instance = extend::current_instance();
        let tweak = mitsuami::kirigami::tweak_any(move |item| {
            if let Some(tweak) = pfnTweak
                && extend::is_live(instance)
            {
                extend::mid_turn(|| unsafe { tweak(node, item.as_ptr(), user as *mut c_void) });
            }
        });
        crate::set_tweak(node, tweak)
    })
}

/// Makes a node that hosts a QML item of the app's, for what no node
/// covers: `pfnCreate` makes it when the platform makes the node, which
/// then owns it. It's as large as Qt measures it; a layout changes that.
///
/// # Safety
/// `createInfo` points to a valid `MimiQtViewCreateInfoROP`; `view` is
/// valid for a write.
///
/// @errors node FUNCTION_UNSUPPORTED
/// @param view kind=MIMI_NODE_KIND_NATIVE_VIEW
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiCreateQtViewROP(
    instance: MimiInstance,
    createInfo: *const MimiQtViewCreateInfoROP,
    view: *mut MimiNode,
) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiCreateQtViewROP", &[("instance", instance.0)], || {
        let out = unsafe { extend::out_ref(view, "view")? };
        let (info, _) = unsafe { extend::input(createInfo, "createInfo", &[])? };
        let create = info
            .pfnCreate
            .ok_or_else(|| extend::Error::of("createInfo.pfnCreate", "null", "createInfo.pfnCreate is NULL"))?;
        let user = info.userData as usize;
        let native = mitsuami::kirigami::NativeView::qml(move |cx| {
            unsafe { mitsuami::kirigami::QmlObject::from_ptr(crate::created(instance, || create(user as *mut c_void))) }
                .unwrap_or_else(|| cx.load("Item {}"))
        });
        *out = crate::create_view(instance, info.parent, info.userData, native)?;
        Ok(())
    })
}

/// Makes a QML item from `qml`, mitsuami's imports in front
/// (`"QQC2.SpinBox { to: 5 }"`), for `pfnCreate` to return: `*item` is its
/// `QObject *`. QML that doesn't load is `MIMI_ERROR_VALIDATION_FAILURE`,
/// the messenger saying why.
///
/// # Safety
/// `qml` is a NUL-terminated string; `item` is valid for a write.
///
/// @errors node FUNCTION_UNSUPPORTED
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiLoadQmlROP(
    instance: MimiInstance,
    qml: *const std::ffi::c_char,
    item: *mut *mut c_void,
) -> MimiResult {
    // Called from pfnCreate, mid-turn: it only asks Qt for an item.
    extend::extension_api_mid_turn(&EXTENSION, "mimiLoadQmlROP", &[("instance", instance.0)], || {
        let out = unsafe { extend::out_ref(item, "item")? };
        extend::instance_ui(instance)?;
        let qml = unsafe { extend::text(qml, "qml")? };
        let loaded = mitsuami::kirigami::QmlObject::try_load(&qml)
            .map_err(|why| extend::Error::of("qml", "load", format!("the QML didn't load: {why}")))?;
        *out = loaded.as_ptr();
        Ok(())
    })
}
