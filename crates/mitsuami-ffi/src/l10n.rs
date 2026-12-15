//! Translations: the app's Fluent files, its language, and its text in it;
//! and an extension's own Fluent files, in the app's language; and numbers
//! and dates written the user's way, outside any message.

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
/// No value: a selector's default variant, an empty placeable.
pub const MIMI_TRANSLATION_ARG_TYPE_NONE: MimiTranslationArgType = 3;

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
        let all = unsafe { read_locales(localeCount, locales, fallbackLanguage)? };
        mitsuami::core::l10n::set_locales(all);
        Ok(())
    });
    warn_translation_errors("mimiSetLocales", instance);
    result
}

/// An extension's own translations, apart from the app's, so their ids
/// never meet: what a plug-in's text is looked up in
/// (`mimiTranslateExtension`). Given again, they replace the last.
///
/// The extension's language follows the app's: the language the app
/// shows when the extension has it, else the first of the user's it
/// has, then `fallbackLanguage` (NULL: the first one given). A change to the app's language, or to these, comes as
/// `MIMI_TYPE_EVENT_DATA_LANGUAGE_CHANGED`, which an extension hears with
/// `mimiAddInstanceListener`. They're checked as `mimiSetLocales` checks
/// the app's. `extensionName` is an extension the instance enabled:
/// any other is `MIMI_ERROR_EXTENSION_NOT_PRESENT`.
///
/// # Safety
/// `extensionName` is a NUL-terminated string; `locales` points to
/// `localeCount` locales.
///
/// @errors node EXTENSION_NOT_PRESENT
/// @param locales len=localeCount
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiSetExtensionLocales(
    instance: MimiInstance,
    extensionName: *const c_char,
    localeCount: u32,
    locales: *const MimiLocale,
    fallbackLanguage: *const c_char,
) -> MimiResult {
    let result = api("mimiSetExtensionLocales", &[("instance", instance.0)], || {
        nodes::instance_ui(instance)?;
        let name = unsafe { enabled_extension(instance, extensionName)? };
        let all = unsafe { read_locales(localeCount, locales, fallbackLanguage)? };
        mitsuami::core::l10n::set_domain_locales(&name, all);
        Ok(())
    });
    warn_translation_errors("mimiSetExtensionLocales", instance);
    result
}

/// `locales` and the fallback as the core has them, refused as Rust's
/// `locales!` refuses them as it compiles.
unsafe fn read_locales(
    localeCount: u32,
    locales: *const MimiLocale,
    fallbackLanguage: *const c_char,
) -> Result<mitsuami::core::l10n::Locales> {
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
        all = all
            .try_add(&language, source)
            .map_err(|why| Error::of("locales.source", "fluent", format!("locales[{i}].source ({language}): {why}")))?;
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
    Ok(all)
}

/// `extensionName`, if `instance` enabled it.
unsafe fn enabled_extension(instance: MimiInstance, extensionName: *const c_char) -> Result<String> {
    let name = unsafe { text(extensionName, "extensionName")? };
    if !plugins::is_enabled(instance, &name)? {
        return Err(Error::new(
            MIMI_ERROR_EXTENSION_NOT_PRESENT,
            check_id("extensionName", "enabled"),
            format!("extensionName {name:?} isn't an extension the instance enabled"),
        ));
    }
    Ok(name)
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
        let values = unsafe { read_args(argCount, args)? };
        let pairs: Vec<(&str, mitsuami::core::l10n::Arg)> =
            values.iter().map(|(name, value)| (name.as_str(), value.clone())).collect();
        let translated = mitsuami::core::l10n::tr(&id, &pairs);
        unsafe { write_string(&translated, textCapacityInput, textCountOutput, text) }
    });
    warn_translation_errors("mimiTranslate", instance);
    result
}

