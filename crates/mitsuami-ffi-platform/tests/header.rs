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
        "win32_native.rs",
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
    // mitsuami-sys's `extensions.rs` is written by hand: it declares each
    // module this generates, and only those, or one is never compiled (or
    // one that's gone still is).
    let sys = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../mitsuami-sys/src");
    let listed = std::fs::read_to_string(sys.join("extensions.rs")).expect("mitsuami-sys's extensions.rs");
    let mut declared: Vec<String> = listed
        .lines()
        .filter_map(|l| l.trim().strip_prefix("pub mod ")?.strip_suffix(';').map(|m| format!("{m}.rs")))
        .collect();
    let mut files: Vec<String> = std::fs::read_dir(sys.join("extensions"))
        .expect("mitsuami-sys's extensions")
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    let mut generated: Vec<String> = modules.iter().map(|m| m.to_string()).collect();
    declared.sort();
    files.sort();
    generated.sort();
    assert_eq!(declared, generated, "mitsuami-sys's extensions.rs declares other modules than this generates");
    assert_eq!(files, generated, "mitsuami-sys's src/extensions has other files than this generates");
}
