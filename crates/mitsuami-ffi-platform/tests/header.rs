//! Each extension's C header (`include/mitsuami/mitsuami_rop_<name>.h`) and
//! registry fragment (`registry/mimi_rop_<name>.xml`) are generated from
//! its module, against mitsuami-ffi's source, by mitsuami-ffi-gen: this
//! fails when any is stale, and `MITSUAMI_UPDATE_SNAPSHOTS=1` writes them.

fn main() {
    let modules = [
        "gtk_native.rs",
        "qt_native.rs",
        "appkit_native.rs",
        "winui_native.rs",
        "wayland_surface.rs",
        "xlib_surface.rs",
        "xcb_surface.rs",
        "appkit_surface.rs",
        "win32_surface.rs",
    ];
    for module in modules {
        let library =
            mitsuami_ffi_gen::Library::extension(env!("CARGO_MANIFEST_DIR"), env!("MITSUAMI_FFI_DIR")).file(module);
        mitsuami_ffi_gen::generate(&library);
    }
}
