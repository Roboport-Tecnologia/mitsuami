//! Localization: the app's messages in the user's language, plural forms,
//! numbers and dates the platform writes, right-to-left languages, and
//! mitsuami's own strings. The translations are in `tests/locales`.

use mitsuami::core::UiCore;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use mitsuami::core::l10n::{CurrencyDisplay, DateTimeFormat, DateTimeStyle, NumberFormat, NumberStyle};
use mitsuami::core::{HorizontalAlign, LayoutDirection, Prop};
use mitsuami::prelude::*;
use mitsuami_test::prelude::*;

fn app_locales() -> Locales {
    locales!("locales")
}

/// 2026-09-29 15:04:05 UTC.
fn tuesday() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_790_694_245)
}

/// Messages are in the first of the user's languages the app has, and
/// follow when that changes.
#[mitsuami_test::test]
async fn messages_are_in_the_users_language(app: TestApp) {
    app.set_locales(app_locales());
    app.mount(|| Column::new().children((Text::new(t!("greeting", name = "Ana")), Button::new(t!("save")))));
    app.expect(by_text("Hello, Ana!")).to_be_visible().await;
    app.expect(by_role(Role::Button, "Save")).to_be_visible().await;

    app.set_languages(&["pt-BR", "en-US"]).await;
    app.expect(by_text("Olá, Ana!")).to_be_visible().await;
    app.expect(by_role(Role::Button, "Salvar")).to_be_visible().await;
    assert_eq!(app.ui().core().language().to_string(), "pt-BR");
}

/// A language the app lacks falls back to a close one, else to the
/// fallback; a message missing from a language comes from the next.
#[mitsuami_test::test]
async fn languages_the_app_lacks_fall_back(app: TestApp) {
    app.set_locales(app_locales());
    app.mount(|| Column::new().children((Text::new(t!("save")), Text::new(t!("only-in-english")))));

    app.set_languages(&["de-DE"]).await;
    app.expect(by_text("Save")).to_be_visible().await;

    // Portugal's Portuguese reads Brazil's rather than English.
    app.set_languages(&["pt-PT"]).await;
    app.expect(by_text("Salvar")).to_be_visible().await;
    app.expect(by_text("Only in English")).to_be_visible().await;
}

/// Each language picks its own plural form: English has two, Arabic six.
#[mitsuami_test::test]
async fn plurals_follow_each_languages_rules(app: TestApp) {
    app.set_locales(app_locales());
    let count = signal(1);
    app.mount(move || Text::new(t!("files", count = count)).test_id("files"));
    let text = |app: &TestApp| app.get_by_test_id("files").text().unwrap();
    assert_eq!(text(&app), "1 file");
    count.set(5);
    app.settle().await;
    assert_eq!(text(&app), "5 files");

    app.set_languages(&["ar"]).await;
    for (n, expected) in
        [(0, "لا ملفات"), (1, "ملف واحد"), (2, "ملفان"), (3, "3 ملفات"), (11, "11 ملفًا"), (100, "100 ملف")]
    {
        count.set(n);
        app.settle().await;
        assert_eq!(text(&app), expected, "{n} in Arabic");
    }
}

/// A message's attribute is `id.attribute`.
#[mitsuami_test::test]
async fn attributes_are_messages_too(app: TestApp) {
    app.set_locales(app_locales());
    app.mount(|| TextInput::new().a11y_label(t!("search")).placeholder(t!("search.placeholder")).test_id("search"));
    let field = app.get_by_test_id("search");
    assert!(field.native_state().props.contains(&Prop::Placeholder("Search files".into())));
    app.set_languages(&["pt-BR"]).await;
    assert!(field.native_state().props.contains(&Prop::Placeholder("Pesquisar arquivos".into())));
}

