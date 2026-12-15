//! What `DESIGN.md` §15 holds the API to, checked between two registries:
//! an older one (the last release's, or before 1.0 a snapshot) and the one
//! the source makes now. Only what can break an app or a plug-in built
//! against the older one counts. Comments and registry attributes are
//! words: §15 lets any release change them, so they're left out.
//!
//! - Nothing named goes: a command, type, struct, value or extension.
//! - A command's return type and parameters stay as they were, names too,
//!   since bindings call by them; so does a callback's (`PFN_*`), and the
//!   type under a handle, a base type or a flags type.
//! - A struct the app allocates, and a value struct without `type`, keep
//!   their members, in order and of their types, and a `type` member its
//!   structure type. One only the library allocates and hands out
//!   (`returnedonly`: an event, the messenger's data, a plug-in's load
//!   info) may grow at its end. One the app allocates for the library to
//!   fill (`MimiPlatformMetrics`, an array of `MimiExtensionProperties`) is
//!   `returnedonly` too, but its size is the app's: it's held as the
//!   app's are, and so is a header another struct starts with.
//! - A value keeps its number, and an extension its number. An
//!   extension's version (`*_SPEC_VERSION`) may only go up.
//!
//! A `#define`'s value may change (`MIMI_CURRENT_API_VERSION` does with
//! each minor): only its name is held.

use std::collections::BTreeMap;

/// What a registry promises, by name.
#[derive(Default)]
struct Promises {
    /// Commands: the declaration of the return and of each parameter.
    commands: BTreeMap<String, Vec<String>>,
    /// Structs: whether only the library allocates them, and each member's
    /// declaration.
    structs: BTreeMap<String, (bool, Vec<String>)>,
    /// Structs the app passes a command to be filled (an output pointer),
    /// and structs another one starts with (`parentstruct`): held as the
    /// app's, `returnedonly` or not.
    fixed: std::collections::BTreeSet<String>,
    /// Callbacks, handles, base and flags types: their declaration.
    types: BTreeMap<String, String>,
    /// Defines and enum types: their names alone.
    names: BTreeMap<String, &'static str>,
    /// Every value, in an enum of the core's or extending one.
    values: BTreeMap<String, i128>,
    /// Extensions: their numbers.
    extensions: BTreeMap<String, String>,
}

