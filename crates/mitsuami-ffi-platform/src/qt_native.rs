//! `MIMI_ROP_qt_native`: on Qt Quick and Kirigami, a node's own
//! `QQuickItem` to tweak, QML items the app makes, as nodes, and QML text
//! loaded into one.

use std::ffi::c_void;

use mitsuami_ffi::extend::{self, Extension};
use mitsuami_ffi::{MimiFlags64, MimiInstance, MimiNode, MimiResult, MimiStructureType};

pub static EXTENSION: Extension = Extension {
    name: "MIMI_ROP_qt_native",
    version: 1,
    number: 5,
    requires: &[],
    functions: &[
        mitsuami_ffi::function!(mimiSetQtTweakROP),
        mitsuami_ffi::function!(mimiCreateQtViewROP),
        mitsuami_ffi::function!(mimiLoadQmlROP),
        mitsuami_ffi::function!(mimiSetQtBoolPropertyROP),
        mitsuami_ffi::function!(mimiSetQtIntPropertyROP),
        mitsuami_ffi::function!(mimiSetQtRealPropertyROP),
        mitsuami_ffi::function!(mimiSetQtStringPropertyROP),
        mitsuami_ffi::function!(mimiFindQtObjectROP),
        mitsuami_ffi::function!(mimiGetQtObjectPropertyROP),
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

/// `MimiQtViewCreateInfoROP`'s flags: none yet.
pub type MimiQtViewCreateFlagsROP = MimiFlags64;

/// What `mimiCreateQtViewROP` makes.
#[repr(C)]
pub struct MimiQtViewCreateInfoROP {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// Reserved: 0.
    pub flags: MimiQtViewCreateFlagsROP,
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
        crate::running(mitsuami::Toolkit::Kirigami)?;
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
        crate::running(mitsuami::Toolkit::Kirigami)?;
        let out = unsafe { extend::out_ref(view, "view")? };
        *out = MimiNode::NULL;
        let (info, _) = unsafe { extend::input(createInfo, "createInfo", &[])? };
        extend::reserved_flags(info.flags, "createInfo.flags")?;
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
        crate::running(mitsuami::Toolkit::Kirigami)?;
        let out = unsafe { extend::out_ref(item, "item")? };
        *out = std::ptr::null_mut();
        extend::instance_ui(instance)?;
        let qml = unsafe { extend::text(qml, "qml")? };
        let loaded = mitsuami::kirigami::QmlObject::try_load(&qml)
            .map_err(|why| extend::Error::of("qml", "load", format!("the QML didn't load: {why}")))?;
        *out = loaded.as_ptr();
        Ok(())
    })
}

/// A `QObject *` the app was given (a tweak's item, a found one). Only
/// NULL is checked: as in Qt, a pointer to an object that's gone (its
/// node destroyed) is the app's error, which nothing can tell from a new
/// object at the same address.
///
/// # Safety
/// `object` is null or a live `QObject *`, on the UI thread.
unsafe fn qt_object(object: *mut c_void) -> extend::Result<mitsuami::kirigami::QmlObject> {
    unsafe { mitsuami::kirigami::QmlObject::from_ptr(object) }
        .ok_or_else(|| extend::Error::of("object", "null", "object is NULL"))
}

/// A property's name, which Qt needs: an error for NULL or empty.
///
/// # Safety
/// `name` is null or a NUL-terminated string.
unsafe fn property_name(name: *const std::ffi::c_char) -> extend::Result<String> {
    let name = unsafe { extend::text(name, "name")? };
    if name.is_empty() {
        return Err(extend::Error::of("name", "empty", "name is NULL or empty: name a property"));
    }
    Ok(name)
}

/// Sets a property of a QML object (a tweak's item, or one found in it):
/// what C can't do itself, `QObject::setProperty`, as Rust's `QmlObject`
/// does (a button's `flat`, `keyNavigationWraps`). A name the object hasn't is a
/// dynamic property it gets, as Qt makes one. A tweak may call it.
///
/// # Safety
/// `object` is a live `QObject *` on the instance's thread; `name` is a
/// NUL-terminated string.
///
/// @errors node FUNCTION_UNSUPPORTED
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiSetQtBoolPropertyROP(
    object: *mut c_void,
    name: *const std::ffi::c_char,
    value: mitsuami_ffi::MimiBool32,
) -> MimiResult {
    extend::extension_api_mid_turn(&EXTENSION, "mimiSetQtBoolPropertyROP", &[], || {
        crate::running(mitsuami::Toolkit::Kirigami)?;
        let object = unsafe { qt_object(object)? };
        object.set_bool(&unsafe { property_name(name)? }, value != 0);
        Ok(())
    })
}

