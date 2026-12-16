//! The C header (`include/mitsuami/mitsuami.h`) and the API registry
//! (`registry/mimi.xml`, as Vulkan's `vk.xml` and OpenXR's `xr.xml`, for
//! generating bindings in any language) are generated from this crate's
//! source, from one model of the API, so they can't drift from it or from
//! each other. Each crate's header test runs [`generate`]: it fails when a file is
//! stale, and `MITSUAMI_UPDATE_SNAPSHOTS=1` writes them, as it accepts
//! snapshots.
//!
//! An extension (`DESIGN.md` §10) is generated the same way, from its own
//! source and the core's, which its items refer to and extend: its header
//! (`mitsuami/mitsuami_<tag>_<name>.h`) and its registry fragment
//! (`registry/mimi_<tag>_<name>.xml`), whose values must be in the
//! thousand its number reserves. Its name, version and number are its
//! `EXTENSION`'s.
//!
//! The model comes from parsing the source with syn:
//!
//! - `pub type Name = i32;` and its constants are an enum: in C an
//!   `int32_t` with its values in an `enum` (the Rust takes a raw `i32`,
//!   as C may pass any number). Not a `typedef enum`: an extension's
//!   values are `#define`s, and `switch` on an enum type warns at a value
//!   that isn't one of its own (`-Wswitch`); `pub type NameFlags = MimiFlags64;` and its constants a
//!   bitmask; other aliases of integers base types; `pub type PFN_* =
//!   Option<fn>` function pointers.
//! - `#[repr(C)]` structs are structs; `#[repr(transparent)]` ones handles.
//! - `#[unsafe(no_mangle)]` functions are commands.
//!
//! What C types can't say comes from `@` lines in doc comments, which the
//! header leaves out: a command's `@errors` (required for every command
//! that returns a `MimiResult`; `node` stands for the five every call on a
//! node can return; an extension's commands get `FUNCTION_UNSUPPORTED`
//! without saying it, as each returns it when not enabled) and
//! `@successes`, `@thread any`, a request's
//! `@answer <structure type of the event that answers it>`, `@param <name>
//! optional|path|len=<param>|array=<constant>|made=<command>.<output>`; a
//! member's `@optional`, `@path`, `@len <member>` and `@mask <bit>`; an
//! enum value's `@path` (a text property whose value is a path); an enum
//! property's `@enum <enum>`; an event about a node that only the nodes one
//! create call makes send, `@made <command>.<output>` (as an extension's
//! are, whose kinds the core's facts don't know); a struct's `@extends <struct>` and
//! `@returnedonly`; a handle's `@parent`. Strings (`const char *`) are always optional and
//! NUL-terminated, as `next` and `userData` are always optional.
//!
//! cbindgen derives a header from the same source on its own: the test
//! compares every struct and function with it, so the model's C can't be
//! wrong where cbindgen's is right. Where a C and a C++ compiler are
//! installed, the header must compile with both, warnings as errors.

pub mod compat;

use std::collections::{BTreeSet, HashMap};
use std::fmt::Write;
use std::path::{Path, PathBuf};

use syn::ext::IdentExt;

/// The core's values stay below this; extension `n` owns the thousand from
/// `EXTENSION_BASE + (n - 1) * 1000`.
pub const EXTENSION_BASE: i64 = 1_000_000_000;

/// What [`generate`] generates for: the core, or an extension.
pub struct Library {
    /// The crate's folder, its `Cargo.toml`'s.
    pub dir: PathBuf,
    /// For an extension, the core's (mitsuami-ffi's) folder: its source is
    /// what the extension's refers to and extends, and its header is what
    /// the extension's includes. `None`: this is the core, or a plug-in
    /// (`plugin`), which has the core this generator was built with.
    pub core: Option<PathBuf>,
    /// A plug-in: an extension generated against the core's registry and
    /// header as this generator holds them, with no source of the core's.
    pub plugin: bool,
    /// For a crate of several extensions, the file in `src` that is this
    /// one (`"wayland_surface.rs"`): each has its own `EXTENSION`, and is
    /// generated on its own. `None`: the whole of `src`.
    pub file: Option<PathBuf>,
    /// For the core, what it says about each kind of node, which the
    /// registry writes down (`Library::facts`).
    pub facts: Option<Box<dyn Facts>>,
    /// More reservations than the core's: a `reservations.toml` of an
    /// extension's own, until the core's has its line.
    pub reservations: Option<PathBuf>,
    /// Whether the files are written or checked: `None`, as
    /// `MITSUAMI_UPDATE_SNAPSHOTS` says.
    pub update: Option<bool>,
    /// Whether the header is laid out by clang-format (and so needs it).
    pub format: bool,
    /// Whether the header is checked against cbindgen's reading of the
    /// source.
    pub oracle: bool,
    /// For an extension, where its declarations for Rust go: a module of
    /// mitsuami-sys, for plug-ins that build on it.
    pub rust: Option<PathBuf>,
}

/// The core's registry and header, as this generator was built with them:
/// what a plug-in is generated against.
const CORE_REGISTRY: &str = include_str!("../../mitsuami-ffi/registry/mimi.xml");
const CORE_HEADER: &str = include_str!("../../mitsuami-ffi/include/mitsuami/mitsuami.h");

/// The numbers of extensions nobody reserved (`MIMI_ADHOC_EXTENSION_NUMBER_FIRST`
/// to `…_LAST`): theirs go with a tag that starts with `X`.
pub const ADHOC_NUMBERS: std::ops::RangeInclusive<i64> = 10000..=20000;

/// A number for an extension nobody reserved one for, from its name: the
/// same for everyone who builds it, and one of [`ADHOC_NUMBERS`]. Two
/// names may share one; then they can't both be in a process.
pub fn adhoc_number(name: &str) -> i64 {
    // FNV-1a.
    let hash = name.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    let count = (ADHOC_NUMBERS.end() - ADHOC_NUMBERS.start() + 1) as u64;
    ADHOC_NUMBERS.start() + (hash % count) as i64
}

/// What the core says about each kind of node (DESIGN.md §12a), asked of
/// the tables the library refuses calls by; mitsuami-ffi's header test
/// hands them over. Values are the enums' numbers; names, a property's
/// constant or a function.
pub trait Facts {
    /// The node kinds a property (`value` of the enum `enum_name`) goes
    /// on; `None` for an enum that isn't a property's.
    fn property_kinds(&self, enum_name: &str, value: i64) -> Option<Vec<i64>>;
    /// For a node event, by its structure type: the kinds that send it by
    /// themselves, and the properties or calls that turn it on for any
    /// node that takes them.
    fn event(&self, structure_type: i64) -> Option<(Vec<i64>, Vec<String>)>;
    /// For a kind: the call that makes it, and the text property its
    /// create info's `text` sets.
    fn kind(&self, kind: i64) -> Option<(String, Option<i64>)>;
    /// Whether the enum property `property` (a `MimiEnumProperty`) takes
    /// `value`: each one's `@enum` is checked against it.
    fn enum_property_takes(&self, property: i64, value: i64) -> bool;
    /// The kinds of node a command's node parameter takes, from the table
    /// the library refuses a call by; `None` for one it has no line for.
    fn command_kinds(&self, command: &str, param: &str) -> Option<Vec<i64>>;
    /// What a `MimiLayoutInfo` member is before any set, as its `@default`
    /// writes it; `None` where the library doesn't say, which leaves the
    /// tag unchecked.
    fn layout_default(&self, member: &str) -> Option<String> {
        let _ = member;
        None
    }
    /// The node kinds `mimiSetMenu` takes a `MimiMenuTarget` for, none for
    /// a target it refuses; `None` for a value that isn't a target.
    fn menu_target_kinds(&self, target: i64) -> Option<Vec<i64>> {
        let _ = target;
        None
    }
    /// A setter's value before any set (`mimiSetNumberRange.max`), as its
    /// `@param … default=` writes it; `None` for none of this library's.
    fn param_default(&self, param: &str) -> Option<String> {
        let _ = param;
        None
    }
    /// The `MimiMenuTarget` a struct's menu's choices come with
    /// (`MimiSidebarItem.menuItems`); `None` for none of this library's.
    fn menu_target(&self, member: &str) -> Option<i64> {
        let _ = member;
        None
    }
}

/// The enums whose values are properties.
const PROPERTY_ENUMS: [&str; 7] = [
    "MimiTextProperty",
    "MimiBoolProperty",
    "MimiNumberProperty",
    "MimiEnumProperty",
    "MimiColorProperty",
    "MimiStringsProperty",
    "MimiIndexProperty",
];

thread_local! {
    /// The registry attributes facts add, by the name of the item they're on.
    static EXTRA: std::cell::RefCell<HashMap<String, String>> = std::cell::RefCell::new(HashMap::new());
}

fn extra(name: &str) -> String {
    EXTRA.with(|e| e.borrow().get(name).cloned().unwrap_or_default())
}

/// The registry attributes `facts` give the core's items, checked to cover
/// every property, node event and kind.
fn fact_attributes(api: &Api, facts: &dyn Facts) -> HashMap<String, String> {
    let values = |enum_name: &str| -> Vec<(String, i64)> {
        api.enums
            .iter()
            .find(|e| e.0 == enum_name)
            .map(|e| e.2.iter().map(|v| (v.name.clone(), v.value.parse().unwrap())).collect())
            .unwrap_or_default()
    };
    let kinds = values("MimiNodeKind");
    let name_of = |list: &[(String, i64)], n: i64| -> String {
        list.iter().find(|(_, v)| *v == n).map(|(name, _)| name.clone()).unwrap_or_else(|| panic!("no value {n}"))
    };
    let kinds_attr = |of: &[i64]| -> String {
        if !of.is_empty() && kinds.iter().all(|(_, v)| of.contains(v)) {
            "all".to_string()
        } else {
            of.iter().map(|k| name_of(&kinds, *k)).collect::<Vec<_>>().join(",")
        }
    };
    let mut out = HashMap::new();
    for property_enum in PROPERTY_ENUMS {
        for (name, value) in values(property_enum) {
            let of = facts.property_kinds(property_enum, value).unwrap_or_else(|| panic!("no facts for {name}"));
            assert!(!of.is_empty(), "no kind takes {name}");
            let mut attrs = format!(" kinds=\"{}\"", kinds_attr(&of));
            // An enum property's values are an enum's, which it names: every
            // one of them, and no more, as the library takes them.
            if property_enum == "MimiEnumProperty" {
                let doc = &api.enums.iter().find(|e| e.0 == property_enum).unwrap().2;
                let doc = &doc.iter().find(|v| v.name == name).unwrap().doc;
                let named = doc.tag("enum").unwrap_or_else(|| panic!("{name} says no @enum"));
                let taken = values(named);
                assert!(!taken.is_empty(), "{name}'s @enum {named} isn't an enum");
                for (v_name, v) in &taken {
                    assert!(facts.enum_property_takes(value, *v), "{name} doesn't take {v_name}, which its @enum has");
                }
                let past = taken.iter().map(|(_, v)| *v).max().unwrap() + 1;
                assert!(!facts.enum_property_takes(value, past), "{name} takes {past}, which {named} hasn't");
                let _ = write!(attrs, " enum=\"{named}\"");
            }
            out.insert(name, attrs);
        }
    }
    // The kinds mimiSetMenu takes each menu target for: none (kinds="")
    // where it takes it for none (a menu bar, the tray, a sidebar's items'
    // menus have calls or structs of their own).
    for (name, value) in values("MimiMenuTarget") {
        let of = facts.menu_target_kinds(value).unwrap_or_else(|| panic!("no facts for {name}"));
        out.insert(name, format!(" kinds=\"{}\"", kinds_attr(&of)));
    }
    // A layout member's @default is what the library starts every node at.
    if let Some(layout) = api.structs.iter().find(|s| s.name == "MimiLayoutInfo") {
        for m in layout.members.iter().filter(|m| m.mask.is_some()) {
            let tag = m.doc.tag("default").expect("checked");
            if let Some(start) = facts.layout_default(&m.name) {
                assert_eq!(tag, start, "MimiLayoutInfo.{}'s @default isn't what nodes start at", m.name);
            }
        }
    }
    // A setter's value before any set is what the library starts it at.
    for c in &api.commands {
        for p in c.params.iter().filter(|p| p.default.is_some()) {
            let at = format!("{}.{}", c.name, p.name);
            let start = facts.param_default(&at).unwrap_or_else(|| panic!("no facts for {at}'s default"));
            assert_eq!(p.default.as_deref(), Some(start.as_str()), "{at}'s default isn't what nodes start at");
        }
    }
    // A menu's target is the one its choices come with.
    let targets = values("MimiMenuTarget");
    for s in &api.structs {
        for m in s.members.iter().filter(|m| m.target.is_some()) {
            let target = m.target.as_deref().unwrap();
            let at = format!("{}.{}", s.name, m.name);
            let value = targets.iter().find(|(n, _)| n == target).expect("checked as parsed").1;
            let sent = facts.menu_target(&at).unwrap_or_else(|| panic!("no facts for {at}'s target"));
            assert_eq!(sent, value, "{at} says @target {target}, but its choices come with {sent}");
        }
    }
    let types = values("MimiStructureType");
    for s in &api.structs {
        if event_parent(s) != Some("MimiEventDataNodeHeader") {
            continue;
        }
        let value = types.iter().find(|(n, _)| Some(n) == s.type_value.as_ref()).expect("its type").1;
        let (sent, turned) = facts.event(value).unwrap_or_else(|| panic!("no facts for {}", s.name));
        assert!(!sent.is_empty() || !turned.is_empty(), "nothing sends {}", s.name);
        // What a member reports, every kind sending the event takes.
        for m in s.members.iter().filter(|m| m.reports.is_some()) {
            let property = m.reports.as_deref().unwrap();
            let (family, value) = PROPERTY_ENUMS
                .iter()
                .find_map(|e| values(e).into_iter().find(|(n, _)| n == property).map(|(_, v)| (*e, v)))
                .unwrap_or_else(|| panic!("{}.{} reports {property}, which isn't a property", s.name, m.name));
            let takes = facts.property_kinds(family, value).expect("checked above");
            for kind in &sent {
                assert!(
                    takes.contains(kind),
                    "{}.{} reports {property}, which {} doesn't take, though it sends it",
                    s.name,
                    m.name,
                    name_of(&kinds, *kind)
                );
            }
        }
        let mut attrs = format!(" kinds=\"{}\"", kinds_attr(&sent));
        if !turned.is_empty() {
            let _ = write!(attrs, " enabledby=\"{}\"", turned.join(","));
        }
        out.insert(s.name.clone(), attrs);
    }
    // Each command's node parameters' kinds, from the library's table.
    for c in &api.commands {
        for p in &c.params {
            if p.ty.base != "MimiNode" || !p.ty.consts.is_empty() || p.made.is_some() {
                continue;
            }
            let of = facts
                .command_kinds(&c.name, &p.name)
                .unwrap_or_else(|| panic!("{}'s {} has no line in the library's kinds table", c.name, p.name));
            assert!(!of.is_empty(), "{}'s {} takes no kind", c.name, p.name);
            out.insert(format!("{}.{}", c.name, p.name), format!(" kinds=\"{}\"", kinds_attr(&of)));
        }
    }
    let texts = values("MimiTextProperty");
    for (name, value) in &kinds {
        let (create, text) = facts.kind(*value).unwrap_or_else(|| panic!("no facts for {name}"));
        let mut attrs = format!(" create=\"{create}\"");
        if let Some(text) = text {
            let _ = write!(attrs, " text=\"{}\"", name_of(&texts, text));
        }
        out.insert(name.clone(), attrs);
    }
    out
}

impl Library {
    /// The core, mitsuami-ffi, in `dir`.
    pub fn core(dir: impl Into<PathBuf>) -> Library {
        Library { core: None, ..Library::new(dir) }
    }

    fn new(dir: impl Into<PathBuf>) -> Library {
        Library {
            dir: dir.into(),
            core: None,
            plugin: false,
            file: None,
            facts: None,
            reservations: None,
            update: None,
            format: true,
            oracle: true,
            rust: None,
        }
    }

    /// The plug-in in `dir`: an extension in a library of its own,
    /// generated against the core this generator was built with. Its
    /// source isn't checked against cbindgen unless asked.
    pub fn plugin(dir: impl Into<PathBuf>) -> Library {
        Library { plugin: true, oracle: false, ..Library::new(dir) }
    }

    /// More reservations than the core's: a file as the core's
    /// `registry/reservations.toml` is, the extension's own until its line
    /// is merged there.
    pub fn reservations(mut self, path: impl Into<PathBuf>) -> Library {
        self.reservations = Some(path.into());
        self
    }

    /// Writes the files (`true`) or checks them (`false`), whatever
    /// `MITSUAMI_UPDATE_SNAPSHOTS` says.
    pub fn update(mut self, update: bool) -> Library {
        self.update = Some(update);
        self
    }

    /// Whether clang-format lays the header out. Without it the header is
    /// as the generator writes it, which compiles the same.
    pub fn format(mut self, format: bool) -> Library {
        self.format = format;
        self
    }

    /// Writes the extension's declarations for Rust too, as `path`.
    pub fn rust(mut self, path: impl Into<PathBuf>) -> Library {
        self.rust = Some(path.into());
        self
    }

    /// Whether the header is checked against cbindgen's.
    pub fn oracle(mut self, oracle: bool) -> Library {
        self.oracle = oracle;
        self
    }

    /// The extension in `dir`, generated against the core in `core`.
    pub fn extension(dir: impl Into<PathBuf>, core: impl Into<PathBuf>) -> Library {
        Library { core: Some(core.into()), ..Library::new(dir) }
    }

    /// The core's facts about its kinds of node, for the registry.
    pub fn facts(mut self, facts: impl Facts + 'static) -> Library {
        self.facts = Some(Box::new(facts));
        self
    }

    /// Of a crate of several extensions, the one in `file` of `src`.
    pub fn file(mut self, file: impl Into<PathBuf>) -> Library {
        self.file = Some(file.into());
        self
    }
}

