//! Each extension's C header (`include/mitsuami/mitsuami_rop_<name>.h`) and
//! registry fragment (`registry/mimi_rop_<name>.xml`) are generated from
//! its module, against mitsuami-ffi's source, by mitsuami-ffi-gen, with
//! its declarations for Rust (mitsuami-sys's `extensions`): this fails
//! when any is stale, and `MITSUAMI_UPDATE_SNAPSHOTS=1` writes them.

// Every binary that links mitsuami-ffi lists its extensions: MSVC's
// linker wants the list even where nothing reads it.
mitsuami_ffi::extensions![; mitsuami_ffi_platform::EXTENSIONS];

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
        "testing.rs",
    ];
    for module in modules {
        // Declared for Rust too, in mitsuami-sys: a plug-in builds on these
        // (a GPU surface's handles, a native view) as an app does.
        let sys = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../mitsuami-sys/src/extensions").join(module);
        let library = mitsuami_ffi_gen::Library::extension(env!("CARGO_MANIFEST_DIR"), env!("MITSUAMI_FFI_DIR"))
            .file(module)
            .rust(sys);
        mitsuami_ffi_gen::generate(&library);
    }
}
