//! The API grows only as `DESIGN.md` §15 allows: the core's registry and
//! the platform extensions' fragments, as the source makes them now, break
//! nothing their baselines (`registry/baseline/`) promised. Before 1.0 a
//! baseline is a snapshot, and a break is accepted on purpose with
//! `MITSUAMI_ACCEPT_ABI_BREAK=1`, which writes the registries as they are
//! over their baselines; from 1.0 the baselines are the last release's.
//!
//! The rules themselves are exercised on a small registry first, so a
//! check that stopped catching a break fails here rather than passing
//! every registry.

use std::path::{Path, PathBuf};

use mitsuami_ffi_gen::compat::breaks;

/// A registry with one of everything §15 holds: a command, a struct the
/// app allocates, one only the library does, a value struct, a callback,
/// an enum and an extension. `edit` changes its text before it's read.
fn registry(edit: impl Fn(String) -> String) -> String {
    edit(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<registry>
    <comment>A registry.</comment>
    <types>
        <type category="define">#define <name>MIMI_CURRENT_API_VERSION</name> 1</type>
        <type category="handle"><type>MIMI_DEFINE_HANDLE</type>(<name>MimiNode</name>)<comment>A node.</comment></type>
        <type category="bitmask" bitvalues="MimiThingFlagBits">typedef <type>MimiFlags64</type> <name>MimiThingFlags</name>;</type>
        <type category="funcpointer">typedef <type>void</type> (*<name>PFN_mimiCallback</name>)(<type>MimiNode</type> <name>node</name>);</type>
        <type name="MimiKind" category="enum"/>
        <type category="struct" name="MimiThingInfo">
            <comment>What the app passes.</comment>
            <member values="MIMI_TYPE_THING_INFO"><type>MimiStructureType</type> <name>type</name></member>
            <member optional="true">const <type>void</type>* <name>next</name></member>
            <member><type>MimiThingFlags</type> <name>flags</name><comment>Reserved: 0.</comment></member>
        </type>
        <type category="struct" name="MimiEventHeader" returnedonly="true">
            <member><type>MimiStructureType</type> <name>type</name></member>
        </type>
        <type category="struct" name="MimiEventDataThing" returnedonly="true" parentstruct="MimiEventHeader">
            <member><type>MimiStructureType</type> <name>type</name></member>
            <member><type>MimiNode</type> <name>node</name></member>
        </type>
        <type category="struct" name="MimiMetrics" returnedonly="true">
            <member><type>float</type> <name>spacing</name></member>
        </type>
        <type category="struct" name="MimiPoint">
            <member><type>float</type> <name>x</name></member>
            <member><type>float</type> <name>y</name></member>
        </type>
    </types>
    <enums name="MimiKind" type="enum" comment="Kinds.">
        <enum value="1" name="MIMI_KIND_ONE" comment="One."/>
        <enum value="2" name="MIMI_KIND_TWO" comment=""/>
    </enums>
    <enums name="MimiThingFlagBits" type="bitmask">
        <enum value="0x1" name="MIMI_THING_FIRST_BIT"/>
    </enums>
    <commands>
        <command successcodes="MIMI_SUCCESS" errorcodes="MIMI_ERROR_VALIDATION_FAILURE">
            <proto><type>MimiResult</type> <name>mimiMakeThing</name></proto>
            <param>const <type>MimiThingInfo</type>* <name>info</name></param>
            <param><type>MimiNode</type>* <name>node</name></param>
            <comment>Makes a thing.</comment>
        </command>
        <command>
            <proto><type>MimiResult</type> <name>mimiGetMetrics</name></proto>
            <param><type>MimiMetrics</type>* <name>metrics</name></param>
        </command>
    </commands>
    <extensions>
        <extension name="MIMI_ROP_things" number="7">
            <require>
                <enum value="2" name="MIMI_ROP_things_SPEC_VERSION"/>
                <enum value="1000006001" extends="MimiStructureType" name="MIMI_TYPE_THING_INFO"/>
                <enum value="1000006002" extends="MimiStructureType" name="MIMI_TYPE_OTHER_INFO"/>
            </require>
        </extension>
    </extensions>
</registry>
"#
        .to_owned(),
    )
}

/// What `edit` breaks, against the registry unchanged.
fn found(edit: impl Fn(String) -> String) -> Vec<String> {
    breaks(&registry(|s| s), &registry(edit)).expect("both are registries")
}

/// `edit` breaks something, and what's said about it names `what`.
fn breaks_it(edit: impl Fn(String) -> String, what: &str) {
    let found = found(edit);
    assert!(found.iter().any(|line| line.contains(what)), "expected a break naming {what}, found {found:?}");
}

fn replace(from: &'static str, to: &'static str) -> impl Fn(String) -> String {
    move |s: String| {
        assert!(s.contains(from), "the registry has no {from:?}");
        s.replacen(from, to, 1)
    }
}