/// Generates a library's header and registry, checks them against
/// cbindgen and a C and C++ compiler, and compares them with the files
/// there: stale, the process exits with 1, unless
/// `MITSUAMI_UPDATE_SNAPSHOTS=1` asks to write them.
pub fn generate(library: &Library) {
    let dir = &library.dir;
    let source = match (&library.core, library.plugin) {
        (Some(dir), _) => Some(Some(dir)),
        (None, true) => Some(None),
        (None, false) => None,
    };
    let files = match source {
        None => {
            let api = Api::read(&dir.join("src"), None, None);
            let reservations = Reservations::read(&dir.join(RESERVATIONS));
            if let Some(facts) = &library.facts {
                let attrs = fact_attributes(&api, facts.as_ref());
                EXTRA.with(|e| *e.borrow_mut() = attrs);
            }
            let header = if library.format { laid_out("mitsuami.h", header(&api)) } else { Text::Final(header(&api)) };
            if library.oracle {
                oracle(dir, &api, || Api::read(&dir.join("src"), None, None), true);
            }
            compile(
                &[("mitsuami.h", header.text())],
                "mitsuami.h",
                "MimiNode node = MIMI_NULL_HANDLE; return MIMI_FAILED(mimiDestroyNode(node));",
            );
            vec![
                (dir.join("include/mitsuami/mitsuami.h"), header),
                (dir.join("registry/mimi.xml"), Text::Final(registry(&api, &reservations))),
                (dir.join("src/commands.rs"), Text::Final(commands(&api))),
                (dir.join("src/defaults.rs"), Text::Final(rustfmt(dir, defaults(&api)))),
                (dir.join("../mitsuami-sys/src/lib.rs"), Text::Final(rustfmt(dir, rust_sys(&api)))),
            ]
        }
        Some(core_dir) => {
            // The core: its source, or for a plug-in what this generator
            // holds of it.
            let (core, mut reservations, core_header) = match core_dir {
                Some(core_dir) => (
                    Api::read(&core_dir.join("src"), None, None),
                    Reservations::read(&core_dir.join(RESERVATIONS)),
                    std::fs::read_to_string(core_dir.join("include/mitsuami/mitsuami.h"))
                        .expect("the core's header, next to its source"),
                ),
                None => {
                    let (api, reservations) = from_registry(CORE_REGISTRY);
                    (api, reservations, CORE_HEADER.to_string())
                }
            };
            if let Some(more) = &library.reservations {
                reservations.add(Reservations::read(more));
            }
            let api = Api::read(&dir.join("src"), Some(&core), library.file.as_deref());
            let info = api.extension.clone().expect("an extension's source has its `pub static EXTENSION`");
            // Its name and number are reserved, so no two clash; or it's
            // one nobody reserved, its tag's X saying so.
            let (tag, _) = info.parts();
            if tag.starts_with('X') {
                assert!(
                    ADHOC_NUMBERS.contains(&info.number),
                    "{}'s tag starts with X, which is for unreserved numbers ({} to {}), and its number is {}: \
                     adhoc_number gives {}",
                    info.name,
                    ADHOC_NUMBERS.start(),
                    ADHOC_NUMBERS.end(),
                    info.number,
                    adhoc_number(&info.name)
                );
            } else {
                assert!(
                    reservations.extensions.iter().any(|(name, number)| *name == info.name && *number == info.number),
                    "{} (number {}) isn't reserved as that in mitsuami-ffi's {RESERVATIONS}: reserve it there, name \
                     the file that does (`reservations`), or call it MIMI_X{tag}_… with a number of {} to {}",
                    info.name,
                    info.number,
                    ADHOC_NUMBERS.start(),
                    ADHOC_NUMBERS.end()
                );
            }
            check_range(&api, &info);
            let stem = info.stem();
            let file = format!("{stem}.h");
            let header = extension_header(&api, &info, library.plugin);
            let header = if library.format { laid_out(&file, header) } else { Text::Final(header) };
            if library.oracle {
                // Every file's items, not only this extension's.
                let crate_api = || Api::read(&dir.join("src"), Some(&core), None);
                oracle(dir, &api, crate_api, library.file.is_none());
            }
            // A switch over the enum an extension adds to takes its values
            // with -Wall -Werror (the enums are int32_ts for this).
            let main_body = match api.extends.first() {
                Some((ty, v)) => {
                    format!("{ty} value = 0; switch (value) {{ case {}: return 1; default: return 0; }}", v.name)
                }
                None => "return 0;".to_string(),
            };
            compile(&[("mitsuami.h", core_header.as_str()), (file.as_str(), header.text())], &file, &main_body);
            let mut files = vec![
                (dir.join(format!("include/mitsuami/{stem}.h")), header),
                (dir.join(format!("registry/{}.xml", info.fragment())), Text::Final(extension_registry(&api, &info))),
            ];
            if let Some(rust) = &library.rust {
                files.push((rust.clone(), Text::Final(rustfmt(dir, rust_extension(&api, &info)))));
            }
            files
        }
    };

    let update = library
        .update
        .unwrap_or_else(|| std::env::var("MITSUAMI_UPDATE_SNAPSHOTS").is_ok_and(|v| v == "1" || v == "true"));
    let mut stale = false;
    for (path, text) in files {
        let text = match text {
            Text::Final(text) => text,
            Text::Unformatted(_) => {
                assert!(!update, "{}: {}", path.display(), NO_CLANG_FORMAT);
                println!("{}: not checked: {NO_CLANG_FORMAT}", path.display());
                continue;
            }
        };
        // As checked out: Git on Windows may give it CRLF line ends.
        if std::fs::read_to_string(&path).unwrap_or_default().replace("\r\n", "\n") == text {
            println!("{}: up to date", path.display());
        } else if update {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, text).unwrap();
            println!("{}: written", path.display());
        } else {
            eprintln!("{} is stale", path.display());
            stale = true;
        }
    }
    if stale {
        eprintln!("`MITSUAMI_UPDATE_SNAPSHOTS=1 cargo test --test header` writes them");
        std::process::exit(1);
    }
}

const RESERVATIONS: &str = "registry/reservations.toml";
const BANNER: &str = "Generated from the crate's Rust source by mitsuami-ffi-gen: don't edit.";

/// An extension's name, version and number, from its `EXTENSION`.
#[derive(Clone, Debug)]
struct ExtensionInfo {
    name: String,
    version: u64,
    number: i64,
    requires: Vec<String>,
}

impl ExtensionInfo {
    /// Its tag and short name: `("ROP", "extras")` for `MIMI_ROP_extras`.
    /// Checked as reservations' are, unreserved names too: they name the
    /// files written, and go into the header and the registry as they are.
    fn parts(&self) -> (&str, &str) {
        self.name
            .strip_prefix("MIMI_")
            .and_then(|rest| rest.split_once('_'))
            .filter(|(tag, name)| {
                tag.starts_with(|c: char| c.is_ascii_uppercase())
                    && tag.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
                    && !name.is_empty()
                    && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
            })
            .unwrap_or_else(|| panic!("{} isn't MIMI_<TAG>_<lowercase name>", self.name))
    }

    /// `mitsuami_rop_extras`: its header's name without `.h`.
    fn stem(&self) -> String {
        let (tag, name) = self.parts();
        format!("mitsuami_{}_{name}", tag.to_lowercase())
    }

    /// `mimi_rop_extras`: its registry fragment's name without `.xml`.
    fn fragment(&self) -> String {
        let (tag, name) = self.parts();
        format!("mimi_{}_{name}", tag.to_lowercase())
    }

    fn base(&self) -> i64 {
        EXTENSION_BASE + (self.number - 1) * 1000
    }
}

/// Every value an extension adds is in the thousand its number reserves
/// (negated for result codes).
fn check_range(api: &Api, info: &ExtensionInfo) {
    let range = info.base()..info.base() + 1000;
    let values = api.enums.iter().flat_map(|(_, _, values)| values).chain(api.extends.iter().map(|(_, v)| v));
    for v in values {
        let n: i64 = v.value.parse().unwrap_or_else(|_| panic!("{} is {}, not a number", v.name, v.value));
        assert!(
            range.contains(&n.abs()),
            "{} is {n}, outside {}'s values, {} to {}",
            v.name,
            info.name,
            range.start,
            range.end - 1
        );
    }
}

// The reservations.

/// `registry/reservations.toml`: vendor tags and extension numbers, checked.
struct Reservations {
    /// Tag, author, contact (empty if none).
    tags: Vec<(String, String, String)>,
    /// Name, number.
    extensions: Vec<(String, i64)>,
}

impl Reservations {
    fn read(path: &Path) -> Reservations {
        let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let table: toml::Table = text.parse().unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        for key in table.keys() {
            assert!(key == "tags" || key == "extensions", "{RESERVATIONS}: [{key}] isn't a section it has");
        }
        let section = |name: &str| table.get(name).and_then(|v| v.as_table()).cloned().unwrap_or_default();
        let tags: Vec<(String, String, String)> = section("tags")
            .into_iter()
            .map(|(tag, who)| {
                assert!(
                    tag.len() >= 2 && tag.chars().all(|c| c.is_ascii_uppercase()),
                    "{RESERVATIONS}: tag {tag} isn't two or more capital letters"
                );
                let who = who.as_str().unwrap_or_else(|| panic!("{RESERVATIONS}: tag {tag}'s author isn't a string"));
                let (author, contact) = match who.split_once('<') {
                    Some((author, contact)) => (author.trim(), contact.trim_end_matches('>').trim()),
                    None => (who.trim(), ""),
                };
                assert!(!author.is_empty(), "{RESERVATIONS}: tag {tag} has no author");
                // X is for extensions nobody reserved a number for.
                assert!(!tag.starts_with('X'), "{RESERVATIONS}: tag {tag} starts with X, which no reserved tag does");
                (tag, author.to_string(), contact.to_string())
            })
            .collect();
        let mut extensions: Vec<(String, i64)> = section("extensions")
            .into_iter()
            .map(|(name, number)| {
                let number =
                    number.as_integer().unwrap_or_else(|| panic!("{RESERVATIONS}: {name}'s number isn't an integer"));
                let tag = name
                    .strip_prefix("MIMI_")
                    .and_then(|rest| rest.split_once('_'))
                    .filter(|(_, rest)| {
                        !rest.is_empty()
                            && rest.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
                    })
                    .map(|(tag, _)| tag)
                    .unwrap_or_else(|| panic!("{RESERVATIONS}: {name} isn't MIMI_<TAG>_<lowercase name>"));
                assert!(tags.iter().any(|t| t.0 == tag), "{RESERVATIONS}: {name}'s tag {tag} isn't in [tags]");
                // Its last value, and that negated, must fit a 32-bit enum.
                let last = EXTENSION_BASE + (number - 1) * 1000 + 999;
                assert!(
                    number >= 1 && last <= i64::from(i32::MAX),
                    "{RESERVATIONS}: {name}'s number {number} is out of range"
                );
                assert!(
                    !ADHOC_NUMBERS.contains(&number),
                    "{RESERVATIONS}: {name}'s number {number} is one of those nobody reserves ({} to {})",
                    ADHOC_NUMBERS.start(),
                    ADHOC_NUMBERS.end()
                );
                (name, number)
            })
            .collect();
        extensions.sort_by_key(|(_, n)| *n);
        for pair in extensions.windows(2) {
            assert!(
                pair[0].1 != pair[1].1,
                "{RESERVATIONS}: {} and {} share number {}",
                pair[0].0,
                pair[1].0,
                pair[0].1
            );
        }
        Reservations { tags, extensions }
    }

    /// Adds an extension's own reservations to the core's. A name or a
    /// number the core's has stays the core's.
    fn add(&mut self, more: Reservations) {
        for tag in more.tags {
            if !self.tags.iter().any(|t| t.0 == tag.0) {
                self.tags.push(tag);
            }
        }
        for (name, number) in more.extensions {
            match self.extensions.iter().find(|(n, m)| *n == name || *m == number) {
                Some(taken) if *taken == (name.clone(), number) => {}
                Some((taken, at)) => panic!("{name} = {number} is against mitsuami-ffi's reservations: {taken} = {at}"),
                None => self.extensions.push((name, number)),
            }
        }
    }
}

/// The core as its registry (`mimi.xml`) has it: what an extension's
/// source refers to (its enums and their values, its structs, its handles
/// and its commands), and the reservations. For a plug-in, generated with
/// no source of the core's.
fn from_registry(xml: &str) -> (Api, Reservations) {
    let doc = roxmltree::Document::parse(xml).expect("the core's registry is XML");
    let root = doc.root_element();
    let named = |node: roxmltree::Node, tag: &str| -> String {
        node.children().find(|c| c.has_tag_name(tag)).and_then(|c| c.text()).unwrap_or_default().to_string()
    };
    // `const <type>char</type>* const* <name>values</name>`: the base type,
    // and whether what each pointer points to is const, innermost first.
    let declared = |node: roxmltree::Node| -> CType {
        let mut before = String::new();
        let mut after = String::new();
        let mut base = String::new();
        for child in node.children() {
            if child.has_tag_name("type") {
                base = child.text().unwrap_or_default().to_string();
            } else if child.has_tag_name("name") {
                break;
            } else if child.is_text() {
                let text = child.text().unwrap_or_default();
                if base.is_empty() { before.push_str(text) } else { after.push_str(text) }
            }
        }
        let levels: Vec<&str> = after.split('*').collect();
        let mut consts = Vec::new();
        for (i, level) in levels.iter().enumerate().take(levels.len() - 1) {
            consts.push(if i == 0 { before.contains("const") } else { level.contains("const") });
        }
        CType { base, consts, array: None }
    };
    let mut api = Api::default();
    let mut reservations = Reservations { tags: Vec::new(), extensions: Vec::new() };
    for section in root.children().filter(|n| n.is_element()) {
        match section.tag_name().name() {
            "tags" => {
                for tag in section.children().filter(|n| n.has_tag_name("tag")) {
                    let of = |name| tag.attribute(name).unwrap_or_default().to_string();
                    reservations.tags.push((of("name"), of("author"), of("contact")));
                }
            }
            "extensions" => {
                for e in section.children().filter(|n| n.has_tag_name("extension")) {
                    let number = e.attribute("number").and_then(|n| n.parse().ok()).expect("an extension's number");
                    reservations.extensions.push((e.attribute("name").unwrap_or_default().to_string(), number));
                }
            }
            "types" => {
                for ty in section.children().filter(|n| n.has_tag_name("type")) {
                    match ty.attribute("category") {
                        Some("handle") => api.handles.push((named(ty, "name"), None, Doc::default())),
                        Some("enum") => {
                            let name = ty.attribute("name").map_or_else(|| named(ty, "name"), str::to_string);
                            if !api.enums.iter().any(|e| e.0 == name) {
                                api.enums.push((name, Doc::default(), Vec::new()));
                            }
                        }
                        Some("struct") => {
                            let mut s = Struct {
                                name: ty.attribute("name").unwrap_or_default().to_string(),
                                doc: Doc::default(),
                                members: Vec::new(),
                                type_value: None,
                            };
                            for m in ty.children().filter(|n| n.has_tag_name("member")) {
                                if let Some(value) = m.attribute("values") {
                                    s.type_value = Some(value.to_string());
                                }
                                s.members.push(Member {
                                    name: named(m, "name"),
                                    ty: declared(m),
                                    doc: Doc::default(),
                                    optional: false,
                                    len: None,
                                    mask: None,
                                    path: false,
                                    reparents: None,
                                    reports: None,
                                    target: None,
                                });
                            }
                            api.structs.push(s);
                        }
                        _ => {}
                    }
                }
            }
            "enums" if section.attribute("type") == Some("enum") => {
                let name = section.attribute("name").unwrap_or_default().to_string();
                let values: Vec<Value> = section
                    .children()
                    .filter(|n| n.has_tag_name("enum"))
                    .map(|v| Value {
                        name: v.attribute("name").unwrap_or_default().to_string(),
                        value: v.attribute("value").unwrap_or_default().to_string(),
                        doc: Doc::default(),
                    })
                    .collect();
                match api.enums.iter_mut().find(|e| e.0 == name) {
                    Some(e) => e.2 = values,
                    None => api.enums.push((name, Doc::default(), values)),
                }
            }
            "commands" => {
                for c in section.children().filter(|n| n.has_tag_name("command")) {
                    let Some(proto) = c.children().find(|n| n.has_tag_name("proto")) else { continue };
                    let params = c
                        .children()
                        .filter(|n| n.has_tag_name("param"))
                        .map(|p| Param { name: named(p, "name"), ty: declared(p), ..Param::default() })
                        .collect();
                    api.commands.push(Command { name: named(proto, "name"), params, ..Command::default() });
                }
            }
            _ => {}
        }
    }
    assert!(!api.enums.is_empty() && !api.commands.is_empty(), "the core's registry has its enums and commands");
    (api, reservations)
}

// The model.

/// A C type: a base type, pointed to through as many levels as `consts`
/// has (innermost first, each saying whether what it points to is const),
/// or an array of `array` of them.
#[derive(Clone, Debug, Default, PartialEq)]
struct CType {
    base: String,
    consts: Vec<bool>,
    array: Option<String>,
}

#[derive(Clone, Debug, Default)]
struct Doc {
    lines: Vec<String>,
    tags: Vec<(String, String)>,
}

impl Doc {
    fn tag(&self, name: &str) -> Option<&str> {
        self.tags.iter().find(|(t, _)| t == name).map(|(_, v)| v.as_str())
    }
    fn tags(&self, name: &str) -> impl Iterator<Item = &str> {
        self.tags.iter().filter(move |(t, _)| t == name).map(|(_, v)| v.as_str())
    }
}

#[derive(Clone, Debug)]
struct Value {
    name: String,
    value: String,
    doc: Doc,
}

#[derive(Clone, Debug)]
struct Member {
    name: String,
    ty: CType,
    doc: Doc,
    optional: bool,
    len: Option<String>,
    /// The bit of the struct's `mask` that applies it.
    mask: Option<String>,
    /// A path, or paths, in the platform's own encoding (`@path`).
    path: bool,
    /// A create info's node that the call moves into one of its outputs
    /// (`@reparents column`): that output.
    reparents: Option<String>,
    /// An event's member that carries a property's new value, as the user
    /// changed it (`@reports MIMI_TEXT_PROPERTY_VALUE`): that property.
    reports: Option<String>,
    /// A menu's items, whose choices come as `MENU_ITEM_CHOSEN` with this
    /// target (`@target MIMI_MENU_TARGET_SIDEBAR_ITEM`).
    target: Option<String>,
}

#[derive(Clone, Debug)]
struct Struct {
    name: String,
    doc: Doc,
    members: Vec<Member>,
    type_value: Option<String>,
}

#[derive(Clone, Debug, Default)]
struct Param {
    name: String,
    ty: CType,
    optional: bool,
    len: Option<String>,
    array: Option<String>,
    /// For a node that only one create call makes: that call and its
    /// output, `mimiCreateTextAreaROP.column`.
    made: Option<String>,
    /// An extension's node parameter: the kinds it takes, or `all`. The
    /// core's come from its table, through `Facts`.
    kinds: Option<String>,
    /// A node output that's always one kind: that kind.
    kind: Option<String>,
    /// A path, in the platform's own encoding (`@param x path`).
    path: bool,
    /// A setter's value that's a property of a node its create call made
    /// (`mirrors=area.MIMI_TEXT_PROPERTY_TEXT`): that output, and the
    /// property, which the user may change after.
    mirrors: Option<String>,
    /// A node output made as another output's child (`parent=column`).
    parent: Option<String>,
    /// A setter's value before any set, as a property's `@default`
    /// (`default=100`).
    default: Option<String>,
}

