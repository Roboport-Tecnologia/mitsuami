//! Translations: the app's Fluent files, its language, and its text in it.

use mitsuami::core::UiCore;
use mitsuami::core::l10n::ToArg;

use super::*;

/// A language's translations: Fluent source, as in a `.ftl` file.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct MimiLocale {
    /// Its BCP 47 tag (`en-US`, `pt-BR`).
    pub language: *const c_char,
    pub source: *const c_char,
}

/// What a translation's argument is.
pub type MimiTranslationArgType = i32;
pub const MIMI_TRANSLATION_ARG_TYPE_STRING: MimiTranslationArgType = 0;
/// A number, formatted for the language.
pub const MIMI_TRANSLATION_ARG_TYPE_NUMBER: MimiTranslationArgType = 1;
/// A moment, `number` seconds since 1970 (UTC), for Fluent's `DATETIME`.
pub const MIMI_TRANSLATION_ARG_TYPE_DATE: MimiTranslationArgType = 2;

/// A translation's argument: `{ $name }` in the Fluent message.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct MimiTranslationArg {
    pub name: *const c_char,
    pub argType: MimiTranslationArgType,
    /// For `MIMI_TRANSLATION_ARG_TYPE_STRING`.
    pub string: *const c_char,
    /// For `NUMBER` and `DATE`.
    pub number: f64,
}

/// The app's translations, and the language shown when none of the user's
/// is there (NULL: the first one given). The app's language is the first
/// of the user's they have, or the one `mimiSetLanguage` asked for.
/// mitsuami's own strings follow it.
///
/// # Safety
/// `locales` points to `localeCount` locales.
///
/// @errors node
/// @param locales len=localeCount
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiSetLocales(
    instance: MimiInstance,
    localeCount: u32,
    locales: *const MimiLocale,
    fallbackLanguage: *const c_char,
) -> MimiResult {
    let result = api("mimiSetLocales", &[("instance", instance.0)], || {
        nodes::instance_ui(instance)?;
        let mut all = mitsuami::core::l10n::Locales::new();
        for (i, locale) in unsafe { array(locales, localeCount, "locales")? }.iter().enumerate() {
            let language = unsafe { text(locale.language, &format!("locales[{i}].language"))? };
            let source = unsafe { text(locale.source, &format!("locales[{i}].source"))? };
            if mitsuami::core::l10n::parse_tag(&language).is_none() {
                return Err(Error::of(
                    "locales.language",
                    "tag",
                    format!("locales[{i}].language {language:?} isn't a language tag"),
                ));
            }
            // Refused, as Rust's `locales!` refuses it as it compiles.
            all = all.try_add(&language, source).map_err(|why| {
                Error::of("locales.source", "fluent", format!("locales[{i}].source ({language}): {why}"))
            })?;
        }
        let fallback = unsafe { text(fallbackLanguage, "fallbackLanguage")? };
        if !fallback.is_empty() {
            if mitsuami::core::l10n::parse_tag(&fallback).is_none() {
                return Err(Error::of(
                    "fallbackLanguage",
                    "tag",
                    format!("fallbackLanguage {fallback:?} isn't a language tag"),
                ));
            }
            all = all.fallback(&fallback);
        }
        mitsuami::core::l10n::set_locales(all);
        Ok(())
    });
    warn_translation_errors("mimiSetLocales", instance);
    result
}

/// Shows the app in `language`, if it has translations for it, over the
/// user's languages; NULL goes back to them.
///
/// # Safety
/// `language` is null or a NUL-terminated string.
///
/// @errors node
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiSetLanguage(instance: MimiInstance, language: *const c_char) -> MimiResult {
    let result = api("mimiSetLanguage", &[("instance", instance.0)], || {
        nodes::instance_ui(instance)?;
        let language = unsafe { text(language, "language")? };
        if !language.is_empty() && mitsuami::core::l10n::parse_tag(&language).is_none() {
            return Err(Error::of("language", "tag", format!("language {language:?} isn't a language tag")));
        }
        mitsuami::core::l10n::set_language((!language.is_empty()).then_some(language.as_str()));
        Ok(())
    });
    warn_translation_errors("mimiSetLanguage", instance);
    result
}

