//! A plug-in's translations, over the C API. A plug-in's library has its
//! own copy of mitsuami-model, with no `Ui` of its own to translate with:
//! its catalogs go to the host (`mimiSetExtensionLocales`, a domain per
//! extension) and its messages come back formatted by it
//! (`mimiTranslateExtension`, or `mimiTranslate` for the app's). So
//! numbers and dates are the host's platform's (`mimiFormatNumber` and
//! `mimiFormatDateTime` outside messages), and the language is the host
//! app's, heard as it changes.

use std::cell::RefCell;
use std::ffi::{CString, c_char};

use mitsuami_model::l10n::{
    Arg, ArgValue, CurrencyDisplay, DateTimeFormat, DateTimeStyle, HostTranslator, LanguageIdentifier, Locales,
    NumberFormat, NumberStyle, PlatformLocale, parse_tag,
};
use mitsuami_sys as sys;

/// The host's translations, as an instance's calls reach them.
#[doc(hidden)]
pub struct OverCalls {
    api: &'static sys::Api,
    instance: sys::MimiInstance,
    /// The host app's language, as last heard.
    language: RefCell<Option<LanguageIdentifier>>,
}

impl OverCalls {
    pub fn new(api: &'static sys::Api, instance: sys::MimiInstance) -> OverCalls {
        let over = OverCalls { api, instance, language: RefCell::default() };
        over.heard(None);
        over
    }

    /// The host app's language is now `language`, or what
    /// `mimiGetLanguage` says.
    pub fn heard(&self, language: Option<String>) {
        let language = language.or_else(|| self.host_language());
        *self.language.borrow_mut() = language.as_deref().and_then(parse_tag);
    }

    fn host_language(&self) -> Option<String> {
        let get = self.api.mimiGetLanguage;
        two_call(|capacity, count, buffer| unsafe { get(self.instance, capacity, count, buffer) })
    }
}

impl HostTranslator for OverCalls {
    fn language(&self) -> Option<LanguageIdentifier> {
        self.language.borrow().clone()
    }

    fn set_domain_locales(&self, domain: &str, locales: &Locales) {
        // What can't cross (a NUL in a file) crosses empty, and the host
        // says what's missing as each message is asked for.
        let files: Vec<(CString, CString)> =
            locales.sources().map(|(language, source)| (c(&language.to_string()), c(source))).collect();
        let pointers: Vec<sys::MimiLocale> = files
            .iter()
            .map(|(language, source)| sys::MimiLocale { language: language.as_ptr(), source: source.as_ptr() })
            .collect();
        let fallback = locales.fallback_language().map(|f| c(&f.to_string()));
        let (name, set) = (c(domain), self.api.mimiSetExtensionLocales);
        // A refusal is said by the library, to the instance's messenger.
        let _ = unsafe {
            set(
                self.instance,
                name.as_ptr(),
                u32::try_from(pointers.len()).unwrap_or(u32::MAX),
                pointers.as_ptr(),
                fallback.as_ref().map_or(std::ptr::null(), |f| f.as_ptr()),
            )
        };
    }

    fn translate(&self, domain: Option<&str>, id: &str, args: &[(&str, Arg)]) -> String {
        let names: Vec<CString> = args.iter().map(|(name, _)| c(name)).collect();
        let strings: Vec<Option<CString>> = args
            .iter()
            .map(|(_, arg)| match arg.value() {
                ArgValue::String(s) => Some(c(s)),
                _ => None,
            })
            .collect();
        let c_args: Vec<sys::MimiTranslationArg> = args
            .iter()
            .zip(&names)
            .zip(&strings)
            .map(|(((_, arg), name), string)| {
                let (arg_type, number) = match arg.value() {
                    ArgValue::String(_) => (sys::MIMI_TRANSLATION_ARG_TYPE_STRING, 0.0),
                    ArgValue::Number(n) => (sys::MIMI_TRANSLATION_ARG_TYPE_NUMBER, n),
                    ArgValue::Date(time) => {
                        let seconds = time.duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64());
                        (sys::MIMI_TRANSLATION_ARG_TYPE_DATE, seconds)
                    }
                    ArgValue::None => (sys::MIMI_TRANSLATION_ARG_TYPE_NONE, 0.0),
                };
                sys::MimiTranslationArg {
                    name: name.as_ptr(),
                    argType: arg_type,
                    string: string.as_ref().map_or(std::ptr::null(), |s| s.as_ptr()),
                    number,
                }
            })
            .collect();
        let (c_id, count) = (c(id), u32::try_from(c_args.len()).unwrap_or(u32::MAX));
        let text = match domain {
            Some(domain) => {
                let (name, call) = (c(domain), self.api.mimiTranslateExtension);
                two_call(|capacity, out, buffer| unsafe {
                    call(self.instance, name.as_ptr(), c_id.as_ptr(), count, c_args.as_ptr(), capacity, out, buffer)
                })
            }
            None => {
                let call = self.api.mimiTranslate;
                two_call(|capacity, out, buffer| unsafe {
                    call(self.instance, c_id.as_ptr(), count, c_args.as_ptr(), capacity, out, buffer)
                })
            }
        };
        // Refused (said by the library): the id, as a missing message is.
        text.unwrap_or_else(|| id.to_owned())
    }
}

/// The host's platform writes numbers and dates, as it does the host
/// app's.
impl PlatformLocale for OverCalls {
    /// The host app's language: the user's are the host's to choose from.
    fn languages(&self) -> Vec<String> {
        self.language.borrow().iter().map(|l| l.to_string()).collect()
    }

