//! The generator as a program, for a plug-in's author: it holds the core's
//! registry and header, so it needs nothing of mitsuami's but itself.
//!
//! ```text
//! mitsuami-ffi-gen <crate folder> [--check] [--reservations <file>] [--file <name.rs>]
//!                                 [--no-format] [--oracle]
//! mitsuami-ffi-gen adhoc <MIMI_XTAG_name>
//! mitsuami-ffi-gen compat <old.xml> <new.xml>
//! ```

use std::path::PathBuf;
use std::process::ExitCode;

use mitsuami_ffi_gen::{ADHOC_NUMBERS, Library, adhoc_number, generate};

const USAGE: &str = "\
mitsuami-ffi-gen <crate folder> [options]
    Writes the header (include/mitsuami/<extension>.h) and the registry
    fragment (registry/<extension>.xml) of the plug-in whose source is in
    the folder's src, and compiles the header as C and as C++.

    --check                 Writes nothing: fails if either file is stale.
    --reservations <file>   Tags and numbers reserved beside the core's, as
                            its registry/reservations.toml has them: the
                            extension's own, until its line is merged.
    --file <name.rs>        Of a crate of several extensions, the one in
                            this file of src.
    --no-format             Doesn't lay the header out with clang-format.
    --oracle                Checks the header against cbindgen's too.

mitsuami-ffi-gen adhoc <MIMI_XTAG_name>
    The number for an extension nobody reserved one for, from its name.

mitsuami-ffi-gen compat <old.xml> <new.xml>
    Fails if the newer registry (or fragment) breaks what the older one
    promised, by DESIGN.md §15: a name gone, a signature or an app's
    struct changed, a number moved. Adding and rewording pass.";

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let Some(first) = args.next() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    if first == "--help" || first == "-h" {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    if first == "compat" {
        let (Some(old), Some(new)) = (args.next(), args.next()) else {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        };
        let read = |path: &str| std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"));
        let found = read(&old).and_then(|old| read(&new).and_then(|new| mitsuami_ffi_gen::compat::breaks(&old, &new)));
        return match found {
            Err(error) => {
                eprintln!("{error}");
                ExitCode::from(2)
            }
            Ok(found) if found.is_empty() => ExitCode::SUCCESS,
            Ok(found) => {
                for line in &found {
                    eprintln!("{line}");
                }
                eprintln!("{} change(s) that §15 doesn't allow", found.len());
                ExitCode::FAILURE
            }
        };
    }
    if first == "adhoc" {
        let Some(name) = args.next() else {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        };
        let tagged = name.strip_prefix("MIMI_X").and_then(|rest| rest.split_once('_')).is_some_and(|(tag, rest)| {
            !tag.is_empty() && tag.chars().all(|c| c.is_ascii_uppercase()) && !rest.is_empty()
        });
        if !tagged {
            eprintln!(
                "{name} isn't MIMI_X<TAG>_<name>: an extension with one of the numbers nobody reserves ({} to {}) has \
                 a tag that starts with X",
                ADHOC_NUMBERS.start(),
                ADHOC_NUMBERS.end()
            );
            return ExitCode::from(2);
        }
        println!("{}", adhoc_number(&name));
        return ExitCode::SUCCESS;
    }
    let mut library = Library::plugin(PathBuf::from(first)).update(true);
    while let Some(arg) = args.next() {
        library = match arg.as_str() {
            "--check" => library.update(false),
            "--no-format" => library.format(false),
            "--oracle" => library.oracle(true),
            "--reservations" | "--file" => {
                let Some(value) = args.next() else {
                    eprintln!("{arg} takes a file\n\n{USAGE}");
                    return ExitCode::from(2);
                };
                if arg == "--file" { library.file(value) } else { library.reservations(value) }
            }
            other => {
                eprintln!("{other}: not an option\n\n{USAGE}");
                return ExitCode::from(2);
            }
        };
    }
    generate(&library);
    ExitCode::SUCCESS
}