#[derive(Clone, Debug, Default)]
struct Command {
    name: String,
    doc: Doc,
    ret: Option<CType>,
    params: Vec<Param>,
    successes: Vec<String>,
    errors: Vec<String>,
    any_thread: bool,
    /// Needs no instance: `mimiGetInstanceProcAddr` gives it without one.
    global: bool,
    /// The API version it came in (`@since 1.1`), as major and minor;
    /// `None` for its major's first, as every function was at 1.0.
    since: Option<(u64, u64)>,
    /// Its body, without spaces: what it calls is checked.
    body: String,
}

#[derive(Clone, Debug)]
struct FuncPointer {
    name: String,
    doc: Doc,
    ret: Option<CType>,
    params: Vec<Param>,
}

#[derive(Default)]
struct Api {
    version: (u64, u64, u64),
    /// Base types: name, its C type, doc.
    basetypes: Vec<(String, String, Doc)>,
    handles: Vec<(String, Option<String>, Doc)>,
    enums: Vec<(String, Doc, Vec<Value>)>,
    /// Bitmasks: name, the base type, doc, bits.
    bitmasks: Vec<(String, String, Doc, Vec<Value>)>,
    /// Constants of no enum: name, C type, value, doc.
    constants: Vec<(String, String, String, Doc)>,
    funcpointers: Vec<FuncPointer>,
    structs: Vec<Struct>,
    commands: Vec<Command>,
    /// An extension's values of the core's enums: the enum, the value.
    extends: Vec<(String, Value)>,
    /// An extension's `EXTENSION`.
    extension: Option<ExtensionInfo>,
}

/// The result codes every call on a node can return, which `@errors node`
/// stands for.
const NODE_ERRORS: [&str; 5] =
    ["VALIDATION_FAILURE", "HANDLE_INVALID", "WRONG_THREAD", "CALL_ORDER_INVALID", "RUNTIME_FAILURE"];

/// The doc comment of `item`: its lines and its `@` tags. A line holding
/// `*/` would end the C comment it goes in, so it's refused.
fn doc_of(attrs: &[syn::Attribute], item: &str) -> Doc {
    let mut doc = Doc::default();
    for attr in attrs {
        if !attr.path().is_ident("doc") {
            continue;
        }
        let syn::Meta::NameValue(nv) = &attr.meta else { continue };
        let syn::Expr::Lit(syn::ExprLit { lit: syn::Lit::Str(s), .. }) = &nv.value else { continue };
        let value = s.value();
        let line = value.strip_prefix(' ').unwrap_or(&value).to_string();
        assert!(
            !line.contains("*/"),
            "{item}'s doc comment has `*/`, which would end the header's C comment: write it another way ({line:?})"
        );
        if let Some(tag) = line.strip_prefix('@') {
            let (name, rest) = tag.split_once(' ').unwrap_or((tag, ""));
            doc.tags.push((name.to_string(), rest.trim().to_string()));
        } else if line != "# Safety" {
            doc.lines.push(line);
        }
    }
    while doc.lines.last().is_some_and(|l| l.is_empty()) {
        doc.lines.pop();
    }
    doc
}

fn has_attr(attrs: &[syn::Attribute], text: &str) -> bool {
    attrs.iter().any(|a| quote_tokens(&a.meta).contains(text))
}

fn quote_tokens(meta: &syn::Meta) -> String {
    use quote::ToTokens;
    meta.to_token_stream().to_string().replace(' ', "")
}

fn is_pub(vis: &syn::Visibility) -> bool {
    matches!(vis, syn::Visibility::Public(_))
}

fn last_ident(path: &syn::Path) -> String {
    path.segments.last().unwrap().ident.unraw().to_string()
}

fn ctype(ty: &syn::Type) -> CType {
    match ty {
        syn::Type::Ptr(p) => {
            let mut inner = ctype(&p.elem);
            inner.consts.push(p.const_token.is_some());
            inner
        }
        syn::Type::Array(a) => {
            let len = match &a.len {
                syn::Expr::Path(p) => last_ident(&p.path),
                syn::Expr::Lit(syn::ExprLit { lit: syn::Lit::Int(i), .. }) => i.to_string(),
                other => panic!("an array length {}", quote_expr(other)),
            };
            CType { array: Some(len), ..ctype(&a.elem) }
        }
        syn::Type::Path(p) => {
            let name = last_ident(&p.path);
            let base = match name.as_str() {
                "i32" => "int32_t",
                "u32" => "uint32_t",
                "i64" => "int64_t",
                "u64" => "uint64_t",
                "u8" => "uint8_t",
                "f32" => "float",
                "f64" => "double",
                "usize" => "size_t",
                "c_char" => "char",
                "c_void" => "void",
                other if other.starts_with("Mimi") || other.starts_with("PFN_mimi") => other,
                other => panic!("a type the API can't have: {other}"),
            };
            CType { base: base.to_string(), consts: Vec::new(), array: None }
        }
        other => panic!("a type the API can't have: {}", {
            use quote::ToTokens;
            other.to_token_stream()
        }),
    }
}

fn quote_expr(expr: &syn::Expr) -> String {
    use quote::ToTokens;
    expr.to_token_stream().to_string()
}

/// A constant's value as C writes it: `1`, `-1`, `0x100`. The number is
/// read and written again, so a Rust spelling C hasn't (`1_000`,
/// `0x10u64`) doesn't reach the header; hexadecimal stays hexadecimal.
fn value_of(expr: &syn::Expr) -> String {
    match expr {
        syn::Expr::Lit(syn::ExprLit { lit: syn::Lit::Int(i), .. }) => {
            let n: u128 = i.base10_parse().unwrap_or_else(|e| panic!("{i}: {e}"));
            if i.to_string().starts_with("0x") { format!("{n:#x}") } else { n.to_string() }
        }
        syn::Expr::Unary(syn::ExprUnary { op: syn::UnOp::Neg(_), expr, .. }) => format!("-{}", value_of(expr)),
        other => panic!("a constant whose value isn't a number: {}", quote_expr(other)),
    }
}

