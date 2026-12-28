//! Localization, with [Project Fluent](https://projectfluent.org).
//!
//! The app's translations are Fluent files, one set per language
//! ([`Locales`], usually made by `locales!`). The core picks the app's
//! language from the user's, as the platform lists them, and every
//! message, number and date follows it:
//!
//! ```ignore
//! // locales/en-US/app.ftl:
//! //   files-selected = { $count ->
//! //       [one] One file selected
//! //      *[other] { $count } files selected
//! //   }
//! view! { <Text>{t!("files-selected", count = selected.get().len())}</Text> }
//! ```
//!
//! [`t!`](crate::t) makes a closure, so the text follows the language and
//! the arguments' signals; [`tr!`](crate::tr) gives the string once.
//! Numbers and dates in messages are written by the platform, the way the
//! user's region writes them. A right-to-left language lays the app out
//! right to left, native controls and window chrome included.
//!
//! A library of views, a plug-in among them, has catalogs of its own: a
//! domain, named as its extension is (`MIMI_ROP_extras`), kept apart from
//! the app's so their ids can't meet. It follows the app's language where
//! it has a translation for it. Its views translate from it inside
//! [`with_domain`]:
//!
//! ```ignore
//! l10n::set_domain_locales("MIMI_ROP_extras", locales!("../locales"));
//! l10n::with_domain("MIMI_ROP_extras", || view! { <Text>{t!("characters", count = 3)}</Text> }.build(ui))
//! ```

mod format;

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::{Rc, Weak};
use std::time::SystemTime;

use fluent_bundle::bundle::FluentBundle;
use fluent_bundle::{FluentArgs, FluentResource, FluentValue};
use fluent_langneg::{NegotiationStrategy, negotiate_languages};
use mitsuami_reactive::{Computed, Owner, Signal, signal};
use unic_langid::CharacterDirection;

pub use format::{
    CurrencyDisplay, DateTimeFormat, DateTimeStyle, NegativeSign, NumberFormat, NumberStyle, NumberSymbols,
    PlatformLocale, basic_date_time, basic_number, format_date_time, format_number, format_number_with, rounded,
};
pub use unic_langid::LanguageIdentifier;

/// The language mitsuami's own strings are written in, and the last one
/// every app falls back to.
const TOOLKIT_LANGUAGE: &str = "en-US";
const TOOLKIT_STRINGS: &str = include_str!("../../locales/en-US/mitsuami.ftl");

/// The app's translations: Fluent files, per language. `locales!` makes
/// one from a folder at compile time, checking each file's syntax.
///
/// ```ignore
/// Locales::new()
///     .fallback("en-US")
///     .add("en-US", include_str!("../locales/en-US/app.ftl"))
///     .add("pt-BR", include_str!("../locales/pt-BR/app.ftl"))
/// ```
#[derive(Clone, Default)]
pub struct Locales {
    fallback: Option<LanguageIdentifier>,
    resources: Vec<(LanguageIdentifier, Rc<FluentResource>)>,
}

impl std::fmt::Debug for Locales {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Locales").field("fallback", &self.fallback).field("languages", &self.languages()).finish()
    }
}

impl Locales {
    pub fn new() -> Locales {
        Locales::default()
    }

    /// The language shown when none of the user's is there, and where a
    /// message missing from theirs is looked up. Without one, or one the
    /// app has no files for, the first language added.
    ///
    /// # Panics
    /// If `language` isn't a language tag.
    pub fn fallback(mut self, language: &str) -> Locales {
        self.fallback =
            Some(parse_tag(language).unwrap_or_else(|| panic!("mitsuami: {language:?} isn't a language tag")));
        self
    }

    /// Adds a Fluent file's text to a language.
    ///
    /// # Panics
    /// If `language` isn't a language tag, or the text isn't Fluent.
    pub fn add(self, language: &str, source: impl Into<String>) -> Locales {
        self.add_file(language, "(source)", source)
    }

    /// [`add`](Locales::add), naming the file in errors.
    pub fn add_file(self, language: &str, file: &str, source: impl Into<String>) -> Locales {
        self.try_add(language, source).unwrap_or_else(|why| panic!("mitsuami: {file} ({language}): {why}"))
    }