/// An element's text, its comments left out and its spaces collapsed: a
/// declaration as C reads it (`const char* text`).
fn declaration(node: roxmltree::Node) -> String {
    fn gather(node: roxmltree::Node, out: &mut String) {
        for child in node.children() {
            if child.is_text() {
                out.push_str(child.text().unwrap_or_default());
            } else if child.is_element() && child.tag_name().name() != "comment" {
                gather(child, out);
            }
        }
    }
    let mut text = String::new();
    gather(node, &mut text);
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The `<name>` inside an element.
fn inner_name(node: roxmltree::Node) -> Option<String> {
    node.children().find(|c| c.has_tag_name("name")).and_then(|n| n.text()).map(str::to_owned)
}

/// A value as the registry writes it: decimal, negative, or hex.
fn number(text: &str) -> Option<i128> {
    let text = text.trim();
    let (negative, digits) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let value = match digits.strip_prefix("0x").or_else(|| digits.strip_prefix("0X")) {
        Some(hex) => i128::from_str_radix(hex.trim_end_matches(['U', 'L', 'u', 'l']), 16).ok()?,
        None => digits.trim_end_matches(['U', 'L', 'u', 'l']).parse().ok()?,
    };
    Some(if negative { -value } else { value })
}

fn promises(xml: &str) -> Result<Promises, String> {
    let doc = roxmltree::Document::parse(xml).map_err(|e| format!("not a registry: {e}"))?;
    let mut p = Promises::default();
    for node in doc.descendants().filter(|n| n.is_element()) {
        match node.tag_name().name() {
            "type" if node.parent().is_some_and(|parent| parent.has_tag_name("types")) => {
                let category = node.attribute("category").unwrap_or_default();
                let name = node.attribute("name").map(str::to_owned).or_else(|| inner_name(node));
                let Some(name) = name else { continue };
                match category {
                    "struct" => {
                        // A member's structure type is part of its layout.
                        let member = |m: roxmltree::Node| match m.attribute("values") {
                            Some(values) => format!("{} = {values}", declaration(m)),
                            None => declaration(m),
                        };
                        let members = node.children().filter(|c| c.has_tag_name("member")).map(member).collect();
                        if let Some(parent) = node.attribute("parentstruct") {
                            p.fixed.insert(parent.to_owned());
                        }
                        p.structs.insert(name, (node.attribute("returnedonly") == Some("true"), members));
                    }
                    "funcpointer" | "handle" | "basetype" | "bitmask" => {
                        p.types.insert(name, declaration(node));
                    }
                    "define" => {
                        p.names.insert(name, "define");
                    }
                    "enum" => {
                        p.names.insert(name, "enum type");
                    }
                    // Includes and C's own types.
                    _ => {}
                }
            }
            "command" => {
                let Some(proto) = node.children().find(|c| c.has_tag_name("proto")) else { continue };
                let Some(name) = inner_name(proto) else { continue };
                let mut signature = vec![declaration(proto)];
                for param in node.children().filter(|c| c.has_tag_name("param")) {
                    let declared = declaration(param);
                    // `MimiPlatformMetrics* metrics`: the app's struct, filled.
                    let output = !declared.starts_with("const ") && declared.contains('*');
                    if let Some(ty) = param.children().find(|c| c.has_tag_name("type")).and_then(|t| t.text())
                        && output
                    {
                        p.fixed.insert(ty.to_owned());
                    }
                    signature.push(declared);
                }
                p.commands.insert(name, signature);
            }
            "enum" => {
                let (Some(name), Some(value)) = (node.attribute("name"), node.attribute("value")) else { continue };
                if let Some(value) = number(value) {
                    p.values.insert(name.to_owned(), value);
                }
            }
            "enums" => {
                if let Some(name) = node.attribute("name").filter(|n| *n != "API Constants") {
                    p.names.insert(name.to_owned(), "enum");
                }
            }
            "extension" => {
                if let Some(name) = node.attribute("name") {
                    p.extensions.insert(name.to_owned(), node.attribute("number").unwrap_or_default().to_owned());
                }
            }
            _ => {}
        }
    }
    Ok(p)
}

/// An extension nobody reserved a number for (an `X` tag) promises
/// nothing (§15): its names and numbers change when it's reserved.
fn unreserved(name: &str) -> bool {
    name.strip_prefix("MIMI_X").is_some_and(|rest| rest.contains('_'))
}

/// What `new` breaks of what `old` promised, one line each, by §15; empty
/// when it only adds or rewords. Either one not a registry is an error.
pub fn breaks(old: &str, new: &str) -> Result<Vec<String>, String> {
    let (old, new) = (promises(old)?, promises(new)?);
    let mut found = Vec::new();
    if !old.extensions.is_empty() && old.extensions.keys().all(|name| unreserved(name)) {
        return Ok(found);
    }

    for (name, signature) in &old.commands {
        match new.commands.get(name) {
            None => found.push(format!("{name}: the command is gone")),
            Some(now) if now != signature => found.push(format!(
                "{name}: its signature changed, from `{}` to `{}`",
                signature.join(", "),
                now.join(", ")
            )),
            Some(_) => {}
        }
    }

    for (name, (returned, members)) in &old.structs {
        // Whether it may grow at its end: the library's, and not filled
        // in the app's memory nor another's header.
        let returned = &(*returned && !old.fixed.contains(name));
        let Some((returned_now, now)) = new.structs.get(name) else {
            found.push(format!("{name}: the struct is gone"));
            continue;
        };
        if *returned && !now.starts_with(members) {
            found.push(format!(
                "{name}: only the library allocates it, so it may only grow at its end; its members were `{}`, now `{}`",
                members.join("; "),
                now.join("; ")
            ));
        } else if !*returned && now != members {
            found.push(format!(
                "{name}: the app allocates it (or it's a header), so its layout is fixed; its members were `{}`, now `{}`",
                members.join("; "),
                now.join("; ")
            ));
        }
        if !*returned && *returned_now && !new.fixed.contains(name) {
            found.push(format!("{name}: the app allocated it, and now it's the library's (`returnedonly`)"));
        }
    }

    for (name, declared) in &old.types {
        match new.types.get(name) {
            None => found.push(format!("{name}: the type is gone")),
            Some(now) if now != declared => {
                found.push(format!("{name}: its declaration changed, from `{declared}` to `{now}`"))
            }
            Some(_) => {}
        }
    }

    for (name, what) in &old.names {
        if !new.names.contains_key(name) {
            found.push(format!("{name}: the {what} is gone"));
        }
    }

    for (name, value) in &old.values {
        match new.values.get(name) {
            None => found.push(format!("{name}: the value is gone")),
            // An extension's version: it versions on its own, upwards.
            Some(now) if name.ends_with("_SPEC_VERSION") => {
                if now < value {
                    found.push(format!("{name}: the extension's version went down, from {value} to {now}"));
                }
            }
            Some(now) if now != value => found.push(format!("{name}: its number changed, from {value} to {now}")),
            Some(_) => {}
        }
    }

    for (name, number) in &old.extensions {
        if unreserved(name) {
            continue;
        }
        match new.extensions.get(name) {
            None => found.push(format!("{name}: the extension is gone")),
            Some(now) if now != number => found.push(format!("{name}: its number changed, from {number} to {now}")),
            Some(_) => {}
        }
    }

    Ok(found)
}
