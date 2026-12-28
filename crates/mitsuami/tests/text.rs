//! Text options: a line limit, the last line cut off with the platform's
//! ellipsis at its start, middle or end, colour, weight, italics, alignment, and raw platform settings. How text wraps and is measured is
//! in the conformance and layout suites.

use std::cell::RefCell;
use std::rc::Rc;

use mitsuami::core::{HorizontalAlign, Prop};
use mitsuami::prelude::*;
use mitsuami_test::prelude::*;

const LONG: &str = "Native widgets only: the platform's own controls, laid out by one shared \
                    engine, with text that wraps across as many lines as it needs to at this width.";

fn height(app: &TestApp, id: &str) -> f32 {
    app.get_by_test_id(id).frame().height()
}

/// A limit makes wrapped text shorter, and one line is as high as a short
/// text; the whole text is still what's read out.
#[mitsuami_test::test]
async fn max_lines_cuts_off_wrapped_text(app: TestApp) {
    app.mount(|| {
        Column::new().width(160).align(Align::Stretch).children((
            Text::new(LONG).test_id("all"),
            Text::new(LONG).max_lines(2).test_id("two"),
            Text::new(LONG).max_lines(1).test_id("one"),
            Text::new("Short").test_id("short"),
        ))
    });
    let (all, two, one, short) = (height(&app, "all"), height(&app, "two"), height(&app, "one"), height(&app, "short"));
    assert!(all > two, "the limit didn't shorten it: {all} and {two}");
    assert!(two > one, "two lines aren't higher than one: {two} and {one}");
    assert_eq!(one, short, "one line isn't as high as a short text");
    assert!(app.get_by_test_id("one").native_state().props.contains(&Prop::MaxLines(Some(1))));
    assert_eq!(app.get_by_test_id("one").text().as_deref(), Some(LONG));
}

/// Monospace text goes back to the body font when its style does: narrow
/// letters are as wide as any in the platform's monospace font, and
/// narrower in its body one. On WinUI the monospace font is a value of its
/// own, which outlived the style.
#[mitsuami_test::test]
async fn monospace_text_goes_back_to_the_body_font(app: TestApp) {
    let style = signal(TextStyle::Body);
    app.mount(move || Column::new().align(Align::Start).child(Text::new("iiiiiiii").text_style(style).test_id("text")));
    if app.is_headless() {
        return;
    }
    let width = |id: &str| app.get_by_test_id(id).frame().width();
    let body = width("text");
    style.set(TextStyle::Monospace);
    app.settle().await;
    let mono = width("text");
    assert!(mono > body, "monospace isn't wider: {mono} and {body}");
    style.set(TextStyle::Body);
    app.settle().await;
    assert_eq!(width("text"), body, "the body font didn't come back");
}

/// Without Plasma's platform theme, as in the tests, Qt's small font is any
/// the system has: captions on Kirigami are the body's font, smaller.
#[mitsuami_test::test]
async fn kirigami_captions_are_the_bodys_font(app: TestApp) {
    if app.backend_name() != "kirigami" {
        return;
    }
    const TEXT: &str = "Quick brown foxes jump over the lazy dogs by the river";
    app.mount(|| {
        Column::new().align(Align::Start).children((
            Text::new(TEXT).test_id("body"),
            Text::new(TEXT).text_style(TextStyle::Caption).test_id("caption"),
        ))
    });
    let width = |id: &str| app.get_by_test_id(id).frame().width();
    let ratio = width("caption") / width("body");
    // 0.8 of its size, and a little wider than that as hinting has it; in
    // the font database's first font (DejaVu Sans) it was 0.91.
    assert!((0.75..0.88).contains(&ratio), "a caption is {ratio} as wide as the body");
}

/// Text within the limit is as high as without one.
#[mitsuami_test::test]
async fn text_within_the_limit_keeps_its_height(app: TestApp) {
    app.mount(|| {
        Column::new()
            .align(Align::Start)
            .children((Text::new("Short").test_id("plain"), Text::new("Short").max_lines(3).test_id("limited")))
    });
    assert_eq!(app.get_by_test_id("limited").frame().size, app.get_by_test_id("plain").frame().size);
}

/// The limit follows its signal, and 0 lifts it.
#[mitsuami_test::test]
async fn max_lines_follows_its_signal(app: TestApp) {
    let lines = signal(1u32);
    app.mount(move || Column::new().width(160).child(Text::new(LONG).max_lines(lines).test_id("text")));
    let one = height(&app, "text");

    lines.set(0);
    app.settle().await;
    assert!(height(&app, "text") > one);
    assert!(app.get_by_test_id("text").native_state().props.contains(&Prop::MaxLines(None)));

    lines.set(1);
    app.settle().await;
    assert_eq!(height(&app, "text"), one);
}