    /// [`add`](Locales::add), with what's wrong as an error rather than a
    /// panic: for text the app is handed at run time (the C API's).
    pub fn try_add(mut self, language: &str, source: impl Into<String>) -> Result<Locales, String> {
        let tag = parse_tag(language).ok_or_else(|| format!("{language:?} isn't a language tag"))?;
        let source = source.into();
        check_nesting(&source)?;
        let resource =
            FluentResource::try_new(source).map_err(|(_, errors)| format!("it isn't valid Fluent: {errors:?}"))?;
        self.resources.push((tag, Rc::new(resource)));
        Ok(self)
    }

    /// The language [`fallback`](Locales::fallback) named, if it did.
    pub fn fallback_language(&self) -> Option<&LanguageIdentifier> {
        self.fallback.as_ref()
    }

    /// Each file's language and Fluent source, in the order they were
    /// added: what crosses the C API to a plug-in's host.
    #[doc(hidden)]
    pub fn sources(&self) -> impl Iterator<Item = (&LanguageIdentifier, &str)> {
        self.resources.iter().map(|(language, resource)| (language, resource.source()))
    }

    /// The languages it has, in the order they were added.
    pub fn languages(&self) -> Vec<LanguageIdentifier> {
        let mut languages: Vec<LanguageIdentifier> = Vec::new();
        for (language, _) in &self.resources {
            if !languages.contains(language) {
                languages.push(language.clone());
            }
        }
        languages
    }
}

/// How deep placeables and calls may nest in a Fluent file. Fluent's parser
/// recurses for each level, so a deep one would overflow the stack,
/// which can't be caught; no translation nests more than a few.
const MAX_NESTING: usize = 64;

/// An error if `source` nests placeables (`{ { … } }`), selectors' variants
/// or calls (`F(G(…))`) past [`MAX_NESTING`], as Fluent's grammar reads
/// them: braces in comments and string literals don't nest, nor do
/// parentheses in text. Where a broken file leaves the two reading it
/// differently, this one counts more, never fewer: once an entry may have
/// been left unfinished (a line starts one while a placeable is open, and
/// the parser skips to it), what a string literal holds counts too, as the
/// parser may be reading it as text.
fn check_nesting(source: &str) -> Result<(), String> {
    #[derive(Clone, Copy, PartialEq)]
    enum In {
        /// A placeable's expression.
        Expression,
        /// A call's arguments.
        Call,
        /// A selector's variants: text, as a message's is.
        Variants,
    }
    let mut stack: Vec<In> = Vec::new();
    // A string literal's openers so far: it ends at its quote or its line.
    let mut literal: Option<usize> = None;
    let (mut escaped, mut comment, mut line_start, mut previous) = (false, false, true, '\n');
    let mut unsure = false;
    let deep = |depth: usize| {
        (depth > MAX_NESTING).then(|| format!("it nests placeables or calls more than {MAX_NESTING} deep"))
    };
    for c in source.chars() {
        let starts = std::mem::replace(&mut line_start, c == '\n');
        let before = std::mem::replace(&mut previous, c);
        if comment {
            comment = c != '\n';
            continue;
        }
        if let Some(openers) = literal.as_mut() {
            match c {
                '\n' => literal = None,
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => literal = None,
                '{' | '(' if unsure => {
                    *openers += 1;
                    if let Some(why) = deep(stack.len() + *openers) {
                        return Err(why);
                    }
                }
                _ => {}
            }
            continue;
        }
        let top = stack.last().copied();
        if starts && top.is_some() && (c.is_ascii_alphabetic() || c == '-' || c == '#') {
            unsure = true;
        }
        match (top, c) {
            (None, '#') if starts => comment = true,
            (Some(In::Expression | In::Call), '"') => literal = Some(0),
            (_, '{') => stack.push(In::Expression),
            (Some(In::Expression | In::Call), '(') => stack.push(In::Call),
            (Some(In::Call), ')') | (Some(In::Expression | In::Variants), '}') => _ = stack.pop(),
            (Some(In::Expression), '>') if before == '-' => *stack.last_mut().expect("the top") = In::Variants,
            _ => {}
        }
        if let Some(why) = deep(stack.len()) {
            return Err(why);
        }
    }
    Ok(())
}

/// A value passed to a message: a string, a number (which selects plural
/// forms, and which the platform writes), or a date ([`SystemTime`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Arg(FluentValue<'static>);

