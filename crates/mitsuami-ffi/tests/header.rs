//! The C header, `include/mitsuami/mitsuami.h`, is generated from this
//! crate's source by cbindgen, so it can't drift from the ABI: this test
//! fails when it's stale, and `MITSUAMI_UPDATE_SNAPSHOTS=1` writes it, as
//! it accepts snapshots.

use std::path::Path;

const GUARD: &str = "MITSUAMI_H";

/// After the system headers: what Windows needs to import the functions.
const PRELUDE: &str = r#"#if defined(_WIN32) && !defined(MITSUAMI_STATIC)
#define MITSUAMI_API __declspec(dllimport)
#else
#define MITSUAMI_API
#endif"#;

fn main() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let path = dir.join("include/mitsuami/mitsuami.h");
    let text = generate(dir);
    let old = std::fs::read_to_string(&path).unwrap_or_default();
    if old == text {
        println!("header: up to date");
        return;
    }
    let update = std::env::var("MITSUAMI_UPDATE_SNAPSHOTS").is_ok_and(|v| v == "1" || v == "true");
    if update {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        println!("header: wrote {}", path.display());
    } else {
        eprintln!(
            "header: {} is stale; `MITSUAMI_UPDATE_SNAPSHOTS=1 cargo test -p mitsuami-ffi --test header` writes it",
            path.display()
        );
        std::process::exit(1);
    }
}

fn generate(dir: &Path) -> String {
    let mut config = cbindgen::Config {
        language: cbindgen::Language::C,
        cpp_compat: true,
        // Written below, around the helpers too: cbindgen puts its trailer
        // after its guard.
        include_guard: None,
        sys_includes: vec!["stdbool.h".into(), "stddef.h".into(), "stdint.h".into()],
        no_includes: true,
        usize_is_size_t: true,
        documentation_style: cbindgen::DocumentationStyle::Doxy,
        after_includes: Some(PRELUDE.into()),
        ..Default::default()
    };
    config.function.prefix = Some("MITSUAMI_API".into());
    config.enumeration.rename_variants = cbindgen::RenameRule::ScreamingSnakeCase;
    config.enumeration.prefix_with_name = true;
    config.parse.parse_deps = false;
    // The ABI takes enums as u32s, so no signature names them: every one
    // the source declares goes in, or a new one would be left out silently.
    config.export.include = repr_enums(&dir.join("src"));
    let mut out = Vec::new();
    cbindgen::Builder::new()
        .with_config(config)
        .with_crate(dir)
        .generate()
        .expect("cbindgen generates the header")
        .write(&mut out);
    let body = String::from_utf8(out).unwrap();
    let helpers = include_str!("header_helpers.h");
    format!(
        "/* mitsuami's C ABI. Generated from mitsuami-ffi's source by its tests/header.rs: don't edit. */\n\n\
         #ifndef {GUARD}\n#define {GUARD}\n{body}\n{helpers}\n#endif /* {GUARD} */\n"
    )
}

/// Every `#[repr(u32)] pub enum` in the crate's source.
fn repr_enums(src: &Path) -> Vec<String> {
    let mut names = Vec::new();
    let mut files: Vec<_> = walk(src);
    files.sort();
    for file in files {
        let text = std::fs::read_to_string(file).unwrap();
        let mut repr = false;
        for line in text.lines().map(str::trim) {
            if line.starts_with("#[repr(u32)]") {
                repr = true;
            } else if let Some(rest) = line.strip_prefix("pub enum ").filter(|_| repr) {
                names.push(rest.split(|c: char| !c.is_alphanumeric()).next().unwrap().to_owned());
                repr = false;
            } else if !line.starts_with("#[") && !line.starts_with("///") {
                repr = false;
            }
        }
    }
    names
}

fn walk(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            files.extend(walk(&path));
        } else if path.extension().is_some_and(|e| e == "rs") {
            files.push(path);
        }
    }
    files
}