/// Numbers and dates are written by the platform, as the user's region
/// writes them. Tests fix the region as US English, and dates in UTC; the
/// headless backend and AppKit's formatters agree there, and every
/// backend writes what `format_number` and `format_date_time` do.
#[mitsuami_test::test]
async fn numbers_and_dates_are_the_platforms(app: TestApp) {
    app.set_locales(app_locales());
    app.mount(|| {
        Column::new().children((
            Text::new(t!("size", bytes = 1_234_567)).test_id("size"),
            Text::new(t!("done", fraction = 0.25)).test_id("done"),
            Text::new(t!("price", amount = 9.5)).test_id("price"),
            Text::new(t!("year", year = 2026)).test_id("year"),
            Text::new(t!("modified", date = tuesday())).test_id("modified"),
            Text::new(t!("modified-at", date = tuesday())).test_id("modified-at"),
        ))
    });
    let text = |id: &str| app.get_by_test_id(id).text().unwrap();
    let number = |value: f64, format: NumberFormat| l10n::format_number(value, &format);
    assert_eq!(text("size"), format!("{} bytes", number(1_234_567.0, NumberFormat::default())));
    assert_eq!(
        text("done"),
        format!("{} done", number(0.25, NumberFormat { style: NumberStyle::Percent, ..Default::default() }))
    );
    assert_eq!(text("year"), "2026", "no grouping when the message says so");
    let long = DateTimeFormat { date: Some(DateTimeStyle::Long), time: None };
    assert_eq!(text("modified"), format!("Modified {}", l10n::format_date_time(tuesday(), &long)));
    if matches!(app.backend_name(), "headless" | "appkit") {
        assert_eq!(text("size"), "1,234,567 bytes");
        assert_eq!(text("done"), "25% done");
        assert_eq!(text("price"), "$9.50");
        assert_eq!(text("modified"), "Modified September 29, 2026");
        assert_eq!(text("modified-at"), "9/29/26, 3:04\u{202f}PM");
    }
}

/// A minimum of integer digits pads with zeros, before grouping, on every
/// platform: AppKit's formatter has the option, Qt's shim pads with the
/// locale's zero, and GTK and WinUI write mitsuami's own.
#[mitsuami_test::test]
async fn numbers_pad_to_their_minimum_integer_digits(app: TestApp) {
    app.set_locales(app_locales());
    let padded = |value: f64, digits: usize, style: NumberStyle| {
        l10n::format_number(value, &NumberFormat { minimum_integer_digits: Some(digits), style, ..Default::default() })
    };
    assert_eq!(padded(3.0, 3, NumberStyle::Decimal), "003");
    assert_eq!(padded(-3.0, 3, NumberStyle::Decimal), "-003");
    assert_eq!(padded(1234.0, 3, NumberStyle::Decimal), "1,234");
    assert_eq!(padded(3.0, 5, NumberStyle::Decimal), "00,003");
    assert_eq!(padded(0.05, 3, NumberStyle::Percent), "005%");
    let usd = NumberStyle::Currency { code: "USD".into(), display: CurrencyDisplay::Symbol };
    assert_eq!(padded(3.0, 3, usd), "$003.00");
}

/// What the headless backend writes, and platforms that give only their
/// symbols build on, rounds and pads as `Intl.NumberFormat("en-US")`
/// does (the expected values are Node's).
#[mitsuami_test::test]
async fn mitsuamis_own_numbers_are_intls(_app: TestApp) {
    let number = |value: f64, format: NumberFormat| l10n::basic_number(value, &format);
    let currency = |code: &str| NumberStyle::Currency { code: code.into(), display: CurrencyDisplay::Symbol };
    assert_eq!(number(1_234_567.891, NumberFormat::default()), "1,234,567.891");
    assert_eq!(number(999.9996, NumberFormat::default()), "1,000");
    assert_eq!(number(0.1, NumberFormat { minimum_significant_digits: Some(1), ..Default::default() }), "0.1");
    assert_eq!(number(0.1, NumberFormat { maximum_fraction_digits: Some(20), ..Default::default() }), "0.1");
    assert_eq!(number(1234.5, NumberFormat { maximum_significant_digits: Some(2), ..Default::default() }), "1,200");
    // Ties go away from zero, not to even.
    assert_eq!(number(0.125, NumberFormat { style: NumberStyle::Percent, ..Default::default() }), "13%");
    assert_eq!(number(0.125, NumberFormat { style: currency("USD"), ..Default::default() }), "$0.13");
    // A currency's own digits, and a maximum below them.
    assert_eq!(number(1000.0, NumberFormat { style: currency("JPY"), ..Default::default() }), "¥1,000");
    assert_eq!(
        number(1.4, NumberFormat { style: currency("USD"), maximum_fraction_digits: Some(0), ..Default::default() }),
        "$1"
    );
    // What isn't a number keeps its percent and currency, and a percent
    // past what a number holds is one of them.
    let percent = NumberFormat { style: NumberStyle::Percent, ..Default::default() };
    assert_eq!(number(f64::INFINITY, percent.clone()), "∞%");
    assert_eq!(number(1e307, percent.clone()), "∞%");
    assert_eq!(number(-1e307, percent.clone()), "-∞%");
    assert_eq!(number(f64::NAN, percent), "NaN%");
    assert_eq!(number(f64::NEG_INFINITY, NumberFormat { style: currency("USD"), ..Default::default() }), "-$∞");
    assert_eq!(number(f64::INFINITY, NumberFormat::default()), "∞");
}