/// What an [`Arg`] holds, for code that passes it on: a plug-in's model
/// to its host, over the C API.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ArgValue<'a> {
    String(&'a str),
    Number(f64),
    Date(SystemTime),
    None,
}

impl Arg {
    #[doc(hidden)]
    pub fn value(&self) -> ArgValue<'_> {
        match &self.0 {
            FluentValue::String(s) => ArgValue::String(s),
            FluentValue::Number(n) => ArgValue::Number(n.value),
            FluentValue::Custom(custom) => match custom.as_any().downcast_ref::<format::DateTimeArg>() {
                Some(date) => ArgValue::Date(date.time),
                None => ArgValue::None,
            },
            FluentValue::None | FluentValue::Error => ArgValue::None,
        }
    }
}

/// What can be passed to a message in [`t!`](crate::t) and
/// [`tr!`](crate::tr). A signal passes its value, and is tracked.
pub trait ToArg {
    fn to_arg(&self) -> Arg;
}

impl ToArg for Arg {
    fn to_arg(&self) -> Arg {
        self.clone()
    }
}

impl<T: ToArg + ?Sized> ToArg for &T {
    fn to_arg(&self) -> Arg {
        (**self).to_arg()
    }
}

impl ToArg for str {
    fn to_arg(&self) -> Arg {
        Arg(FluentValue::String(self.to_owned().into()))
    }
}

impl ToArg for String {
    fn to_arg(&self) -> Arg {
        self.as_str().to_arg()
    }
}

impl ToArg for std::borrow::Cow<'_, str> {
    fn to_arg(&self) -> Arg {
        self.as_ref().to_arg()
    }
}

impl ToArg for char {
    fn to_arg(&self) -> Arg {
        self.to_string().to_arg()
    }
}

/// `"true"` or `"false"`, to select on: `[true] … *[false] …`.
impl ToArg for bool {
    fn to_arg(&self) -> Arg {
        self.to_string().to_arg()
    }
}

macro_rules! number_args {
    ($($t:ty),*) => {$(
        impl ToArg for $t {
            fn to_arg(&self) -> Arg {
                Arg(FluentValue::from(*self))
            }
        }
    )*};
}

number_args!(i8, i16, i32, i64, isize, u8, u16, u32, u64, usize, f32, f64);

impl ToArg for SystemTime {
    fn to_arg(&self) -> Arg {
        Arg(FluentValue::Custom(Box::new(format::DateTimeArg { time: *self, format: DateTimeFormat::default() })))
    }
}

/// `None` is no value: a selector's default variant, an empty placeable.
impl<T: ToArg> ToArg for Option<T> {
    fn to_arg(&self) -> Arg {
        match self {
            Some(value) => value.to_arg(),
            None => Arg(FluentValue::None),
        }
    }
}

impl<T: ToArg + 'static> ToArg for Signal<T> {
    fn to_arg(&self) -> Arg {
        self.with(|value| value.to_arg())
    }
}

impl<T: ToArg + Clone + 'static> ToArg for Computed<T> {
    fn to_arg(&self) -> Arg {
        self.get().to_arg()
    }
}

/// A message as a closure, for any text a view shows: it follows the app's
/// language, and the signals the arguments read.
///
/// ```ignore
/// <Text>{t!("greeting", name = user.get().name)}</Text>
/// <Button>{t!("save")}</Button>
/// <TextInput placeholder=t!("search.placeholder")/>
/// ```
///
/// `id.attribute` is one of a message's attributes. Arguments are
/// anything [`ToArg`]: strings, numbers (which select plural forms, and
/// which the platform writes, as the user's region writes them), dates
/// ([`SystemTime`]), signals. Each is evaluated again in the closure.
///
/// The message is the [domain](with_domain)'s the closure is made in, so
/// a text the app hands a library's view stays the app's.
#[macro_export]
macro_rules! t {
    ($id:expr $(, $name:ident = $value:expr)* $(,)?) => {{
        let domain = $crate::l10n::domain();
        move || {
            $crate::l10n::tr_from(
                domain,
                ::core::convert::AsRef::<str>::as_ref(&$id),
                &[$((::core::stringify!($name), $crate::l10n::ToArg::to_arg(&$value))),*],
            )
        }
    }};
}