/// The message `id` of an extension's own translations
/// (`mimiSetExtensionLocales`), in the app's language as far as the
/// extension has it, with its arguments, by the two-call idiom. Numbers
/// and dates are written as the app's are. A message they don't have
/// comes back as its id, and one that doesn't format as far as it does;
/// the messenger warns of each, once, naming the extension. One of
/// mitsuami's own strings they don't give is the app's. `extensionName`
/// is an extension the instance enabled.
///
/// # Safety
/// `extensionName` and `id` are NUL-terminated strings; `args` points to
/// `argCount` arguments; `textCountOutput` is valid for a write; `text`
/// holds `textCapacityInput` bytes.
///
/// @errors node EXTENSION_NOT_PRESENT SIZE_INSUFFICIENT
/// @param args len=argCount
/// @param text optional len=textCapacityInput
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiTranslateExtension(
    instance: MimiInstance,
    extensionName: *const c_char,
    id: *const c_char,
    argCount: u32,
    args: *const MimiTranslationArg,
    textCapacityInput: u32,
    textCountOutput: *mut u32,
    text: *mut c_char,
) -> MimiResult {
    let result = api("mimiTranslateExtension", &[("instance", instance.0)], || {
        nodes::instance_ui(instance)?;
        let name = unsafe { enabled_extension(instance, extensionName)? };
        let id = unsafe { crate::text(id, "id")? };
        if id.is_empty() {
            return Err(Error::of("id", "empty", "id is empty"));
        }
        let values = unsafe { read_args(argCount, args)? };
        let pairs: Vec<(&str, mitsuami::core::l10n::Arg)> =
            values.iter().map(|(name, value)| (name.as_str(), value.clone())).collect();
        let translated = mitsuami::core::l10n::tr_in(&name, &id, &pairs);
        unsafe { write_string(&translated, textCapacityInput, textCountOutput, text) }
    });
    warn_translation_errors("mimiTranslateExtension", instance);
    result
}

