//! `MIMI_ROP_gtk_native`: on GTK 4, a node's own `GtkWidget` to tweak, and
//! widgets the app makes with GTK, as nodes.

use std::ffi::c_void;

use mitsuami_ffi::extend::{self, Extension};
use mitsuami_ffi::{MimiFlags64, MimiInstance, MimiNode, MimiResult, MimiStructureType};

pub static EXTENSION: Extension = Extension {
    name: "MIMI_ROP_gtk_native",
    version: 1,
    number: 2,
    requires: &[],
    functions: &[mitsuami_ffi::function!(mimiSetGtkTweakROP), mitsuami_ffi::function!(mimiCreateGtkViewROP)],
    kinds: &[],
};

pub const MIMI_TYPE_GTK_VIEW_CREATE_INFO_ROP: MimiStructureType = 1000001001;

/// Runs on a node's `GtkWidget *` (`widget`, borrowed for the call): the
/// control itself, a list's or text area's own view and not the scrolled
/// window around it, a group's card. `userData` is the one it was set with.
///
/// It may make no mimi calls: the platform runs it while it changes the
/// tree, and they fail with `MIMI_ERROR_CALL_ORDER_INVALID`.
pub type PFN_mimiGtkTweakCallbackROP =
    Option<unsafe extern "C" fn(node: MimiNode, widget: *mut c_void, userData: *mut c_void)>;

/// Makes the `GtkWidget *` a view hosts, once, when the platform makes its
/// node, as `gtk_*_new` returns it (a floating reference, which the node
/// takes); NULL: an empty box. `userData` is the view's.
///
/// It may make no mimi calls: the platform runs it while it changes the
/// tree, and they fail with `MIMI_ERROR_CALL_ORDER_INVALID`.
pub type PFN_mimiCreateGtkViewCallbackROP = Option<unsafe extern "C" fn(userData: *mut c_void) -> *mut c_void>;

/// `MimiGtkViewCreateInfoROP`'s flags: none yet.
pub type MimiGtkViewCreateFlagsROP = MimiFlags64;

/// What `mimiCreateGtkViewROP` makes.
#[repr(C)]
pub struct MimiGtkViewCreateInfoROP {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// Reserved: 0.
    pub flags: MimiGtkViewCreateFlagsROP,
    /// @optional
    pub parent: MimiNode,
    /// Given back in its events and to `pfnCreate`.
    pub userData: *mut c_void,
    /// Required.
    pub pfnCreate: PFN_mimiCreateGtkViewCallbackROP,
}

mitsuami_ffi::mimi_structure!(MimiGtkViewCreateInfoROP = MIMI_TYPE_GTK_VIEW_CREATE_INFO_ROP);

/// Runs `pfnTweak` on a node's `GtkWidget` after its other properties are
/// set, and again whenever they change, so what it sets wins: keep it
/// idempotent. A later call replaces it; NULL takes it away. Not for drawn
/// widgets and native views, which have none of mitsuami's widgets.
///
/// @errors node FUNCTION_UNSUPPORTED
/// @param node kinds=all
/// @param pfnTweak optional
/// @param userData optional
#[unsafe(no_mangle)]
pub extern "C" fn mimiSetGtkTweakROP(
    node: MimiNode,
    pfnTweak: PFN_mimiGtkTweakCallbackROP,
    userData: *mut c_void,
) -> MimiResult {
    let user = userData as usize;
    extend::extension_api(&EXTENSION, "mimiSetGtkTweakROP", &[("node", node.0)], || {
        crate::running(mitsuami::Toolkit::Gtk)?;
        use mitsuami::gtk::gtk::glib::object::ObjectType;
        let instance = extend::current_instance();
        let tweak = mitsuami::gtk::tweak_any(move |widget| {
            if let Some(tweak) = pfnTweak
                && extend::is_live(instance)
            {
                extend::mid_turn(|| unsafe { tweak(node, widget.as_ptr().cast(), user as *mut c_void) });
            }
        });
        crate::set_tweak(node, tweak)
    })
}

/// Makes a node that hosts a GTK widget of the app's, for what no node
/// covers: `pfnCreate` makes it when the platform makes the node, which
/// then owns it. It's as large as GTK measures it; a layout changes that.
///
/// # Safety
/// `createInfo` points to a valid `MimiGtkViewCreateInfoROP`; `view` is
/// valid for a write.
///
/// @errors node FUNCTION_UNSUPPORTED
/// @param view kind=MIMI_NODE_KIND_NATIVE_VIEW
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiCreateGtkViewROP(
    instance: MimiInstance,
    createInfo: *const MimiGtkViewCreateInfoROP,
    view: *mut MimiNode,
) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiCreateGtkViewROP", &[("instance", instance.0)], || {
        crate::running(mitsuami::Toolkit::Gtk)?;
        let out = unsafe { extend::out_ref(view, "view")? };
        *out = MimiNode::NULL;
        let (info, _) = unsafe { extend::input(createInfo, "createInfo", &[])? };
        extend::reserved_flags(info.flags, "createInfo.flags")?;
        let create = info
            .pfnCreate
            .ok_or_else(|| extend::Error::of("createInfo.pfnCreate", "null", "createInfo.pfnCreate is NULL"))?;
        let user = info.userData as usize;
        let native = mitsuami::gtk::NativeView::gtk(move |_| {
            use mitsuami::gtk::gtk::glib::gobject_ffi;
            use mitsuami::gtk::gtk::{
                self,
                glib::translate::{IntoGlib, from_glib_none},
                prelude::*,
            };
            match crate::created(instance, || unsafe { create(user as *mut c_void) }) {
                p if p.is_null() => gtk::Box::default().upcast(),
                // A widget, checked: taken unchecked, any other object
                // would be used as one (glib checks only in debug builds).
                p if unsafe {
                    gobject_ffi::g_type_check_instance_is_a(p.cast(), gtk::Widget::static_type().into_glib())
                } == 0 =>
                {
                    extend::warn(
                        "mimiCreateGtkViewROP",
                        "not-widget",
                        None,
                        "pfnCreate returned an object that isn't a GtkWidget: the view is empty",
                    );
                    gtk::Box::default().upcast()
                }
                // Takes the floating reference.
                p => unsafe { from_glib_none::<_, gtk::Widget>(p.cast::<gtk::ffi::GtkWidget>()) },
            }
        });
        *out = crate::create_view(instance, info.parent, info.userData, native)?;
        Ok(())
    })
}
