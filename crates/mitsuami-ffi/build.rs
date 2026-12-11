//! Tells crates that package this library for C where its header is:
//! `DEP_MITSUAMI_INCLUDE` in their build scripts (`links = "mitsuami"`).

fn main() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("include");
    println!("cargo:include={}", dir.display());
    println!("cargo:rerun-if-changed=build.rs");
}
