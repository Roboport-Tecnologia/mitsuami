//! Tells crates that package this library for C where its header and its
//! registry are: `DEP_MITSUAMI_INCLUDE` (the folder holding
//! `mitsuami/mitsuami.h`) and `DEP_MITSUAMI_REGISTRY` (the folder holding
//! `mimi.xml`) in their build scripts (`links = "mitsuami"`).

fn main() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    println!("cargo:include={}", dir.join("include").display());
    println!("cargo:registry={}", dir.join("registry").display());
    println!("cargo:rerun-if-changed=build.rs");
}