/// A message as a `String`, now, for text that isn't a view's: an alert's,
/// a file name. Read in a closure or an effect, it follows the language
/// there. See [`t!`](crate::t).
#[macro_export]
macro_rules! tr {
    ($id:expr $(, $name:ident = $value:expr)* $(,)?) => {
        $crate::l10n::tr(
            ::core::convert::AsRef::<str>::as_ref(&$id),
            &[$((::core::stringify!($name), $crate::l10n::ToArg::to_arg(&$value))),*],
        )
    };
}

/// A message in the app's language; `id.attribute` for an attribute. A
/// message missing from every language is its id, and an error (which
/// fails tests). Tracked: an effect that reads it runs again when the
/// language changes. Inside [`with_domain`], the domain's message. Use
/// [`t!`](crate::t) or [`tr!`](crate::tr).
pub fn tr(id: &str, args: &[(&str, Arg)]) -> String {
    tr_from(domain(), id, args)
}

/// [`tr`](fn@tr) in a domain's catalogs (see [`set_domain_locales`]), wherever
/// it's called.
pub fn tr_in(domain: &str, id: &str, args: &[(&str, Arg)]) -> String {
    tr_from(Some(domain), id, args)
}

/// [`tr`] in `domain`, or the app's with none: what [`t!`](crate::t)
/// calls with the domain it was made in.
#[doc(hidden)]
pub fn tr_from(domain: Option<&str>, id: &str, args: &[(&str, Arg)]) -> String {
    if let Some(l10n) = active() {
        let _ = l10n.version.get();
        return match domain {
            Some(domain) => l10n.format_in(domain, id, args),
            None => l10n.format(id, args),
        };
    }
    match host() {
        Some(host) => {
            let _ = host.version.get();
            host.translator.translate(domain, id, args)
        }
        None => id.to_owned(),
    }
}

/// A library's catalogs: messages its views look up inside
/// [`with_domain`], or with [`tr_in`], apart from the app's. `domain` is
/// the library's extension's name (`MIMI_ROP_extras`), or a name of the
/// same form for a library that isn't one. Its language is the app's
/// where it has a translation for it, else the first of the user's it
/// has, then its fallback. Numbers and dates are written by the platform,
/// as the app's are. Setting them again replaces them.
///
/// In a plug-in's library they go to its host, over the C API
/// (`mimiSetExtensionLocales`), which takes a domain only of an extension
/// the instance enabled.
pub fn set_domain_locales(domain: &str, locales: Locales) {
    if let Some(l10n) = active() {
        l10n.set_domain_locales(domain, locales);
    } else if let Some(host) = host() {
        host.translator.set_domain_locales(domain, &locales);
    }
}

/// Runs `f` in a new scope where [`t!`](crate::t) and [`tr!`](crate::tr)
/// look messages up in `domain`'s catalogs: what a library builds its
/// views in. The scope is the current one's, and goes with it.
pub fn with_domain<R>(domain: &str, f: impl FnOnce() -> R) -> R {
    let domain = intern(domain);
    let scope = Owner::new_child();
    scope.with(|| {
        mitsuami_reactive::provide(Domain(domain));
        f()
    })
}

/// The domain messages are looked up in here (see [`with_domain`]), or
/// `None` for the app's.
pub fn domain() -> Option<&'static str> {
    mitsuami_reactive::inject::<Domain>().map(|Domain(name)| name)
}

/// The domain a scope provides. A name is `'static` so a [`t!`](crate::t)
/// closure that holds it stays `Copy`.
#[derive(Clone, Copy)]
struct Domain(&'static str);

/// Each domain's name, once: there are a few per process.
fn intern(name: &str) -> &'static str {
    thread_local! {
        static NAMES: RefCell<HashSet<&'static str>> = RefCell::default();
    }
    NAMES.with(|names| {
        let mut names = names.borrow_mut();
        match names.get(name) {
            Some(name) => name,
            None => {
                let name: &'static str = Box::leak(name.to_owned().into_boxed_str());
                names.insert(name);
                name
            }
        }
    })
}

/// The app's language: the first of the user's it has (or the app asked
/// for with [`set_language`]), else its fallback. Tracked. In a plug-in's
/// library, its host app's.
pub fn language() -> LanguageIdentifier {
    if let Some(l10n) = active() {
        let _ = l10n.version.get();
        return l10n.state.borrow().chain[0].clone();
    }
    match host() {
        Some(host) => {
            let _ = host.version.get();
            host.translator.language().unwrap_or_else(toolkit_language)
        }
        None => toolkit_language(),
    }
}

