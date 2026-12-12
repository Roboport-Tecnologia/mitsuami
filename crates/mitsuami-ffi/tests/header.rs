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
}

/// The examples the README shows compile against the header as C99 and
/// C11, warnings as errors, where a C compiler is installed.
fn examples_compile() {
    let dir = env!("CARGO_MANIFEST_DIR");
    for example in ["examples/counter.c"] {
        for std in ["-std=c99", "-std=c11"] {
            let status = std::process::Command::new("cc")
                .current_dir(dir)
                .args(["-Iinclude", "-fsyntax-only", "-Wall", "-Wextra", "-pedantic", "-Werror", std, example])
                .status();
            match status {
                Ok(status) => assert!(status.success(), "{example} doesn't compile with cc {std}"),
                Err(_) => return println!("cc isn't installed: the examples aren't compiled"),
            }
        }
    }
}

// Every binary that links mitsuami-ffi lists its extensions: MSVC's
// linker wants the list even where nothing reads it.
mitsuami_ffi::extensions![];

fn main() {
    mitsuami_ffi_gen::generate(&mitsuami_ffi_gen::Library::core(env!("CARGO_MANIFEST_DIR")).facts(Facts));
    examples_compile();
}