/// The app's language, a BCP 47 tag, by the two-call idiom.
///
/// # Safety
/// `languageCountOutput` is valid for a write; `language` holds
/// `languageCapacityInput` bytes.
///
/// @gets mimiSetLanguage
/// @errors node SIZE_INSUFFICIENT
/// @param language optional len=languageCapacityInput
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetLanguage(
    instance: MimiInstance,
    languageCapacityInput: u32,
    languageCountOutput: *mut u32,
    language: *mut c_char,
) -> MimiResult {
    api("mimiGetLanguage", &[("instance", instance.0)], || {
        nodes::instance_ui(instance)?;
        let now = mitsuami::core::l10n::language().to_string();
        unsafe { write_string(&now, languageCapacityInput, languageCountOutput, language) }
    })
}

/// The message `id` in the app's language, with its arguments, by the
/// two-call idiom. A message no locale has comes back as its id, and one
/// that doesn't format as far as it does; the messenger warns of each,
/// once.
///
/// # Safety
/// `id` is a NUL-terminated string; `args` points to `argCount` arguments;
/// `textCountOutput` is valid for a write; `text` holds
/// `textCapacityInput` bytes.
///
/// @errors node SIZE_INSUFFICIENT
/// @param args len=argCount
/// @param text optional len=textCapacityInput
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiTranslate(
    instance: MimiInstance,
    id: *const c_char,
    argCount: u32,
    args: *const MimiTranslationArg,
    textCapacityInput: u32,
    textCountOutput: *mut u32,
    text: *mut c_char,
) -> MimiResult {
    let result = api("mimiTranslate", &[("instance", instance.0)], || {
        nodes::instance_ui(instance)?;
        let id = unsafe { crate::text(id, "id")? };
        if id.is_empty() {
            return Err(Error::of("id", "empty", "id is empty"));
        }
        let mut values = Vec::new();
        for (i, arg) in unsafe { array(args, argCount, "args")? }.iter().enumerate() {
            let name = unsafe { crate::text(arg.name, &format!("args[{i}].name"))? };
            let value = match arg.argType {
                MIMI_TRANSLATION_ARG_TYPE_STRING => {
                    unsafe { crate::text(arg.string, &format!("args[{i}].string"))? }.to_arg()
                }
                MIMI_TRANSLATION_ARG_TYPE_NUMBER => {
                    finite(&format!("args[{i}].number"), &[arg.number])?;
                    arg.number.to_arg()
                }
                MIMI_TRANSLATION_ARG_TYPE_DATE => {
                    // The platform's clock holds a range of its own
                    // (Windows' is narrower than Linux's).
                    let date = std::time::Duration::try_from_secs_f64(arg.number)
                        .ok()
                        .and_then(|since| std::time::UNIX_EPOCH.checked_add(since))
                        .ok_or_else(|| {
                            Error::of(
                                "args.number",
                                "date",
                                format!(
                                    "args[{i}].number is {}: a date is 0 or more, and within the platform's clock",
                                    arg.number
                                ),
                            )
                        })?;
                    date.to_arg()
                }
                other => {
                    return Err(Error::of(
                        "args.argType",
                        "enum",
                        format!("args[{i}].argType is {other}, which isn't a MimiTranslationArgType"),
                    ));
                }
            };
            values.push((name, value));
        }
        let pairs: Vec<(&str, mitsuami::core::l10n::Arg)> =
            values.iter().map(|(name, value)| (name.as_str(), value.clone())).collect();
        let translated = mitsuami::core::l10n::tr(&id, &pairs);
        unsafe { write_string(&translated, textCapacityInput, textCountOutput, text) }
    });
    warn_translation_errors("mimiTranslate", instance);
    result
}

/// Warns of the messages no language has and those that failed to format,
/// and of translations that wouldn't load, once each, after the call that
/// met them (the core finds some as a language comes in, which may be
/// before this call).
fn warn_translation_errors(function: &str, instance: MimiInstance) {
    let Ok(ui) = nodes::instance_ui(instance) else { return };
    for error in ui.core().take_l10n_errors() {
        warn(function, "translation", None, &error);
    }
}