/// Whether the app's language is written right to left, which lays the
/// app out right to left. Tracked.
pub fn is_right_to_left() -> bool {
    is_rtl(&language())
}

/// The languages the app has translations for. None in a plug-in's
/// library: they're its host app's.
pub fn available_languages() -> Vec<LanguageIdentifier> {
    active().map(|l10n| l10n.state.borrow().locales.languages()).unwrap_or_default()
}

/// Shows the app in this language (the one of its languages that best
/// matches it), in place of the user's: an in-app language setting, as
/// some apps have. `None` goes back to the user's. Every message, the
/// direction and mitsuami's own strings follow right away. The app's
/// alone: in a plug-in's library it does nothing.
pub fn set_language(language: Option<&str>) {
    if let Some(l10n) = active() {
        l10n.update(|state| state.requested = language.map(|l| vec![l.to_owned()]));
    }
}

/// Replaces the app's translations (`App::locales` gives the first), and
/// chooses its language from them again: translations the app loads
/// itself, say, or a story's. The app's alone: in a plug-in's library it
/// does nothing (a plug-in's go in a domain, [`set_domain_locales`]).
pub fn set_locales(locales: Locales) {
    if let Some(l10n) = active() {
        l10n.set_locales(locales);
    }
}

/// Tracks the language in the running effect, for code that builds text
/// without [`tr`] (menus, which backends title).
#[doc(hidden)]
pub fn track() {
    if let Some(l10n) = active() {
        let _ = l10n.version.get();
    } else if let Some(host) = host() {
        let _ = host.version.get();
    }
}

/// Whether this copy of the model has a localization of its own: a `Ui`'s
/// core made one. A plug-in's library's copy has none, and translates
/// with its host's ([`HostLocalization`]).
#[doc(hidden)]
pub fn has_localization() -> bool {
    active().is_some()
}

/// What a copy of the model with no localization of its own translates
/// with: in a plug-in's library, its host's over the C API (mitsuami-calls
/// gives it). The host formats, so numbers and dates are its platform's,
/// in messages and out of them (its [`PlatformLocale`]), and its language
/// is the host app's.
#[doc(hidden)]
pub trait HostTranslator: PlatformLocale {
    /// The host app's language, as last heard.
    fn language(&self) -> Option<LanguageIdentifier>;
    fn set_domain_locales(&self, domain: &str, locales: &Locales);
    /// `id` in `domain`'s catalogs, or the app's with none.
    fn translate(&self, domain: Option<&str>, id: &str, args: &[(&str, Arg)]) -> String;
}

/// A [`HostTranslator`] installed in this copy of the model, and the
/// version messages read, bumped as the host's language changes.
#[doc(hidden)]
pub struct HostLocalization {
    translator: Rc<dyn HostTranslator>,
    version: Signal<u64>,
    scope: Owner,
}

impl HostLocalization {
    /// Installs `translator` on this thread: the last installed is the one
    /// used, while it lives, as the last `Ui` made is.
    pub fn install(translator: Rc<dyn HostTranslator>) -> Rc<HostLocalization> {
        let scope = Owner::new_root();
        let version = scope.with(|| signal(0));
        let host = Rc::new(HostLocalization { translator, version, scope });
        HOST.with(|h| *h.borrow_mut() = Rc::downgrade(&host));
        host
    }

    /// The host's language or translations changed: messages are read
    /// again.
    pub fn changed(&self) {
        self.version.update(|v| *v += 1);
    }
}

impl Drop for HostLocalization {
    fn drop(&mut self) {
        self.scope.dispose();
    }
}

/// Parses a BCP 47 tag, or a POSIX locale name (`pt_BR.UTF-8@euro`), as
/// Linux lists them.
pub fn parse_tag(tag: &str) -> Option<LanguageIdentifier> {
    let tag = tag.split(['.', '@']).next().unwrap_or(tag).replace('_', "-");
    if tag.is_empty() || tag == "C" || tag == "POSIX" {
        return None;
    }
    tag.parse().ok()
}

#[doc(hidden)]
pub fn is_rtl(language: &LanguageIdentifier) -> bool {
    language.character_direction() == CharacterDirection::RTL
}

fn toolkit_language() -> LanguageIdentifier {
    TOOLKIT_LANGUAGE.parse().expect("a valid tag")
}

