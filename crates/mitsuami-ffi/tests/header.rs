//! The C header (`include/mitsuami/mitsuami.h`), the API registry
//! (`registry/mimi.xml`) and the command table (`src/commands.rs`) are
//! generated from this crate's source by mitsuami-ffi-gen: this fails when
//! any is stale, and `MITSUAMI_UPDATE_SNAPSHOTS=1` writes them.

fn main() {
    mitsuami_ffi_gen::generate(&mitsuami_ffi_gen::Library { dir: env!("CARGO_MANIFEST_DIR").into(), core: None });
}