impl Api {
    /// The API in `src`; for an extension, `base` is the core's, whose
    /// enums its values may extend and whose names its checks know.
    fn read(src: &Path, base: Option<&Api>, only: Option<&Path>) -> Api {
        let mut files: Vec<PathBuf> = std::fs::read_dir(src)
            .unwrap_or_else(|e| panic!("{}: {e}: the crate's source isn't there", src.display()))
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "rs"))
            // Rust's alone: the API extensions are written with, and the
            // command table this writes.
            .filter(|p| !p.ends_with("extend.rs") && !p.ends_with("commands.rs") && !p.ends_with("defaults.rs"))
            .filter(|p| only.is_none_or(|only| p.ends_with(only)))
            .collect();
        assert!(!files.is_empty(), "no source in {}", src.display());
        files.sort();
        let mut api = Api::default();
        let mut consts: Vec<(String, String, String, Doc)> = Vec::new();
        for file in files {
            let text = std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
            let parsed = syn::parse_file(&text).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
            for item in parsed.items {
                api.item(item, &mut consts);
            }
        }
        // Constants go to their enum or bitmask, or stand alone.
        for (name, ty, value, doc) in consts {
            let value = Value { name: name.clone(), value: value.clone(), doc: doc.clone() };
            if let Some(e) = api.enums.iter_mut().find(|e| e.0 == ty) {
                e.2.push(value);
            } else if let Some(b) = api.bitmasks.iter_mut().find(|b| b.0 == ty) {
                b.3.push(value);
            } else if base.is_some_and(|base| base.enums.iter().any(|e| e.0 == ty)) {
                api.extends.push((ty, value));
            } else {
                let c = ctype(&syn::parse_str::<syn::Type>(&ty).unwrap());
                api.constants.push((name, c.base, value.value, doc));
            }
        }
        api.check(base);
        api
    }

    fn item(&mut self, item: syn::Item, consts: &mut Vec<(String, String, String, Doc)>) {
        // Rust's alone (what extensions use, the tests' hooks).
        let attrs: &[syn::Attribute] = match &item {
            syn::Item::Const(i) => &i.attrs,
            syn::Item::Type(i) => &i.attrs,
            syn::Item::Struct(i) => &i.attrs,
            syn::Item::Fn(i) => &i.attrs,
            syn::Item::Trait(i) => &i.attrs,
            syn::Item::Mod(i) => &i.attrs,
            _ => &[],
        };
        if has_attr(attrs, "doc(hidden)") {
            return;
        }
        match item {
            syn::Item::Const(c) if c.ident == "API_VERSION" => {
                let syn::Expr::Call(call) = &*c.expr else { panic!("API_VERSION is make_version(…)") };
                let parts: Vec<u64> = call.args.iter().map(|a| value_of(a).parse().unwrap()).collect();
                self.version = (parts[0], parts[1], parts[2]);
            }
            syn::Item::Const(c) if is_pub(&c.vis) => {
                let ty = {
                    use quote::ToTokens;
                    c.ty.to_token_stream().to_string()
                };
                consts.push((c.ident.to_string(), ty, value_of(&c.expr), doc_of(&c.attrs, &c.ident.to_string())));
            }
            syn::Item::Type(t) if is_pub(&t.vis) => {
                let name = t.ident.to_string();
                let doc = doc_of(&t.attrs, &name);
                match &*t.ty {
                    syn::Type::Path(p) if p.path.is_ident("Option") || last_ident(&p.path) == "Option" => {
                        self.funcpointers.push(funcpointer(name, doc, p));
                    }
                    syn::Type::Path(p) => {
                        let target = last_ident(&p.path);
                        // A mask is a bitmask only as `MimiFlags64`: as
                        // anything else, its bits would be loose constants.
                        assert!(
                            target == "MimiFlags64" || !name.trim_end_matches(char::is_uppercase).ends_with("Flags"),
                            "pub type {name} = {target}: a mask is a MimiFlags64"
                        );
                        match target.as_str() {
                            "i32" => self.enums.push((name, doc, Vec::new())),
                            "u32" | "u64" => self.basetypes.push((name, ctype(&t.ty).base, doc)),
                            "MimiFlags64" => self.bitmasks.push((name, target, doc, Vec::new())),
                            other => panic!("pub type {name} = {other}: not a kind of type the API has"),
                        }
                    }
                    _ => panic!("pub type {name}: not a kind of type the API has"),
                }
            }
            syn::Item::Struct(s) if is_pub(&s.vis) && s.ident.to_string().starts_with("Mimi") => {
                let name = s.ident.to_string();
                let doc = doc_of(&s.attrs, &name);
                if has_attr(&s.attrs, "repr(transparent)") {
                    let parent = doc.tag("parent").map(str::to_string);
                    self.handles.push((name, parent, doc));
                    return;
                }
                assert!(has_attr(&s.attrs, "repr(C)"), "{name} isn't #[repr(C)]");
                let syn::Fields::Named(fields) = s.fields else { panic!("{name}'s fields aren't named") };
                let members: Vec<Member> = fields
                    .named
                    .iter()
                    .map(|f| {
                        let name = f.ident.as_ref().unwrap().unraw().to_string();
                        let ty = ctype(&f.ty);
                        let doc = doc_of(&f.attrs, &format!("{}.{name}", s.ident));
                        let optional = doc.tag("optional").is_some()
                            || name == "next"
                            || name.ends_with("userData")
                            || name.ends_with("UserData")
                            || is_string(&ty);
                        let len = doc.tag("len").map(str::to_string);
                        let mask = doc.tag("mask").map(str::to_string);
                        let path = doc.tag("path").is_some();
                        assert!(!path || ty.base == "char", "{}.{name}: @path on what isn't a string", s.ident);
                        let reparents = doc.tag("reparents").map(str::to_string);
                        assert!(
                            reparents.is_none() || (ty.base == "MimiNode" && ty.consts.is_empty()),
                            "{}.{name}: @reparents on what isn't a node",
                            s.ident
                        );
                        let reports = doc.tag("reports").map(str::to_string);
                        let target = doc.tag("target").map(str::to_string);
                        Member { name, ty, doc, optional, len, mask, path, reparents, reports, target }
                    })
                    .collect();
                self.structs.push(Struct { name, doc, members, type_value: None });
            }
            syn::Item::Static(s) if s.ident == "EXTENSION" => self.extension = Some(extension_info(&s.expr)),
            // A plug-in's entry point is the loading library's to call,
            // not a function of the API.
            syn::Item::Fn(f) if f.sig.ident == "mimiExtensionMain" => {}
            syn::Item::Fn(f) if is_pub(&f.vis) && has_attr(&f.attrs, "no_mangle") => {
                self.commands.push(command(&f));
            }
            _ => {}
        }
    }

    /// Checks what the model needs that C doesn't say, and fills in each
    /// struct's `type` value.
    /// `made`, `<command>.<output>`, names a command of this API or its
    /// base and a node it makes: a `MimiNode *` output.
    fn check_made(&self, base: Option<&Api>, at: &str, made: &str) {
        let (command, output) = made.split_once('.').unwrap_or_else(|| panic!("{at}: not command.output"));
        let maker = self
            .commands
            .iter()
            .chain(base.into_iter().flat_map(|b| &b.commands))
            .find(|o| o.name == command)
            .unwrap_or_else(|| panic!("{at}: no command {command}"));
        let out =
            maker.params.iter().find(|o| o.name == output).unwrap_or_else(|| panic!("{at}: {command} has no {output}"));
        assert!(out.ty.base == "MimiNode" && out.ty.consts == [false], "{at}: {output} isn't a node it makes");
    }

    fn check(&mut self, base: Option<&Api>) {
        // A function's `@since` is a minor of this major the API has. An
        // extension's functions come with its own version instead.
        for c in &self.commands {
            let Some((major, minor)) = c.since else { continue };
            assert!(base.is_none(), "{}: @since is for the core's functions: an extension versions on its own", c.name);
            let (ours, our_minor, _) = self.version;
            assert!(
                major == ours && minor <= our_minor,
                "{}: @since {major}.{minor}, and the API is {ours}.{our_minor}",
                c.name
            );
        }
        // A getter's setter (`@gets`), a command of this API or the base's;
        // every two-call's capacity, with the count output that goes with
        // it, which the registry ties to its buffer (count=).
        for c in &self.commands {
            if let Some(gets) = c.doc.tag("gets") {
                assert!(
                    self.commands.iter().chain(base.into_iter().flat_map(|b| &b.commands)).any(|o| o.name == gets),
                    "{}: @gets {gets}: no such command",
                    c.name
                );
            }
            for p in c.params.iter().filter(|p| p.len.as_deref().is_some_and(|l| l.ends_with("CapacityInput"))) {
                let capacity = p.len.as_deref().expect("filtered");
                let output = format!("{}CountOutput", capacity.strip_suffix("CapacityInput").expect("filtered"));
                assert!(
                    c.params.iter().any(|q| q.name == output),
                    "{}: {} has len={capacity} and no {output} to count it",
                    c.name,
                    p.name
                );
            }
        }
        // A text's getter has no `set` output: no text may start as the
        // platform's own, which only `set` could tell from a value.
        for e in self.enums.iter().filter(|e| e.0 == "MimiTextProperty") {
            for v in &e.2 {
                assert!(
                    !v.doc.tag("default").is_some_and(|d| d.split_whitespace().any(|w| w.ends_with("platform"))),
                    "{}: a text property can't default to the platform's (mimiGetTextProperty has no `set`)",
                    v.name
                );
            }
        }
        // The values of an enum, the base's and this API's.
        let values_of = |name: &str| -> Vec<(String, i64)> {
            let own = self.enums.iter().chain(base.into_iter().flat_map(|b| &b.enums)).filter(|e| e.0 == name);
            let mut values: Vec<(String, i64)> = own
                .flat_map(|e| &e.2)
                .chain(self.extends.iter().filter(|(e, _)| e == name).map(|(_, v)| v))
                .map(|v| (v.name.clone(), v.value.parse().unwrap_or_else(|_| panic!("{} isn't a number", v.name))))
                .collect();
            values.sort();
            values
        };
        let results: Vec<String> = values_of("MimiResult").into_iter().map(|(n, _)| n).collect();
        // An extension's commands fail with FUNCTION_UNSUPPORTED when the
        // instance didn't enable it (`extension_api`): each has it, said or
        // not.
        if base.is_some() {
            for c in &mut self.commands {
                let unsupported = "MIMI_ERROR_FUNCTION_UNSUPPORTED".to_string();
                if c.ret.as_ref().is_some_and(|r| r.base == "MimiResult") && !c.errors.contains(&unsupported) {
                    c.errors.push(unsupported);
                }
            }
        }
        let node_kinds = values_of("MimiNodeKind");
        let types = values_of("MimiStructureType");
        assert!(!results.is_empty() && !types.is_empty(), "MimiResult and MimiStructureType are the core's");
        if base.is_none() {
            // The core's values stay below the extensions' ranges.
            for (name, _, values) in &self.enums {
                for v in values {
                    let n: i64 =
                        v.value.parse().unwrap_or_else(|_| panic!("{name}'s {} is {}, not a number", v.name, v.value));
                    assert!(n.abs() < EXTENSION_BASE, "{}'s value {n} is in the extensions' ranges", v.name);
                }
            }
        }
        let structs: Vec<String> =
            self.structs.iter().chain(base.into_iter().flat_map(|b| &b.structs)).map(|s| s.name.clone()).collect();
        for s in &mut self.structs {
            if s.members.first().is_some_and(|m| m.name == "type" && m.ty.base == "MimiStructureType") {
                let expected = format!("MIMI_TYPE_{}", screaming(&s.name["Mimi".len()..]));
                if types.iter().any(|(n, _)| *n == expected) {
                    s.type_value = Some(expected);
                } else {
                    assert!(
                        [
                            "MimiBaseInStructure",
                            "MimiEventDataBaseHeader",
                            "MimiEventDataNodeHeader",
                            "MimiEventDataRequestHeader"
                        ]
                        .contains(&s.name.as_str()),
                        "{} starts with type, and there's no {expected}",
                        s.name
                    );
                }
            }
            // A struct with a `mask` says, of each member, which of its
            // bits applies it, and each bit applies one or more.
            let mask = s.members.iter().find(|m| m.name == "mask");
            let bits: Vec<String> = mask
                .and_then(|m| {
                    self.bitmasks.iter().chain(base.into_iter().flat_map(|b| &b.bitmasks)).find(|b| b.0 == m.ty.base)
                })
                .map(|b| b.3.iter().map(|v| v.name.clone()).collect())
                .unwrap_or_default();
            assert!(mask.is_none() || !bits.is_empty(), "{}'s mask isn't a bitmask's", s.name);
            for m in &s.members {
                match (&m.mask, mask.is_some() && !["type", "next", "mask"].contains(&m.name.as_str())) {
                    (Some(bit), true) => {
                        assert!(bits.contains(bit), "{}.{}'s @mask {bit} isn't a bit of its mask", s.name, m.name)
                    }
                    (None, true) => panic!("{}.{} says no @mask", s.name, m.name),
                    (Some(_), false) => panic!("{}.{} has a @mask, and its struct no mask", s.name, m.name),
                    (None, false) => {}
                }
            }
            for bit in &bits {
                assert!(s.members.iter().any(|m| m.mask.as_ref() == Some(bit)), "no member of {} is {bit}'s", s.name);
            }
            for extends in s.doc.tags("extends") {
                assert!(structs.iter().any(|n| n == extends), "{} extends {extends}, which isn't a struct", s.name);
            }
            for m in &s.members {
                if let Some(len) = &m.len {
                    assert!(
                        s.members.iter().any(|o| &o.name == len),
                        "{}.{}'s len {len} isn't a member",
                        s.name,
                        m.name
                    );
                }
            }
        }
        // Node events are numbered 101 to 199 in their range, the core's or
        // an extension's thousand, and requests' answers 200 to 299, and
        // only they: the library finds an event's node, or its request, by
        // its number.
        for s in &self.structs {
            let (Some(value), Some(parent)) = (&s.type_value, event_parent(s)) else { continue };
            let n = types.iter().find(|(name, _)| name == value).expect("a type value").1;
            let offset = if n >= EXTENSION_BASE { (n - EXTENSION_BASE) % 1000 } else { n };
            assert_eq!(
                (101..=199).contains(&offset),
                parent == "MimiEventDataNodeHeader",
                "{} is {n}: node events, and only they, are 101 to 199 in their range",
                s.name
            );
            assert_eq!(
                (200..=299).contains(&offset),
                parent == "MimiEventDataRequestHeader",
                "{} is {n}: requests' answers, and only they, are 200 to 299 in their range",
                s.name
            );
        }
        // A command that makes a request names the event that answers it.
        for c in &self.commands {
            let asks = c.params.iter().any(|p| p.ty.base == "MimiRequest" && p.ty.consts == [false]);
            match (c.doc.tag("answer"), asks) {
                (Some(answer), true) => {
                    let event = self
                        .structs
                        .iter()
                        .chain(base.into_iter().flat_map(|b| &b.structs))
                        .find(|s| s.type_value.as_deref() == Some(answer))
                        .unwrap_or_else(|| panic!("{}'s @answer {answer} is no struct's type", c.name));
                    assert_eq!(
                        event_parent(event),
                        Some("MimiEventDataRequestHeader"),
                        "{}'s @answer {answer} isn't a request's answer",
                        c.name
                    );
                }
                // What makes an extension's request: its answer is the
                // extension's, named as the request is made.
                (None, true) if c.doc.tag("answers").is_some() => {}
                (None, true) => panic!("{} makes a request and says no @answer", c.name),
                (Some(_), false) => panic!("{} has an @answer and makes no request", c.name),
                (None, false) => {}
            }
        }
        for c in &self.commands {
            if c.ret.as_ref().is_some_and(|r| r.base == "MimiResult") {
                assert!(!c.errors.is_empty(), "{} returns a MimiResult and says no @errors", c.name);
            }
            for code in c.errors.iter().chain(&c.successes) {
                assert!(results.contains(code), "{}: {code} isn't a MimiResult", c.name);
            }
            for p in &c.params {
                if let Some(len) = &p.len {
                    assert!(
                        c.params.iter().any(|o| &o.name == len),
                        "{}'s {} len {len} isn't a parameter",
                        c.name,
                        p.name
                    );
                }
                // A node parameter says the kinds it takes: the core's from
                // its table (`Facts`), each asked by the command's body, an
                // extension's with kinds=; an output that's always one kind
                // says it with kind=, which the core's body asserts.
                let core = base.is_none();
                let node_in = p.ty.base == "MimiNode" && p.ty.consts.is_empty();
                let node_out = p.ty.base == "MimiNode" && p.ty.consts == [false];
                let at = format!("{}'s {}", c.name, p.name);
                if let Some(kinds) = &p.kinds {
                    assert!(node_in && !core, "{at}: kinds= is for an extension's node parameter");
                    if kinds != "all" {
                        for kind in kinds.split(',') {
                            assert!(node_kinds.iter().any(|(n, _)| n == kind), "{at}: {kind} isn't a MimiNodeKind");
                        }
                    }
                }
                if node_in && p.made.is_none() {
                    // A call from any thread can't read the tree: it checks
                    // what it's given its own way.
                    if core && c.any_thread {
                    } else if core {
                        let asks =
                            |call: &str| c.body.contains(&format!("kinds::{call}(\"{}\",\"{}\"", c.name, p.name));
                        assert!(
                            asks("node") || asks("check"),
                            "{at}: its body doesn't ask kinds::node or kinds::check"
                        );
                    } else {
                        assert!(p.kinds.is_some(), "{at} says no kinds= (or made=)");
                    }
                }
                if let Some(kind) = &p.kind {
                    assert!(node_out, "{at}: kind= is for a node output");
                    assert!(node_kinds.iter().any(|(n, _)| n == kind), "{at}: {kind} isn't a MimiNodeKind");
                    if core {
                        let made = format!("kinds::made(\"{}\",\"{}\",", c.name, p.name);
                        let at_made = c.body.find(&made).unwrap_or_else(|| panic!("{at}: its body doesn't assert it"));
                        let call = &c.body[at_made..];
                        let end = call.find(';').unwrap_or(call.len());
                        assert!(call[..end].contains(kind.as_str()), "{at}: its body asserts another kind than {kind}");
                    }
                }
                // A node one create call makes: a MimiNode, and that call's
                // MimiNode output, in this API or its base.
                if let Some(made) = &p.made {
                    let at = format!("{}'s {} made={made}", c.name, p.name);
                    assert!(p.ty.base == "MimiNode" && p.ty.consts.is_empty(), "{at}: it isn't a MimiNode");
                    self.check_made(base, &at, made);
                }
                // A node output made inside another of the call's.
                if let Some(parent) = &p.parent {
                    let at = format!("{}'s {} parent={parent}", c.name, p.name);
                    let output = |q: &Param| q.ty.base == "MimiNode" && q.ty.consts == [false];
                    assert!(output(p), "{at}: it isn't a node the call makes");
                    assert!(c.params.iter().any(|q| q.name == *parent && output(q)), "{at}: no node output {parent}");
                }
                // A value that's a property of a node the call's node's
                // create call made: that call's output, and a property.
                if let Some(mirrors) = &p.mirrors {
                    let at = format!("{}'s {} mirrors={mirrors}", c.name, p.name);
                    let (node, property) =
                        mirrors.rsplit_once('.').unwrap_or_else(|| panic!("{at}: not output.PROPERTY"));
                    let made = c
                        .params
                        .iter()
                        .find_map(|q| q.made.as_deref())
                        .unwrap_or_else(|| panic!("{at}: no parameter of {} is made= a create call's", c.name));
                    let (maker, _) = made.split_once('.').expect("checked above");
                    match node.split_once('.') {
                        // A node the app gave the create call, in its create
                        // info: the app holds its handle already.
                        Some(("createInfo", member)) => {
                            let call = self
                                .commands
                                .iter()
                                .chain(base.into_iter().flat_map(|b| &b.commands))
                                .find(|o| o.name == maker)
                                .unwrap_or_else(|| panic!("{at}: no command {maker}"));
                            let info = call
                                .params
                                .iter()
                                .find(|q| q.name == "createInfo")
                                .unwrap_or_else(|| panic!("{at}: {maker} takes no createInfo"));
                            let s = self
                                .structs
                                .iter()
                                .chain(base.into_iter().flat_map(|b| &b.structs))
                                .find(|s| s.name == info.ty.base)
                                .unwrap_or_else(|| panic!("{at}: no struct {}", info.ty.base));
                            let m = s
                                .members
                                .iter()
                                .find(|m| m.name == member)
                                .unwrap_or_else(|| panic!("{at}: {} has no {member}", s.name));
                            // A node handle itself: not a pointer to one, nor an array.
                            assert!(
                                m.ty.base == "MimiNode" && m.ty.consts.is_empty() && m.ty.array.is_none(),
                                "{at}: {}.{member} isn't a node",
                                s.name
                            );
                        }
                        Some(_) => panic!("{at}: not output.PROPERTY or createInfo.member.PROPERTY"),
                        None => self.check_made(base, &at, &format!("{maker}.{node}")),
                    }
                    let properties = self.enums.iter().chain(base.into_iter().flat_map(|b| &b.enums));
                    assert!(
                        properties.filter(|e| e.0.ends_with("Property")).flat_map(|e| &e.2).any(|v| v.name == property),
                        "{at}: {property} isn't a property"
                    );
                }
            }
        }
        // A create info's node that its call moves into an output.
        for s in &self.structs {
            for m in s.members.iter().filter(|m| m.reparents.is_some()) {
                let output = m.reparents.as_deref().unwrap();
                let at = format!("{}.{}'s @reparents {output}", s.name, m.name);
                let maker = self
                    .commands
                    .iter()
                    .find(|c| c.params.iter().any(|p| p.ty.base == s.name))
                    .unwrap_or_else(|| panic!("{at}: no command takes a {}", s.name));
                self.check_made(base, &at, &format!("{}.{output}", maker.name));
            }
        }
        // An event's member that reports a property: an event's, and a
        // property of the member's own kind of value.
        for s in &self.structs {
            for m in s.members.iter().filter(|m| m.reports.is_some()) {
                let property = m.reports.as_deref().unwrap();
                let at = format!("{}.{}'s @reports {property}", s.name, m.name);
                assert!(event_parent(s).is_some(), "{at}: it isn't an event");
                let family = match (m.ty.base.as_str(), m.ty.consts.as_slice()) {
                    ("char", [true]) => "MimiTextProperty",
                    ("MimiBool32", []) => "MimiBoolProperty",
                    ("double" | "float", []) => "MimiNumberProperty",
                    ("uint32_t" | "int32_t", []) => "MimiIndexProperty",
                    ("MimiColor", []) => "MimiColorProperty",
                    _ => panic!("{at}: a {} reports no kind of property", m.ty.base),
                };
                let enums = self.enums.iter().chain(base.into_iter().flat_map(|b| &b.enums));
                assert!(
                    enums.filter(|e| e.0 == family).flat_map(|e| &e.2).any(|v| v.name == property),
                    "{at}: {property} isn't a {family}"
                );
            }
        }
        // A struct's menu: its items' choices' target, a MimiMenuTarget,
        // which every one says.
        for s in &self.structs {
            for m in &s.members {
                let at = format!("{}.{}", s.name, m.name);
                let menu = m.ty.base == "MimiMenuItem";
                assert!(m.target.is_none() || menu, "{at}: @target on what isn't a menu's items");
                let Some(target) = m.target.as_deref().or(menu.then_some("")) else { continue };
                let enums = self.enums.iter().chain(base.into_iter().flat_map(|b| &b.enums));
                assert!(
                    enums.filter(|e| e.0 == "MimiMenuTarget").flat_map(|e| &e.2).any(|v| v.name == target),
                    "{at}: @target {target:?} isn't a MimiMenuTarget (a menu's items say which)"
                );
            }
        }
        // A masked member's value before any set, as a property's: every
        // one says it.
        for s in &self.structs {
            for m in s.members.iter().filter(|m| m.mask.is_some()) {
                assert!(
                    m.doc.tag("default").is_some(),
                    "{}.{} has no @default: its value before any set",
                    s.name,
                    m.name
                );
            }
        }
        // A property's value before any set, which bindings that keep
        // values need: every one says it.
        for e in self.enums.iter().filter(|e| e.0.starts_with("Mimi") && e.0.ends_with("Property")) {
            for v in &e.2 {
                assert!(v.doc.tag("default").is_some(), "{} has no @default: its value before any set", v.name);
            }
        }
        // An event only the nodes one create call makes send: an event
        // about a node, and that call's MimiNode output.
        for s in &self.structs {
            if let Some(made) = s.doc.tag("made") {
                let at = format!("{}'s @made {made}", s.name);
                assert_eq!(event_parent(s), Some("MimiEventDataNodeHeader"), "{at}: it isn't an event about a node");
                self.check_made(base, &at, made);
            }
        }
        let handles: Vec<&String> =
            self.handles.iter().chain(base.into_iter().flat_map(|b| &b.handles)).map(|h| &h.0).collect();
        for (name, parent, _) in &self.handles {
            if let Some(parent) = parent {
                assert!(handles.contains(&parent), "{name}'s parent {parent} isn't a handle");
            }
        }
    }
}

/// An extension's name, version, number and what it requires, from its
/// `EXTENSION`'s fields.
fn extension_info(expr: &syn::Expr) -> ExtensionInfo {
    let syn::Expr::Struct(s) = expr else { panic!("EXTENSION is an Extension {{ … }}") };
    let field = |name: &str| {
        s.fields
            .iter()
            .find(|f| matches!(&f.member, syn::Member::Named(i) if i == name))
            .map(|f| &f.expr)
            .unwrap_or_else(|| panic!("EXTENSION has no {name}"))
    };
    let string = |e: &syn::Expr| match e {
        syn::Expr::Lit(syn::ExprLit { lit: syn::Lit::Str(s), .. }) => s.value(),
        // A plug-in's, which hands them to C as they are.
        syn::Expr::Lit(syn::ExprLit { lit: syn::Lit::CStr(s), .. }) => {
            s.value().into_string().expect("EXTENSION's strings are UTF-8")
        }
        _ => panic!("EXTENSION's strings are literals"),
    };
    let number = |e: &syn::Expr| value_of(e).parse::<i64>().expect("EXTENSION's numbers are literals");
    let requires = match field("requires") {
        syn::Expr::Reference(r) => match &*r.expr {
            syn::Expr::Array(a) => a.elems.iter().map(string).collect(),
            _ => panic!("EXTENSION's requires is &[\"…\"]"),
        },
        _ => panic!("EXTENSION's requires is &[\"…\"]"),
    };
    ExtensionInfo {
        name: string(field("name")),
        version: number(field("version")) as u64,
        number: number(field("number")),
        requires,
    }
}

fn is_string(ty: &CType) -> bool {
    ty.base == "char" && ty.consts == [true] && ty.array.is_none()
}

/// `@param name optional len=x array=y` lines, applied to `params`.
fn apply_params(name: &str, doc: &Doc, params: &mut [Param]) {
    for line in doc.tags("param") {
        let mut words = line.split_whitespace();
        let param = words.next().unwrap_or_else(|| panic!("{name}: an empty @param"));
        let p =
            params.iter_mut().find(|p| p.name == param).unwrap_or_else(|| panic!("{name} has no parameter {param}"));
        for word in words {
            match word.split_once('=') {
                None if word == "optional" => p.optional = true,
                None if word == "path" => {
                    assert!(is_string(&p.ty) || p.ty.base == "char", "{name}: @param {param} path isn't a string");
                    p.path = true;
                }
                Some(("len", len)) => p.len = Some(len.to_string()),
                Some(("array", size)) => p.array = Some(size.to_string()),
                Some(("made", made)) => p.made = Some(made.to_string()),
                Some(("kinds", kinds)) => p.kinds = Some(kinds.to_string()),
                Some(("kind", kind)) => p.kind = Some(kind.to_string()),
                Some(("mirrors", mirrors)) => p.mirrors = Some(mirrors.to_string()),
                Some(("parent", parent)) => p.parent = Some(parent.to_string()),
                Some(("default", default)) => p.default = Some(default.to_string()),
                _ => panic!(
                    "{name}: @param {param} {word}: optional, path, len=…, array=…, made=…, kinds=…, kind=…, \
                     mirrors=…, parent=… or default=…"
                ),
            }
        }
    }
}

fn params_of<'a>(inputs: impl Iterator<Item = (String, &'a syn::Type)>) -> Vec<Param> {
    inputs
        .map(|(name, ty)| {
            let ty = ctype(ty);
            let optional = is_string(&ty) || name.ends_with("userData") || name.ends_with("UserData");
            Param {
                name,
                ty,
                optional,
                len: None,
                array: None,
                made: None,
                kinds: None,
                kind: None,
                path: false,
                mirrors: None,
                parent: None,
                default: None,
            }
        })
        .collect()
}

fn ret_of(output: &syn::ReturnType) -> Option<CType> {
    match output {
        syn::ReturnType::Default => None,
        syn::ReturnType::Type(_, ty) => Some(ctype(ty)),
    }
}

fn command(f: &syn::ItemFn) -> Command {
    let name = f.sig.ident.to_string();
    let doc = doc_of(&f.attrs, &name);
    let inputs = f.sig.inputs.iter().map(|arg| match arg {
        syn::FnArg::Typed(t) => {
            let syn::Pat::Ident(id) = &*t.pat else { panic!("{name}: a parameter without a name") };
            (id.ident.unraw().to_string(), &*t.ty)
        }
        syn::FnArg::Receiver(_) => panic!("{name}: self"),
    });
    let mut params = params_of(inputs);
    apply_params(&name, &doc, &mut params);
    let prefixed = |code: &str| -> String {
        if code.starts_with("MIMI_") { code.to_string() } else { format!("MIMI_ERROR_{code}") }
    };
    let mut errors = Vec::new();
    for line in doc.tags("errors") {
        for word in line.split_whitespace() {
            if word == "node" {
                errors.extend(NODE_ERRORS.iter().map(|c| prefixed(c)));
            } else {
                errors.push(prefixed(word));
            }
        }
    }
    let mut seen = BTreeSet::new();
    errors.retain(|e| seen.insert(e.clone()));
    let mut successes = Vec::new();
    let ret = ret_of(&f.sig.output);
    if ret.as_ref().is_some_and(|r| r.base == "MimiResult") {
        successes.push("MIMI_SUCCESS".to_string());
        for line in doc.tags("successes") {
            successes.extend(line.split_whitespace().map(|w| format!("MIMI_{w}")));
        }
    }
    let any_thread = match doc.tag("thread") {
        None => false,
        Some("any") => true,
        Some(other) => panic!("{name}: @thread {other}: only `any`"),
    };
    let global = doc.tag("global").is_some();
    let since = doc.tag("since").map(|tag| {
        let parsed = tag.split_once('.').and_then(|(major, minor)| Some((major.parse().ok()?, minor.parse().ok()?)));
        parsed.unwrap_or_else(|| panic!("{name}: @since {tag}: a major and a minor, `@since 1.1`"))
    });
    // A function of its major's first version needs no tag.
    let since = since.filter(|&(_, minor)| minor > 0);
    let mut doc = doc;
    if let Some((major, minor)) = since {
        // Said in the header and the registry's comment too, for C's plug-ins.
        doc.lines.extend([String::new(), format!("Since API {major}.{minor}: a library of an older minor hasn't it.")]);
    }
    let body: String = {
        use quote::ToTokens;
        f.block.to_token_stream().to_string().chars().filter(|c| !c.is_whitespace()).collect()
    };
    Command { name, doc, ret, params, successes, errors, any_thread, global, since, body }
}

