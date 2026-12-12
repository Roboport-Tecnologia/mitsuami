//! The C header, `include/mitsuami/mitsuami.h`, is generated from this
//! crate's source, so it can't drift from the API: this test fails when it's
//! stale, and `MITSUAMI_UPDATE_SNAPSHOTS=1` writes it, as it accepts
//! snapshots.
//!
//! cbindgen writes the functions and structs. The enums it can't: the
//! source declares each as an `i32` type and its constants (taking a raw
//! `i32` from C, as an enum value C passes may be any number), and the
//! header gets a real `typedef enum`, so C compilers check switches over
//! them. The handles, macros and inline helpers are written here.

use std::path::Path;

const GUARD: &str = "MITSUAMI_H";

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

/// An enum the source declares as `pub type Name = i32;` and constants.
struct Enum {
    name: String,
    doc: Vec<String>,
    values: Vec<(String, String, Vec<String>)>,
}

fn generate(dir: &Path) -> String {
    let sources = sources(&dir.join("src"));
    let enums = enums(&sources);
    let (major, minor, patch) = api_version(&sources);

    let mut exclude: Vec<String> = vec!["MimiInstance".into(), "MimiNode".into()];
    for e in &enums {
        exclude.push(e.name.clone());
        exclude.extend(e.values.iter().map(|(name, _, _)| name.clone()));
    }
    let mut config = cbindgen::Config {
        language: cbindgen::Language::C,
        cpp_compat: true,
        // Written below, around the helpers too: cbindgen puts its trailer
        // after its guard.
        include_guard: None,
        sys_includes: vec!["stddef.h".into(), "stdint.h".into()],
        no_includes: true,
        usize_is_size_t: true,
        documentation_style: cbindgen::DocumentationStyle::Doxy,
        after_includes: Some(format!("{}\n{}", prelude(major, minor, patch), enum_text(&enums))),
        ..Default::default()
    };
    config.function.prefix = Some("MIMI_API".into());
    config.parse.parse_deps = false;
    config.export.exclude = exclude.clone();
    // Structs reached only through `next` or a cast (chained create infos,
    // events), and types no signature names, are the API's too.
    config.export.include = exported(&sources).into_iter().filter(|name| !exclude.contains(name)).collect();
    let mut out = Vec::new();
    cbindgen::Builder::new()
        .with_config(config)
        .with_crate(dir)
        .generate()
        .expect("cbindgen generates the header")
        .write(&mut out);
    let body = String::from_utf8(out).unwrap();
    format!(
        "/* mitsuami's C API. Generated from mitsuami-ffi's source by its tests/header.rs: don't edit. */\n\n\
         #ifndef {GUARD}\n#define {GUARD}\n{body}\n{HELPERS}\n#endif /* {GUARD} */\n"
    )
}