thread_local! {
    /// The localization of the app on this thread: the last `Ui` made.
    /// Backends' own strings and `tr!` outside any view look it up here.
    static ACTIVE: RefCell<Weak<Localization>> = const { RefCell::new(Weak::new()) };
    /// What a copy of the model with no `Ui` of its own translates with.
    static HOST: RefCell<Weak<HostLocalization>> = const { RefCell::new(Weak::new()) };
    static TOOLKIT: Rc<FluentResource> =
        Rc::new(FluentResource::try_new(TOOLKIT_STRINGS.to_owned()).expect("mitsuami.ftl is valid Fluent"));
}

fn active() -> Option<Rc<Localization>> {
    ACTIVE.with(|a| a.borrow().upgrade())
}

fn host() -> Option<Rc<HostLocalization>> {
    HOST.with(|h| h.borrow().upgrade())
}

/// What writes numbers and dates: the `Ui`'s backend, or in a plug-in's
/// library its host's platform, over the C API.
pub(crate) fn platform_locale() -> Option<Rc<dyn PlatformLocale>> {
    match active() {
        Some(l10n) => Some(l10n.platform.clone()),
        None => host().map(|host| host.translator.clone() as Rc<dyn PlatformLocale>),
    }
}

type Bundle = FluentBundle<Rc<FluentResource>, intl_memoizer::IntlLangMemoizer>;

/// `(language, right to left)`.
type OnChange = Rc<dyn Fn(&LanguageIdentifier, bool)>;

/// A `Ui`'s localization: the app's translations, the languages chosen
/// from them, and the bundles to format messages with.
#[doc(hidden)]
pub struct Localization {
    platform: Rc<dyn PlatformLocale>,
    state: RefCell<State>,
    /// Bumped when the language or the translations change: every message
    /// read in an effect tracks it.
    version: Signal<u64>,
    /// `version`'s scope, disposed with the `Ui`.
    scope: Owner,
    /// Tells the `Ui` the language changed.
    on_change: RefCell<Option<OnChange>>,
}

pub(crate) struct State {
    locales: Locales,
    /// The app's (or a test's) choice, in place of the user's languages.
    requested: Option<Vec<String>>,
    /// The languages messages are looked up in, in order; never empty.
    chain: Vec<LanguageIdentifier>,
    bundles: Vec<Bundle>,
    /// Libraries' catalogs, by domain, each with its own languages.
    domains: HashMap<String, DomainState>,
    /// Missing messages and formatting errors, for tests to fail on.
    errors: Vec<String>,
    reported: HashSet<String>,
}

/// A domain's catalogs, the languages chosen from them, and their bundles.
struct DomainState {
    locales: Locales,
    chain: Vec<LanguageIdentifier>,
    bundles: Vec<Bundle>,
}

impl Localization {
    #[doc(hidden)]
    pub fn new(platform: Rc<dyn PlatformLocale>) -> Rc<Localization> {
        let scope = Owner::new_root();
        let version = scope.with(|| signal(0));
        let mut state = State {
            locales: Locales::new(),
            requested: None,
            chain: Vec::new(),
            bundles: Vec::new(),
            domains: HashMap::new(),
            errors: Vec::new(),
            reported: HashSet::new(),
        };
        state.chain = negotiate(&state, &*platform);
        state.bundles = bundles(&mut state);
        let l10n = Rc::new(Localization {
            platform,
            state: RefCell::new(state),
            version,
            scope,
            on_change: RefCell::new(None),
        });
        ACTIVE.with(|a| *a.borrow_mut() = Rc::downgrade(&l10n));
        l10n
    }

    #[doc(hidden)]
    pub fn set_on_change(&self, f: impl Fn(&LanguageIdentifier, bool) + 'static) {
        *self.on_change.borrow_mut() = Some(Rc::new(f));
    }

    #[doc(hidden)]
    pub fn language(&self) -> LanguageIdentifier {
        self.state.borrow().chain[0].clone()
    }

    /// The language, tracked.
    #[doc(hidden)]
    pub fn current(&self) -> LanguageIdentifier {
        let _ = self.version.get();
        self.language()
    }