/// The buffer a two-call's count output counts: the parameter whose
/// `len=` is the capacity that goes with it (`keyCountOutput` with
/// `keyCapacityInput`).
fn counted<'a>(c: &'a Command, p: &Param) -> Option<&'a str> {
    let capacity = format!("{}CapacityInput", p.name.strip_suffix("CountOutput")?);
    c.params.iter().find(|q| q.len.as_deref() == Some(capacity.as_str())).map(|q| q.name.as_str())
}

fn funcpointer(name: String, doc: Doc, path: &syn::TypePath) -> FuncPointer {
    let syn::PathArguments::AngleBracketed(args) = &path.path.segments.last().unwrap().arguments else {
        panic!("{name}: Option<fn>")
    };
    let Some(syn::GenericArgument::Type(syn::Type::BareFn(f))) = args.args.first() else {
        panic!("{name}: Option<fn>")
    };
    let inputs = f.inputs.iter().map(|a| {
        let (id, _) = a.name.as_ref().unwrap_or_else(|| panic!("{name}: name its parameters"));
        (id.unraw().to_string(), &a.ty)
    });
    let mut params = params_of(inputs);
    apply_params(&name, &doc, &mut params);
    FuncPointer { name, doc, ret: ret_of(&f.output), params }
}

/// `MimiNodeKind` as `MIMI_NODE_KIND`, `NodeKind` as `NODE_KIND`.
fn screaming(name: &str) -> String {
    let mut out = String::new();
    let chars: Vec<char> = name.chars().collect();
    for (i, c) in chars.iter().enumerate() {
        // A word starts at a capital after a small letter, or after a digit
        // when it goes on in small letters (`Win32Surface`: `WIN32_SURFACE`).
        let word = i > 0
            && c.is_uppercase()
            && (chars[i - 1].is_lowercase()
                || (chars[i - 1].is_ascii_digit() && chars.get(i + 1).is_some_and(|n| n.is_lowercase())));
        if word {
            out.push('_');
        }
        out.push(c.to_ascii_uppercase());
    }
    out
}

// C.

/// A declaration: `const char *const *values`, `char name[SIZE]`.
fn decl(ty: &CType, name: &str) -> String {
    let mut out = if ty.consts.first() == Some(&true) { format!("const {}", ty.base) } else { ty.base.clone() };
    if ty.consts.is_empty() {
        out.push(' ');
    } else {
        out.push_str(" *");
        for &c in &ty.consts[1..] {
            out.push_str(if c { "const *" } else { "*" });
        }
    }
    out.push_str(name);
    if let Some(len) = &ty.array {
        let _ = write!(out, "[{len}]");
    }
    out
}

/// A parameter as the header declares it: an `array=` one as an array.
fn param_decl(p: &Param) -> String {
    match &p.array {
        // The pointer becomes the array, its last `*`; what it points to
        // keeps its `const`.
        Some(size) => {
            let pointer = decl(&p.ty, "");
            let element = pointer.strip_suffix('*').unwrap_or(&pointer).trim_end();
            format!("{element} {}[{size}]", p.name)
        }
        None => decl(&p.ty, &p.name),
    }
}

fn c_doc(doc: &Doc, indent: &str) -> String {
    if doc.lines.is_empty() {
        return String::new();
    }
    let mut out = format!("{indent}/**\n");
    for line in &doc.lines {
        if line.is_empty() {
            let _ = writeln!(out, "{indent} *");
        } else {
            let _ = writeln!(out, "{indent} * {line}");
        }
    }
    let _ = writeln!(out, "{indent} */");
    out
}

fn prototype(ret: &Option<CType>, name: &str, params: &[String], prefix: &str) -> String {
    let ret = ret.as_ref().map_or("void".to_string(), |r| decl(r, "").trim_end().to_string());
    let one_line =
        format!("{prefix}{ret} {name}({});", if params.is_empty() { "void".into() } else { params.join(", ") });
    if one_line.len() <= 110 {
        return one_line;
    }
    let indent = " ".repeat(format!("{prefix}{ret} {name}(").len());
    format!("{prefix}{ret} {name}({});", params.join(&format!(",\n{indent}")))
}

/// Structs in an order C takes: each after the structs it holds by value.
fn struct_order(api: &Api) -> Vec<&Struct> {
    let mut done: Vec<&str> = Vec::new();
    let mut out = Vec::new();
    fn visit<'a>(api: &'a Api, s: &'a Struct, done: &mut Vec<&'a str>, out: &mut Vec<&'a Struct>) {
        if done.contains(&s.name.as_str()) {
            return;
        }
        done.push(&s.name);
        for m in &s.members {
            if m.ty.consts.is_empty()
                && let Some(dep) = api.structs.iter().find(|d| d.name == m.ty.base)
            {
                visit(api, dep, done, out);
            }
        }
        out.push(s);
    }
    for s in &api.structs {
        visit(api, s, &mut done, &mut out);
    }
    out
}

fn prelude(api: &Api) -> String {
    let (major, minor, patch) = api.version;
    let versions: String = (0..=minor)
        .map(|later| format!("#define MIMI_API_VERSION_{major}_{later} MIMI_MAKE_VERSION({major}, {later}, 0)\n"))
        .collect();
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
/** Each minor version of the API: what a plug-in needs, as `MimiExtensionRegistrationInfo.apiVersion` says. */
{versions}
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
"#
    )
}

/// A field a helper sets: from a constant, or from its parameter.
enum Set {
    Constant(&'static str),
    Param,
}

/// One of the header's small helpers, which are the header's, not the
/// ABI's: a struct filled in from its one parameter, or from constants
/// alone. Described as data, so the registry lists them (`<helpers>`) for
/// bindings to make their own.
struct Helper {
    name: &'static str,
    doc: &'static str,
    returns: &'static str,
    param: Option<(&'static str, &'static str)>,
    sets: &'static [(&'static str, Set)],
}

const HELPERS: &[Helper] = &[
    Helper {
        name: "mimiLengthPoints",
        doc: "A length in points.",
        returns: "MimiLength",
        param: Some(("float", "points")),
        sets: &[("unit", Set::Constant("MIMI_LENGTH_UNIT_POINTS")), ("value", Set::Param)],
    },
    Helper {
        name: "mimiLengthSpacing",
        doc: "One of the platform's spacings.",
        returns: "MimiLength",
        param: Some(("MimiSpacing", "spacing")),
        sets: &[("unit", Set::Constant("MIMI_LENGTH_UNIT_SPACING")), ("value", Set::Param)],
    },
    Helper {
        name: "mimiLengthPercent",
        doc: "A percentage of the container's length.",
        returns: "MimiLength",
        param: Some(("float", "percent")),
        sets: &[("unit", Set::Constant("MIMI_LENGTH_UNIT_PERCENT")), ("value", Set::Param)],
    },
    Helper {
        name: "mimiLengthFr",
        doc: "A fraction of a grid's free space.",
        returns: "MimiLength",
        param: Some(("float", "fraction")),
        sets: &[("unit", Set::Constant("MIMI_LENGTH_UNIT_FR")), ("value", Set::Param)],
    },
    Helper {
        name: "mimiLengthEm",
        doc: "A length in the node's font size.",
        returns: "MimiLength",
        param: Some(("float", "em")),
        sets: &[("unit", Set::Constant("MIMI_LENGTH_UNIT_EM")), ("value", Set::Param)],
    },
    Helper {
        name: "mimiLengthRem",
        doc: "A length in the platform's body font size.",
        returns: "MimiLength",
        param: Some(("float", "rem")),
        sets: &[("unit", Set::Constant("MIMI_LENGTH_UNIT_REM")), ("value", Set::Param)],
    },
    Helper {
        name: "mimiLengthMaxContent",
        doc: "The node's natural size.",
        returns: "MimiLength",
        param: None,
        sets: &[("unit", Set::Constant("MIMI_LENGTH_UNIT_MAX_CONTENT")), ("value", Set::Constant("0"))],
    },
    Helper {
        name: "mimiLengthMinContent",
        doc: "Its content's least size: grid tracks only.",
        returns: "MimiLength",
        param: None,
        sets: &[("unit", Set::Constant("MIMI_LENGTH_UNIT_MIN_CONTENT")), ("value", Set::Constant("0"))],
    },
    Helper {
        name: "mimiLengthVw",
        doc: "A percentage of the window's content's width.",
        returns: "MimiLength",
        param: Some(("float", "percent")),
        sets: &[("unit", Set::Constant("MIMI_LENGTH_UNIT_VW")), ("value", Set::Param)],
    },
    Helper {
        name: "mimiLengthVh",
        doc: "A percentage of the window's content's height.",
        returns: "MimiLength",
        param: Some(("float", "percent")),
        sets: &[("unit", Set::Constant("MIMI_LENGTH_UNIT_VH")), ("value", Set::Param)],
    },
    Helper {
        name: "mimiLengthVmin",
        doc: "A percentage of the window's content's smaller side.",
        returns: "MimiLength",
        param: Some(("float", "percent")),
        sets: &[("unit", Set::Constant("MIMI_LENGTH_UNIT_VMIN")), ("value", Set::Param)],
    },
    Helper {
        name: "mimiLengthVmax",
        doc: "A percentage of the window's content's larger side.",
        returns: "MimiLength",
        param: Some(("float", "percent")),
        sets: &[("unit", Set::Constant("MIMI_LENGTH_UNIT_VMAX")), ("value", Set::Param)],
    },
    Helper {
        name: "mimiEdgesAll",
        doc: "The same length on every side.",
        returns: "MimiEdges",
        param: Some(("MimiLength", "length")),
        sets: &[("top", Set::Param), ("end", Set::Param), ("bottom", Set::Param), ("start", Set::Param)],
    },
    Helper {
        name: "mimiColorSemantic",
        doc: "One of the platform's own colours.",
        returns: "MimiColor",
        param: Some(("MimiSemanticColor", "semantic")),
        sets: &[
            ("semantic", Set::Param),
            ("r", Set::Constant("0")),
            ("g", Set::Constant("0")),
            ("b", Set::Constant("0")),
            ("a", Set::Constant("0")),
        ],
    },
];

/// After everything: the helpers, in C. `mimiColorRgba`, of four
/// parameters, is written out; the rest come from [`HELPERS`].
fn helpers_c() -> String {
    let mut c = String::from(
        "#if defined(__cplusplus)\n#define MIMI_INLINE inline\n#else\n#define MIMI_INLINE static inline\n#endif\n",
    );
    for h in HELPERS {
        let (ty, param) = h.param.unwrap_or(("void", ""));
        let params = if param.is_empty() { ty.to_string() } else { format!("{ty} {param}") };
        let var = h.returns.trim_start_matches("Mimi").to_lowercase();
        let _ = write!(
            c,
            "\n/** {} */\nMIMI_INLINE {} {}({params})\n{{\n    {} {var};\n",
            h.doc, h.returns, h.name, h.returns
        );
        for (member, set) in h.sets {
            let value = match set {
                Set::Constant(v) => v.to_string(),
                // A spacing is a float length's value.
                Set::Param if ty == "MimiSpacing" => format!("(float){param}"),
                Set::Param => param.to_string(),
            };
            let _ = writeln!(c, "    {var}.{member} = {value};");
        }
        let _ = writeln!(c, "    return {var};\n}}");
        if h.name == "mimiEdgesAll" {
            c.push_str(RGBA);
        }
    }
    c
}

/// The helper of four parameters, in the registry too (`helpers_xml`).
const RGBA: &str = r#"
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
"#;

/// The helpers in the registry: what each returns, its parameters, and
/// each member it sets, to a constant (`value`) or a parameter (`param`).
fn helpers_xml(x: &mut String) {
    x.push_str(
        "    <helpers comment=\"Inline functions the header has beside the ABI, which fill in a struct: \
         not in the library, so bindings make their own.\">\n",
    );
    let mut write = |name: &str, doc: &str, returns: &str, params: &[(&str, &str)], sets: &[(&str, String, bool)]| {
        let _ = writeln!(x, "        <helper name=\"{name}\" returns=\"{returns}\" comment=\"{}\">", esc(doc));
        for (ty, param) in params {
            let _ = writeln!(x, "            <param><type>{ty}</type> <name>{param}</name></param>");
        }
        for (member, value, is_param) in sets {
            let attr = if *is_param { "param" } else { "value" };
            let _ = writeln!(x, "            <set member=\"{member}\" {attr}=\"{value}\"/>");
        }
        x.push_str("        </helper>\n");
    };
    for h in HELPERS {
        let sets: Vec<(&str, String, bool)> = h
            .sets
            .iter()
            .map(|(m, set)| match set {
                Set::Constant(v) => (*m, v.to_string(), false),
                Set::Param => (*m, h.param.map_or("", |p| p.1).to_string(), true),
            })
            .collect();
        let params: Vec<(&str, &str)> = h.param.into_iter().collect();
        write(h.name, h.doc, h.returns, &params, &sets);
        if h.name == "mimiEdgesAll" {
            let sets: Vec<(&str, String, bool)> =
                std::iter::once(("semantic", "MIMI_SEMANTIC_COLOR_NONE".to_string(), false))
                    .chain(["r", "g", "b", "a"].map(|c| (c, c.to_string(), true)))
                    .collect();
            let params = [("uint8_t", "r"), ("uint8_t", "g"), ("uint8_t", "b"), ("uint8_t", "a")];
            write("mimiColorRgba", "A fixed colour.", "MimiColor", &params, &sets);
        }
    }
    x.push_str("    </helpers>\n");
}

fn header(api: &Api) -> String {
    let guard = "MITSUAMI_H";
    let mut h = String::new();
    let _ = writeln!(h, "/* mitsuami's C API. {BANNER} */\n");
    let _ = writeln!(h, "#ifndef {guard}\n#define {guard}\n");
    h.push_str("#include <stddef.h>\n#include <stdint.h>\n\n");
    h.push_str(&prelude(api));
    h.push_str("\n#if defined(__cplusplus)\nextern \"C\" {\n#endif\n");
    h.push_str(&body(api, false));
    h.push('\n');
    h.push_str(&helpers_c());
    h.push_str("\n#if defined(__cplusplus)\n} /* extern \"C\" */\n#endif\n");
    let _ = writeln!(h, "\n#endif /* {guard} */");
    h
}

/// An extension's header: what it adds to `mitsuami.h`, which it includes.
fn extension_header(api: &Api, info: &ExtensionInfo, plugin: bool) -> String {
    let stem = info.stem();
    let guard = format!("{}_H", stem.to_uppercase());
    let name_macro = format!("{}_EXTENSION_NAME", info.name.to_uppercase());
    let mut h = String::new();
    let _ = writeln!(h, "/* The {} extension to mitsuami's C API. {BANNER} */\n", info.name);
    let _ = writeln!(h, "#ifndef {guard}\n#define {guard}\n");
    h.push_str("#include <mitsuami/mitsuami.h>\n");
    h.push_str("\n#if defined(__cplusplus)\nextern \"C\" {\n#endif\n\n");
    let _ = writeln!(h, "/** The extension: enable it by this name in `MimiInstanceCreateInfo`. */");
    let _ = writeln!(h, "#define {} 1", info.name);
    let _ = writeln!(h, "#define {}_SPEC_VERSION {}", info.name, info.version);
    let _ = writeln!(h, "#define {name_macro} \"{}\"", info.name);
    if !info.requires.is_empty() {
        let _ = writeln!(h, "/* Requires {} enabled with it. */", info.requires.join(", "));
    }
    h.push('\n');
    for (ty, v) in &api.extends {
        let _ = writeln!(h, "{}#define {} (({ty}){})", c_doc(&v.doc, ""), v.name, v.value);
    }
    h.push_str(&body(api, plugin));
    h.push_str("\n#if defined(__cplusplus)\n} /* extern \"C\" */\n#endif\n");
    let _ = writeln!(h, "\n#endif /* {guard} */");
    h
}

/// Every declaration an API makes, the core's or an extension's: types,
/// constants, structs, a `PFN_` for each function (for
/// `mimiGetInstanceProcAddr`), and the functions.
fn body(api: &Api, plugin: bool) -> String {
    let mut h = String::new();
    for (name, base, doc) in &api.basetypes {
        let _ = write!(h, "\n{}typedef {base} {name};\n", c_doc(doc, ""));
    }
    h.push('\n');
    for (name, ty, value, doc) in &api.constants {
        let _ = writeln!(h, "{}#define {name} (({ty}){value})", c_doc(doc, ""));
    }
    for (name, parent, doc) in &api.handles {
        let mut doc = doc.clone();
        if let Some(parent) = parent {
            doc.lines.push(format!("Belongs to a `{parent}`, destroyed with it."));
        }
        let _ = write!(h, "\n{}MIMI_DEFINE_HANDLE({name})\n", c_doc(&doc, ""));
    }
    for (name, doc, values) in &api.enums {
        // An int32_t, so a switch over it takes extensions' values too.
        let _ = write!(h, "\n{}typedef int32_t {name};\n", c_doc(doc, ""));
        if values.is_empty() {
            continue;
        }
        h.push_str("enum {\n");
        for (i, v) in values.iter().enumerate() {
            let comma = if i + 1 < values.len() { "," } else { "" };
            let _ = writeln!(h, "{}    {} = {}{comma}", c_doc(&v.doc, "    "), v.name, v.value);
        }
        h.push_str("};\n");
    }
    for (name, base, doc, bits) in &api.bitmasks {
        let _ = write!(h, "\n{}typedef {base} {name};\n", c_doc(doc, ""));
        for b in bits {
            let _ = writeln!(h, "{}#define {} (({name}){})", c_doc(&b.doc, ""), b.name, b.value);
        }
    }
    h.push('\n');
    for s in &api.structs {
        let _ = writeln!(h, "typedef struct {0} {0};", s.name);
    }
    for f in &api.funcpointers {
        let params: Vec<String> = f.params.iter().map(param_decl).collect();
        let _ =
            write!(h, "\n{}{}\n", c_doc(&f.doc, ""), prototype(&f.ret, &format!("(*{})", f.name), &params, "typedef "));
    }
    for s in struct_order(api) {
        let _ = write!(h, "\n{}struct {} {{\n", c_doc(&s.doc, ""), s.name);
        for m in &s.members {
            let _ = writeln!(h, "{}    {};", c_doc(&m.doc, "    "), decl(&m.ty, &m.name));
        }
        h.push_str("};\n");
    }
    h.push('\n');
    for c in &api.commands {
        let params: Vec<String> = c.params.iter().map(param_decl).collect();
        let _ = writeln!(h, "{}", prototype(&c.ret, &format!("(*PFN_{})", c.name), &params, "typedef "));
    }
    for c in &api.commands {
        let params: Vec<String> = c.params.iter().map(param_decl).collect();
        if plugin {
            let _ = write!(h, "\n{}{}", c_doc(&c.doc, ""), found_call(c, &params));
        } else {
            let _ = write!(h, "\n{}{}\n", c_doc(&c.doc, ""), prototype(&c.ret, &c.name, &params, "MIMI_API "));
        }
    }
    h
}

