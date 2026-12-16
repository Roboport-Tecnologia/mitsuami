//! A function a later minor of the API adds (`@since 1.1`), on a copy of
//! the core's source at 1.1: the registry lists it in that version's
//! feature, the header and the registry say so, and mitsuami-sys has it as
//! an `Option`, looked up as one, so a plug-in built with those
//! declarations loads in a 1.0 library. No real function is marked: every
//! one is 1.0's until 1.0 is released.

use std::path::{Path, PathBuf};

use mitsuami_ffi_gen::{Library, generate};

const NEWER: &str = r#"
/// Does nothing: what a later minor added.
///
/// @since 1.1
/// @global
/// @thread any
/// @errors RUNTIME_FAILURE
#[unsafe(no_mangle)]
pub extern "C" fn mimiDoNothingNewer() -> MimiResult {
    MIMI_SUCCESS
}
"#;

/// The core's source in a folder of its own, its version made 1.1 and
/// `extra` added to its types, with a mitsuami-sys beside it for the
/// declarations.
fn core_at_1_1(name: &str, extra: &str) -> PathBuf {
    let core = Path::new(env!("CARGO_MANIFEST_DIR")).join("../mitsuami-ffi");
    let dir = std::env::temp_dir().join(format!("mitsuami-ffi-gen-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let src = dir.join("core/src");
    std::fs::create_dir_all(&src).unwrap();
    std::fs::create_dir_all(dir.join("core/registry")).unwrap();
    std::fs::create_dir_all(dir.join("mitsuami-sys/src")).unwrap();
    std::fs::copy(core.join("registry/reservations.toml"), dir.join("core/registry/reservations.toml")).unwrap();
    for entry in std::fs::read_dir(core.join("src")).unwrap().flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|e| e == "rs") {
            let mut text = std::fs::read_to_string(&path).unwrap();
            if path.ends_with("types.rs") {
                let at_1_0 = "API_VERSION: MimiVersion = make_version(1, 0, 0);";
                assert!(text.contains(at_1_0), "the core is 1.0: this test makes it 1.1");
                text = text.replace(at_1_0, "API_VERSION: MimiVersion = make_version(1, 1, 0);") + extra;
            }
            std::fs::write(src.join(path.file_name().unwrap()), text).unwrap();
        }
    }
    dir
}

fn generated(dir: &Path) {
    generate(&Library::core(dir.join("core")).update(true).format(false).oracle(false));
}

/// The text between `from` and the next `until` after it.
fn section<'a>(text: &'a str, from: &str, until: &str) -> &'a str {
    let start = text.find(from).unwrap_or_else(|| panic!("no {from}"));
    let rest = &text[start..];
    &rest[..rest.find(until).unwrap_or(rest.len())]
}

#[test]
fn a_later_minor_s_function_is_optional() {
    let dir = core_at_1_1("since", NEWER);
    generated(&dir);
    let registry = std::fs::read_to_string(dir.join("core/registry/mimi.xml")).unwrap();
    let first = section(&registry, "<feature api=\"mimi\" name=\"MIMI_VERSION_1_0\" number=\"1.0\">", "</feature>");
    let later = section(&registry, "<feature api=\"mimi\" name=\"MIMI_VERSION_1_1\" number=\"1.1\">", "</feature>");
    assert!(first.contains("<command name=\"mimiCreateInstance\"/>"), "1.0 has the functions of no @since");
    assert!(first.contains("<type name=\"MIMI_API_VERSION_1_0\"/>"));
    assert!(!first.contains("mimiDoNothingNewer"), "1.0 hasn't 1.1's function");
    assert!(later.contains("<command name=\"mimiDoNothingNewer\"/>"), "1.1 has it");
    assert!(later.contains("<type name=\"MIMI_API_VERSION_1_1\"/>"));
    assert!(!later.contains("mimiCreateInstance"), "1.1 has only what it added");
    assert!(registry.contains("#define <name>MIMI_API_VERSION_1_1</name> <type>MIMI_MAKE_VERSION</type>(1, 1, 0)"));
    assert!(registry.contains("Since API 1.1: a library of an older minor hasn't it."));

    let header = std::fs::read_to_string(dir.join("core/include/mitsuami/mitsuami.h")).unwrap();
    assert!(header.contains("#define MIMI_API_VERSION_1_0 MIMI_MAKE_VERSION(1, 0, 0)"));
    assert!(header.contains("#define MIMI_API_VERSION_1_1 MIMI_MAKE_VERSION(1, 1, 0)"));
    assert!(header.contains("Since API 1.1: a library of an older minor hasn't it."));
    assert!(header.contains("mimiDoNothingNewer(void);"));

    // A plain pointer for 1.0's, required; an Option for 1.1's, looked up
    // as one.
    let sys = std::fs::read_to_string(dir.join("mitsuami-sys/src/lib.rs")).unwrap();
    let sys: String = sys.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(sys.contains("pub const MIMI_API_VERSION_1_1: MimiVersion = (1 << 48) | (1 << 32);"));
    assert!(sys.contains("pub mimiDoNothingNewer: Option<unsafe extern \"C\" fn() -> MimiResult>,"), "{sys}");
    assert!(sys.contains("pub mimiCreateInstance: unsafe extern \"C\" fn("));
    assert!(sys.contains("mimiDoNothingNewer: lookup.optional(c\"mimiDoNothingNewer\", MIMI_API_VERSION_1_1)?"));
    assert!(sys.contains("lookup.required(c\"mimiCreateInstance\")?"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_function_is_of_a_minor_the_api_has() {
    let dir = core_at_1_1("since-later", &NEWER.replace("@since 1.1", "@since 1.2"));
    let refused = std::panic::catch_unwind(|| generated(&dir)).expect_err("1.2's function in a 1.1 API");
    let why = refused.downcast_ref::<String>().cloned().unwrap_or_default();
    assert!(why.contains("mimiDoNothingNewer: @since 1.2, and the API is 1.1"), "{why}");
    let _ = std::fs::remove_dir_all(&dir);
}