/// A translation's arguments as the core has them.
unsafe fn read_args(
    argCount: u32,
    args: *const MimiTranslationArg,
) -> Result<Vec<(String, mitsuami::core::l10n::Arg)>> {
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
            MIMI_TRANSLATION_ARG_TYPE_DATE => date(arg.number, &format!("args[{i}].number"))?.to_arg(),
            MIMI_TRANSLATION_ARG_TYPE_NONE => None::<f64>.to_arg(),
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
    Ok(values)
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

/// `seconds` since 1970 (UTC) as a moment. The platform's clock holds a
/// range of its own (Windows' is narrower than Linux's).
fn date(seconds: f64, what: &str) -> Result<std::time::SystemTime> {
    std::time::Duration::try_from_secs_f64(seconds)
        .ok()
        .and_then(|since| std::time::UNIX_EPOCH.checked_add(since))
        .ok_or_else(|| {
            Error::of(
                what,
                "date",
                format!("{what} is {seconds}: a date is 0 or more, and within the platform's clock"),
            )
        })
}

/// How a number is written.
pub type MimiNumberStyle = i32;
pub const MIMI_NUMBER_STYLE_DECIMAL: MimiNumberStyle = 0;
/// The value times 100, with the region's percent sign.
pub const MIMI_NUMBER_STYLE_PERCENT: MimiNumberStyle = 1;
/// An amount of `MimiNumberFormat.currency`.
pub const MIMI_NUMBER_STYLE_CURRENCY: MimiNumberStyle = 2;

/// How a currency is named next to its amount.
pub type MimiCurrencyDisplay = i32;
/// Its symbol (€), where the region has one.
pub const MIMI_CURRENCY_DISPLAY_SYMBOL: MimiCurrencyDisplay = 0;
/// Its code (EUR).
pub const MIMI_CURRENCY_DISPLAY_CODE: MimiCurrencyDisplay = 1;
/// Its name (euros), where the platform has one.
pub const MIMI_CURRENCY_DISPLAY_NAME: MimiCurrencyDisplay = 2;

/// Which of `MimiNumberFormat`'s fields are given: those left out are the
/// default, as Fluent's `NUMBER()` options left out are. Other bits are
/// refused, so a field added later is never read by mistake.
pub type MimiNumberFormatFlags = MimiFlags64;
pub const MIMI_NUMBER_FORMAT_STYLE_BIT: MimiNumberFormatFlags = 0x1;
pub const MIMI_NUMBER_FORMAT_USE_GROUPING_BIT: MimiNumberFormatFlags = 0x2;
pub const MIMI_NUMBER_FORMAT_MINIMUM_INTEGER_DIGITS_BIT: MimiNumberFormatFlags = 0x4;
pub const MIMI_NUMBER_FORMAT_MINIMUM_FRACTION_DIGITS_BIT: MimiNumberFormatFlags = 0x8;
pub const MIMI_NUMBER_FORMAT_MAXIMUM_FRACTION_DIGITS_BIT: MimiNumberFormatFlags = 0x10;
pub const MIMI_NUMBER_FORMAT_MINIMUM_SIGNIFICANT_DIGITS_BIT: MimiNumberFormatFlags = 0x20;
pub const MIMI_NUMBER_FORMAT_MAXIMUM_SIGNIFICANT_DIGITS_BIT: MimiNumberFormatFlags = 0x40;

/// How `mimiFormatNumber` writes a number: Fluent's `NUMBER()` options,
/// which are ECMAScript `Intl.NumberFormat`'s. Each platform does what its
/// own formatter can of them. A mask of 0 is a plain decimal, grouped.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct MimiNumberFormat {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub mask: MimiNumberFormatFlags,
    /// @mask MIMI_NUMBER_FORMAT_STYLE_BIT
    /// @default MIMI_NUMBER_STYLE_DECIMAL
    pub style: MimiNumberStyle,
    /// For `MIMI_NUMBER_STYLE_CURRENCY`: its ISO 4217 code (`EUR`).
    ///
    /// @mask MIMI_NUMBER_FORMAT_STYLE_BIT
    /// @default ""
    pub currency: *const c_char,
    /// @mask MIMI_NUMBER_FORMAT_STYLE_BIT
    /// @default MIMI_CURRENCY_DISPLAY_SYMBOL
    pub currencyDisplay: MimiCurrencyDisplay,
    /// Separators between groups of digits, where the region has them.
    ///
    /// @mask MIMI_NUMBER_FORMAT_USE_GROUPING_BIT
    /// @default MIMI_TRUE
    pub useGrouping: MimiBool32,
    /// 1 to 21.
    ///
    /// @mask MIMI_NUMBER_FORMAT_MINIMUM_INTEGER_DIGITS_BIT
    /// @default 1
    pub minimumIntegerDigits: u32,
    /// 0 to 100, no more than the maximum. The fraction digits left out
    /// are the style's own (a decimal's 0 to 3, a currency's cents), which
    /// the defaults here are a decimal's.
    ///
    /// @mask MIMI_NUMBER_FORMAT_MINIMUM_FRACTION_DIGITS_BIT
    /// @default 0
    pub minimumFractionDigits: u32,
    /// 0 to 100.
    ///
    /// @mask MIMI_NUMBER_FORMAT_MAXIMUM_FRACTION_DIGITS_BIT
    /// @default 3
    pub maximumFractionDigits: u32,
    /// 1 to 21, no more than the maximum: significant digits, in place of
    /// the fraction digits when either is given.
    ///
    /// @mask MIMI_NUMBER_FORMAT_MINIMUM_SIGNIFICANT_DIGITS_BIT
    /// @default 1
    pub minimumSignificantDigits: u32,
    /// 1 to 21.
    ///
    /// @mask MIMI_NUMBER_FORMAT_MAXIMUM_SIGNIFICANT_DIGITS_BIT
    /// @default 21
    pub maximumSignificantDigits: u32,
}

in_structure!(MimiNumberFormat = MIMI_TYPE_NUMBER_FORMAT);

/// How long a date or a time is written, from the shortest (`9/29/26`,
/// `3:04 PM`) to the longest (`Tuesday, September 29, 2026`).
pub type MimiDateTimeStyle = i32;
/// Not shown.
pub const MIMI_DATE_TIME_STYLE_NONE: MimiDateTimeStyle = 0;
pub const MIMI_DATE_TIME_STYLE_SHORT: MimiDateTimeStyle = 1;
pub const MIMI_DATE_TIME_STYLE_MEDIUM: MimiDateTimeStyle = 2;
pub const MIMI_DATE_TIME_STYLE_LONG: MimiDateTimeStyle = 3;
pub const MIMI_DATE_TIME_STYLE_FULL: MimiDateTimeStyle = 4;

/// Reserved: 0.
pub type MimiDateTimeFormatFlags = MimiFlags64;

/// How `mimiFormatDateTime` writes a moment: Fluent's `DATETIME()`
/// `dateStyle` and `timeStyle`. Each platform maps them to the styles it
/// has. Neither: the date, short.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct MimiDateTimeFormat {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub flags: MimiDateTimeFormatFlags,
    pub dateStyle: MimiDateTimeStyle,
    pub timeStyle: MimiDateTimeStyle,
}