    /// Changes the translations or the languages asked for, and chooses
    /// again.
    pub(crate) fn update(&self, f: impl FnOnce(&mut State)) {
        let language = {
            let mut state = self.state.borrow_mut();
            f(&mut state);
            state.chain = negotiate(&state, &*self.platform);
            state.bundles = bundles(&mut state);
            // The domains follow the app's languages.
            let names: Vec<String> = state.domains.keys().cloned().collect();
            for name in names {
                choose_domain(&mut state, &*self.platform, &name);
            }
            state.chain[0].clone()
        };
        let on_change = self.on_change.borrow().clone();
        if let Some(on_change) = on_change {
            on_change(&language, is_rtl(&language));
        }
        self.version.update(|v| *v += 1);
    }

    #[doc(hidden)]
    pub fn set_locales(&self, locales: Locales) {
        self.update(|state| state.locales = locales);
    }

    /// Replaces a domain's catalogs and chooses its languages. The app's
    /// language stays, but messages are read again.
    #[doc(hidden)]
    pub fn set_domain_locales(&self, domain: &str, locales: Locales) {
        {
            let mut state = self.state.borrow_mut();
            let empty = DomainState { locales, chain: Vec::new(), bundles: Vec::new() };
            state.domains.insert(domain.to_owned(), empty);
            choose_domain(&mut state, &*self.platform, domain);
        }
        self.version.update(|v| *v += 1);
    }

    #[doc(hidden)]
    pub fn set_requested(&self, languages: Option<Vec<String>>) {
        self.update(|state| state.requested = languages);
    }

    #[doc(hidden)]
    pub fn take_errors(&self) -> Vec<String> {
        std::mem::take(&mut self.state.borrow_mut().errors)
    }

    fn format(&self, id: &str, args: &[(&str, Arg)]) -> String {
        let found = find(&self.state.borrow().bundles, id, args);
        match found {
            Some((text, errors)) => {
                if !errors.is_empty() {
                    self.report(format!("message {id:?}: {errors:?}"));
                }
                text
            }
            None => {
                let chain = self.state.borrow().chain.iter().map(|l| l.to_string()).collect::<Vec<_>>().join(", ");
                self.report(format!("no message {id:?} in {chain}"));
                id.to_owned()
            }
        }
    }

    /// A message of `domain`'s catalogs. One of mitsuami's own that the
    /// domain doesn't give is the app's, as everywhere else.
    fn format_in(&self, domain: &str, id: &str, args: &[(&str, Arg)]) -> String {
        // `None`: the domain has no catalogs at all.
        let (found, chain) = {
            let state = self.state.borrow();
            match state.domains.get(domain) {
                Some(d) => (find(&d.bundles, id, args), Some(d.chain.clone())),
                None => (None, None),
            }
        };
        if let Some((text, errors)) = found {
            if !errors.is_empty() {
                self.report(format!("{domain}: message {id:?}: {errors:?}"));
            }
            return text;
        }
        if is_toolkit_message(id.split_once('.').map_or(id, |(message, _)| message)) {
            return self.format(id, args);
        }
        match chain {
            Some(chain) => {
                let chain = chain.iter().map(|l| l.to_string()).collect::<Vec<_>>().join(", ");
                self.report(format!("{domain}: no message {id:?} in {chain}"));
            }
            None => self.report(format!("{domain}: no message {id:?}: the domain has no catalogs")),
        }
        id.to_owned()
    }

    fn report(&self, error: String) {
        // Once each: a message shown by an effect that runs often would
        // grow the list for as long as the app runs.
        let mut state = self.state.borrow_mut();
        if state.reported.insert(error.clone()) {
            eprintln!("mitsuami: {error}");
            state.errors.push(error);
        }
    }
}

/// `id` formatted by the first of `bundles` that has it, with the errors
/// formatting met.
fn find(bundles: &[Bundle], id: &str, args: &[(&str, Arg)]) -> Option<(String, Vec<fluent_bundle::FluentError>)> {
    let (message_id, attribute) = match id.split_once('.') {
        Some((message, attribute)) => (message, Some(attribute)),
        None => (id, None),
    };
    let mut fluent_args = FluentArgs::with_capacity(args.len());
    for (name, Arg(value)) in args {
        fluent_args.set(*name, value.clone());
    }
    bundles.iter().find_map(|bundle| {
        let message = bundle.get_message(message_id)?;
        let pattern = match attribute {
            Some(attribute) => message.get_attribute(attribute)?.value(),
            None => message.value()?,
        };
        let mut errors = Vec::new();
        let text = bundle.format_pattern(pattern, Some(&fluent_args), &mut errors).into_owned();
        Some((text, errors))
    })
}