/// A text with a line limit shrinks below its longest word (a long
/// identifier), as ellipsizing labels do on every platform; one without
/// keeps the word's width and runs past its row. Not a path: Qt (and
/// Pango) may break a line after a slash, as Unicode's line breaking
/// allows, so a path is several words there.
#[mitsuami_test::test]
async fn a_line_limit_lets_text_shrink_below_its_longest_word(app: TestApp) {
    const WORD: &str = "someone_documents_projects_mitsuami_crates_mitsuami_examples";
    app.mount(|| {
        Column::new().width(120).align(Align::Stretch).children((
            Row::new().child(Text::new(WORD).max_lines(1).shrink(1.0).test_id("limited")),
            Row::new().child(Text::new(WORD).shrink(1.0).test_id("unlimited")),
        ))
    });
    let (limited, unlimited) = (app.get_by_test_id("limited").frame(), app.get_by_test_id("unlimited").frame());
    assert!(limited.width() <= 120.0, "the limited text didn't shrink: {limited:?}");
    assert!(unlimited.width() > 120.0, "the unlimited text shrank below its word: {unlimited:?}");
}

/// Cut off at its start or middle, a line is as big as one cut off at its
/// end, and still read out in full. AppKit, Qt and WinUI show it on a
/// single line only; GTK, where Pango does, at every limit. The mirror check reads it back after every
/// settle.
#[mitsuami_test::test]
async fn truncation_cuts_off_the_start_middle_or_end(app: TestApp) {
    const PATH: &str = "/Users/someone/Documents/Projects/mitsuami/crates/mitsuami/examples/files/screen.rs";
    app.mount(|| {
        Column::new().width(160).align(Align::Stretch).children((
            Text::new(PATH).max_lines(1).truncation(Truncation::Start).test_id("start"),
            Text::new(PATH).max_lines(1).truncation(Truncation::Middle).test_id("middle"),
            Text::new(PATH).max_lines(1).truncation(Truncation::End).test_id("end"),
            Text::new(PATH).max_lines(1).test_id("default"),
            Text::new(LONG).max_lines(2).truncation(Truncation::Middle).test_id("two"),
            Text::new(LONG).max_lines(2).test_id("two_at_end"),
        ))
    });
    let end = app.get_by_test_id("end").frame().size;
    for id in ["start", "middle", "default"] {
        assert_eq!(app.get_by_test_id(id).frame().size, end, "{id} isn't as big as a line cut off at its end");
    }
    assert_eq!(height(&app, "two"), height(&app, "two_at_end"));
    assert!(has(&app, "start", Prop::Truncation(Truncation::Start)));
    assert!(has(&app, "middle", Prop::Truncation(Truncation::Middle)));
    assert!(has(&app, "two", Prop::Truncation(Truncation::Middle)));
    assert_eq!(app.get_by_test_id("middle").text().as_deref(), Some(PATH));
}

/// The truncation follows its signal, and so does the limit under it: a
/// line cut off in the middle wraps again without a limit.
#[mitsuami_test::test]
async fn truncation_follows_its_signal(app: TestApp) {
    let truncation = signal(Truncation::Middle);
    let lines = signal(1u32);
    app.mount(move || {
        Column::new().width(160).child(Text::new(LONG).max_lines(lines).truncation(truncation).test_id("text"))
    });
    let one = height(&app, "text");

    truncation.set(Truncation::Start);
    app.settle().await;
    assert!(has(&app, "text", Prop::Truncation(Truncation::Start)));
    assert_eq!(height(&app, "text"), one);

    lines.set(0);
    app.settle().await;
    assert!(height(&app, "text") > one, "the unlimited text didn't wrap");

    lines.set(1);
    truncation.set(Truncation::End);
    app.settle().await;
    assert!(has(&app, "text", Prop::Truncation(Truncation::End)));
    assert_eq!(height(&app, "text"), one);
}

/// Logs the text the native label shows, each time the tweak runs.
fn log_text(log: Rc<RefCell<Vec<String>>>) -> Tweak<Text> {
    platform! {
        macos => mitsuami::appkit::tweak(move |t: &mitsuami::appkit::objc2_app_kit::NSTextField| {
            log.borrow_mut().push(t.stringValue().to_string())
        }),
        gtk => mitsuami::gtk::tweak(move |l: &mitsuami::gtk::gtk::Label| log.borrow_mut().push(l.text().to_string())),
        kde => mitsuami::kirigami::tweak(move |l: &mitsuami::kirigami::QmlObject| log.borrow_mut().push(l.str("text"))),
        winui => mitsuami::winui::tweak(move |t: &mitsuami::winui::bindings::TextBlock| {
            use mitsuami::winui::windows_core::Interface;
            log.borrow_mut().push(t.cast::<mitsuami::winui::bindings::ITextBlock>()?.Text()?);
            Ok(())
        }),
        win32 => mitsuami::win32::tweak(move |t: &mitsuami::win32::Control| log.borrow_mut().push(t.text())),
    }
}

