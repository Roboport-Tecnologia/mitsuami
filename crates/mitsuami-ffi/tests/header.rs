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
    fn enum_property_takes(&self, property: i64, value: i64) -> bool {
        mitsuami_ffi::facts::enum_property_takes(property, value)
    }
    fn command_kinds(&self, command: &str, param: &str) -> Option<Vec<i64>> {
        mitsuami_ffi::facts::command_kinds(command, param)
    }
    fn layout_default(&self, member: &str) -> Option<String> {
        mitsuami_ffi::facts::layout_default(member)
    }

    fn menu_target_kinds(&self, target: i64) -> Option<Vec<i64>> {
        mitsuami_ffi::facts::menu_target_kinds(target)
    }

    fn param_default(&self, param: &str) -> Option<String> {
        mitsuami_ffi::facts::param_default(param)
    }

    fn menu_target(&self, member: &str) -> Option<i64> {
        mitsuami_ffi::facts::menu_target(member)
    }

    fn built_menu(&self, property: i64) -> Option<i64> {
        mitsuami_ffi::facts::built_menu(property)
    }
}

/// The example the README shows compiles against the header, warnings as
/// errors, where a C compiler is installed, and clang-tidy (the repository's
/// `.clang-tidy`: the analyzer) finds nothing in it, where it's installed.
fn examples_compile() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    mitsuami_ffi_gen::check_syntax(dir, &["include"], "examples/counter.c");
    for std in ["-std=c99", "-std=c11"] {
        mitsuami_ffi_gen::check_tidy(dir, &["include"], "examples/counter.c", std);
    }
}

// Every binary that links mitsuami-ffi lists its extensions: MSVC's
// linker wants the list even where nothing reads it.
mitsuami_ffi::extensions![];

fn main() {
    mitsuami_ffi_gen::generate(&mitsuami_ffi_gen::Library::core(env!("CARGO_MANIFEST_DIR")).facts(Facts));
    examples_compile();
}
