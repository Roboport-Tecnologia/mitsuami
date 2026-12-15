//! The generator as a plug-in's author runs it: the program, with the
//! core's registry in it and none of mitsuami's source. It writes the
//! header and the registry fragment of an extension nobody reserved a
//! number for (an `X` tag, one of the numbers that are nobody's), refuses
//! a name that's neither that nor reserved, and takes a reservation the
//! author brings.

use std::path::{Path, PathBuf};
use std::process::Command;

const GENERATOR: &str = env!("CARGO_BIN_EXE_mitsuami-ffi-gen");

/// A plug-in's crate in a folder of its own: one extension, one function.
fn plugin(name: &str, tag: &str, number: i64) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mitsuami-ffi-gen-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    let source = format!(
        r#"
pub static EXTENSION: Extension = Extension {{
    name: c"{name}",
    version: 1,
    number: {number},
    requires: &[],
    functions: &[],
}};

/// Makes a chart in `parent`.
///
/// # Safety
/// `chart` is valid for a write.
///
/// @errors node
/// @param parent kinds=MIMI_NODE_KIND_CONTAINER
/// @param chart kind=MIMI_NODE_KIND_DRAWN
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiCreateChart{tag}(parent: MimiNode, chart: *mut MimiNode) -> MimiResult {{
    0
}}

/// Names a chart, from a fixed-size buffer.
///
/// # Safety
/// `name` points to a buffer of that size.
///
/// @errors node
/// @param chart kinds=MIMI_NODE_KIND_DRAWN
/// @param name array=MIMI_MAX_RESULT_STRING_SIZE
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiSetChartName{tag}(chart: MimiNode, name: *const c_char) -> MimiResult {{
    0
}}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiExtensionMain(loadInfo: *const MimiExtensionLoadInfo) -> MimiResult {{
    0
}}
"#
    );
    std::fs::write(dir.join("src/lib.rs"), source).unwrap();
    dir
}

/// Runs the generator, laying nothing out (clang-format may not be
/// installed): whether it succeeded, and what it said.
fn generate(dir: &Path, args: &[&str]) -> (bool, String) {
    let out = Command::new(GENERATOR).arg(dir).arg("--no-format").args(args).output().unwrap();
    (out.status.success(), String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout))
}

#[test]
fn an_unreserved_extension_takes_a_number_thats_nobodys() {
    let out = Command::new(GENERATOR).args(["adhoc", "MIMI_XACME_charts"]).output().unwrap();
    let number: i64 = String::from_utf8(out.stdout).unwrap().trim().parse().unwrap();
    assert!((10000..=20000).contains(&number));
    // From the name: the same for everyone who builds it.
    assert_eq!(mitsuami_ffi_gen::adhoc_number("MIMI_XACME_charts"), number);
    assert_ne!(mitsuami_ffi_gen::adhoc_number("MIMI_XACME_plots"), number);
    // Only for a name that says it's unreserved.
    assert!(!Command::new(GENERATOR).args(["adhoc", "MIMI_ACME_charts"]).status().unwrap().success());

    let dir = plugin("MIMI_XACME_charts", "XACME", number);
    // Nothing written yet: a check fails, and writes nothing.
    let (ok, said) = generate(&dir, &["--check"]);
    assert!(!ok && said.contains("is stale"), "{said}");
    assert!(!dir.join("include").exists());

    let (ok, said) = generate(&dir, &[]);
    assert!(ok, "{said}");
    let header = std::fs::read_to_string(dir.join("include/mitsuami/mitsuami_xacme_charts.h")).unwrap();
    assert!(header.contains("#define MIMI_XACME_CHARTS_EXTENSION_NAME \"MIMI_XACME_charts\""));
    // C calls it through the instance: the library it links hasn't the symbol.
    assert!(header.contains("static inline MimiResult mimiCreateChartXACME(MimiNode parent, MimiNode *chart)"));
    assert!(header.contains("mimiGetInstanceProcAddr(mimiInstance_, \"mimiCreateChartXACME\""));
    // An array parameter keeps what it points to `const`.
    assert!(header.contains("const char name[MIMI_MAX_RESULT_STRING_SIZE]"), "{header}");
    // Its entry point is the loading library's to call, not the app's.
    assert!(!header.contains("mimiExtensionMain"));
    let fragment = std::fs::read_to_string(dir.join("registry/mimi_xacme_charts.xml")).unwrap();
    assert!(fragment.contains(&format!("number=\"{number}\"")), "{fragment}");
    let (ok, said) = generate(&dir, &["--check"]);
    assert!(ok, "{said}");

    // An X tag goes with those numbers alone.
    let dir = plugin("MIMI_XACME_plots", "XACME", 17);
    let (ok, said) = generate(&dir, &[]);
    assert!(!ok && said.contains("starts with X"), "{said}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_reserved_name_is_the_registrys_or_the_authors_own_file() {
    // Neither unreserved by its name nor in the core's reservations.
    let dir = plugin("MIMI_ACME_charts", "ACME", 17);
    let (ok, said) = generate(&dir, &[]);
    assert!(!ok && said.contains("isn't reserved"), "{said}");

    // Until its line is merged, the author's own file reserves it.
    let own = dir.join("reservations.toml");
    std::fs::write(&own, "[tags]\nACME = \"Acme Corp\"\n\n[extensions]\nMIMI_ACME_charts = 17\n").unwrap();
    let (ok, said) = generate(&dir, &["--reservations", own.to_str().unwrap()]);
    assert!(ok, "{said}");
    assert!(dir.join("include/mitsuami/mitsuami_acme_charts.h").exists());

    // It can't take what the core's has, a number or a name.
    std::fs::write(&own, "[tags]\nACME = \"Acme Corp\"\n\n[extensions]\nMIMI_ACME_charts = 1\n").unwrap();
    let (ok, said) = generate(&dir, &["--reservations", own.to_str().unwrap()]);
    assert!(!ok && said.contains("MIMI_ROP_extras"), "{said}");
    // Nor a number that's nobody's, or a tag that says so.
    std::fs::write(&own, "[tags]\nACME = \"Acme Corp\"\n\n[extensions]\nMIMI_ACME_charts = 12000\n").unwrap();
    let (ok, said) = generate(&dir, &["--reservations", own.to_str().unwrap()]);
    assert!(!ok && said.contains("nobody reserves"), "{said}");
    let _ = std::fs::remove_dir_all(&dir);
}