/// Given before the text, the tweak still runs after it, and again when it
/// changes.
#[mitsuami_test::test(core)]
async fn a_tweak_runs_on_the_native_label_after_its_props(app: TestApp) {
    let log = Rc::new(RefCell::new(Vec::new()));
    let text = signal("first".to_string());
    let tweak = log_text(log.clone());
    app.mount(move || Text::new(text).native(tweak).test_id("text"));

    assert!(app.get_by_test_id("text").native_state().props.iter().any(|p| matches!(p, Prop::Tweak(_))));
    if app.is_headless() {
        assert!(log.borrow().is_empty());
        return;
    }
    assert_eq!(log.borrow().last().map(String::as_str), Some("first"));
    text.set("second".into());
    app.settle().await;
    assert_eq!(log.borrow().last().map(String::as_str), Some("second"));
}

fn has(app: &TestApp, id: &str, prop: Prop) -> bool {
    app.get_by_test_id(id).native_state().props.contains(&prop)
}

/// Each option reaches the native label, which the mirror check then reads
/// back after every settle.
#[mitsuami_test::test]
async fn colour_weight_italics_and_alignment_reach_the_label(app: TestApp) {
    app.mount(|| {
        Column::new().children((
            Text::new("Failed").color(Color::Error).test_id("error"),
            Text::new("Fixed").color(Color::rgb(0x33, 0x66, 0x99)).test_id("rgb"),
            Text::new("3").color(Color::OnAccent).test_id("on-accent"),
            Text::new("Bold").weight(FontWeight::Bold).test_id("bold"),
            Text::new("Slanted").italic(true).test_id("italic"),
            Text::new("Centred").text_align(TextAlign::Center).test_id("centred"),
        ))
    });
    assert!(has(&app, "error", Prop::TextColor(Color::Error)));
    assert!(has(&app, "rgb", Prop::TextColor(Color::rgb(0x33, 0x66, 0x99))));
    assert!(has(&app, "on-accent", Prop::TextColor(Color::OnAccent)));
    assert!(has(&app, "bold", Prop::FontWeight(FontWeight::Bold)));
    assert!(has(&app, "italic", Prop::Italic(true)));
    assert!(has(&app, "centred", Prop::TextAlign(HorizontalAlign::Center)));
}

/// A heavier font is no narrower, on every platform; how much wider is the
/// platform's font's.
#[mitsuami_test::test]
async fn bold_text_is_at_least_as_wide(app: TestApp) {
    app.mount(|| {
        Column::new().align(Align::Start).children((
            Text::new("Weighty words").test_id("regular"),
            Text::new("Weighty words").weight(FontWeight::Bold).test_id("bold"),
        ))
    });
    let regular = app.get_by_test_id("regular").frame().width();
    let bold = app.get_by_test_id("bold").frame().width();
    assert!(bold >= regular, "bold {bold} is narrower than regular {regular}");
}

/// A label is as wide as its text, on every platform: twice the text is
/// twice as wide, give or take a point of rounding each. AppKit's labels
/// inset their text 2pt a side, outside their alignment rect, where layout
/// places them: measured with the insets, each label came out 4pt wider
/// than its text and drew it 2pt left of where it was placed (a letter
/// centred in a 14pt badge showed at its left, SourceGit's status marks).
#[mitsuami_test::test]
async fn a_label_is_as_wide_as_its_text(app: TestApp) {
    app.mount(|| {
        Column::new().align(Align::Start).children((
            Text::new("M").test_id("one"),
            Text::new("MM").test_id("two"),
            Text::new("MMMM").test_id("four"),
        ))
    });
    let width = |id| app.get_by_test_id(id).frame().width();
    let (one, two, four) = (width("one"), width("two"), width("four"));
    assert!((two - 2.0 * one).abs() <= 2.0, "\"MM\" is {two} wide, \"M\" {one}");
    assert!((four - 2.0 * two).abs() <= 2.0, "\"MMMM\" is {four} wide, \"MM\" {two}");
}

/// Start and end are the text's direction's: left and right in
/// left-to-right text, the other way round in right-to-left.
#[mitsuami_test::test]
async fn alignment_follows_the_direction(app: TestApp) {
    let rtl = signal(false);
    app.mount(move || {
        Column::new().direction(move || if rtl.get() { TextDirection::Rtl } else { TextDirection::Ltr }).children((
            Text::new("Start").text_align(TextAlign::Start).test_id("start"),
            Text::new("End").text_align(TextAlign::End).test_id("end"),
        ))
    });
    assert!(has(&app, "start", Prop::TextAlign(HorizontalAlign::Left)));
    assert!(has(&app, "end", Prop::TextAlign(HorizontalAlign::Right)));

    rtl.set(true);
    app.settle().await;
    assert!(has(&app, "start", Prop::TextAlign(HorizontalAlign::Right)));
    assert!(has(&app, "end", Prop::TextAlign(HorizontalAlign::Left)));
}