in_structure!(MimiDateTimeFormat = MIMI_TYPE_DATE_TIME_FORMAT);

/// `value` written as the user's region writes numbers, by the platform's
/// formatter, as the app's messages write them: for a number outside any
/// message (a table's size column), or an extension's. By the two-call
/// idiom.
///
/// # Safety
/// `format` points to a valid `MimiNumberFormat`; `textCountOutput` is
/// valid for a write; `text` holds `textCapacityInput` bytes.
///
/// @errors node SIZE_INSUFFICIENT
/// @param text optional len=textCapacityInput
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiFormatNumber(
    instance: MimiInstance,
    value: f64,
    format: *const MimiNumberFormat,
    textCapacityInput: u32,
    textCountOutput: *mut u32,
    text: *mut c_char,
) -> MimiResult {
    api("mimiFormatNumber", &[("instance", instance.0)], || {
        nodes::instance_ui(instance)?;
        finite("value", &[value])?;
        let format = unsafe { number_format(format)? };
        let written = mitsuami::core::l10n::format_number(value, &format);
        unsafe { write_string(&written, textCapacityInput, textCountOutput, text) }
    })
}

/// `seconds` since 1970 (UTC) written as the user's region writes dates
/// and times, in the user's time zone, by the platform's formatter, as the
/// app's messages write them. By the two-call idiom.
///
/// # Safety
/// `format` points to a valid `MimiDateTimeFormat`; `textCountOutput` is
/// valid for a write; `text` holds `textCapacityInput` bytes.
///
/// @errors node SIZE_INSUFFICIENT
/// @param text optional len=textCapacityInput
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiFormatDateTime(
    instance: MimiInstance,
    seconds: f64,
    format: *const MimiDateTimeFormat,
    textCapacityInput: u32,
    textCountOutput: *mut u32,
    text: *mut c_char,
) -> MimiResult {
    api("mimiFormatDateTime", &[("instance", instance.0)], || {
        nodes::instance_ui(instance)?;
        let time = date(seconds, "seconds")?;
        let (format, _) = unsafe { input(format, "format", &[])? };
        reserved_flags(format.flags, "format.flags")?;
        let style = |value: MimiDateTimeStyle, what: &str| {
            use mitsuami::core::l10n::DateTimeStyle;
            Ok(match value {
                MIMI_DATE_TIME_STYLE_NONE => None,
                MIMI_DATE_TIME_STYLE_SHORT => Some(DateTimeStyle::Short),
                MIMI_DATE_TIME_STYLE_MEDIUM => Some(DateTimeStyle::Medium),
                MIMI_DATE_TIME_STYLE_LONG => Some(DateTimeStyle::Long),
                MIMI_DATE_TIME_STYLE_FULL => Some(DateTimeStyle::Full),
                other => {
                    return Err(Error::of(what, "enum", format!("{what} is {other}, which isn't a MimiDateTimeStyle")));
                }
            })
        };
        let format = mitsuami::core::l10n::DateTimeFormat {
            date: style(format.dateStyle, "format.dateStyle")?,
            time: style(format.timeStyle, "format.timeStyle")?,
        };
        let written = mitsuami::core::l10n::format_date_time(time, &format);
        unsafe { write_string(&written, textCapacityInput, textCountOutput, text) }
    })
}