/// A plug-in's function, for C: the library an app links doesn't have it,
/// so the header gives the app the call under the function's own name,
/// found through `mimiGetInstanceProcAddr` of the instance it's called
/// for (its own, or its node's), which gives it once the instance enabled
/// the extension. An app that calls one often keeps the pointer instead
/// (its `PFN_`), as the wrappers do.
fn found_call(c: &Command, params: &[String]) -> String {
    let result = c.ret.as_ref().is_some_and(|r| r.base == "MimiResult" && r.consts.is_empty());
    assert!(result, "{}: a plug-in's function returns a MimiResult, which says it wasn't found", c.name);
    let by = |base: &str| c.params.iter().find(|p| p.ty.base == base && p.ty.consts.is_empty());
    let mut f = String::new();
    let _ = writeln!(f, "static inline MimiResult {}({}) {{", c.name, params.join(", "));
    f.push_str("    PFN_mimiVoidFunction mimiFound_ = 0;\n    MimiResult mimiResult_;\n");
    let instance = match (by("MimiInstance"), by("MimiNode")) {
        (Some(instance), _) => instance.name.clone(),
        (None, Some(node)) => {
            let _ = writeln!(
                f,
                "    MimiInstance mimiInstance_ = MIMI_NULL_HANDLE;\n    \
                 mimiResult_ = mimiGetNodeInstance({}, &mimiInstance_);\n    \
                 if (MIMI_FAILED(mimiResult_)) return mimiResult_;",
                node.name
            );
            "mimiInstance_".to_string()
        }
        (None, None) => panic!("{}: a plug-in's function takes an instance or a node, to be found by", c.name),
    };
    let args: Vec<&str> = c.params.iter().map(|p| p.name.as_str()).collect();
    let _ = writeln!(
        f,
        "    mimiResult_ = mimiGetInstanceProcAddr({instance}, \"{0}\", &mimiFound_);\n    \
         if (MIMI_FAILED(mimiResult_)) return mimiResult_;\n    \
         return ((PFN_{0})mimiFound_)({1});\n}}",
        c.name,
        args.join(", ")
    );
    f
}

// Rust, for plug-ins: the API as a client declares it.

/// A C type in Rust: `*const *const c_char`, `[c_char; SIZE]`.
fn rust_type(ty: &CType) -> String {
    let mut out = match ty.base.as_str() {
        "int32_t" => "i32",
        "uint32_t" => "u32",
        "int64_t" => "i64",
        "uint64_t" => "u64",
        "uint8_t" => "u8",
        "float" => "f32",
        "double" => "f64",
        "size_t" => "usize",
        "char" => "c_char",
        "void" => "c_void",
        other => other,
    }
    .to_string();
    for &c in &ty.consts {
        out = format!("*{} {out}", if c { "const" } else { "mut" });
    }
    match &ty.array {
        Some(len) => format!("[{out}; {len}]"),
        None => out,
    }
}

fn rust_doc(doc: &Doc, indent: &str) -> String {
    doc.lines.iter().fold(String::new(), |mut out, line| {
        let _ = writeln!(out, "{indent}///{}{line}", if line.is_empty() { "" } else { " " });
        out
    })
}

/// A field's or a parameter's name: `type` is a keyword.
fn rust_name(name: &str) -> String {
    if name == "type" { "r#type".into() } else { name.into() }
}

fn rust_signature(ret: &Option<CType>, params: &[Param]) -> String {
    let params: Vec<String> = params.iter().map(|p| format!("{}: {}", rust_name(&p.name), rust_type(&p.ty))).collect();
    let ret = ret.as_ref().map_or(String::new(), |r| format!(" -> {}", rust_type(r)));
    format!("unsafe extern \"C\" fn({}){ret}", params.join(", "))
}

/// mitsuami-sys's source: the core's API as a client of it declares it,
/// for plug-ins written in Rust. Types, constants and structs as the
/// header has them, and the functions as a table filled through the
/// lookup a plug-in is handed: a plug-in links none of them.
/// An API's types, constants and structs, the core's or an extension's,
/// as Rust declares them.
fn rust_items(api: &Api, r: &mut String) {
    for (name, base, doc) in &api.basetypes {
        let base = rust_type(&CType { base: base.clone(), consts: Vec::new(), array: None });
        let _ = writeln!(r, "{}pub type {name} = {base};\n", rust_doc(doc, ""));
    }
    for (name, ty, value, doc) in &api.constants {
        let ty = rust_type(&CType { base: ty.clone(), consts: Vec::new(), array: None });
        let _ = writeln!(r, "{}pub const {name}: {ty} = {value};", rust_doc(doc, ""));
    }
    for (name, _, doc) in &api.handles {
        let _ = writeln!(
            r,
            "\n{}#[repr(transparent)]\n#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]\n\
             pub struct {name}(pub u64);\n\n\
             impl {name} {{\n    /// `MIMI_NULL_HANDLE`.\n    pub const NULL: {name} = {name}(0);\n}}",
            rust_doc(doc, "")
        );
    }
    for (name, doc, values) in &api.enums {
        let _ = writeln!(r, "\n{}pub type {name} = i32;", rust_doc(doc, ""));
        for v in values {
            let _ = writeln!(r, "{}pub const {}: {name} = {};", rust_doc(&v.doc, ""), v.name, v.value);
        }
    }
    for (name, base, doc, bits) in &api.bitmasks {
        let _ = writeln!(r, "\n{}pub type {name} = {base};", rust_doc(doc, ""));
        for b in bits {
            let _ = writeln!(r, "{}pub const {}: {name} = {};", rust_doc(&b.doc, ""), b.name, b.value);
        }
    }
    for f in &api.funcpointers {
        let _ = writeln!(
            r,
            "\n{}pub type {} = Option<{}>;",
            rust_doc(&f.doc, ""),
            f.name,
            rust_signature(&f.ret, &f.params)
        );
    }
    for s in &api.structs {
        let _ = writeln!(r, "\n{}#[repr(C)]\n#[derive(Clone, Copy)]\npub struct {} {{", rust_doc(&s.doc, ""), s.name);
        for m in &s.members {
            let _ = writeln!(r, "{}    pub {}: {},", rust_doc(&m.doc, "    "), rust_name(&m.name), rust_type(&m.ty));
        }
        r.push_str("}\n");
        // Zero is every field's nothing (NULL, 0, no callback), and a
        // struct that has a type starts with it set.
        let set = s.type_value.as_ref().map_or(String::new(), |t| format!("r#type: {t}, "));
        let _ = writeln!(
            r,
            "\nimpl Default for {0} {{\n    fn default() -> {0} {{\n        \
             {0} {{ {set}..unsafe {{ core::mem::zeroed() }} }}\n    }}\n}}",
            s.name
        );
    }
}

/// An extension's declarations for Rust, a module of mitsuami-sys: its
/// types and constants, and its functions as a table an instance that
/// enabled it fills (`Functions::load`), for a plug-in that builds on it.
fn rust_extension(api: &Api, info: &ExtensionInfo) -> String {
    let mut r = String::new();
    let _ = writeln!(
        r,
        "//! The {0} extension to mitsuami's C API, declared for Rust: for a plug-in that\n\
         //! builds on it. {BANNER}\n\n\
         #![allow(unused_imports)]\n\n\
         use core::ffi::{{CStr, c_char, c_void}};\n\n\
         use crate::*;\n\n\
         /// The extension's name: what an instance enables it by.\n\
         pub const EXTENSION_NAME: &CStr = c\"{0}\";\n",
        info.name
    );
    for (ty, v) in &api.extends {
        let _ = writeln!(r, "{}pub const {}: {ty} = {};", rust_doc(&v.doc, ""), v.name, v.value);
    }
    rust_items(api, &mut r);
    let mut commands: Vec<&Command> = api.commands.iter().collect();
    commands.sort_by(|a, b| a.name.cmp(&b.name));
    r.push_str("\n/// The extension's functions, as an instance that enabled it has them.\n#[derive(Clone, Copy)]\npub struct Functions {\n");
    for c in &commands {
        let _ = writeln!(r, "{}    pub {}: {},", rust_doc(&c.doc, "    "), c.name, rust_signature(&c.ret, &c.params));
    }
    r.push_str(
        "}\n\nimpl Functions {\n    /// The extension's functions, from `instance`: what\n    \
         /// `mimiGetInstanceProcAddr` answered for the first it doesn't have (the instance\n    \
         /// didn't enable the extension, or the library hasn't it).\n    \
         pub fn load(instance: MimiInstance) -> core::result::Result<Functions, MimiResult> {\n        \
         let find = |name: &'static CStr| {\n            \
         let mut function: PFN_mimiVoidFunction = None;\n            \
         let result = unsafe { (api().mimiGetInstanceProcAddr)(instance, name.as_ptr(), &mut function) };\n            \
         function.ok_or(if result < 0 { result } else { MIMI_ERROR_FUNCTION_UNSUPPORTED })\n        };\n        \
         Ok(Functions {\n",
    );
    for c in &commands {
        let _ = writeln!(
            r,
            "            {0}: unsafe {{ core::mem::transmute::<unsafe extern \"C\" fn(), {1}>(find(c\"{0}\")?) }},",
            c.name,
            rust_signature(&c.ret, &c.params)
        );
    }
    r.push_str("        })\n    }\n}\n");
    r
}

fn rust_sys(api: &Api) -> String {
    let (major, minor, patch) = api.version;
    let mut r = String::new();
    let _ = writeln!(
        r,
        "//! mitsuami's C API, declared for Rust: for plug-ins, which call it through the table\n\
         //! [`Api`] that their `mimiExtensionMain` fills from what it's handed, and link none of\n\
         //! it. {BANNER}\n//!\n\
         //! A function the API added in a later minor than its major's first is an `Option` in\n\
         //! [`Api`]: `None` in a library of an older minor, so a plug-in built with newer\n\
         //! declarations still loads there. One states the minor it needs as it loads\n\
         //! ([`load_requiring`]); [`load`] needs the major's first.\n\n\
         #![allow(non_camel_case_types, non_snake_case, non_upper_case_globals)]\n\
         #![allow(clippy::identity_op, clippy::erasing_op, clippy::derivable_impls)]\n\n\
         use core::ffi::{{CStr, c_char, c_void}};\n\n\
         // What a plug-in is written with, by hand. Its `Error` and `Result` stay in it:\n\
         // the names are everyone's.\n\
         pub mod plugin;\n\
         pub use plugin::{{Extension, Function, api, c_string, listener_data, load, load_requiring, ok, say, text}};\n\n\
         // The extensions a library may have in it, each declared in a module of its own.\n\
         pub mod extensions;\n\n\
         /// The API these declarations are of.\n\
         pub const MIMI_CURRENT_API_VERSION: MimiVersion = ({major} << 48) | ({minor} << 32) | {patch};"
    );
    for later in 0..=minor {
        let _ = writeln!(
            r,
            "/// API {major}.{later}: what a plug-in that calls nothing newer needs.\n\
             pub const MIMI_API_VERSION_{major}_{later}: MimiVersion = ({major} << 48) | ({later} << 32);"
        );
    }
    r.push('\n');
    rust_items(api, &mut r);
    let mut commands: Vec<&Command> = api.commands.iter().collect();
    commands.sort_by(|a, b| a.name.cmp(&b.name));
    r.push_str(
        "\n/// Every function of the core, as a plug-in has them: looked up by name once, as it's\n\
         /// loaded. One that came after the major's first is an `Option`: `None` where the\n\
         /// library is of an older minor.\n#[derive(Clone, Copy)]\npub struct Api {\n",
    );
    for c in &commands {
        let signature = rust_signature(&c.ret, &c.params);
        let ty = if c.since.is_some() { format!("Option<{signature}>") } else { signature };
        let _ = writeln!(r, "{}    pub {}: {ty},", rust_doc(&c.doc, "    "), c.name);
    }
    r.push_str(
        "}\n\nimpl Api {\n    /// The core's functions, through the lookup `mimiExtensionMain` was handed\n    \
         /// (`MimiExtensionLoadInfo.pfnGetProcAddr`), in the library its `mimiGetApiVersion`\n    \
         /// says it is: [`from_lookup`](Api::from_lookup).\n    ///\n    /// # Safety\n    \
         /// `get` is a library's lookup.\n    \
         pub unsafe fn load(get: PFN_mimiGetProcAddr) -> core::result::Result<Api, &'static CStr> {\n        \
         Api::from_lookup(&unsafe { plugin::Lookup::asking(get) }?)\n    }\n\n    \
         /// The core's functions, through `lookup`. Those of the library's version are\n    \
         /// required: the name of one it doesn't have, if any. Those of a newer minor are\n    \
         /// `None` where it hasn't them.\n    \
         pub fn from_lookup(lookup: &plugin::Lookup) -> core::result::Result<Api, &'static CStr> {\n        \
         Ok(Api {\n",
    );
    for c in &commands {
        let signature = rust_signature(&c.ret, &c.params);
        match c.since {
            None => {
                let _ = writeln!(
                    r,
                    "            {0}: unsafe {{ core::mem::transmute::<unsafe extern \"C\" fn(), {signature}>(lookup.required(c\"{0}\")?) }},",
                    c.name
                );
            }
            Some((major, minor)) => {
                let _ = writeln!(
                    r,
                    "            {0}: lookup.optional(c\"{0}\", MIMI_API_VERSION_{major}_{minor})?.map(|f| unsafe {{ \
                     core::mem::transmute::<unsafe extern \"C\" fn(), {signature}>(f) }}),",
                    c.name
                );
            }
        }
    }
    r.push_str("        })\n    }\n}\n");
    r
}

/// `text`, Rust source, laid out by rustfmt as the repository's is.
fn rustfmt(dir: &Path, text: String) -> String {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mut child = Command::new("rustfmt")
        .args(["--edition", "2024", "--emit", "stdout", "--config", "max_width=120,use_small_heuristics=Max"])
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("rustfmt runs");
    child.stdin.take().expect("its input").write_all(text.as_bytes()).expect("rustfmt reads the source");
    let out = child.wait_with_output().expect("rustfmt runs");
    assert!(out.status.success(), "rustfmt fails on mitsuami-sys's source");
    String::from_utf8(out.stdout).expect("rustfmt writes UTF-8")
}

// The registry.

/// `src/defaults.rs`: each property's value before any set, from its
/// `@default`, for the getters to give when a node has none of its own.
/// A row per kind where it differs, then the rest's (kind 0); `None` is
/// the platform's own. Texts and strings start empty and colours are the
/// platform's, so they need no table.
fn defaults(api: &Api) -> String {
    let mut out = String::from(
        "//! Each property's value before any set, by its `@default`. Generated from the source by\n\
         //! tests/header.rs: don't edit.\n\nuse super::*;\n",
    );
    for (family, table, value, cast) in [
        ("MimiBoolProperty", "BOOLS", "MimiBool32", ""),
        ("MimiNumberProperty", "NUMBERS", "f64", "_f64"),
        ("MimiEnumProperty", "ENUMS", "i32", ""),
        ("MimiIndexProperty", "INDEXES", "i32", ""),
    ] {
        let values = &api.enums.iter().find(|e| e.0 == family).unwrap_or_else(|| panic!("no {family}")).2;
        let _ = writeln!(
            out,
            "\n/// `{family}`'s: the property, the kind it's for (0: the others), and the value.\n\
             pub(crate) static {table}: &[({family}, MimiNodeKind, Option<{value}>)] = &["
        );
        let some = |w: &str| if w == "platform" { "None".to_string() } else { format!("Some({w}{cast})") };
        for v in values {
            let tag = v.doc.tag("default").unwrap_or_else(|| panic!("{} has no @default", v.name));
            let mut words = tag.split_whitespace();
            let general = words.next().unwrap_or_else(|| panic!("{}: an empty @default", v.name));
            for word in words {
                let (kind, of) = word.split_once('=').unwrap_or_else(|| panic!("@default {tag}: not KIND=value"));
                let _ = writeln!(out, "    ({}, {kind}, {}),", v.name, some(of));
            }
            let _ = writeln!(out, "    ({}, 0, {}),", v.name, some(general));
        }
        out.push_str("];\n");
    }
    out
}

/// `src/commands.rs`: every core function by name, for
/// `mimiGetInstanceProcAddr`, and whether it needs an instance.
fn commands(api: &Api) -> String {
    let mut out = String::from(
        "//! Every core function, by name, for `mimiGetInstanceProcAddr`. Generated from the source by\n\
         //! tests/header.rs: don't edit.\n\nuse super::*;\nuse crate::extend::Function;\n\n\
         /// Each function, and whether it needs no instance (`@global`).\n\
         pub(crate) static COMMANDS: &[(bool, Function)] = &[\n",
    );
    let mut commands: Vec<&Command> = api.commands.iter().collect();
    commands.sort_by(|a, b| a.name.cmp(&b.name));
    for c in commands {
        let _ = writeln!(out, "    ({}, crate::function!({})),", c.global, c.name);
    }
    out.push_str("];\n");
    out
}

