//! Focus from code: a `NodeRef` focuses its control, and selects part of
//! a text field's text, as file managers select a name without its
//! extension to rename it. Asked before the control is built (a window's
//! `on_open`), it's done once it is.

use mitsuami::prelude::*;
use mitsuami_test::prelude::*;

#[mitsuami_test::test]
async fn a_node_ref_focuses_its_control(app: TestApp) {
    app.mount(move || {
        let second = node_ref();
        Column::new().children((
            TextInput::new().a11y_label("First"),
            TextInput::new().a11y_label("Second").node_ref(second),
            Button::new("Next").on_click(move || second.focus()),
        ))
    });
    app.get_by_role(Role::Button, "Next").click().await;
    app.expect(by_label("Second")).to_be_focused().await;
}

/// A file's name without its extension, and what's typed replaces it.
#[mitsuami_test::test]
async fn a_selection_selects_part_of_a_field(app: TestApp) {
    let name = signal("notes.txt".to_owned());
    app.mount(move || {
        let field = node_ref();
        Column::new().children((
            TextInput::new().bind(name).a11y_label("Name").node_ref(field),
            Button::new("Rename").on_click(move || field.select_text(0..5)),
        ))
    });
    app.get_by_role(Role::Button, "Rename").click().await;
    let field = app.get_by_label("Name");
    assert!(field.is_focused());
    assert_eq!(field.text_selection(), Some(0..5));

    field.type_text("todo").await;
    assert_eq!(name.get_untracked(), "todo.txt");
}

/// Filling a field drops its selection, so what's typed next goes at the
/// end of the new text. Headless only: where each platform leaves the
/// caret after its text is set is its own business.
#[mitsuami_test::test(headless)]
async fn filling_a_field_drops_its_selection(app: TestApp) {
    let name = signal("notes.txt".to_owned());
    app.mount(move || {
        let field = node_ref();
        Column::new().children((
            TextInput::new().bind(name).a11y_label("Name").node_ref(field),
            Button::new("Rename").on_click(move || field.select_text(0..5)),
        ))
    });
    app.get_by_role(Role::Button, "Rename").click().await;
    let field = app.get_by_label("Name");
    field.fill("a").await;
    field.type_text("b").await;
    assert_eq!(name.get_untracked(), "ab");
}

/// Characters as people see them, not bytes nor UTF-16 units: an emoji is
/// one; a range past the end is cut to it; a text area selects too.
#[mitsuami_test::test]
async fn selections_count_characters(app: TestApp) {
    let (name, notes) = (signal("📁 Photos.zip".to_owned()), signal("first\nsecond".to_owned()));
    app.mount(move || {
        let (field, area) = (node_ref(), node_ref());
        Column::new().children((
            TextInput::new().bind(name).a11y_label("Name").node_ref(field),
            TextArea::new().bind(notes).a11y_label("Notes").node_ref(area),
            Button::new("Photos").on_click(move || field.select_text(2..8)),
            Button::new("Past the end").on_click(move || field.select_text(9..99)),
            Button::new("Second line").on_click(move || area.select_text(6..12)),
        ))
    });
    app.get_by_role(Role::Button, "Photos").click().await;
    assert_eq!(app.get_by_label("Name").text_selection(), Some(2..8));
    app.get_by_role(Role::Button, "Past the end").click().await;
    assert_eq!(app.get_by_label("Name").text_selection(), Some(9..12));

    app.get_by_role(Role::Button, "Second line").click().await;
    let area = app.get_by_label("Notes");
    assert!(area.is_focused());
    assert_eq!(area.text_selection(), Some(6..12));
    area.type_text("2nd").await;
    assert_eq!(notes.get_untracked(), "first\n2nd");
}

/// A dialog asks in `on_open`, before its content is built: its field is
/// focused, with its new text selected, once it's there.
#[mitsuami_test::test]
async fn asked_before_the_control_is_built(app: TestApp) {
    let (open, draft) = (signal(false), signal(String::new()));
    app.mount(move || {
        let field = node_ref();
        Column::new().children((
            Button::new("Rename…").on_click(move || open.set(true)),
            Window::new("Rename")
                .bind(open)
                .on_open(move || {
                    draft.set("report.pdf".into());
                    field.select_text(0..6);
                })
                .content(move || {
                    Column::new().padding(12).children((
                        Text::new("New name:"),
                        TextInput::new().bind(draft).a11y_label("New name").node_ref(field),
                    ))
                }),
        ))
    });
    app.get_by_role(Role::Button, "Rename…").click().await;
    let field = app.get_by_label("New name");
    app.expect(by_label("New name")).to_be_focused().await;
    assert_eq!(field.text_selection(), Some(0..6));
}

