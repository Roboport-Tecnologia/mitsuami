//! Localization.

use super::*;

/// One language's translations: its tag (`pt-BR`) and a Fluent file's text.
/// A language can come more than once, a file each.
#[repr(C)]
pub struct MitsuamiLocale {
    pub language: MitsuamiStr,
    pub source: MitsuamiStr,
}

/// The app's translations, and the language shown when none of the user's
/// is there (empty: the first one given). The app's language is chosen
/// from them: the first of the user's they have, or the one
/// `mitsuami_set_language` asked for. mitsuami's own strings (the app
/// menu, an alert's OK) follow it. False, with nothing changed, if a tag
/// isn't a language or a text isn't Fluent.
///
/// # Safety
/// `locales` points to `count` locales, their strings as [`string`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_set_locales(
    locales: *const MitsuamiLocale,
    count: usize,
    fallback: MitsuamiStr,
) -> bool {
    guard(|| {
        ui()?;
        let locales = if count == 0 { &[][..] } else { unsafe { std::slice::from_raw_parts(locales, count) } };
        let mut all = mitsuami::core::l10n::Locales::new();
        for locale in locales {
            let (language, source) = unsafe {
                (string(locale.language.ptr, locale.language.len)?, string(locale.source.ptr, locale.source.len)?)
            };
            if mitsuami::core::l10n::parse_tag(&language).is_none() {
                return Err(format!("{language:?} isn't a language tag"));
            }
            all = all.add(&language, source);
        }
        let fallback = unsafe { string(fallback.ptr, fallback.len)? };
        if !fallback.is_empty() {
            all = all.fallback(&fallback);
        }
        mitsuami::core::l10n::set_locales(all);
        Ok(())
    })
    .is_some()
}

/// Shows the app in this language (the one of its languages that best
/// matches it), in place of the user's, as an in-app language setting
/// does; empty goes back to the user's. Every message, the layout's
/// direction and mitsuami's own strings follow right away.
///
/// # Safety
/// The tag is as [`string`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_set_language(language: MitsuamiStr) -> bool {
    guard(|| {
        ui()?;
        let language = unsafe { string(language.ptr, language.len)? };
        mitsuami::core::l10n::set_language((!language.is_empty()).then_some(language.as_str()));
        Ok(())
    })
    .is_some()
}

thread_local! {
    /// What `mitsuami_tr` and `mitsuami_language` last gave.
    pub(crate) static TRANSLATED: RefCell<String> = const { RefCell::new(String::new()) };
}

pub(crate) fn hand_out(text: String, ptr: *mut *const u8) -> usize {
    TRANSLATED.with(|t| {
        *t.borrow_mut() = text;
        let t = t.borrow();
        unsafe { *ptr = t.as_ptr() };
        t.len()
    })
}

/// The app's language, as a tag: its length, with `*ptr` set to its bytes,
/// valid until the next call to this or `mitsuami_tr`.
///
/// # Safety
/// `ptr` is valid for a write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_language(ptr: *mut *const u8) -> usize {
    hand_out(mitsuami::core::l10n::language().to_string(), ptr)
}

/// A value passed to a message: `Text` (`text`), `Number` (`number`, which
/// selects plural forms, and which the platform writes) or `Date`
/// (`number` seconds since 1970), 0 to 2.
#[repr(C)]
pub struct MitsuamiArg {
    pub name: MitsuamiStr,
    pub kind: u32,
    pub text: MitsuamiStr,
    pub number: f64,
}

/// A message in the app's language (`id.attribute` for an attribute), with
/// its arguments: its length, with `*ptr` set to its UTF-8, valid until the
/// next call to this or `mitsuami_language`. A message missing from every
/// language is its id. Set texts again when the language changes
/// (`mitsuami_on_language_changed`).
///
/// # Safety
/// The strings are as [`string`] says, `args` points to `count` arguments,
/// and `ptr` is valid for a write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_tr(
    id: MitsuamiStr,
    args: *const MitsuamiArg,
    count: usize,
    ptr: *mut *const u8,
) -> usize {
    use mitsuami::core::l10n::ToArg;
    let text = guard(|| {
        let id = unsafe { string(id.ptr, id.len)? };
        let args = if count == 0 { &[][..] } else { unsafe { std::slice::from_raw_parts(args, count) } };
        let mut values = Vec::with_capacity(args.len());
        for arg in args {
            let name = unsafe { string(arg.name.ptr, arg.name.len)? };
            let value = match arg.kind {
                0 => unsafe { string(arg.text.ptr, arg.text.len)? }.to_arg(),
                1 => arg.number.to_arg(),
                2 if arg.number.is_finite() && arg.number >= 0.0 => {
                    (std::time::UNIX_EPOCH + std::time::Duration::from_secs_f64(arg.number)).to_arg()
                }
                kind => return Err(format!("bad argument kind {kind}")),
            };
            values.push((name, value));
        }
        let pairs: Vec<(&str, mitsuami::core::l10n::Arg)> =
            values.iter().map(|(name, value)| (name.as_str(), value.clone())).collect();
        Ok(mitsuami::core::l10n::tr(&id, &pairs))
    });
    hand_out(text.unwrap_or_default(), ptr)
}

/// Calls `callback(user, language, len)` with the app's language now and
/// whenever it changes (the user's settings, `mitsuami_set_language`, new
/// translations): for the app to set its texts again. Returns the
/// observer, stopped with `mitsuami_unobserve`; 0 if it fails.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_on_language_changed(
    callback: extern "C" fn(*mut c_void, *const u8, usize),
    user: *mut c_void,
) -> u64 {
    let user = user as usize;
    guard(|| {
        ui()?;
        let observer = NEXT_OBSERVER.with(|n| n.replace(n.get() + 1));
        let owner = Owner::new_root();
        let call = move |language: &str| {
            if guard(|| {
                callback(user as *mut c_void, language.as_ptr(), language.len());
                Ok(())
            })
            .is_none()
            {
                eprintln!("mitsuami: a language callback panicked");
            }
        };
        // An effect, not a watch: it runs again for new translations in the
        // same language too, as `language()` tracks every change of them.
        owner.with(|| mitsuami::reactive::effect(move || call(&mitsuami::core::l10n::language().to_string())));
        OBSERVERS.with(|o| o.borrow_mut().insert(observer, owner));
        Ok(observer)
    })
    .unwrap_or(0)
}