fn esc(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// A doc as one line, for a `comment`.
fn comment(doc: &Doc) -> String {
    let mut out = String::new();
    for line in &doc.lines {
        if line.is_empty() {
            out.push_str("\n\n");
        } else {
            if !out.is_empty() && !out.ends_with('\n') {
                out.push(' ');
            }
            out.push_str(line);
        }
    }
    esc(&out)
}

/// A type in the registry's markup: `const <type>char</type>* const*`.
/// A property value's `@default <value> [<KIND>=<value>…]`, as registry
/// attributes: `default`, its value before any set (`platform`: the
/// platform's own, so no set is redundant), and `defaults`, the kinds
/// where it differs. `""` is empty.
fn default_attrs(doc: &Doc) -> String {
    let Some(tag) = doc.tag("default") else { return String::new() };
    let mut words = tag.split_whitespace();
    let value = |w: &str| if w == "\"\"" { String::new() } else { esc(w) };
    let mut attrs = format!(" default=\"{}\"", value(words.next().unwrap_or_else(|| panic!("an empty @default"))));
    let kinds: Vec<String> = words
        .map(|w| {
            let (kind, v) = w.split_once('=').unwrap_or_else(|| panic!("@default {tag}: {w} isn't KIND=value"));
            assert!(kind.starts_with("MIMI_NODE_KIND_"), "@default {tag}: {kind} isn't a node kind");
            format!("{kind}={}", value(v))
        })
        .collect();
    if !kinds.is_empty() {
        let _ = write!(attrs, " defaults=\"{}\"", kinds.join(" "));
    }
    attrs
}

/// [`comment`] for an attribute's value, where XML reads a line break as a
/// space: its paragraphs' breaks kept as character references.
fn attribute_comment(doc: &Doc) -> String {
    comment(doc).replace('\n', "&#10;")
}

fn xml_type(ty: &CType) -> String {
    let mut out = if ty.consts.first() == Some(&true) { "const ".to_string() } else { String::new() };
    let _ = write!(out, "<type>{}</type>", ty.base);
    if !ty.consts.is_empty() {
        out.push('*');
        for &c in &ty.consts[1..] {
            out.push_str(if c { " const*" } else { "*" });
        }
    }
    out
}

fn xml_decl(ty: &CType, name: &str, array: Option<&str>) -> String {
    let mut ty = ty.clone();
    // An `array=` parameter: a pointer the header writes as an array.
    let array = match array {
        Some(size) => {
            ty.consts.pop();
            Some(size.to_string())
        }
        None => ty.array.take(),
    };
    let mut out = format!("{} <name>{name}</name>", xml_type(&ty));
    if let Some(len) = array {
        let len = if len.chars().all(|c| c.is_ascii_digit()) { len } else { format!("<enum>{len}</enum>") };
        let _ = write!(out, "[{len}]");
    }
    out
}

/// The header an event starts as, as OpenXR's registry gives its events'
/// `parentstruct`: `MimiEventDataNodeHeader` for an event about a node
/// (it starts with `node` and `nodeUserData`), `MimiEventDataBaseHeader`
/// for the others.
fn event_parent(s: &Struct) -> Option<&'static str> {
    if !s.name.starts_with("MimiEventData") || s.name == "MimiEventDataBaseHeader" {
        return None;
    }
    let names: Vec<(&str, &str)> = s.members.iter().map(|m| (m.name.as_str(), m.ty.base.as_str())).collect();
    let about_a_node = names.get(2..4) == Some(&[("node", "MimiNode"), ("nodeUserData", "void")][..]);
    let answers = names.get(2..5)
        == Some(&[("request", "MimiRequest"), ("userData", "void"), ("outcome", "MimiRequestOutcome")][..]);
    Some(if about_a_node && s.name != "MimiEventDataNodeHeader" {
        "MimiEventDataNodeHeader"
    } else if answers && s.name != "MimiEventDataRequestHeader" {
        "MimiEventDataRequestHeader"
    } else {
        "MimiEventDataBaseHeader"
    })
}

fn registry(api: &Api, reservations: &Reservations) -> String {
    let mut x = String::new();
    x.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<registry>\n");
    let _ = writeln!(
        x,
        "    <comment>mitsuami's C API registry, laid out as OpenXR's xr.xml. {BANNER} A command \
         with thread=\"any\" may be called from any thread; the others only on the instance's. \
         Every MimiResult a command can return is in its successcodes or errorcodes. A property \
         says the node kinds that take it in kinds, and a node event the kinds that send it by \
         themselves, and in enabledby the properties or commands that turn it on for any node that \
         takes them (all: every kind). A node kind says the command that makes it in create, and \
         the text property its create info's text sets in text. An enum property says the enum its \
         values are in enum, and a member of a struct with a mask the bit of it that applies the \
         member in mask. A command's node parameter that only one create call makes says that call \
         and its output in made (mimiCreateTextAreaROP.column), as does an event about a node \
         only the nodes that call makes send, and a command that makes a \
         request the structure type of the event that answers it in answer. A string with \
         path=\"true\" (a parameter, a member, or the value a text property takes) is a path in \
         the platform's own encoding, not necessarily UTF-8: on Unix its bytes, on Windows \
         WTF-8. A create call's node output made as another output's child says that output in \
         parent; a create info's node that the call moves into an output says the output in \
         reparents; a setter's value that's a property of a node its create call made, which the \
         user may change after, says the output and the property in mirrors \
         (area.MIMI_TEXT_PROPERTY_TEXT), or, for a node the app gave the create call, its \
         create info's member and the property (createInfo.field.MIMI_TEXT_PROPERTY_ERROR). \
         A getter says the setter whose value it reads back in gets. A two-call's count \
         output says the buffer it counts in count. A property value says its value before any set in \
         default, as does a member of a struct with a mask (a length as UNIT,value, the unit \
         alone for MIMI_LENGTH_UNIT_AUTO; edges as one length, every side's; a grid \
         placement as start,span; an array of tracks, \"\", as none). An event's member that \
         carries a property's new value, as the user changed it, says the property in \
         reports. A struct's menu items say in target the MimiMenuTarget their choices come \
         with. A setter's parameter says in default the value before any set. A \
         MimiMenuTarget says in kinds the node kinds mimiSetMenu sets it on (empty: none; \
         those menus are set by calls of their own).</comment>"
    );
    x.push_str("    <tags>\n");
    for (tag, author, contact) in &reservations.tags {
        let _ = writeln!(x, "        <tag name=\"{tag}\" author=\"{}\" contact=\"{}\"/>", esc(author), esc(contact));
    }
    x.push_str("    </tags>\n");
    x.push_str("    <types>\n");
    x.push_str("        <type name=\"stddef\" category=\"include\">#include &lt;stddef.h&gt;</type>\n");
    x.push_str("        <type name=\"stdint\" category=\"include\">#include &lt;stdint.h&gt;</type>\n");
    for base in ["int32_t", "uint8_t", "uint32_t", "int64_t", "uint64_t"] {
        let _ = writeln!(x, "        <type requires=\"stdint\" name=\"{base}\"/>");
    }
    x.push_str("        <type requires=\"stddef\" name=\"size_t\"/>\n");
    for base in ["char", "float", "double", "void"] {
        let _ = writeln!(x, "        <type name=\"{base}\"/>");
    }
    let (major, minor, patch) = api.version;
    let defines = [
        (
            "MIMI_MAKE_VERSION",
            "#define <name>MIMI_MAKE_VERSION</name>(major, minor, patch) ((((uint64_t)(major) &amp; 0xffffULL) &lt;&lt; 48) | (((uint64_t)(minor) &amp; 0xffffULL) &lt;&lt; 32) | ((uint64_t)(patch) &amp; 0xffffffffULL))".to_string(),
        ),
        (
            "MIMI_VERSION_MAJOR",
            "#define <name>MIMI_VERSION_MAJOR</name>(version) ((uint16_t)(((uint64_t)(version) &gt;&gt; 48) &amp; 0xffffULL))".to_string(),
        ),
        (
            "MIMI_VERSION_MINOR",
            "#define <name>MIMI_VERSION_MINOR</name>(version) ((uint16_t)(((uint64_t)(version) &gt;&gt; 32) &amp; 0xffffULL))".to_string(),
        ),
        (
            "MIMI_VERSION_PATCH",
            "#define <name>MIMI_VERSION_PATCH</name>(version) ((uint32_t)((uint64_t)(version) &amp; 0xffffffffULL))".to_string(),
        ),
        (
            "MIMI_CURRENT_API_VERSION",
            format!("#define <name>MIMI_CURRENT_API_VERSION</name> <type>MIMI_MAKE_VERSION</type>({major}, {minor}, {patch})"),
        ),
        ("MIMI_SUCCEEDED", "#define <name>MIMI_SUCCEEDED</name>(result) ((result) &gt;= 0)".to_string()),
        ("MIMI_FAILED", "#define <name>MIMI_FAILED</name>(result) ((result) &lt; 0)".to_string()),
        ("MIMI_UNQUALIFIED_SUCCESS", "#define <name>MIMI_UNQUALIFIED_SUCCESS</name>(result) ((result) == 0)".to_string()),
        (
            "MIMI_DEFINE_HANDLE",
            "#if defined(__LP64__) || defined(_WIN64) || (defined(__x86_64__) &amp;&amp; !defined(__ILP32__)) || defined(_M_X64) || defined(__ia64) || defined(_M_IA64) || defined(__aarch64__) || defined(_M_ARM64) || defined(__powerpc64__)\n#define <name>MIMI_DEFINE_HANDLE</name>(object) typedef struct object##_T *object;\n#else\n#define MIMI_DEFINE_HANDLE(object) typedef uint64_t object;\n#endif".to_string(),
        ),
        ("MIMI_NULL_HANDLE", "#define <name>MIMI_NULL_HANDLE</name> 0".to_string()),
    ];
    for (_, text) in &defines {
        let _ = writeln!(x, "        <type category=\"define\">{text}</type>");
    }
    for later in 0..=minor {
        let _ = writeln!(
            x,
            "        <type category=\"define\">#define <name>MIMI_API_VERSION_{major}_{later}</name> \
             <type>MIMI_MAKE_VERSION</type>({major}, {later}, 0)</type>"
        );
    }
    api_types(api, &mut x);
    x.push_str("    </types>\n");

    api_enums_and_commands(api, &mut x);
    helpers_xml(&mut x);

    // A feature per minor version, as Vulkan's and OpenXR's are: its
    // major's first has the types and the functions of no `@since`, each
    // later one what it added.
    let _ = writeln!(x, "    <feature api=\"mimi\" name=\"MIMI_VERSION_{major}_0\" number=\"{major}.0\">");
    x.push_str("        <require>\n");
    for (name, _) in &defines {
        let _ = writeln!(x, "            <type name=\"{name}\"/>");
    }
    let _ = writeln!(x, "            <type name=\"MIMI_API_VERSION_{major}_0\"/>");
    let types = api
        .basetypes
        .iter()
        .map(|b| &b.0)
        .chain(api.bitmasks.iter().map(|b| &b.0))
        .chain(api.handles.iter().map(|h| &h.0))
        .chain(api.enums.iter().map(|e| &e.0))
        .chain(api.funcpointers.iter().map(|f| &f.name))
        .chain(api.structs.iter().map(|s| &s.name));
    for name in types {
        let _ = writeln!(x, "            <type name=\"{name}\"/>");
    }
    for (name, _, _, _) in &api.constants {
        let _ = writeln!(x, "            <enum name=\"{name}\"/>");
    }
    for c in api.commands.iter().filter(|c| c.since.is_none()) {
        let _ = writeln!(x, "            <command name=\"{}\"/>", c.name);
    }
    x.push_str("        </require>\n    </feature>\n");
    for later in 1..=minor {
        let _ =
            writeln!(x, "    <feature api=\"mimi\" name=\"MIMI_VERSION_{major}_{later}\" number=\"{major}.{later}\">");
        x.push_str("        <require>\n");
        let _ = writeln!(x, "            <type name=\"MIMI_API_VERSION_{major}_{later}\"/>");
        for c in api.commands.iter().filter(|c| c.since == Some((major, later))) {
            let _ = writeln!(x, "            <command name=\"{}\"/>", c.name);
        }
        x.push_str("        </require>\n    </feature>\n");
    }
    // Reserved numbers; what each extension adds is in its own registry
    // fragment, generated from its source.
    x.push_str("    <extensions>\n");
    for (name, number) in &reservations.extensions {
        let first = EXTENSION_BASE + (number - 1) * 1000;
        let _ = writeln!(
            x,
            "        <extension name=\"{name}\" number=\"{number}\" comment=\"values {first} to {}\"/>",
            first + 999
        );
    }
    x.push_str("    </extensions>\n</registry>\n");
    x
}

/// The `<type>`s an API declares, in a registry's `<types>`.
fn api_types(api: &Api, x: &mut String) {
    for (name, base, doc) in &api.basetypes {
        let _ = writeln!(
            x,
            "        <type category=\"basetype\">typedef <type>{base}</type> <name>{name}</name>;<comment>{}</comment></type>",
            comment(doc)
        );
    }
    for (name, base, doc, _) in &api.bitmasks {
        let _ = writeln!(
            x,
            "        <type category=\"bitmask\" bitvalues=\"{}\">typedef <type>{base}</type> <name>{name}</name>;<comment>{}</comment></type>",
            bits_name(name),
            comment(doc)
        );
    }
    for (name, parent, doc) in &api.handles {
        let parent = parent.as_ref().map_or(String::new(), |p| format!(" parent=\"{p}\""));
        let _ = writeln!(
            x,
            "        <type category=\"handle\"{parent}><type>MIMI_DEFINE_HANDLE</type>(<name>{name}</name>)<comment>{}</comment></type>",
            comment(doc)
        );
    }
    for (name, _, _) in &api.enums {
        let _ = writeln!(x, "        <type name=\"{name}\" category=\"enum\"/>");
    }
    for f in &api.funcpointers {
        let ret = f.ret.as_ref().map_or("<type>void</type>".to_string(), xml_type);
        let params: Vec<String> = f.params.iter().map(|p| xml_decl(&p.ty, &p.name, p.array.as_deref())).collect();
        let _ = writeln!(
            x,
            "        <type category=\"funcpointer\">typedef {ret} (*<name>{}</name>)({});<comment>{}</comment></type>",
            f.name,
            params.join(", "),
            comment(&f.doc)
        );
    }
    for s in struct_order(api) {
        let mut attrs = format!("category=\"struct\" name=\"{}\"", s.name);
        if s.name.starts_with("MimiEventData") || s.doc.tag("returnedonly").is_some() {
            attrs.push_str(" returnedonly=\"true\"");
        }
        let extends: Vec<&str> = s.doc.tags("extends").collect();
        if !extends.is_empty() {
            let _ = write!(attrs, " structextends=\"{}\"", extends.join(","));
        }
        if let Some(parent) = event_parent(s) {
            let _ = write!(attrs, " parentstruct=\"{parent}\"");
        }
        if let Some(made) = s.doc.tag("made") {
            let _ = write!(attrs, " made=\"{made}\"");
        }
        attrs.push_str(&extra(&s.name));
        let _ = writeln!(x, "        <type {attrs}>");
        if !s.doc.lines.is_empty() {
            let _ = writeln!(x, "            <comment>{}</comment>", comment(&s.doc));
        }
        for m in &s.members {
            let mut attrs = String::new();
            if m.name == "type"
                && let Some(value) = &s.type_value
            {
                let _ = write!(attrs, " values=\"{value}\"");
            }
            if m.optional {
                attrs.push_str(" optional=\"true\"");
            }
            if let Some(len) = &m.len {
                let _ = write!(attrs, " len=\"{len}\"");
            } else if is_string(&m.ty) {
                attrs.push_str(" len=\"null-terminated\"");
            }
            if let Some(mask) = &m.mask {
                let _ = write!(attrs, " mask=\"{mask}\"");
            }
            if let Some(output) = &m.reparents {
                let _ = write!(attrs, " reparents=\"{output}\"");
            }
            if let Some(property) = &m.reports {
                let _ = write!(attrs, " reports=\"{property}\"");
            }
            if let Some(target) = &m.target {
                let _ = write!(attrs, " target=\"{target}\"");
            }
            if m.mask.is_some() {
                attrs.push_str(&default_attrs(&m.doc));
            }
            if m.path {
                attrs.push_str(" path=\"true\"");
            }
            let note =
                if m.doc.lines.is_empty() { String::new() } else { format!("<comment>{}</comment>", comment(&m.doc)) };
            let _ = writeln!(x, "            <member{attrs}>{}{note}</member>", xml_decl(&m.ty, &m.name, None));
        }
        x.push_str("        </type>\n");
    }
}

/// The `<enums>` and `<commands>` an API declares.
fn api_enums_and_commands(api: &Api, x: &mut String) {
    x.push_str("    <enums name=\"API Constants\" comment=\"Constants that aren't an enum's\">\n");
    for (name, ty, value, doc) in &api.constants {
        let _ = writeln!(
            x,
            "        <enum value=\"{value}\" name=\"{name}\" type=\"{ty}\" comment=\"{}\"/>",
            attribute_comment(doc)
        );
    }
    x.push_str("    </enums>\n");
    for (name, doc, values) in &api.enums {
        let _ = writeln!(x, "    <enums name=\"{name}\" type=\"enum\" comment=\"{}\">", attribute_comment(doc));
        for v in values {
            let _ = writeln!(
                x,
                "        <enum value=\"{}\" name=\"{}\"{}{}{} comment=\"{}\"/>",
                v.value,
                v.name,
                if v.doc.tag("path").is_some() { " path=\"true\"" } else { "" },
                default_attrs(&v.doc),
                extra(&v.name),
                attribute_comment(&v.doc)
            );
        }
        x.push_str("    </enums>\n");
    }
    for (name, _, _, bits) in &api.bitmasks {
        let _ = writeln!(x, "    <enums name=\"{}\" type=\"bitmask\">", bits_name(name));
        for b in bits {
            let _ = writeln!(
                x,
                "        <enum value=\"{}\" name=\"{}\" comment=\"{}\"/>",
                b.value,
                b.name,
                attribute_comment(&b.doc)
            );
        }
        x.push_str("    </enums>\n");
    }

    x.push_str("    <commands>\n");
    for c in &api.commands {
        let mut attrs = String::new();
        if !c.successes.is_empty() {
            let _ = write!(attrs, " successcodes=\"{}\"", c.successes.join(","));
        }
        if !c.errors.is_empty() {
            let _ = write!(attrs, " errorcodes=\"{}\"", c.errors.join(","));
        }
        if c.any_thread {
            attrs.push_str(" thread=\"any\"");
        }
        if let Some(answer) = c.doc.tag("answer") {
            let _ = write!(attrs, " answer=\"{answer}\"");
        }
        if let Some(gets) = c.doc.tag("gets") {
            let _ = write!(attrs, " gets=\"{gets}\"");
        }
        let _ = writeln!(x, "        <command{attrs}>");
        let ret = c.ret.as_ref().map_or("<type>void</type>".to_string(), xml_type);
        let _ = writeln!(x, "            <proto>{ret} <name>{}</name></proto>", c.name);
        for p in &c.params {
            let mut attrs = String::new();
            if p.optional {
                attrs.push_str(" optional=\"true\"");
            }
            if let Some(len) = &p.len {
                let _ = write!(attrs, " len=\"{len}\"");
            } else if is_string(&p.ty) {
                attrs.push_str(" len=\"null-terminated\"");
            }
            if let Some(made) = &p.made {
                let _ = write!(attrs, " made=\"{made}\"");
            }
            if p.path {
                attrs.push_str(" path=\"true\"");
            }
            if let Some(kinds) = &p.kinds {
                let _ = write!(attrs, " kinds=\"{kinds}\"");
            }
            attrs.push_str(&extra(&format!("{}.{}", c.name, p.name)));
            if let Some(kind) = &p.kind {
                let _ = write!(attrs, " kind=\"{kind}\"");
            }
            if let Some(parent) = &p.parent {
                let _ = write!(attrs, " parent=\"{parent}\"");
            }
            if let Some(mirrors) = &p.mirrors {
                let _ = write!(attrs, " mirrors=\"{mirrors}\"");
            }
            if let Some(buffer) = counted(c, p) {
                let _ = write!(attrs, " count=\"{buffer}\"");
            }
            if let Some(default) = &p.default {
                let _ = write!(attrs, " default=\"{}\"", esc(default));
            }
            let _ = writeln!(x, "            <param{attrs}>{}</param>", xml_decl(&p.ty, &p.name, p.array.as_deref()));
        }
        if !c.doc.lines.is_empty() {
            let _ = writeln!(x, "            <comment>{}</comment>", comment(&c.doc));
        }
        x.push_str("        </command>\n");
    }
    x.push_str("    </commands>\n");
}