/// Whether `id` is one of mitsuami's own messages.
fn is_toolkit_message(id: &str) -> bool {
    thread_local! {
        static OWN: Bundle = make_bundles(&[toolkit_language()], &Locales::new(), true, |_| ()).remove(0);
    }
    OWN.with(|own| own.has_message(id))
}

impl Drop for Localization {
    fn drop(&mut self) {
        self.scope.dispose();
    }
}

/// The app's languages the user prefers, in the user's order, then the
/// app's fallback, then mitsuami's own language for its strings.
fn negotiate(state: &State, platform: &dyn PlatformLocale) -> Vec<LanguageIdentifier> {
    let requested = state.requested.clone().unwrap_or_else(|| platform.languages());
    let requested: Vec<LanguageIdentifier> = requested.iter().filter_map(|tag| parse_tag(tag)).collect();
    let available = state.locales.languages();
    // A fallback the app has no translations for would show every
    // message's id: its first language stands in.
    let fallback =
        state.locales.fallback.clone().filter(|f| available.contains(f)).or_else(|| available.first().cloned());
    let mut chain: Vec<LanguageIdentifier> = match &fallback {
        Some(fallback) => negotiate_languages(&requested, &available, Some(fallback), NegotiationStrategy::Filtering)
            .into_iter()
            .cloned()
            .collect(),
        None => Vec::new(),
    };
    let toolkit = toolkit_language();
    if !chain.contains(&toolkit) {
        chain.push(toolkit);
    }
    chain
}

fn bundles(state: &mut State) -> Vec<Bundle> {
    let mut errors = Vec::new();
    let bundles = make_bundles(&state.chain, &state.locales, true, |e| errors.push(e));
    state.errors.extend(errors);
    bundles
}

/// A bundle per language of `chain`, with `locales`' files for it, and
/// mitsuami's own strings in theirs if `toolkit`.
fn make_bundles(
    chain: &[LanguageIdentifier],
    locales: &Locales,
    toolkit: bool,
    mut error: impl FnMut(String),
) -> Vec<Bundle> {
    let toolkit_language = toolkit_language();
    chain
        .iter()
        .map(|language| {
            let mut bundle = Bundle::new(vec![language.clone()]);
            bundle.set_formatter(Some(format::format_value));
            let _ = bundle.add_builtins();
            let _ = bundle.add_function("DATETIME", format::DATETIME);
            for (_, resource) in locales.resources.iter().filter(|(l, _)| l == language) {
                if let Err(e) = bundle.add_resource(resource.clone()) {
                    error(format!("{language}: {e:?}"));
                }
            }
            // The app's own messages win over mitsuami's.
            if toolkit && *language == toolkit_language {
                let _ = bundle.add_resource(TOOLKIT.with(Rc::clone));
            }
            bundle
        })
        .collect()
}

/// Chooses `name`'s languages again, from the app's: the app's language
/// first, so it reads as the app does; then the user's (or the app's
/// choice); then its own fallback. Not the rest of the app's chain: the
/// app's fallback is the app's, and the domain has its own.
fn choose_domain(state: &mut State, platform: &dyn PlatformLocale, name: &str) {
    // mitsuami's own language is the app's only if the app has it.
    let shown = state.chain.first().filter(|l| state.locales.languages().contains(l));
    let mut requested: Vec<LanguageIdentifier> = shown.into_iter().cloned().collect();
    let user = state.requested.clone().unwrap_or_else(|| platform.languages());
    requested.extend(user.iter().filter_map(|tag| parse_tag(tag)));
    let Some(domain) = state.domains.get_mut(name) else { return };
    let available = domain.locales.languages();
    let fallback =
        domain.locales.fallback.clone().filter(|f| available.contains(f)).or_else(|| available.first().cloned());
    domain.chain = match &fallback {
        Some(fallback) => negotiate_languages(&requested, &available, Some(fallback), NegotiationStrategy::Filtering)
            .into_iter()
            .cloned()
            .collect(),
        None => Vec::new(),
    };
    let mut errors = Vec::new();
    domain.bundles = make_bundles(&domain.chain, &domain.locales, false, |e| errors.push(format!("{name}: {e}")));
    state.errors.extend(errors);
}
