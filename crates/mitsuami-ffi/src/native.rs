//! The escape hatch past semantic props: code run on a node's native view.

use super::*;

/// Runs `apply` on node `id`'s native view after its other props are set,
/// and again whenever they change, so what it sets wins: keep it
/// idempotent. `native` is the view itself: a `GtkWidget *` on GTK, an
/// `NSView *` on macOS, a `QObject *` (the item) with the `kde` build, and
/// a `UIElement`'s `IInspectable *` on Windows, borrowed for the call. It's
/// the control a `Tweak` gets: on GTK a list's or text area's own view,
/// not the scrolled window around it, and a group's card. A later call
/// replaces the earlier one. Headless tests don't run it.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_native_tweak(
    id: u32,
    apply: extern "C" fn(user: *mut c_void, native: *mut c_void),
    user: *mut c_void,
) -> bool {
    let user = user as usize;
    guard(|| {
        let ui = ui()?;
        let run = move |native: *mut c_void| apply(user as *mut c_void, native);
        #[cfg(all(target_os = "linux", not(feature = "kde")))]
        let tweak = {
            use mitsuami::gtk::gtk::glib::object::ObjectType;
            mitsuami::gtk::tweak_any(move |widget| run(widget.as_ptr().cast()))
        };
        #[cfg(all(target_os = "linux", feature = "kde"))]
        let tweak = mitsuami::kirigami::tweak_any(move |item| run(item.as_ptr()));
        #[cfg(target_os = "macos")]
        let tweak = mitsuami::appkit::tweak_any(move |view| run(std::ptr::from_ref(view).cast_mut().cast()));
        #[cfg(windows)]
        let tweak = {
            use mitsuami::winui::windows_core::Interface;
            mitsuami::winui::tweak_any(move |element| {
                run(element.as_raw());
                Ok(())
            })
        };
        ui.set_prop(node(id), Prop::Tweak(tweak));
        Ok(())
    })
    .is_some()
}

/// Makes a node that hosts a native view of the app's own, for what no
/// widget covers. `create` runs once, when the backend creates the node,
/// and returns the view, which the node then owns: a new `GtkWidget *` as
/// `gtk_*_new` returns it (floating) on GTK, an `NSView *` with a
/// reference the node takes on macOS, a `QObject *` (a `QQuickItem`) on
/// Qt, and a `UIElement`'s `IInspectable *` with a reference the node
/// takes on Windows. Its size is the platform's natural one: set a size
/// to change it. Null makes an empty view. Headless tests don't call
/// `create`. 0 if it fails.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_create_native_view(
    create: extern "C" fn(user: *mut c_void) -> *mut c_void,
    user: *mut c_void,
) -> u32 {
    let user = user as usize;
    guard(|| {
        let ui = ui()?;
        let create = move || create(user as *mut c_void);
        #[cfg(all(target_os = "linux", not(feature = "kde")))]
        let view = mitsuami::gtk::NativeView::gtk(move |_| {
            use mitsuami::gtk::gtk::{self, glib::translate::from_glib_none, prelude::*};
            match create() {
                p if p.is_null() => gtk::Box::default().upcast(),
                // Takes the floating reference.
                p => unsafe { from_glib_none::<_, gtk::Widget>(p.cast::<gtk::ffi::GtkWidget>()) },
            }
        });
        #[cfg(all(target_os = "linux", feature = "kde"))]
        let view = mitsuami::kirigami::NativeView::qml(move |cx| {
            unsafe { mitsuami::kirigami::QmlObject::from_ptr(create()) }.unwrap_or_else(|| cx.load("Item {}"))
        });
        #[cfg(target_os = "macos")]
        let view = mitsuami::appkit::NativeView::appkit(move |_| {
            use mitsuami::appkit::objc2_app_kit::NSView;
            unsafe { mitsuami::appkit::objc2::rc::Retained::from_raw(create().cast::<NSView>()) }.unwrap_or_else(|| {
                NSView::new(mitsuami::appkit::objc2::MainThreadMarker::new().expect("the UI thread"))
            })
        });
        #[cfg(windows)]
        let view = mitsuami::winui::NativeView::xaml(move |_| {
            use mitsuami::winui::bindings as w;
            use mitsuami::winui::windows_core::Interface;
            match create() {
                p if p.is_null() => w::Grid::new()?.cast::<w::UIElement>(),
                p => Ok(unsafe { w::UIElement::from_raw(p) }),
            }
        });
        let owner = Owner::new_root();
        let id = owner.with(|| view.build(&ui));
        free_with_node(&ui, id, owner);
        Ok(id.raw32())
    })
    .unwrap_or(0)
}

/// On Qt (the `kde` build), makes a QML item from `qml`, with mitsuami's
/// imports in front (`QQC2.SpinBox { to: 5 }`), and returns its
/// `QObject *` for `mitsuami_create_native_view`'s `create` to return.
/// Null on other platforms, and if the QML doesn't load.
///
/// # Safety
/// `qml` is as [`string`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_qml_load(qml: MitsuamiStr) -> *mut c_void {
    guard(|| {
        ui()?;
        let qml = unsafe { string(qml.ptr, qml.len)? };
        #[cfg(all(target_os = "linux", feature = "kde"))]
        {
            let item = mitsuami::kirigami::QmlObject::load(&qml).as_ptr();
            if item.is_null() { Err(format!("the QML didn't load: {qml}")) } else { Ok(item) }
        }
        #[cfg(not(all(target_os = "linux", feature = "kde")))]
        {
            let _ = qml;
            Err("QML views are only on Qt".to_string())
        }
    })
    .unwrap_or(std::ptr::null_mut())
}