/// What goes before everything: the import macro, versions, results and
/// handles.
fn prelude(major: u64, minor: u64, patch: u64) -> String {
    format!(
        r#"#if defined(_WIN32) && !defined(MIMI_STATIC)
#define MIMI_API __declspec(dllimport)
#else
#define MIMI_API
#endif

/** A version, as `MimiVersion` holds it: 16 bits of major, 16 of minor, 32 of patch. */
#define MIMI_MAKE_VERSION(major, minor, patch) \
    ((((uint64_t)(major) & 0xffffULL) << 48) | (((uint64_t)(minor) & 0xffffULL) << 32) | ((uint64_t)(patch) & 0xffffffffULL))
#define MIMI_VERSION_MAJOR(version) ((uint16_t)(((uint64_t)(version) >> 48) & 0xffffULL))
#define MIMI_VERSION_MINOR(version) ((uint16_t)(((uint64_t)(version) >> 32) & 0xffffULL))
#define MIMI_VERSION_PATCH(version) ((uint32_t)((uint64_t)(version) & 0xffffffffULL))
/** The API this header declares: what `MimiApplicationInfo.apiVersion` takes. */
#define MIMI_CURRENT_API_VERSION MIMI_MAKE_VERSION({major}, {minor}, {patch})

/** Whether a `MimiResult` succeeded (`MIMI_SUCCESS` or a positive code) or failed. */
#define MIMI_SUCCEEDED(result) ((result) >= 0)
#define MIMI_FAILED(result) ((result) < 0)
#define MIMI_UNQUALIFIED_SUCCESS(result) ((result) == 0)

/* Handles: on 64-bit targets each is its own pointer type, so the compiler
   tells them apart; under it is an id, never an address. */
#if !defined(MIMI_DEFINE_HANDLE)
#if defined(__LP64__) || defined(_WIN64) || (defined(__x86_64__) && !defined(__ILP32__)) || defined(_M_X64) || \
    defined(__ia64) || defined(_M_IA64) || defined(__aarch64__) || defined(_M_ARM64) || defined(__powerpc64__)
#define MIMI_DEFINE_HANDLE(object) typedef struct object##_T *object;
#else
#define MIMI_DEFINE_HANDLE(object) typedef uint64_t object;
#endif
#endif

#if !defined(MIMI_NULL_HANDLE)
#if defined(__cplusplus) && ((defined(_MSVC_LANG) && _MSVC_LANG >= 201103L) || __cplusplus >= 201103L)
#define MIMI_NULL_HANDLE nullptr
#else
#define MIMI_NULL_HANDLE 0
#endif
#endif

/** The app: made by `mimiCreateInstance`. */
MIMI_DEFINE_HANDLE(MimiInstance)
/** A widget or a window. Its id is never reused: a destroyed node's handle is
    `MIMI_ERROR_HANDLE_INVALID`, never another node. */
MIMI_DEFINE_HANDLE(MimiNode)
"#
    )
}

/// After everything: small helpers, which are the header's, not the ABI's.
const HELPERS: &str = r#"#if defined(__cplusplus)
#define MIMI_INLINE inline
#else
#define MIMI_INLINE static inline
#endif

/** A length in points. */
MIMI_INLINE MimiLength mimiLengthPoints(float points)
{
    MimiLength length;
    length.unit = MIMI_LENGTH_UNIT_POINTS;
    length.value = points;
    return length;
}

/** One of the platform's spacings. */
MIMI_INLINE MimiLength mimiLengthSpacing(MimiSpacing spacing)
{
    MimiLength length;
    length.unit = MIMI_LENGTH_UNIT_SPACING;
    length.value = (float)spacing;
    return length;
}

/** A percentage of the container's length. */
MIMI_INLINE MimiLength mimiLengthPercent(float percent)
{
    MimiLength length;
    length.unit = MIMI_LENGTH_UNIT_PERCENT;
    length.value = percent;
    return length;
}

/** A fraction of a grid's free space. */
MIMI_INLINE MimiLength mimiLengthFr(float fraction)
{
    MimiLength length;
    length.unit = MIMI_LENGTH_UNIT_FR;
    length.value = fraction;
    return length;
}

/** The same length on every side. */
MIMI_INLINE MimiEdges mimiEdgesAll(MimiLength length)
{
    MimiEdges edges;
    edges.top = length;
    edges.end = length;
    edges.bottom = length;
    edges.start = length;
    return edges;
}

/** A fixed colour. */
MIMI_INLINE MimiColor mimiColorRgba(uint8_t r, uint8_t g, uint8_t b, uint8_t a)
{
    MimiColor color;
    color.semantic = MIMI_SEMANTIC_COLOR_NONE;
    color.r = r;
    color.g = g;
    color.b = b;
    color.a = a;
    return color;
}

/** One of the platform's own colours. */
MIMI_INLINE MimiColor mimiColorSemantic(MimiSemanticColor semantic)
{
    MimiColor color;
    color.semantic = semantic;
    color.r = 0;
    color.g = 0;
    color.b = 0;
    color.a = 0;
    return color;
}
"#;

/// Every source file, sorted, with its text.
fn sources(src: &Path) -> Vec<(std::path::PathBuf, String)> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(src).unwrap().flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|e| e == "rs") {
            let text = std::fs::read_to_string(&path).unwrap();
            files.push((path, text));
        }
    }
    files.sort();
    files
}

