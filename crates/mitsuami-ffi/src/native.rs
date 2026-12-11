//! The escape hatch past semantic props: code run on a node's native view.

use super::*;

/// Runs `apply` on node `id`'s native view after its other props are set,
/// and again whenever they change, so what it sets wins: keep it
/// idempotent. `native` is the view itself: a `GtkWidget *` on GTK, an
/// `NSView *` on macOS, a `QObject *` (the item) with the `kde` build, and
/// a `UIElement`'s `IInspectable *` on Windows, borrowed for the call. A
/// later call replaces the earlier one. Headless tests don't run it.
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