/// A character made of several code points is one, never split: an
/// accent written as a combining mark, a family emoji joined with
/// zero-width joiners, a flag.
#[mitsuami_test::test]
async fn selections_count_graphemes(app: TestApp) {
    // "e" + U+0301; man, woman, girl joined by U+200D; the regional
    // indicators for Portugal.
    let name = signal("e\u{301}cole 👨\u{200d}👩\u{200d}👧 🇵🇹.txt".to_owned());
    app.mount(move || {
        let field = node_ref();
        Column::new().children((
            TextInput::new().bind(name).a11y_label("Name").node_ref(field),
            Button::new("École").on_click(move || field.select_text(0..5)),
            Button::new("Family").on_click(move || field.select_text(6..7)),
            Button::new("Flag").on_click(move || field.select_text(8..9)),
        ))
    });
    let field = app.get_by_label("Name");
    app.get_by_role(Role::Button, "École").click().await;
    assert_eq!(field.text_selection(), Some(0..5));
    app.get_by_role(Role::Button, "Family").click().await;
    assert_eq!(field.text_selection(), Some(6..7));
    app.get_by_role(Role::Button, "Flag").click().await;
    assert_eq!(field.text_selection(), Some(8..9));

    field.type_text("PT").await;
    assert_eq!(name.get_untracked(), "e\u{301}cole 👨\u{200d}👩\u{200d}👧 PT.txt");
}

/// A control whose row goes takes its focus nowhere unrelated: GTK moved
/// it to the window's first focusable widget, a sidebar's list, which
/// scrolled back to its top (the showcase's icon page, 2026-12-13). On GTK
/// it moves to the next row's control; elsewhere it stays with the window.
#[mitsuami_test::test]
async fn focus_in_a_row_that_goes_stays_near(app: TestApp) {
    let rows = signal(vec![1, 2, 3]);
    app.mount(move || {
        Column::new().children((
            List::new(vec!["Inbox".to_string(), "Archive".to_string()], |s: &String| s.clone(), Text::new)
                .a11y_label("Places"),
            For::new(
                move || rows.get(),
                |n| *n,
                move |n| {
                    Row::new().child(
                        Button::new(format!("Remove {n}")).on_click(move || rows.update(|r| r.retain(|m| *m != n))),
                    )
                },
            ),
        ))
    });
    let first = app.get_by_role(Role::Button, "Remove 1");
    first.focus().await;
    first.click().await;
    app.settle().await;
    app.expect(by_label("Places")).not_to_be_focused().await;
    if matches!(app.backend_name(), "gtk" | "winui") {
        app.expect(by_role(Role::Button, "Remove 2")).to_be_focused().await;
    }
}

/// A focused control goes even when the control beside it holds focus in
/// something that isn't an element: a link in a text block, which WinUI's
/// `FindFirstFocusableElement` gives as the `Hyperlink` itself. Keeping
/// focus near is the backend's best effort, never a reason to fail.
#[cfg(all(windows, not(feature = "win32")))]
#[mitsuami_test::test(core)]
async fn a_control_goes_beside_a_link_in_text(app: TestApp) {
    // Built with both Windows toolkits, the app may run on Win32.
    if mitsuami::toolkit() != mitsuami::Toolkit::WinUI {
        return;
    }
    use mitsuami::winui::bindings as w;
    use mitsuami::winui::windows_core::Interface;
    let shown = signal(true);
    app.mount(move || {
        let link = mitsuami::winui::tweak(|border: &w::Border| {
            let markup = r#"<TextBlock xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"><Hyperlink>A link</Hyperlink></TextBlock>"#;
            let text: w::UIElement = w::XamlReader::Load(markup)?.cast()?;
            border.cast::<w::IBorder>()?.SetChild(&text)
        });
        Column::new().children((
            Show::new(move || shown.get(), move || Button::new("Remove").on_click(move || shown.set(false))),
            Separator::new().native(link),
        ))
    });
    let remove = app.get_by_role(Role::Button, "Remove");
    remove.focus().await;
    remove.click().await;
    app.settle().await;
    app.expect(by_role(Role::Button, "Remove")).not_to_exist().await;
}

mitsuami_test::main!();
