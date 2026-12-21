//! Compiles the C++ layer (`cpp/`) against the system's Qt 6, when the `qt`
//! feature is on and the target is Linux. Qt is found with pkg-config, and
//! moc runs on the one header that declares QObjects.
//!
//! It's linked into the crate, and Qt with it, unless the `dlopen` feature
//! is on (`mitsuami`'s `gtk-kde`): then it's a shared library of its own,
//! which links Qt and which the crate carries and loads as the app starts
//! on Kirigami (`src/shim.rs`), so the program links no Qt and runs on GTK
//! where Qt isn't installed.

use std::path::PathBuf;
use std::process::Command;

// QtDBus for notifications: Plasma's notification server is on the session
// bus.
const MODULES: [&str; 6] = ["Qt6Widgets", "Qt6Quick", "Qt6Qml", "Qt6QuickControls2", "Qt6Gui", "Qt6DBus"];

fn main() {
    println!("cargo:rerun-if-changed=cpp/shim.h");
    println!("cargo:rerun-if-changed=cpp/shim.cpp");
    println!("cargo:rerun-if-changed=cpp/probe.cpp");
    println!("cargo:rerun-if-env-changed=MITSUAMI_SKIP_QT");
    let linux = std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "linux");
    // `MITSUAMI_SKIP_QT=1`: no C++ layer, for type-checking (`cargo check`,
    // `clippy`) where Qt isn't installed, e.g. from macOS. Doesn't link.
    // docs.rs (`DOCS_RS`) has no Qt either, and documenting doesn't link.
    let skip = ["MITSUAMI_SKIP_QT", "DOCS_RS"].iter().any(|var| std::env::var_os(var).is_some());
    if !linux || std::env::var_os("CARGO_FEATURE_QT").is_none() {
        return;
    }
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let shared = std::env::var_os("CARGO_FEATURE_DLOPEN").is_some();
    let library = out.join("libmitsuami_kirigami_shim.so");
    if skip {
        // Nothing to carry: loading it says so (`src/shim.rs`).
        if shared {
            std::fs::write(&library, []).expect("mitsuami-kirigami: an empty shim library");
        }
        return;
    }
    let mut includes = Vec::new();
    let mut links = Vec::new();
    for module in MODULES {
        // A shared shim links Qt itself: nothing of Qt's goes to the crate.
        match pkg_config::Config::new().atleast_version("6.5").cargo_metadata(!shared).probe(module) {
            Ok(lib) => {
                links.extend(lib.link_paths.iter().map(|path| format!("-L{}", path.display())));
                links.extend(lib.link_files.iter().map(|file| file.display().to_string()));
                links.extend(lib.libs.iter().map(|name| format!("-l{name}")));
                // Qt's platform headers (`qpa/`, for a window's
                // `wl_surface`) are under the module's version.
                if module == "Qt6Gui" {
                    for path in lib.include_paths.iter().filter(|p| p.ends_with("QtGui")) {
                        includes.push(path.join(&lib.version));
                        includes.push(path.join(&lib.version).join("QtGui"));
                    }
                }
                includes.extend(lib.include_paths)
            }
            Err(e) => panic!(
                "mitsuami-kirigami: the Qt 6 development files are missing ({module}): {e}\n\
                 Install Qt 6.5 or newer with Qt Quick Controls, plus Kirigami and qqc2-desktop-style."
            ),
        }
    }
    let libexec = pkg_config::get_variable("Qt6Core", "libexecdir").expect("Qt6Core has a libexecdir");
    let moc_out = out.join("moc_shim.cpp");
    let status = Command::new(PathBuf::from(libexec).join("moc"))
        .arg("cpp/shim.h")
        .arg("-o")
        .arg(&moc_out)
        .status()
        .expect("mitsuami-kirigami: cannot run Qt's moc");
    assert!(status.success(), "mitsuami-kirigami: moc failed");

    // For tests/shim.rs, which lints the shim with clang-tidy.
    let paths = std::env::join_paths(&includes).expect("Qt's include paths join");
    println!("cargo:rustc-env=MITSUAMI_KIRIGAMI_QT_INCLUDES={}", paths.display());

    let mut build = cc::Build::new();
    build.cpp(true).std("c++17").file("cpp/shim.cpp").file("cpp/probe.cpp").file(&moc_out).include("cpp").flag("-fPIC");
    for include in includes {
        build.include(include);
    }
    if !shared {
        build.compile("mitsuami_kirigami_shim");
        return;
    }
    // `-z defs`: a symbol Qt doesn't have fails here, not as the app starts.
    let objects = build.compile_intermediates();
    let status = build
        .get_compiler()
        .to_command()
        .arg("-shared")
        .arg("-Wl,-soname,libmitsuami_kirigami_shim.so")
        .arg("-Wl,-z,defs")
        .arg("-Wl,--as-needed")
        .arg("-o")
        .arg(&library)
        .args(&objects)
        .args(&links)
        .status()
        .expect("mitsuami-kirigami: cannot run the C++ compiler to link the shim");
    assert!(status.success(), "mitsuami-kirigami: linking the shim failed");
}