/// A negative amount of money is written as the region writes it, where
/// the platform gives only its symbols: its minus before or after it all,
/// beside the digits, or parentheses instead, with the symbol and a space
/// where the region puts them for negative amounts. A positive amount and
/// other numbers keep the minus first.
#[mitsuami_test::test]
async fn negative_money_is_written_the_regions_way(_app: TestApp) {
    use mitsuami::core::l10n::{NegativeSign, NumberSymbols, format_number_with};
    let usd = NumberFormat {
        style: NumberStyle::Currency { code: "USD".into(), display: CurrencyDisplay::Symbol },
        ..Default::default()
    };
    let written = |sign, before, space, value: f64| {
        let symbols = NumberSymbols {
            negative_sign: sign,
            negative_currency_before: before,
            negative_currency_space: space,
            ..NumberSymbols::us_english()
        };
        format_number_with(value, &usd, &symbols).replace('\u{a0}', " ")
    };
    assert_eq!(written(NegativeSign::Before, true, false, -1.1), "-$1.10");
    assert_eq!(written(NegativeSign::Parentheses, true, false, -1.1), "($1.10)");
    assert_eq!(written(NegativeSign::BeforeAmount, true, false, -1.1), "$-1.10");
    assert_eq!(written(NegativeSign::BeforeAmount, true, true, -1.1), "$ -1.10");
    assert_eq!(written(NegativeSign::After, true, true, -1.1), "$ 1.10-");
    assert_eq!(written(NegativeSign::Before, false, true, -1.1), "-1.10 $");
    assert_eq!(written(NegativeSign::AfterAmount, false, false, -1.1), "1.10-$");
    assert_eq!(written(NegativeSign::AfterAmount, false, true, -1.1), "1.10- $");
    assert_eq!(written(NegativeSign::Parentheses, false, true, -1.1), "(1.10 $)");
    // A positive amount keeps the positive symbol's place.
    assert_eq!(written(NegativeSign::Parentheses, false, true, 1.1), "$1.10");
    // Zero isn't negative, rounded to it neither.
    assert_eq!(written(NegativeSign::Parentheses, true, false, -0.001), "$0.00");
    // Other numbers keep the minus first.
    let accounting = NumberSymbols { negative_sign: NegativeSign::Parentheses, ..NumberSymbols::us_english() };
    assert_eq!(format_number_with(-1.5, &NumberFormat::default(), &accounting), "-1.5");
}

/// Arguments that are signals are tracked: the text follows them.
#[mitsuami_test::test]
async fn messages_follow_their_arguments(app: TestApp) {
    app.set_locales(app_locales());
    let name = signal("Ana".to_string());
    app.mount(move || Text::new(t!("greeting", name = name)));
    app.expect(by_text("Hello, Ana!")).to_be_visible().await;
    name.set("Bruno".into());
    app.expect(by_text("Hello, Bruno!")).to_be_visible().await;
}

/// Fluent isolates a message's values with invisible marks, so a name
/// written right to left doesn't reorder the sentence around it. Queries
/// and `text()` see the text as people do.
#[mitsuami_test::test]
async fn values_are_isolated_from_the_sentence(app: TestApp) {
    app.set_locales(app_locales());
    app.mount(|| Text::new(t!("greeting", name = "Ana")).test_id("greeting"));
    let a11y = app.a11y_tree();
    let raw = a11y.children.iter().find_map(|n| n.name.clone()).unwrap();
    assert_eq!(raw, "Hello, \u{2068}Ana\u{2069}!");
    assert_eq!(app.get_by_test_id("greeting").text().as_deref(), Some("Hello, Ana!"));
    app.expect(by_text("Hello, Ana!")).to_be_visible().await;
}

