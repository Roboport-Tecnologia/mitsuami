//! The C header (`include/mitsuami/mitsuami.h`), the API registry
//! (`registry/mimi.xml`) and the command table (`src/commands.rs`) are
//! generated from this crate's source by mitsuami-ffi-gen: this fails when
//! any is stale, and `MITSUAMI_UPDATE_SNAPSHOTS=1` writes them.

/// The core's facts about its kinds of node, from mitsuami-ffi's tables.
struct Facts;

impl mitsuami_ffi_gen::Facts for Facts {
    fn property_kinds(&self, enum_name: &str, value: i64) -> Option<Vec<i64>> {
        mitsuami_ffi::facts::property_kinds(enum_name, value)
    }
    fn event(&self, structure_type: i64) -> Option<(Vec<i64>, Vec<String>)> {
        mitsuami_ffi::facts::event(structure_type)
    }
    fn kind(&self, kind: i64) -> Option<(String, Option<i64>)> {
        mitsuami_ffi::facts::kind(kind)
    }
}

fn main() {
    mitsuami_ffi_gen::generate(&mitsuami_ffi_gen::Library::core(env!("CARGO_MANIFEST_DIR")).facts(Facts));
}
