//! The MIMI_ROP_qt_native extension to mitsuami's C API, declared for Rust: for a plug-in that
//! builds on it. Generated from the crate's Rust source by mitsuami-ffi-gen: don't edit.

#![allow(unused_imports)]

use core::ffi::{CStr, c_char, c_void};

use crate::*;

/// The extension's name: what an instance enables it by.
pub const EXTENSION_NAME: &CStr = c"MIMI_ROP_qt_native";

pub const MIMI_TYPE_QT_VIEW_CREATE_INFO_ROP: MimiStructureType = 1000004001;

/// `MimiQtViewCreateInfoROP`'s flags: none yet.
pub type MimiQtViewCreateFlagsROP = MimiFlags64;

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
#[derive(Clone, Copy)]
pub struct MimiQtViewCreateInfoROP {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// Reserved: 0.
    pub flags: MimiQtViewCreateFlagsROP,
    pub parent: MimiNode,
    /// Given back in its events and to `pfnCreate`.
    pub userData: *mut c_void,
    /// Required.
    pub pfnCreate: PFN_mimiCreateQtViewCallbackROP,
}

impl Default for MimiQtViewCreateInfoROP {
    fn default() -> MimiQtViewCreateInfoROP {
        MimiQtViewCreateInfoROP { r#type: MIMI_TYPE_QT_VIEW_CREATE_INFO_ROP, ..unsafe { core::mem::zeroed() } }
    }
}

/// The extension's functions, as an instance that enabled it has them.
#[derive(Clone, Copy)]
pub struct Functions {
    /// Makes a node that hosts a QML item of the app's, for what no node
    /// covers: `pfnCreate` makes it when the platform makes the node, which
    /// then owns it. It's as large as Qt measures it; a layout changes that.
    ///
    /// `createInfo` points to a valid `MimiQtViewCreateInfoROP`; `view` is
    /// valid for a write.
    pub mimiCreateQtViewROP: unsafe extern "C" fn(
        instance: MimiInstance,
        createInfo: *const MimiQtViewCreateInfoROP,
        view: *mut MimiNode,
    ) -> MimiResult,
    /// A QML object inside `object` (its `QObject` children, all the way
    /// down) whose `property` reads as `value` (`"scrollFlickableTarget"`,
    /// `"true"`: the desktop style's wheel handler), as Rust's
    /// `QmlObject::find`: `*found` is it, or NULL when none is. A tweak may
    /// call it.
    ///
    /// `object` is a live `QObject *` on the instance's thread; `property`
    /// and `value` are NUL-terminated strings; `found` is valid for a write.
    pub mimiFindQtObjectROP: unsafe extern "C" fn(
        object: *mut c_void,
        property: *const c_char,
        value: *const c_char,
        found: *mut *mut c_void,
    ) -> MimiResult,
    /// The object an object-valued property of a QML object holds (`palette`,
    /// which Qt makes with no parent, so no find reaches it): `*value` is its
    /// `QObject *`, for the setters, or NULL when the property holds none, as
    /// Rust's `QmlObject::object`. A tweak may call it.
    ///
    /// `object` is a live `QObject *` on the instance's thread; `name` is a
    /// NUL-terminated string; `value` is valid for a write.
    pub mimiGetQtObjectPropertyROP:
        unsafe extern "C" fn(object: *mut c_void, name: *const c_char, value: *mut *mut c_void) -> MimiResult,
    /// Makes a QML item from `qml`, mitsuami's imports in front
    /// (`"QQC2.SpinBox { to: 5 }"`), for `pfnCreate` to return: `*item` is its
    /// `QObject *`. QML that doesn't load is `MIMI_ERROR_VALIDATION_FAILURE`,
    /// the messenger saying why.
    ///
    /// `qml` is a NUL-terminated string; `item` is valid for a write.
    pub mimiLoadQmlROP:
        unsafe extern "C" fn(instance: MimiInstance, qml: *const c_char, item: *mut *mut c_void) -> MimiResult,
    /// Sets a property of a QML object (a tweak's item, or one found in it):
    /// what C can't do itself, `QObject::setProperty`, as Rust's `QmlObject`
    /// does (a button's `flat`, `keyNavigationWraps`). A name the object hasn't is a
    /// dynamic property it gets, as Qt makes one. A tweak may call it.
    ///
    /// `object` is a live `QObject *` on the instance's thread; `name` is a
    /// NUL-terminated string.
    pub mimiSetQtBoolPropertyROP:
        unsafe extern "C" fn(object: *mut c_void, name: *const c_char, value: MimiBool32) -> MimiResult,
    /// `mimiSetQtBoolPropertyROP`, for an `int` (`snapMode`, `wrapMode`).
    ///
    /// As `mimiSetQtBoolPropertyROP`'s.
    pub mimiSetQtIntPropertyROP:
        unsafe extern "C" fn(object: *mut c_void, name: *const c_char, value: i32) -> MimiResult,
    /// `mimiSetQtBoolPropertyROP`, for a `real` (`padding`, `verticalStepSize`).
    ///
    /// As `mimiSetQtBoolPropertyROP`'s.
    pub mimiSetQtRealPropertyROP:
        unsafe extern "C" fn(object: *mut c_void, name: *const c_char, value: f64) -> MimiResult,
    /// `mimiSetQtBoolPropertyROP`, for a `string` (UTF-8).
    ///
    /// As `mimiSetQtBoolPropertyROP`'s; `value` is a NUL-terminated string.
    pub mimiSetQtStringPropertyROP:
        unsafe extern "C" fn(object: *mut c_void, name: *const c_char, value: *const c_char) -> MimiResult,
    /// Runs `pfnTweak` on a node's `QtWidget` after its other properties are
    /// set, and again whenever they change, so what it sets wins: keep it
    /// idempotent. A later call replaces it; NULL takes it away. Not for drawn
    /// widgets and native views, which have none of mitsuami's widgets.
    pub mimiSetQtTweakROP:
        unsafe extern "C" fn(node: MimiNode, pfnTweak: PFN_mimiQtTweakCallbackROP, userData: *mut c_void) -> MimiResult,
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
            mimiCreateQtViewROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        createInfo: *const MimiQtViewCreateInfoROP,
                        view: *mut MimiNode,
                    ) -> MimiResult,
                >(find(c"mimiCreateQtViewROP")?)
            },
            mimiFindQtObjectROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        object: *mut c_void,
                        property: *const c_char,
                        value: *const c_char,
                        found: *mut *mut c_void,
                    ) -> MimiResult,
                >(find(c"mimiFindQtObjectROP")?)
            },
            mimiGetQtObjectPropertyROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        object: *mut c_void,
                        name: *const c_char,
                        value: *mut *mut c_void,
                    ) -> MimiResult,
                >(find(c"mimiGetQtObjectPropertyROP")?)
            },
            mimiLoadQmlROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        qml: *const c_char,
                        item: *mut *mut c_void,
                    ) -> MimiResult,
                >(find(c"mimiLoadQmlROP")?)
            },
            mimiSetQtBoolPropertyROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(object: *mut c_void, name: *const c_char, value: MimiBool32) -> MimiResult,
                >(find(c"mimiSetQtBoolPropertyROP")?)
            },
            mimiSetQtIntPropertyROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(object: *mut c_void, name: *const c_char, value: i32) -> MimiResult,
                >(find(c"mimiSetQtIntPropertyROP")?)
            },
            mimiSetQtRealPropertyROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(object: *mut c_void, name: *const c_char, value: f64) -> MimiResult,
                >(find(c"mimiSetQtRealPropertyROP")?)
            },
            mimiSetQtStringPropertyROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(object: *mut c_void, name: *const c_char, value: *const c_char) -> MimiResult,
                >(find(c"mimiSetQtStringPropertyROP")?)
            },
            mimiSetQtTweakROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        node: MimiNode,
                        pfnTweak: PFN_mimiQtTweakCallbackROP,
                        userData: *mut c_void,
                    ) -> MimiResult,
                >(find(c"mimiSetQtTweakROP")?)
            },
        })
    }
}