/// A message missing from every language shows its id, and fails the
/// test unless the test takes the error.
#[mitsuami_test::test]
async fn missing_messages_show_their_id(app: TestApp) {
    app.set_locales(app_locales());
    app.mount(|| Text::new(t!("no-such-message")));
    app.expect(by_text("no-such-message")).to_be_visible().await;
    let errors = app.take_l10n_errors();
    assert!(errors.iter().any(|e| e.contains("no-such-message")), "{errors:?}");
}

/// A right-to-left language lays the app out right to left: rows run from
/// the right, text starts on the right, and every native widget, and the
/// platform's own chrome, are told.
#[mitsuami_test::test]
async fn right_to_left_languages_mirror_the_app(app: TestApp) {
    app.set_locales(app_locales());
    app.mount(|| {
        Column::new().align(Align::Stretch).children((
            Row::new()
                .gap(Spacing::Md)
                .children((Button::new(t!("save")).test_id("first"), Checkbox::new(t!("remember")).test_id("second"))),
            Text::new(t!("name")).test_id("text"),
        ))
    });
    let x = |id: &str| app.get_by_test_id(id).frame().origin.x;
    assert!(x("first") < x("second"));
    assert!(
        !app.get_by_test_id("first")
            .native_state()
            .props
            .iter()
            .any(|p| matches!(p, Prop::LayoutDirection(d) if *d == LayoutDirection::RightToLeft))
    );

    app.set_languages(&["ar"]).await;
    assert!(x("first") > x("second"), "the row runs from the right");
    for id in ["first", "second", "text"] {
        assert!(
            app.get_by_test_id(id).native_state().props.contains(&Prop::LayoutDirection(LayoutDirection::RightToLeft)),
            "{id} is right to left"
        );
    }
    assert!(app.get_by_test_id("text").native_state().props.contains(&Prop::TextAlign(HorizontalAlign::Right)));
    if app.is_headless() {
        assert_eq!(app.headless().app_locale(), Some(("ar".into(), true)));
    }

    app.set_languages(&["en-US"]).await;
    assert!(x("first") < x("second"), "and back");
    assert!(
        app.get_by_test_id("first").native_state().props.contains(&Prop::LayoutDirection(LayoutDirection::LeftToRight))
    );
}

/// The app can choose its language itself, as an in-app setting does.
#[mitsuami_test::test]
async fn the_app_can_choose_its_language(app: TestApp) {
    app.set_locales(app_locales());
    app.mount(|| {
        Column::new().children((
            Text::new(move || l10n::language().to_string()).test_id("language"),
            Button::new("Português").on_click(|| l10n::set_language(Some("pt-BR"))),
            Button::new("System").on_click(|| l10n::set_language(None)),
        ))
    });
    app.expect(by_test_id("language")).to_have_text("en-US").await;
    app.get_by_role(Role::Button, "Português").click().await;
    app.expect(by_test_id("language")).to_have_text("pt-BR").await;
    assert_eq!(l10n::available_languages().len(), 3);
    app.get_by_role(Role::Button, "System").click().await;
    app.expect(by_test_id("language")).to_have_text("en-US").await;
}

/// Window titles can be messages, and follow the language.
#[mitsuami_test::test]
async fn window_titles_are_messages(app: TestApp) {
    app.set_locales(app_locales());
    app.mount(|| Window::new(t!("window-title")).open(true).content(|| Text::new(t!("save"))));
    assert!(app.window_titled("Documents").is_some());
    app.set_languages(&["pt-BR"]).await;
    assert!(app.window_titled("Documentos").is_some());
}

/// mitsuami's own strings are in the app's language, and an app can give
/// them: here the button of an alert the app gave none.
#[mitsuami_test::test]
async fn mitsumamis_own_strings_follow_the_app(app: TestApp) {
    app.set_locales(app_locales());
    app.mount(|| {
        Button::new("Ask").on_click(|| {
            spawn_local(async {
                alert(Alert::new("Saved")).await;
            });
        })
    });
    app.get_by_role(Role::Button, "Ask").click().await;
    let pending = app.services().take_alert().expect("an alert is showing");
    assert_eq!(pending.request.effective_buttons(), ["OK"]);
    pending.respond(0);

    app.set_languages(&["pt-BR"]).await;
    app.get_by_role(Role::Button, "Ask").click().await;
    let pending = app.services().take_alert().expect("an alert is showing");
    assert_eq!(pending.request.effective_buttons(), ["Certo"]);
    pending.respond(0);
}

