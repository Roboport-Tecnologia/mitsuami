//! A plug-in with Fluent catalogs of its own, built as a library of its
//! own, which mitsuami-ffi's `plugin_library` test loads as an app would.
//! Its copy of mitsuami-model has no `Localization`, so `Calls::start`
//! has it translate with the host's (`mitsuami_calls::l10n::OverCalls`):
//! a plug-in linked into the host can't show that switch, as its model is
//! the host's.

// The C names: mimiCreateWordsXLOCALE, loadInfo.
#![allow(non_snake_case)]

use std::cell::RefCell;
use std::collections::HashMap;

use mitsuami_calls::Calls;
use mitsuami_model::l10n::NumberFormat;
use mitsuami_sys::plugin::Error;
use mitsuami_sys::{self as sys, Extension, MimiExtensionLoadInfo, MimiInstance, MimiNode, MimiResult};
use mitsuami_widgets::prelude::*;

/// The extension, as the library hears of it.
pub static EXTENSION: Extension = Extension {
    name: c"MIMI_XLOCALE_words",
    version: 1,
    // `mitsuami-ffi-gen adhoc MIMI_XLOCALE_words`.
    number: 13313,
    requires: &[],
    uses: &[],
    functions: &[sys::function!(mimiCreateWordsXLOCALE)],
    instance_ending: Some(instance_ending),
};

/// Its catalogs' domain: its extension's name.
const DOMAIN: &str = "MIMI_XLOCALE_words";

/// # Safety
/// `loadInfo` is the loading library's.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiExtensionMain(loadInfo: *const MimiExtensionLoadInfo) -> MimiResult {
    unsafe { sys::load(loadInfo, &[&EXTENSION]) }
}

/// Its catalogs. Its fallback is Portuguese, not the English the app
/// falls back to, so a language it lacks shows whose fallback it took.
fn locales() -> Locales {
    Locales::new()
        .fallback("pt-BR")
        .add("en-US", include_str!("../locales/en-US/words.ftl"))
        .add("pt-BR", include_str!("../locales/pt-BR/words.ftl"))
}

/// An instance's `Ui` over the calls, and the scopes of the views built
/// in it, which go as the instance ends.
struct Built {
    ui: Ui,
    scopes: Vec<Owner>,
}

thread_local! {
    static BUILT: RefCell<HashMap<u64, Built>> = RefCell::default();
}

/// The `Ui` that builds views into `instance`. Its catalogs go to the host
/// as it's made: only then does this copy of the model translate with it.
fn ui(instance: MimiInstance) -> Ui {
    if let Some(ui) = BUILT.with(|b| b.borrow().get(&instance.0).map(|built| built.ui.clone())) {
        return ui;
    }
    let ui = Calls::start(sys::plugin::api(), instance);
    BUILT.with(|b| b.borrow_mut().insert(instance.0, Built { ui: ui.clone(), scopes: Vec::new() }));
    l10n::set_domain_locales(DOMAIN, locales());
    ui
}

unsafe extern "C" fn instance_ending(instance: MimiInstance) {
    sys::plugin::guard(instance, c"instance_ending", || {
        if let Some(built) = BUILT.with(|b| b.borrow_mut().remove(&instance.0)) {
            built.scopes.into_iter().for_each(Owner::dispose);
        }
    });
}

/// Makes a column of two texts about `count` files, in the app's
/// language: `*files` says how many, from the extension's own catalogs,
/// and `*number` is the count alone, written outside any message. Both
/// follow the language as the app changes it.
///
/// # Safety
/// `column`, `files` and `number` are valid for writes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiCreateWordsXLOCALE(
    instance: MimiInstance,
    count: f64,
    column: *mut MimiNode,
    files: *mut MimiNode,
    number: *mut MimiNode,
) -> MimiResult {
    EXTENSION.call(c"mimiCreateWordsXLOCALE", instance, |_| {
        let (Some(column), Some(files), Some(number)) =
            (unsafe { column.as_mut() }, unsafe { files.as_mut() }, unsafe { number.as_mut() })
        else {
            return Err(Error::of("column", "null", "column, files and number are written to"));
        };
        let ui = ui(instance);
        let scope = Owner::new_root();
        let made = scope.with(|| {
            l10n::with_domain(DOMAIN, || {
                let written = NumberFormat { maximum_fraction_digits: Some(1), ..Default::default() };
                Column::new()
                    .children((
                        Text::new(mitsuami_model::t!("files", count = count)),
                        // Not a message, so it reads the language to follow it.
                        Text::new(move || {
                            let _ = l10n::language();
                            l10n::format_number(count, &written)
                        }),
                    ))
                    .build(&ui)
            })
        });
        BUILT.with(|b| b.borrow_mut().get_mut(&instance.0).map(|built| built.scopes.push(scope)));
        let texts = ui.children(made);
        *column = MimiNode(made.raw());
        *files = MimiNode(texts[0].raw());
        *number = MimiNode(texts[1].raw());
        Ok(())
    })
}