    fn format_number(&self, value: f64, format: &NumberFormat) -> Option<String> {
        let (style, code, display) = match &format.style {
            NumberStyle::Decimal => (sys::MIMI_NUMBER_STYLE_DECIMAL, None, sys::MIMI_CURRENCY_DISPLAY_SYMBOL),
            NumberStyle::Percent => (sys::MIMI_NUMBER_STYLE_PERCENT, None, sys::MIMI_CURRENCY_DISPLAY_SYMBOL),
            NumberStyle::Currency { code, display } => (
                sys::MIMI_NUMBER_STYLE_CURRENCY,
                Some(c(code)),
                match display {
                    CurrencyDisplay::Symbol => sys::MIMI_CURRENCY_DISPLAY_SYMBOL,
                    CurrencyDisplay::Code => sys::MIMI_CURRENCY_DISPLAY_CODE,
                    CurrencyDisplay::Name => sys::MIMI_CURRENCY_DISPLAY_NAME,
                },
            ),
        };
        let mut info = sys::MimiNumberFormat {
            mask: sys::MIMI_NUMBER_FORMAT_STYLE_BIT | sys::MIMI_NUMBER_FORMAT_USE_GROUPING_BIT,
            style,
            currency: code.as_ref().map_or(std::ptr::null(), |c| c.as_ptr()),
            currencyDisplay: display,
            useGrouping: if format.grouping { sys::MIMI_TRUE } else { sys::MIMI_FALSE },
            ..Default::default()
        };
        // Each digit count the format gives, in the range the call takes.
        let digits = [
            (format.minimum_integer_digits, sys::MIMI_NUMBER_FORMAT_MINIMUM_INTEGER_DIGITS_BIT, 1, 21),
            (format.minimum_fraction_digits, sys::MIMI_NUMBER_FORMAT_MINIMUM_FRACTION_DIGITS_BIT, 0, 100),
            (format.maximum_fraction_digits, sys::MIMI_NUMBER_FORMAT_MAXIMUM_FRACTION_DIGITS_BIT, 0, 100),
            (format.minimum_significant_digits, sys::MIMI_NUMBER_FORMAT_MINIMUM_SIGNIFICANT_DIGITS_BIT, 1, 21),
            (format.maximum_significant_digits, sys::MIMI_NUMBER_FORMAT_MAXIMUM_SIGNIFICANT_DIGITS_BIT, 1, 21),
        ];
        let mut values = [0u32; 5];
        for (i, (given, bit, min, max)) in digits.into_iter().enumerate() {
            if let Some(n) = given {
                info.mask |= bit;
                values[i] = (n as u32).clamp(min, max);
            }
        }
        [
            info.minimumIntegerDigits,
            info.minimumFractionDigits,
            info.maximumFractionDigits,
            info.minimumSignificantDigits,
            info.maximumSignificantDigits,
        ] = values;
        // The call refuses a minimum past its maximum; the model raises the
        // maximum to it, so that's what's sent.
        let both = |min_bit, max_bit| info.mask & min_bit != 0 && info.mask & max_bit != 0;
        if both(
            sys::MIMI_NUMBER_FORMAT_MINIMUM_FRACTION_DIGITS_BIT,
            sys::MIMI_NUMBER_FORMAT_MAXIMUM_FRACTION_DIGITS_BIT,
        ) {
            info.maximumFractionDigits = info.maximumFractionDigits.max(info.minimumFractionDigits);
        }
        if both(
            sys::MIMI_NUMBER_FORMAT_MINIMUM_SIGNIFICANT_DIGITS_BIT,
            sys::MIMI_NUMBER_FORMAT_MAXIMUM_SIGNIFICANT_DIGITS_BIT,
        ) {
            info.maximumSignificantDigits = info.maximumSignificantDigits.max(info.minimumSignificantDigits);
        }
        let call = self.api.mimiFormatNumber;
        two_call(|capacity, out, buffer| unsafe { call(self.instance, value, &info, capacity, out, buffer) })
    }

    fn format_date_time(&self, time: std::time::SystemTime, format: &DateTimeFormat) -> Option<String> {
        let style = |style: Option<DateTimeStyle>| match style {
            None => sys::MIMI_DATE_TIME_STYLE_NONE,
            Some(DateTimeStyle::Short) => sys::MIMI_DATE_TIME_STYLE_SHORT,
            Some(DateTimeStyle::Medium) => sys::MIMI_DATE_TIME_STYLE_MEDIUM,
            Some(DateTimeStyle::Long) => sys::MIMI_DATE_TIME_STYLE_LONG,
            Some(DateTimeStyle::Full) => sys::MIMI_DATE_TIME_STYLE_FULL,
        };
        let info = sys::MimiDateTimeFormat {
            dateStyle: style(format.date),
            timeStyle: style(format.time),
            ..Default::default()
        };
        let seconds = time.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs_f64();
        let call = self.api.mimiFormatDateTime;
        two_call(|capacity, out, buffer| unsafe { call(self.instance, seconds, &info, capacity, out, buffer) })
    }
}

/// A string by the two-call idiom: the size, then the text.
fn two_call(call: impl Fn(u32, *mut u32, *mut c_char) -> sys::MimiResult) -> Option<String> {
    let mut count = 0;
    if call(0, &mut count, std::ptr::null_mut()) != sys::MIMI_SUCCESS {
        return None;
    }
    let mut bytes = vec![0u8; count as usize];
    if call(count, &mut count, bytes.as_mut_ptr().cast()) != sys::MIMI_SUCCESS {
        return None;
    }
    let end = bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len());
    Some(String::from_utf8_lossy(&bytes[..end]).into_owned())
}

/// `text` for C, its NULs taken out.
fn c(text: &str) -> CString {
    CString::new(text.replace('\0', "")).unwrap_or_default()
}