/// `mimiSetQtBoolPropertyROP`, for an `int` (`snapMode`, `wrapMode`).
///
/// # Safety
/// As `mimiSetQtBoolPropertyROP`'s.
///
/// @errors node FUNCTION_UNSUPPORTED
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiSetQtIntPropertyROP(
    object: *mut c_void,
    name: *const std::ffi::c_char,
    value: i32,
) -> MimiResult {
    extend::extension_api_mid_turn(&EXTENSION, "mimiSetQtIntPropertyROP", &[], || {
        crate::running(mitsuami::Toolkit::Kirigami)?;
        let object = unsafe { qt_object(object)? };
        object.set_int(&unsafe { property_name(name)? }, value);
        Ok(())
    })
}

/// `mimiSetQtBoolPropertyROP`, for a `real` (`padding`, `verticalStepSize`).
///
/// # Safety
/// As `mimiSetQtBoolPropertyROP`'s.
///
/// @errors node FUNCTION_UNSUPPORTED
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiSetQtRealPropertyROP(
    object: *mut c_void,
    name: *const std::ffi::c_char,
    value: f64,
) -> MimiResult {
    extend::extension_api_mid_turn(&EXTENSION, "mimiSetQtRealPropertyROP", &[], || {
        crate::running(mitsuami::Toolkit::Kirigami)?;
        let object = unsafe { qt_object(object)? };
        mitsuami_ffi::extend::finite("value", &[value])?;
        object.set_real(&unsafe { property_name(name)? }, value);
        Ok(())
    })
}

/// `mimiSetQtBoolPropertyROP`, for a `string` (UTF-8).
///
/// # Safety
/// As `mimiSetQtBoolPropertyROP`'s; `value` is a NUL-terminated string.
///
/// @errors node FUNCTION_UNSUPPORTED
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiSetQtStringPropertyROP(
    object: *mut c_void,
    name: *const std::ffi::c_char,
    value: *const std::ffi::c_char,
) -> MimiResult {
    extend::extension_api_mid_turn(&EXTENSION, "mimiSetQtStringPropertyROP", &[], || {
        crate::running(mitsuami::Toolkit::Kirigami)?;
        let object = unsafe { qt_object(object)? };
        let value = unsafe { extend::text(value, "value")? };
        object.set_str(&unsafe { property_name(name)? }, &value);
        Ok(())
    })
}

/// A QML object inside `object` (its `QObject` children, all the way
/// down) whose `property` reads as `value` (`"scrollFlickableTarget"`,
/// `"true"`: the desktop style's wheel handler), as Rust's
/// `QmlObject::find`: `*found` is it, or NULL when none is. A tweak may
/// call it.
///
/// # Safety
/// `object` is a live `QObject *` on the instance's thread; `property`
/// and `value` are NUL-terminated strings; `found` is valid for a write.
///
/// @errors node FUNCTION_UNSUPPORTED
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiFindQtObjectROP(
    object: *mut c_void,
    property: *const std::ffi::c_char,
    value: *const std::ffi::c_char,
    found: *mut *mut c_void,
) -> MimiResult {
    extend::extension_api_mid_turn(&EXTENSION, "mimiFindQtObjectROP", &[], || {
        crate::running(mitsuami::Toolkit::Kirigami)?;
        let out = unsafe { extend::out_ref(found, "found")? };
        *out = std::ptr::null_mut();
        let object = unsafe { qt_object(object)? };
        let property = unsafe { extend::text(property, "property")? };
        let value = unsafe { extend::text(value, "value")? };
        *out = object.find(&property, &value).map_or(std::ptr::null_mut(), |o| o.as_ptr());
        Ok(())
    })
}

/// The object an object-valued property of a QML object holds (`palette`,
/// which Qt makes with no parent, so no find reaches it): `*value` is its
/// `QObject *`, for the setters, or NULL when the property holds none, as
/// Rust's `QmlObject::object`. A tweak may call it.
///
/// # Safety
/// `object` is a live `QObject *` on the instance's thread; `name` is a
/// NUL-terminated string; `value` is valid for a write.
///
/// @errors node FUNCTION_UNSUPPORTED
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetQtObjectPropertyROP(
    object: *mut c_void,
    name: *const std::ffi::c_char,
    value: *mut *mut c_void,
) -> MimiResult {
    extend::extension_api_mid_turn(&EXTENSION, "mimiGetQtObjectPropertyROP", &[], || {
        crate::running(mitsuami::Toolkit::Kirigami)?;
        let out = unsafe { extend::out_ref(value, "value")? };
        *out = std::ptr::null_mut();
        let object = unsafe { qt_object(object)? };
        let name = unsafe { property_name(name)? };
        *out = object.object(&name).map_or(std::ptr::null_mut(), |o| o.as_ptr());
        Ok(())
    })
}