/// Every `pub struct` and `pub type` the source declares.
fn exported(sources: &[(std::path::PathBuf, String)]) -> Vec<String> {
    let mut names = Vec::new();
    for (_, text) in sources {
        for line in text.lines().map(str::trim) {
            let rest = line.strip_prefix("pub struct ").or_else(|| line.strip_prefix("pub type "));
            if let Some(rest) = rest {
                let name: String = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
                if name.starts_with("Mimi") || name.starts_with("PFN_mimi") {
                    names.push(name);
                }
            }
        }
    }
    names
}

/// `make_version(1, 0, 0)` in `API_VERSION`'s definition.
fn api_version(sources: &[(std::path::PathBuf, String)]) -> (u64, u64, u64) {
    for (_, text) in sources {
        for line in text.lines() {
            if let Some(rest) = line.trim().strip_prefix("pub(crate) const API_VERSION: MimiVersion = make_version(") {
                let parts: Vec<u64> =
                    rest.trim_end_matches(");").split(',').map(|p| p.trim().parse().unwrap()).collect();
                return (parts[0], parts[1], parts[2]);
            }
        }
    }
    panic!("API_VERSION isn't defined");
}

/// The enums: `pub type Name = i32;` and the constants of that type that
/// follow it, each with its doc comment.
fn enums(sources: &[(std::path::PathBuf, String)]) -> Vec<Enum> {
    let mut enums: Vec<Enum> = Vec::new();
    for (_, text) in sources {
        let mut doc: Vec<String> = Vec::new();
        for line in text.lines().map(str::trim) {
            if let Some(d) = line.strip_prefix("///") {
                doc.push(d.strip_prefix(' ').unwrap_or(d).to_string());
                continue;
            }
            if let Some(rest) = line.strip_prefix("pub type ")
                && let Some(name) = rest.strip_suffix(" = i32;")
            {
                enums.push(Enum { name: name.to_string(), doc: std::mem::take(&mut doc), values: Vec::new() });
                continue;
            }
            if let Some(rest) = line.strip_prefix("pub const ")
                && let Some((name, rest)) = rest.split_once(": ")
                && let Some((ty, value)) = rest.split_once(" = ")
                && let Some(e) = enums.iter_mut().find(|e| e.name == ty)
            {
                let value = value.trim_end_matches(';').to_string();
                e.values.push((name.to_string(), value, std::mem::take(&mut doc)));
                continue;
            }
            doc.clear();
        }
    }
    enums
}

fn doc_comment(doc: &[String], indent: &str) -> String {
    if doc.is_empty() {
        return String::new();
    }
    let mut out = format!("{indent}/**\n");
    for line in doc {
        if line.is_empty() {
            out.push_str(&format!("{indent} *\n"));
        } else {
            out.push_str(&format!("{indent} * {line}\n"));
        }
    }
    out.push_str(&format!("{indent} */\n"));
    out
}

/// The enums as C: `typedef enum Name { ..., NAME_MAX_ENUM = 0x7FFFFFFF } Name;`,
/// the last value making each 32 bits, as Vulkan's are.
fn enum_text(enums: &[Enum]) -> String {
    let mut out = String::new();
    for e in enums {
        out.push('\n');
        out.push_str(&doc_comment(&e.doc, ""));
        out.push_str(&format!("typedef enum {} {{\n", e.name));
        for (name, value, doc) in &e.values {
            out.push_str(&doc_comment(doc, "    "));
            out.push_str(&format!("    {name} = {value},\n"));
        }
        out.push_str(&format!("    {}_MAX_ENUM = 0x7FFFFFFF\n}} {};\n", screaming(&e.name), e.name));
    }
    out
}

/// `MimiNodeKind` as `MIMI_NODE_KIND`.
fn screaming(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_uppercase() && i > 0 {
            out.push('_');
        }
        out.push(c.to_ascii_uppercase());
    }
    out
}
