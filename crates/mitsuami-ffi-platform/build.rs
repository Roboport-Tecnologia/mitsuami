//! Tells crates that package these extensions where their headers and
//! registry fragments are (`links = "mitsuami-platform"`), and gives the
//! tests mitsuami-ffi's folder, whose source they're generated against.

fn main() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    println!("cargo:include={}", dir.join("include").display());
    println!("cargo:registry={}", dir.join("registry").display());
    let core = std::env::var("DEP_MITSUAMI_INCLUDE").expect("mitsuami-ffi publishes its include folder");
    let core = std::path::Path::new(&core).parent().expect("mitsuami-ffi's folder");
    println!("cargo:rustc-env=MITSUAMI_FFI_DIR={}", core.display());
    println!("cargo:rerun-if-env-changed=DEP_MITSUAMI_INCLUDE");
    println!("cargo:rerun-if-changed=build.rs");
}