/// The options follow their signals, and a new text style keeps the
/// weight and italics set over it.
#[mitsuami_test::test]
async fn the_options_follow_their_signals(app: TestApp) {
    let color = signal(Color::SecondaryLabel);
    let weight = signal(FontWeight::Semibold);
    let italic = signal(true);
    let style = signal(TextStyle::Body);
    let align = signal(TextAlign::Center);
    app.mount(move || {
        Column::new().child(
            Text::new("Changing")
                .color(color)
                .weight(weight)
                .italic(italic)
                .text_style(style)
                .text_align(align)
                .test_id("text"),
        )
    });
    assert!(has(&app, "text", Prop::FontWeight(FontWeight::Semibold)));

    style.set(TextStyle::Title);
    app.settle().await;
    assert!(has(&app, "text", Prop::FontWeight(FontWeight::Semibold)), "the style dropped the weight");
    assert!(has(&app, "text", Prop::Italic(true)), "the style dropped italics");

    color.set(Color::Accent);
    weight.set(FontWeight::Regular);
    italic.set(false);
    align.set(TextAlign::End);
    app.settle().await;
    assert!(has(&app, "text", Prop::TextColor(Color::Accent)));
    assert!(has(&app, "text", Prop::FontWeight(FontWeight::Regular)));
    assert!(has(&app, "text", Prop::Italic(false)));
    assert!(has(&app, "text", Prop::TextAlign(HorizontalAlign::Right)));
}

/// Selectable text is the platform's selectable label, and still reads as
/// text; a label isn't selectable unless it says so.
#[mitsuami_test::test]
async fn selectable_text_reaches_the_label(app: TestApp) {
    app.mount(|| {
        Column::new().children((
            Text::new("ABCD-1234").selectable(true).test_id("key"),
            Text::new("Licence key").test_id("label"),
        ))
    });

    assert!(has(&app, "key", Prop::Selectable(true)));
    assert!(!has(&app, "label", Prop::Selectable(true)));
    app.expect(by_role(Role::StaticText, "ABCD-1234")).to_be_visible().await;
}

/// The theme's colours follow the theme while the app runs, those GTK's
/// theme has no class for too: a hint made in the dark stayed white on a
/// light window (extras' text areas).
#[cfg(all(target_os = "linux", any(feature = "gtk", feature = "gtk-kde")))]
#[mitsuami_test::test(core)]
async fn theme_colours_follow_the_theme(app: TestApp) {
    use mitsuami::core::UiCore;
    use mitsuami::gtk::adw::{ColorScheme, StyleManager};
    if app.backend_name() != "gtk" {
        return;
    }
    app.mount(|| {
        Column::new().padding(10).children((
            Text::new("Hint hint hint").color(Color::Placeholder).test_id("placeholder"),
            Text::new("Hint hint hint").color(Color::WindowBackground).test_id("background"),
        ))
    });
    // The strongest difference from the window's background in a text.
    let contrast = async |id: &str| {
        let image = app.ui().core().capture(app.window()).await.expect("a capture");
        let frame = app.get_by_test_id(id).frame();
        let px = |x: f32, y: f32| {
            let i = ((y * image.scale_factor) as usize * image.width as usize + (x * image.scale_factor) as usize) * 4;
            [0, 1, 2].map(|c| i32::from(image.rgba[i + c]))
        };
        let background = px(2.0, 2.0);
        let mut most = 0;
        for y in frame.y() as i32..(frame.y() + frame.height()) as i32 {
            for x in frame.x() as i32..(frame.x() + frame.width()) as i32 {
                let at = px(x as f32, y as f32);
                most = most.max((0..3).map(|c| (at[c] - background[c]).abs()).max().unwrap());
            }
        }
        most
    };
    let manager = StyleManager::default();
    let before = manager.color_scheme();
    let mut seen = Vec::new();
    for scheme in [ColorScheme::ForceLight, ColorScheme::ForceDark, ColorScheme::ForceLight] {
        manager.set_color_scheme(scheme);
        app.settle().await;
        seen.push((contrast("placeholder").await, contrast("background").await));
    }
    manager.set_color_scheme(before);
    // The hint shows on either, and the window's own colour on neither.
    assert!(seen.iter().all(|(hint, same)| *hint > 60 && *same < 10), "{seen:?}");
}

mitsuami_test::main!();