/// An extension's registry fragment, laid out as an `xr.xml` extension:
/// its types, enums and commands, and an `<extension>` that requires them
/// and the core enums' values it adds. Bindings merge it with `mimi.xml`.
fn extension_registry(api: &Api, info: &ExtensionInfo) -> String {
    let mut x = String::new();
    x.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<registry>\n");
    let _ = writeln!(
        x,
        "    <comment>The {} extension to mitsuami's C API: a fragment to merge with mimi.xml. {BANNER}</comment>",
        info.name
    );
    x.push_str("    <types>\n");
    api_types(api, &mut x);
    x.push_str("    </types>\n");
    api_enums_and_commands(api, &mut x);
    let requires =
        if info.requires.is_empty() { String::new() } else { format!(" requires=\"{}\"", info.requires.join(",")) };
    let _ = writeln!(x, "    <extensions>");
    let _ = writeln!(
        x,
        "        <extension name=\"{}\" number=\"{}\" type=\"instance\" supported=\"mimi\"{requires}>",
        info.name, info.number
    );
    x.push_str("            <require>\n");
    let _ = writeln!(x, "                <enum value=\"{}\" name=\"{}_SPEC_VERSION\"/>", info.version, info.name);
    let _ = writeln!(
        x,
        "                <enum value=\"&quot;{}&quot;\" name=\"{}_EXTENSION_NAME\"/>",
        info.name,
        info.name.to_uppercase()
    );
    for (ty, v) in &api.extends {
        let _ = writeln!(x, "                <enum value=\"{}\" extends=\"{ty}\" name=\"{}\"/>", v.value, v.name);
    }
    let types = api
        .basetypes
        .iter()
        .map(|b| &b.0)
        .chain(api.bitmasks.iter().map(|b| &b.0))
        .chain(api.handles.iter().map(|h| &h.0))
        .chain(api.enums.iter().map(|e| &e.0))
        .chain(api.funcpointers.iter().map(|f| &f.name))
        .chain(api.structs.iter().map(|s| &s.name));
    for name in types {
        let _ = writeln!(x, "                <type name=\"{name}\"/>");
    }
    for (name, _, _, _) in &api.constants {
        let _ = writeln!(x, "                <enum name=\"{name}\"/>");
    }
    for c in &api.commands {
        let _ = writeln!(x, "                <command name=\"{}\"/>", c.name);
    }
    x.push_str("            </require>\n        </extension>\n    </extensions>\n</registry>\n");
    x
}

/// `MimiInstanceCreateFlags`' bits: `MimiInstanceCreateFlagBits`. An
/// extension's vendor tag stays last, as Vulkan's do:
/// `MimiEditorCreateFlagsBTV`' are `MimiEditorCreateFlagBitsBTV`.
fn bits_name(flags: &str) -> String {
    let tag_len = flags.chars().rev().take_while(char::is_ascii_uppercase).count();
    let (stem, tag) = flags.split_at(flags.len() - tag_len);
    // A tag is two capitals or more; one is the end of a word.
    let (stem, tag) = if tag.len() >= 2 { (stem, tag) } else { (flags, "") };
    let base = stem.strip_suffix("Flags").unwrap_or_else(|| panic!("{flags} doesn't end in Flags or Flags<tag>"));
    format!("{base}FlagBits{tag}")
}

// Checks.

/// cbindgen's own header from the same source: each struct's members,
/// each function's prototype, each function pointer's and base type's
/// typedef and each constant's value must match the model's, as C reads
/// them. Of a crate of several extensions (`whole` false), cbindgen's
/// functions the model hasn't are the other files'.
fn oracle(dir: &Path, api: &Api, crate_api: impl FnOnce() -> Api, whole: bool) {
    let theirs = cbindgen_header(dir, crate_api);
    let norm = |s: &str| -> String {
        let s = s.replace("struct ", "");
        let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
        s.replace(" *", "*").replace("* ", "*").replace("( ", "(").replace(" )", ")")
    };

    let mut mismatches = Vec::new();
    for s in &api.structs {
        let start = format!("typedef struct {} {{", s.name);
        let Some(at) = theirs.find(&start) else {
            mismatches.push(format!("cbindgen has no struct {}", s.name));
            continue;
        };
        let body_end = theirs[at..].find(&format!("}} {};", s.name)).unwrap() + at;
        let fields: Vec<String> =
            theirs[at + start.len()..body_end].split(';').map(norm).filter(|f| !f.is_empty()).collect();
        let ours: Vec<String> = s.members.iter().map(|m| norm(&decl(&m.ty, &m.name))).collect();
        if fields != ours {
            mismatches.push(format!("{}: cbindgen {fields:?}, ours {ours:?}", s.name));
        }
    }
    // Constants are `#define`s: their values are compared as numbers, as
    // the header writes them cast (`((uint32_t)128)`) and cbindgen doesn't.
    let defines: HashMap<&str, &str> = theirs
        .lines()
        .filter_map(|l| l.trim().strip_prefix("#define "))
        .filter_map(|l| l.split_once(' '))
        .map(|(name, value)| (name, value.trim()))
        .collect();
    let number = |v: &str| -> Option<i128> {
        let v = v.trim().trim_start_matches('(').trim_end_matches(')').trim();
        let v = v.trim_end_matches(['u', 'U', 'l', 'L']);
        let (negative, v) = v.strip_prefix('-').map_or((false, v), |v| (true, v));
        let n = match v.strip_prefix("0x").or_else(|| v.strip_prefix("0X")) {
            Some(hex) => i128::from_str_radix(hex, 16).ok()?,
            None => v.parse().ok()?,
        };
        Some(if negative { -n } else { n })
    };
    let bits = api.bitmasks.iter().flat_map(|(_, _, _, bits)| bits.iter().map(|b| (&b.name, &b.value)));
    let constants = api.constants.iter().map(|(name, _, value, _)| (name, value));
    for (name, ours) in constants.chain(bits) {
        match defines.get(name.as_str()) {
            Some(value) if *value == ours || number(value).is_some_and(|n| number(ours) == Some(n)) => {}
            Some(value) => mismatches.push(format!("{name}: cbindgen `{value}`, ours `{ours}`")),
            None => mismatches.push(format!("cbindgen has no constant {name}")),
        }
    }
    // Prototypes end in `;`; preprocessor lines don't, so they go first.
    let code: String = theirs.lines().filter(|l| !l.trim_start().starts_with('#')).collect::<Vec<_>>().join("\n");
    let flat = code.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut functions: HashMap<String, String> = HashMap::new();
    let mut typedefs: HashMap<String, String> = HashMap::new();
    for proto in flat.split(';') {
        let proto = proto.trim();
        if let Some(rest) = proto.strip_prefix("typedef ") {
            // A function pointer's `(*PFN_x)(…)`, or a type's last word.
            let name = match rest.split_once("(*") {
                Some((_, after)) => after.split(')').next().unwrap_or_default(),
                None => rest.split_whitespace().last().unwrap_or_default(),
            };
            typedefs.insert(name.to_string(), norm(proto));
        } else if let Some(open) = proto.find('(')
            && let Some(name) = proto[..open].split_whitespace().last()
            && name.starts_with("mimi")
        {
            functions.insert(name.to_string(), norm(proto));
        }
    }
    let mut typedef = |name: &str, ours: String| match typedefs.get(name) {
        Some(theirs) if *theirs == ours => {}
        Some(theirs) => mismatches.push(format!("{name}: cbindgen `{theirs}`, ours `{ours}`")),
        None => mismatches.push(format!("cbindgen has no typedef {name}")),
    };
    for (name, base, _) in &api.basetypes {
        typedef(name, norm(&format!("typedef {base} {name}")));
    }
    for (name, base, _, _) in &api.bitmasks {
        typedef(name, norm(&format!("typedef {base} {name}")));
    }
    for f in &api.funcpointers {
        let params: Vec<String> = f.params.iter().map(|p| decl(&p.ty, &p.name)).collect();
        let ours = norm(&prototype(&f.ret, &format!("(*{})", f.name), &params, "typedef "));
        typedef(&f.name, ours.trim_end_matches(';').to_string());
    }
    for c in &api.commands {
        let params: Vec<String> = c.params.iter().map(|p| decl(&p.ty, &p.name)).collect();
        let ours = norm(&prototype(&c.ret, &c.name, &params, ""));
        let ours = ours.trim_end_matches(';').to_string();
        match functions.remove(&c.name) {
            Some(theirs) if theirs == ours => {}
            Some(theirs) => mismatches.push(format!("{}: cbindgen `{theirs}`, ours `{ours}`", c.name)),
            None => mismatches.push(format!("cbindgen has no function {}", c.name)),
        }
    }
    // cbindgen sees the whole crate: of a crate of several extensions, the
    // other files' functions are theirs.
    if whole {
        mismatches.extend(functions.keys().map(|name| format!("{name} is cbindgen's and not the model's")));
    }
    assert!(mismatches.is_empty(), "the model and cbindgen disagree:\n{}", mismatches.join("\n"));
}

/// cbindgen's header of the crate in `dir`, every item of `crate_api`
/// (the model of all its files) exported. Made once per crate: an
/// extension crate's files are each checked against the same header.
fn cbindgen_header(dir: &Path, crate_api: impl FnOnce() -> Api) -> String {
    thread_local! {
        static MADE: std::cell::RefCell<HashMap<PathBuf, String>> = Default::default();
    }
    if let Some(header) = MADE.with(|m| m.borrow().get(dir).cloned()) {
        return header;
    }
    let api = crate_api();
    let mut exclude: Vec<String> = api.handles.iter().map(|h| h.0.clone()).collect();
    for (name, _, values) in &api.enums {
        exclude.push(name.clone());
        exclude.extend(values.iter().map(|v| v.name.clone()));
    }
    let mut config = cbindgen::Config {
        language: cbindgen::Language::C,
        no_includes: true,
        usize_is_size_t: true,
        documentation: false,
        ..Default::default()
    };
    config.parse.parse_deps = false;
    config.export.exclude = exclude;
    config.export.include = (api.structs.iter().map(|s| &s.name))
        .chain(api.funcpointers.iter().map(|f| &f.name))
        .chain(api.basetypes.iter().map(|b| &b.0))
        .chain(api.bitmasks.iter().map(|b| &b.0))
        .cloned()
        .collect();
    let mut out = Vec::new();
    cbindgen::Builder::new()
        .with_config(config)
        .with_crate(dir)
        .generate()
        .expect("cbindgen generates a header")
        .write(&mut out);
    let header = String::from_utf8(out).unwrap();
    MADE.with(|m| m.borrow_mut().insert(dir.to_path_buf(), header.clone()));
    header
}

/// The headers (each a file name in `mitsuami/` and its text) compile as
/// C and C++, warnings as errors, where the compilers are installed: a
/// program includes `include` and runs `main_body`.
fn compile(headers: &[(&str, &str)], include: &str, main_body: &str) {
    // Made new, never one that was there: another user's directory, or a
    // link, at the name would get the files, so a name that's taken is
    // passed over for the next.
    let base = std::env::temp_dir().join(format!("mitsuami-header-{}-{include}", std::process::id()));
    let dir = (0..1000)
        .map(|n| base.with_file_name(format!("{}-{n}", base.file_name().unwrap().to_string_lossy())))
        .find(|dir| std::fs::create_dir(dir).is_ok())
        .unwrap_or_else(|| {
            panic!("no folder could be made in {} to compile the header in", std::env::temp_dir().display())
        });
    std::fs::create_dir(dir.join("mitsuami")).unwrap();
    for (name, text) in headers {
        std::fs::write(dir.join("mitsuami").join(name), text).unwrap();
    }
    let source = format!("#include <mitsuami/{include}>\nint main(void) {{ {main_body} }}\n");
    std::fs::write(dir.join("check.c"), &source).unwrap();
    std::fs::write(dir.join("check.cpp"), &source).unwrap();
    check_syntax(&dir, &["."], "check.c");
    check_syntax(&dir, &["."], "check.cpp");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The clang-format the headers are laid out with. Each release lays code
/// out a little differently, so it's this one, which CI's formatting check
/// pins too.
pub const CLANG_FORMAT_VERSION: &str = "23.1.5";

const NO_CLANG_FORMAT: &str = "clang-format 23.1.5 isn't installed, so the header can't be laid out \
     (`pipx install clang-format==23.1.5`, or CLANG_FORMAT naming it)";

/// A file to write: final, or a header that would be clang-format's but
/// isn't, as the right clang-format isn't installed.
enum Text {
    Final(String),
    Unformatted(String),
}

impl Text {
    /// What it says, laid out or not: either compiles the same.
    fn text(&self) -> &str {
        match self {
            Text::Final(text) | Text::Unformatted(text) => text,
        }
    }
}

/// `text`, the header `name`, laid out by clang-format in Google's style,
/// as people read it and as the C and C++ written by hand are (the style is
/// given, so a library's own `.clang-format` doesn't change it): with
/// [`CLANG_FORMAT_VERSION`], `CLANG_FORMAT` or `clang-format` on PATH.
fn laid_out(name: &str, text: String) -> Text {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let program = std::env::var_os("CLANG_FORMAT").unwrap_or_else(|| "clang-format".into());
    let version = Command::new(&program).arg("--version").output();
    let right = version.is_ok_and(|v| {
        String::from_utf8_lossy(&v.stdout).contains(&format!("clang-format version {CLANG_FORMAT_VERSION}"))
    });
    if !right {
        return Text::Unformatted(text);
    }
    let mut child = Command::new(&program)
        .args(["--style=Google", &format!("--assume-filename={name}")])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("clang-format runs");
    child.stdin.take().expect("its input").write_all(text.as_bytes()).expect("clang-format reads the header");
    let out = child.wait_with_output().expect("clang-format runs");
    assert!(out.status.success(), "clang-format fails on {name}");
    Text::Final(String::from_utf8(out.stdout).expect("clang-format writes UTF-8"))
}

/// Checks that `file` (in `dir`, a `.c` or `.cpp`) compiles with each of
/// `includes` on the include path (an extension's example takes its own
/// headers' folder and mitsuami-ffi's `include`), at every standard the
/// API supports, warnings as errors.
/// Where the compiler isn't installed, it says so and passes.
///
/// On Windows that's MSVC's `cl`, found where Visual Studio installed it
/// (a developer prompt isn't needed): C in its default mode, C11 and C17,
/// and C++17. Its C has no C99 mode. Elsewhere it's `cc` (C99, C11) and
/// `c++` (C++17), which are GCC or Clang.
pub fn check_syntax(dir: &Path, includes: &[&str], file: &str) {
    let cxx = file.ends_with(".cpp");
    for (name, command, std) in compilers(cxx) {
        let Some(mut command) = command else {
            return println!("{name} isn't installed: {file} isn't compiled with it");
        };
        let status = command
            .current_dir(dir)
            .args(includes.iter().map(|include| format!("-I{include}")))
            .args(std)
            .arg(file)
            .status();
        match status {
            Ok(status) => assert!(status.success(), "{file} doesn't compile with {name} {std:?}"),
            Err(_) => return println!("{name} isn't installed: {file} isn't compiled with it"),
        }
    }
}

/// Checks that clang-tidy finds nothing in `file` (in `dir`), with each of
/// `includes` on the include path, at `std` (`-std=c11`, say), as the
/// `.clang-tidy` nearest the file configures it: mitsuami's has the
/// analyzer and the compiler's warnings, each finding an error. Where
/// clang-tidy isn't installed, it says so and passes.
pub fn check_tidy(dir: &Path, includes: &[&str], file: &str, std: &str) {
    let status = std::process::Command::new("clang-tidy")
        .current_dir(dir)
        .args(["--quiet", file, "--", std])
        .args(includes.iter().map(|include| format!("-I{include}")))
        .status();
    match status {
        Ok(status) => assert!(status.success(), "clang-tidy finds something in {file} ({std})"),
        Err(_) => println!("clang-tidy isn't installed: {file} isn't linted"),
    }
}

/// Each run of [`check_syntax`]: the compiler's name, its command (None
/// when it isn't installed) and the standard's flags.
fn compilers(cxx: bool) -> Vec<(&'static str, Option<std::process::Command>, &'static [&'static str])> {
    #[cfg(windows)]
    {
        let cl = || {
            cc::windows_registry::find(std::env::consts::ARCH, "cl.exe").map(|mut cl| {
                // /Zs checks syntax only; /utf-8 reads the header as what it is.
                cl.args(["/nologo", "/Zs", "/W4", "/WX", "/utf-8"]);
                cl
            })
        };
        if cxx {
            vec![("cl", cl(), &["/std:c++17", "/permissive-", "/Zc:__cplusplus"])]
        } else {
            vec![("cl", cl(), &[]), ("cl", cl(), &["/std:c11"]), ("cl", cl(), &["/std:c17"])]
        }
    }
    #[cfg(not(windows))]
    {
        let gnu = |name: &str| {
            let mut command = std::process::Command::new(name);
            command.args(["-fsyntax-only", "-Wall", "-Wextra", "-pedantic", "-Werror"]);
            Some(command)
        };
        if cxx {
            vec![("c++", gnu("c++"), &["-std=c++17"])]
        } else {
            vec![("cc", gnu("cc"), &["-std=c99"]), ("cc", gnu("cc"), &["-std=c11"])]
        }
    }
}