#[test]
fn adding_and_rewording_break_nothing() {
    for edit in [
        // A new value, a new bit, a new command.
        replace(
            r#"<enum value="2" name="MIMI_KIND_TWO" comment=""/>"#,
            r#"<enum value="2" name="MIMI_KIND_TWO" comment=""/><enum value="3" name="MIMI_KIND_THREE"/>"#,
        ),
        replace(
            r#"<enum value="0x1" name="MIMI_THING_FIRST_BIT"/>"#,
            r#"<enum value="0x1" name="MIMI_THING_FIRST_BIT"/><enum value="0x2" name="MIMI_THING_SECOND_BIT"/>"#,
        ),
        replace(
            "    </commands>",
            "<command><proto><type>void</type> <name>mimiNew</name></proto></command></commands>",
        ),
        // A member at the end of a struct only the library allocates.
        replace(
            r#"<type>MimiNode</type> <name>node</name></member>
        </type>"#,
            r#"<type>MimiNode</type> <name>node</name></member><member><type>float</type> <name>more</name></member></type>"#,
        ),
        // Words and attributes: a comment, the errors a command lists, a
        // member made optional, a define's value.
        replace("Makes a thing.", "Makes one thing, now said better."),
        replace("<comment>Reserved: 0.</comment>", ""),
        replace(
            r#"errorcodes="MIMI_ERROR_VALIDATION_FAILURE""#,
            r#"errorcodes="MIMI_ERROR_VALIDATION_FAILURE,MIMI_ERROR_RUNTIME_FAILURE""#,
        ),
        replace(r#"<member><type>MimiThingFlags</type>"#, r#"<member optional="true"><type>MimiThingFlags</type>"#),
        replace("MIMI_CURRENT_API_VERSION</name> 1", "MIMI_CURRENT_API_VERSION</name> 2"),
        // An extension's version, up.
        replace(r#"value="2" name="MIMI_ROP_things_SPEC_VERSION""#, r#"value="3" name="MIMI_ROP_things_SPEC_VERSION""#),
    ] {
        assert_eq!(found(edit), Vec::<String>::new());
    }
    // How the file is laid out.
    assert_eq!(found(|s| s.replace("\n        ", "\n  ")), Vec::<String>::new());
}

#[test]
fn a_name_gone_breaks() {
    breaks_it(replace("mimiMakeThing", "mimiMakeThings"), "mimiMakeThing: the command is gone");
    breaks_it(replace(r#"name="MIMI_KIND_TWO""#, r#"name="MIMI_KIND_2""#), "MIMI_KIND_TWO: the value is gone");
    breaks_it(replace(r#"name="MimiPoint""#, r#"name="MimiPoint2Df""#), "MimiPoint: the struct is gone");
    breaks_it(replace("PFN_mimiCallback", "PFN_mimiCall"), "PFN_mimiCallback: the type is gone");
    breaks_it(replace("MIMI_CURRENT_API_VERSION", "MIMI_API_VERSION"), "the define is gone");
    breaks_it(replace(r#"name="MIMI_ROP_things""#, r#"name="MIMI_ROP_stuff""#), "the extension is gone");
}

#[test]
fn a_changed_signature_breaks() {
    // A parameter retyped, renamed, added or taken away.
    breaks_it(
        replace("<type>MimiNode</type>* <name>node</name></param>", "<type>MimiNode</type> <name>node</name></param>"),
        "mimiMakeThing: its signature changed",
    );
    breaks_it(replace("<name>info</name>", "<name>createInfo</name>"), "mimiMakeThing: its signature changed");
    breaks_it(
        replace("<comment>Makes a thing.</comment>", "<param><type>uint32_t</type> <name>count</name></param>"),
        "mimiMakeThing: its signature changed",
    );
    breaks_it(
        replace("<proto><type>MimiResult</type>", "<proto><type>void</type>"),
        "mimiMakeThing: its signature changed",
    );
    // A callback's, and what a flags type or a handle is.
    breaks_it(
        replace(
            "(<type>MimiNode</type> <name>node</name>);",
            "(<type>MimiNode</type> <name>node</name>, <type>void</type>* <name>userData</name>);",
        ),
        "PFN_mimiCallback: its declaration changed",
    );
    breaks_it(
        replace("typedef <type>MimiFlags64</type>", "typedef <type>MimiFlags32</type>"),
        "MimiThingFlags: its declaration changed",
    );
}

#[test]
fn an_apps_struct_keeps_its_layout() {
    // A member added at the end, retyped, or taken away.
    breaks_it(
        replace(
            r#"<name>flags</name><comment>Reserved: 0.</comment></member>"#,
            r#"<name>flags</name></member><member><type>float</type> <name>more</name></member>"#,
        ),
        "MimiThingInfo: the app allocates it",
    );
    breaks_it(
        replace("<type>float</type> <name>y</name>", "<type>double</type> <name>y</name>"),
        "MimiPoint: the app allocates it",
    );
    breaks_it(replace("<member><type>float</type> <name>y</name></member>", ""), "MimiPoint: the app allocates it");
    // Made the library's, it would stop being held.
    breaks_it(replace(r#"name="MimiPoint">"#, r#"name="MimiPoint" returnedonly="true">"#), "now it's the library's");
}

#[test]
fn a_librarys_struct_only_grows_at_its_end() {
    breaks_it(
        replace(
            "<member><type>MimiStructureType</type> <name>type</name></member>\n            <member><type>MimiNode</type>",
            "<member><type>MimiStructureType</type> <name>type</name></member><member><type>float</type> <name>first</name></member><member><type>MimiNode</type>",
        ),
        "MimiEventDataThing: only the library allocates it",
    );
    breaks_it(
        replace("<member><type>MimiNode</type> <name>node</name></member>\n        </type>", "</type>"),
        "MimiEventDataThing: only the library allocates it",
    );
}

#[test]
fn what_the_app_holds_keeps_its_layout_though_the_library_fills_it() {
    // Filled in the app's memory: the app sized it.
    breaks_it(
        replace(
            "<name>spacing</name></member>",
            "<name>spacing</name></member><member><type>float</type> <name>more</name></member>",
        ),
        "MimiMetrics: the app allocates it",
    );
    // A header every event of its kind starts with.
    breaks_it(
        replace(
            "<name>type</name></member>\n        </type>\n        <type category=\"struct\" name=\"MimiEventDataThing\"",
            "<name>type</name></member><member><type>float</type> <name>more</name></member></type><type category=\"struct\" name=\"MimiEventDataThing\"",
        ),
        "MimiEventHeader: the app allocates it (or it's a header)",
    );
    // The structure type its `type` member takes.
    breaks_it(
        replace(r#"values="MIMI_TYPE_THING_INFO""#, r#"values="MIMI_TYPE_OTHER_INFO""#),
        "MimiThingInfo: the app allocates it",
    );
}

#[test]
fn a_number_keeps_its_meaning() {
    breaks_it(
        replace(r#"value="2" name="MIMI_ROP_things_SPEC_VERSION""#, r#"value="1" name="MIMI_ROP_things_SPEC_VERSION""#),
        "the extension's version went down",
    );
    breaks_it(
        replace(r#"value="2" name="MIMI_KIND_TWO""#, r#"value="3" name="MIMI_KIND_TWO""#),
        "MIMI_KIND_TWO: its number changed, from 2 to 3",
    );
    breaks_it(
        replace(r#"value="0x1" name="MIMI_THING_FIRST_BIT""#, r#"value="0x4" name="MIMI_THING_FIRST_BIT""#),
        "MIMI_THING_FIRST_BIT: its number changed",
    );
    breaks_it(replace(r#"value="1000006001""#, r#"value="1000006002""#), "MIMI_TYPE_THING_INFO: its number changed");
    breaks_it(replace(r#"number="7""#, r#"number="8""#), "MIMI_ROP_things: its number changed");
}

#[test]
fn an_unreserved_extension_promises_nothing() {
    let old = registry(replace("MIMI_ROP_things", "MIMI_XACME_things"));
    let new = registry(|s| s.replace("MIMI_ROP_things", "MIMI_XACME_things").replace("mimiMakeThing", "mimiMakeIt"));
    assert_eq!(breaks(&old, &new).unwrap(), Vec::<String>::new());
}

/// The folders whose registries are held: the core's and the platform
/// extensions'.
fn folders() -> Vec<PathBuf> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    ["mitsuami-ffi", "mitsuami-ffi-platform"].iter().map(|dir| crates.join(dir).join("registry")).collect()
}

/// The registry files in a folder, by name.
fn xml_in(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut files: Vec<PathBuf> = entries
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "xml"))
        .collect();
    files.sort();
    files
}

#[test]
fn the_registries_break_nothing_their_baselines_promised() {
    let accept = std::env::var("MITSUAMI_ACCEPT_ABI_BREAK").is_ok_and(|v| v == "1");
    let mut problems = Vec::new();
    for registry in folders() {
        let baselines = registry.join("baseline");
        if accept {
            // The registries as they are, and no baseline of one that's gone.
            for old in xml_in(&baselines) {
                std::fs::remove_file(old).unwrap();
            }
            std::fs::create_dir_all(&baselines).unwrap();
            for now in xml_in(&registry) {
                std::fs::copy(&now, baselines.join(now.file_name().unwrap())).unwrap();
            }
            continue;
        }
        // Each baseline against the registry it promised for; a registry
        // with none is a new extension, with nothing to keep yet.
        for baseline in xml_in(&baselines) {
            let name = baseline.file_name().unwrap().to_string_lossy().into_owned();
            let promised = std::fs::read_to_string(&baseline).unwrap();
            let Ok(current) = std::fs::read_to_string(registry.join(&name)) else {
                problems.push(format!("{name}: the extension's registry is gone"));
                continue;
            };
            for line in breaks(&promised, &current).unwrap() {
                problems.push(format!("{name}: {line}"));
            }
        }
    }
    assert!(
        problems.is_empty(),
        "the API breaks what DESIGN.md §15 holds it to:\n{}\n\nBefore 1.0 a break may be meant: \
         MITSUAMI_ACCEPT_ABI_BREAK=1 makes the registries as they are the baselines.",
        problems.join("\n")
    );
}