/// A library's catalogs, as a plug-in's: a domain of their own.
const WORDS: &str = "MIMI_XTEST_words";

fn library_locales() -> Locales {
    Locales::new()
        .fallback("en-US")
        .add(
            "en-US",
            "save = Keep\nwords = { $count ->\n    [one] One word\n   *[other] { $count } words\n}\n\
             size = { $bytes } bytes kept\nonly-here = Only in the library\n",
        )
        .add(
            "pt-BR",
            "save = Guardar\nwords = { $count ->\n    [one] Uma palavra\n   *[other] { $count } palavras\n}\n",
        )
}

/// A library's views translate from its own catalogs, apart from the
/// app's: the same id is each one's. They follow the app's language where
/// the library has it, and its own fallback where it doesn't; numbers are
/// the platform's, as the app's are. A text the app hands the library's
/// view stays the app's.
#[mitsuami_test::test]
async fn a_librarys_catalogs_are_its_own(app: TestApp) {
    app.set_locales(app_locales());
    l10n::set_domain_locales(WORDS, library_locales());
    let count = signal(1);
    app.mount(move || {
        let handed = t!("save");
        Column::new().children((
            Text::new(t!("save")).test_id("app"),
            l10n::with_domain(WORDS, move || {
                Column::new().children((
                    Text::new(t!("save")).test_id("library"),
                    Text::new(t!("words", count = count)).test_id("words"),
                    Text::new(t!("size", bytes = 1_234_567)).test_id("size"),
                    Text::new(handed).test_id("handed"),
                    Text::new(move || l10n::tr_in(WORDS, "only-here", &[])).test_id("only"),
                ))
            }),
        ))
    });
    let text = |id: &str| app.get_by_test_id(id).text().unwrap();
    assert_eq!(text("app"), "Save");
    assert_eq!(text("library"), "Keep");
    assert_eq!(text("handed"), "Save", "made in the app's code");
    assert_eq!(text("words"), "One word");
    count.set(3);
    app.settle().await;
    assert_eq!(text("words"), "3 words");
    let bytes = l10n::format_number(1_234_567.0, &NumberFormat::default());
    assert_eq!(text("size"), format!("{bytes} bytes kept"));

    // The app's language, which the library has.
    app.set_languages(&["pt-BR"]).await;
    assert_eq!(text("app"), "Salvar");
    assert_eq!(text("library"), "Guardar");
    assert_eq!(text("words"), "3 palavras");
    // Missing from Portuguese: its fallback's, as the app's are.
    assert_eq!(text("only"), "Only in the library");

    // Arabic, which the app has and the library doesn't: its fallback.
    app.set_languages(&["ar"]).await;
    assert_eq!(text("library"), "Keep");

    // Set again, they're replaced, and what shows follows.
    l10n::set_domain_locales(WORDS, Locales::new().add("en-US", "save = Hold\n"));
    app.settle().await;
    assert_eq!(text("library"), "Hold");
    assert_eq!(text("only"), "only-here", "gone with the files it was in");
    let errors = app.take_l10n_errors();
    assert!(errors.iter().any(|e| e.contains(WORDS) && e.contains("\"only-here\"")), "{errors:?}");
}

/// A message a library's catalogs lack is its id, and an error that names
/// the library; one of mitsuami's own is the app's, as anywhere.
#[mitsuami_test::test]
async fn a_librarys_missing_messages_name_it(app: TestApp) {
    app.set_locales(app_locales());
    l10n::set_domain_locales(WORDS, library_locales());
    app.mount(|| {
        l10n::with_domain(WORDS, || {
            Column::new().children((
                Text::new(t!("greeting")).test_id("missing"),
                Text::new(t!("mitsuami-alert-ok")).test_id("own"),
            ))
        })
    });
    assert_eq!(app.get_by_test_id("missing").text().unwrap(), "greeting");
    assert_eq!(app.get_by_test_id("own").text().unwrap(), "OK");
    let errors = app.take_l10n_errors();
    assert!(errors.iter().any(|e| e.contains(WORDS) && e.contains("\"greeting\"")), "{errors:?}");
}

mitsuami_test::main!();