/// `format` as the model has it, refused where `Intl.NumberFormat` throws.
unsafe fn number_format(format: *const MimiNumberFormat) -> Result<mitsuami::core::l10n::NumberFormat> {
    use mitsuami::core::l10n::{CurrencyDisplay, NumberFormat, NumberStyle};
    let (format, _) = unsafe { input(format, "format", &[])? };
    let known = MIMI_NUMBER_FORMAT_STYLE_BIT
        | MIMI_NUMBER_FORMAT_USE_GROUPING_BIT
        | MIMI_NUMBER_FORMAT_MINIMUM_INTEGER_DIGITS_BIT
        | MIMI_NUMBER_FORMAT_MINIMUM_FRACTION_DIGITS_BIT
        | MIMI_NUMBER_FORMAT_MAXIMUM_FRACTION_DIGITS_BIT
        | MIMI_NUMBER_FORMAT_MINIMUM_SIGNIFICANT_DIGITS_BIT
        | MIMI_NUMBER_FORMAT_MAXIMUM_SIGNIFICANT_DIGITS_BIT;
    if format.mask & !known != 0 {
        return Err(Error::of(
            "format.mask",
            "bits",
            format!("format.mask has bits {:#x}, which aren't MIMI_NUMBER_FORMAT_…_BIT", format.mask & !known),
        ));
    }
    let style =
        match if format.mask & MIMI_NUMBER_FORMAT_STYLE_BIT != 0 { format.style } else { MIMI_NUMBER_STYLE_DECIMAL } {
            MIMI_NUMBER_STYLE_DECIMAL => NumberStyle::Decimal,
            MIMI_NUMBER_STYLE_PERCENT => NumberStyle::Percent,
            MIMI_NUMBER_STYLE_CURRENCY => {
                let code = unsafe { crate::text(format.currency, "format.currency")? };
                if code.len() != 3 || !code.bytes().all(|b| b.is_ascii_alphabetic()) {
                    return Err(Error::of(
                        "format.currency",
                        "code",
                        format!("format.currency is {code:?}: a currency is its ISO 4217 code, three letters (EUR)"),
                    ));
                }
                let display = match format.currencyDisplay {
                    MIMI_CURRENCY_DISPLAY_SYMBOL => CurrencyDisplay::Symbol,
                    MIMI_CURRENCY_DISPLAY_CODE => CurrencyDisplay::Code,
                    MIMI_CURRENCY_DISPLAY_NAME => CurrencyDisplay::Name,
                    other => {
                        return Err(Error::of(
                            "format.currencyDisplay",
                            "enum",
                            format!("format.currencyDisplay is {other}, which isn't a MimiCurrencyDisplay"),
                        ));
                    }
                };
                NumberStyle::Currency { code: code.to_ascii_uppercase(), display }
            }
            other => {
                return Err(Error::of(
                    "format.style",
                    "enum",
                    format!("format.style is {other}, which isn't a MimiNumberStyle"),
                ));
            }
        };
    let field = |bit: MimiNumberFormatFlags, value: u32, range: std::ops::RangeInclusive<u32>, what: &str| {
        if format.mask & bit == 0 {
            return Ok(None);
        }
        if !range.contains(&value) {
            return Err(Error::of(
                what,
                "range",
                format!("{what} is {value}: it's from {} to {}", range.start(), range.end()),
            ));
        }
        Ok(Some(value as usize))
    };
    let made = NumberFormat {
        style,
        grouping: format.mask & MIMI_NUMBER_FORMAT_USE_GROUPING_BIT == 0 || format.useGrouping != MIMI_FALSE,
        minimum_integer_digits: field(
            MIMI_NUMBER_FORMAT_MINIMUM_INTEGER_DIGITS_BIT,
            format.minimumIntegerDigits,
            1..=21,
            "format.minimumIntegerDigits",
        )?,
        minimum_fraction_digits: field(
            MIMI_NUMBER_FORMAT_MINIMUM_FRACTION_DIGITS_BIT,
            format.minimumFractionDigits,
            0..=100,
            "format.minimumFractionDigits",
        )?,
        maximum_fraction_digits: field(
            MIMI_NUMBER_FORMAT_MAXIMUM_FRACTION_DIGITS_BIT,
            format.maximumFractionDigits,
            0..=100,
            "format.maximumFractionDigits",
        )?,
        minimum_significant_digits: field(
            MIMI_NUMBER_FORMAT_MINIMUM_SIGNIFICANT_DIGITS_BIT,
            format.minimumSignificantDigits,
            1..=21,
            "format.minimumSignificantDigits",
        )?,
        maximum_significant_digits: field(
            MIMI_NUMBER_FORMAT_MAXIMUM_SIGNIFICANT_DIGITS_BIT,
            format.maximumSignificantDigits,
            1..=21,
            "format.maximumSignificantDigits",
        )?,
    };
    for (min, max, what) in [
        (made.minimum_fraction_digits, made.maximum_fraction_digits, "format.minimumFractionDigits"),
        (made.minimum_significant_digits, made.maximum_significant_digits, "format.minimumSignificantDigits"),
    ] {
        if let (Some(min), Some(max)) = (min, max)
            && min > max
        {
            return Err(Error::of(what, "order", format!("{what} is {min}, more than its maximum, {max}")));
        }
    }
    Ok(made)
}
