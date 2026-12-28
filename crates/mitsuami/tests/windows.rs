//! `Window`: windows the app opens while it runs. Each is shown while its
//! flag is true, builds its content when it opens and disposes it when it
//! closes, closes with the scope that declared it, and leaves the close
//! button to the app.

use mitsuami::core::UiCore;
use std::cell::Cell;
use std::rc::Rc;

use mitsuami::core::{CurrentWindow, Prop, Ui, WidgetKind};
use mitsuami::prelude::*;
use mitsuami_test::prelude::*;

fn machine(app: &TestApp) -> Option<NodeId> {
    app.window_titled("Machine")
}

#[mitsuami_test::test]
async fn opens_and_closes_with_its_flag(app: TestApp) {
    let open = signal(false);
    app.mount(move || {
        Column::new().children((
            Text::new("Launcher"),
            Window::new("Machine").open(open).content(|| Text::new("Machine settings")),
        ))
    });
    assert_eq!(machine(&app), None);
    app.expect(by_text("Machine settings")).not_to_exist().await;

    open.set(true);
    app.settle().await;
    let window = machine(&app).expect("the window opened");
    assert_ne!(window, app.window());
    app.expect(by_text("Machine settings")).to_be_visible().await;
    assert_eq!(app.ui().window_of(app.get(by_text("Machine settings")).id()), Some(window));

    open.set(false);
    app.settle().await;
    assert_eq!(machine(&app), None);
    app.expect(by_text("Machine settings")).not_to_exist().await;
    app.expect(by_text("Launcher")).to_be_visible().await;
}

#[mitsuami_test::test]
async fn the_close_button_clears_a_bound_flag(app: TestApp) {
    let open = signal(true);
    app.mount(move || Window::new("Machine").bind(open).content(|| Text::new("Machine settings")));

    app.close_window(machine(&app).expect("open")).await;
    assert!(!open.get_untracked());
    assert_eq!(machine(&app), None);

    open.set(true);
    app.settle().await;
    assert!(machine(&app).is_some());
}

/// The app decides: here it keeps the window open, as it would to ask about
/// unsaved changes first.
#[mitsuami_test::test]
async fn the_app_decides_whether_it_closes(app: TestApp) {
    let asked = Rc::new(Cell::new(0));
    let count = asked.clone();
    app.mount(move || {
        let count = count.clone();
        Window::new("Machine").on_close_request(move || count.set(count.get() + 1)).content(|| Text::new("Unsaved"))
    });

    app.close_window(machine(&app).expect("open")).await;
    assert_eq!(asked.get(), 1);
    assert!(machine(&app).is_some());
    app.expect(by_text("Unsaved")).to_be_visible().await;
}

#[mitsuami_test::test]
async fn without_a_handler_the_close_button_does_nothing(app: TestApp) {
    app.mount(|| Window::new("Machine").content(|| Text::new("Stays")));

    app.close_window(machine(&app).expect("open")).await;
    assert!(machine(&app).is_some());
}

/// Declared in a part of the tree that goes away, it goes with it.
#[mitsuami_test::test]
async fn closes_with_the_scope_that_declared_it(app: TestApp) {
    let shown = signal(true);
    app.mount(move || {
        Show::new(shown, || {
            Column::new().children((Text::new("Part"), Window::new("Machine").content(|| Text::new("Inside"))))
        })
    });
    assert!(machine(&app).is_some());

    shown.set(false);
    app.settle().await;
    assert_eq!(machine(&app), None);
    app.expect(by_text("Inside")).not_to_exist().await;
}

#[mitsuami_test::test]
async fn its_title_follows_the_app(app: TestApp) {
    let title = signal("Machine".to_owned());
    app.mount(move || Window::new(title).content(|| Text::new("Inside")));
    let window = machine(&app).expect("open");

    title.set("Windows 98".into());
    app.settle().await;
    assert_eq!(app.window_titled("Windows 98"), Some(window));
    let native = app.ui().core().native_state(window).expect("a native window");
    assert!(native.props.contains(&Prop::Title("Windows 98".into())));
}

/// Each opening builds the content afresh: what was typed last time is gone.
#[mitsuami_test::test]
async fn reopening_builds_fresh_content(app: TestApp) {
    let open = signal(true);
    app.mount(move || {
        Window::new("Machine").bind(open).content(|| {
            let name = signal(String::new());
            Column::new().children((
                TextInput::new().a11y_label("Name").bind(name),
                Text::new(move || format!("Name: {}", name.get())),
            ))
        })
    });

    app.get_by_label("Name").fill("Win98").await;
    app.expect(by_text("Name: Win98")).to_exist().await;
    open.set(false);
    app.settle().await;
    open.set(true);
    app.settle().await;
    app.expect(by_text("Name: ")).to_exist().await;
}

#[mitsuami_test::test]
async fn fits_its_height_to_its_content(app: TestApp) {
    app.mount(|| {
        Window::new("Machine")
            .size(WindowSize::FitHeight(360.0))
            .content(|| Column::new().padding(20).child(Row::new().height(100)))
    });
    let size = app.ui().core().window_size(machine(&app).expect("open")).expect("sized");

    assert_eq!(size.width, 360.0);
    // Up to a pixel of slack: platforms size windows in physical pixels.
    assert!((140.0..141.0).contains(&size.height), "{size:?}");
}
/// A scroll view squeezed by its row settles: scroll bars that take room
/// (Win32's) change the view's size, and the size the bars. Laid out each
/// turn, they flipped for good: libmitsuami's cxx17 test never ended on
/// Win32, its row 23 high, then 37, then 23 again.
#[mitsuami_test::test]
async fn a_squeezed_scroll_view_settles(app: TestApp) {
    app.mount(|| {
        Window::new("Machine").size(WindowSize::FitHeight(320.0)).content(|| {
            Row::new().grow(1.0).children((
                Checkbox::new("On"),
                Button::new("Cancel"),
                ScrollView::new()
                    .axes(ScrollAxes::Both)
                    .test_id("scroll")
                    .child(Select::new("Count").options(["One", "Two"])),
                Column::new().width(50.pct()).grow(1.0),
            ))
        })
    });
    let started = std::time::Instant::now();
    app.settle().await;
    assert!(started.elapsed() < std::time::Duration::from_secs(3), "it took {:?} to settle", started.elapsed());
    let frame = app.get_by_test_id("scroll").frame();
    app.settle().await;
    assert_eq!(app.get_by_test_id("scroll").frame(), frame, "still moving");
}

/// Its size is read as it opens: a change applies at the next opening.
#[mitsuami_test::test]
async fn its_size_applies_at_the_next_opening(app: TestApp) {
    let open = signal(true);
    let wide = signal(false);
    app.mount(move || {
        Window::new("Machine")
            .size(move || WindowSize::Fixed(Size::new(if wide.get() { 400.0 } else { 300.0 }, 200.0)))
            .open(open)
            .content(|| Text::new("Screen"))
    });
    assert_eq!(app.ui().core().window_size(machine(&app).expect("open")).expect("sized").width, 300.0);

    wide.set(true);
    app.settle().await;
    assert_eq!(app.ui().core().window_size(machine(&app).expect("still open")).expect("sized").width, 300.0);

    open.set(false);
    app.settle().await;
    open.set(true);
    app.settle().await;
    assert_eq!(app.ui().core().window_size(machine(&app).expect("open again")).expect("sized").width, 400.0);
}

/// Up to a pixel of slack: platforms size windows in physical pixels.
fn height_of(app: &TestApp, window: NodeId) -> f32 {
    app.ui().core().window_size(window).expect("sized").height
}

fn about(height: f32, expected: f32) -> bool {
    (expected..expected + 1.0).contains(&height)
}

/// 20 points of padding around a 100-point row, and another while `more`.
fn growing(more: Signal<bool>) -> impl View {
    Column::new().padding(20).children((Row::new().height(100), Show::new(more, || Row::new().height(100))))
}

/// A `FollowHeight` window grows and shrinks with its content, and the
/// user resizes only its width.
#[mitsuami_test::test]
async fn follows_its_content_height(app: TestApp) {
    let more = signal(false);
    app.mount(move || Window::new("Machine").size(WindowSize::FollowHeight(360.0)).content(move || growing(more)));
    let window = machine(&app).expect("open");
    assert!(native_props(&app, window).contains(&Prop::HeightFollowsContent(true)));
    assert!(about(height_of(&app, window), 140.0), "{:?}", app.ui().core().window_size(window));

    more.set(true);
    app.settle().await;
    assert!(about(height_of(&app, window), 240.0), "grew: {:?}", app.ui().core().window_size(window));

    more.set(false);
    app.settle().await;
    assert!(about(height_of(&app, window), 140.0), "shrank: {:?}", app.ui().core().window_size(window));

    // GTK can't hold only the height, so there the window isn't
    // resizable at all.
    app.resize_window(window, Size::new(480.0, 400.0)).await;
    let size = app.ui().core().window_size(window).expect("sized");
    assert!(about(size.height, 140.0), "the user keeps its height: {size:?}");
    if app.backend_name() != "gtk" {
        assert_eq!(size.width, 480.0);
    }
}

/// The app sets its width; the content keeps setting its height.
#[mitsuami_test::test]
async fn the_app_sets_the_width_of_a_window_that_follows(app: TestApp) {
    let more = signal(false);
    app.mount(move || Window::new("Machine").size(WindowSize::FollowHeight(360.0)).content(move || growing(more)));
    let window = machine(&app).expect("open");

    app.ui().core().set_window_size(window, Size::new(500.0, 600.0));
    app.settle().await;
    let size = app.ui().core().window_size(window).expect("sized");
    assert_eq!(size.width, 500.0);
    assert!(about(size.height, 140.0), "{size:?}");

    more.set(true);
    app.settle().await;
    assert!(about(height_of(&app, window), 240.0), "still follows: {:?}", app.ui().core().window_size(window));
}

/// No shorter than its minimum: the content is laid out at the height the
/// window has, and it follows again once the content is taller.
#[mitsuami_test::test]
async fn a_window_that_follows_keeps_its_minimum(app: TestApp) {
    let more = signal(false);
    app.mount(move || {
        Window::new("Machine")
            .size(WindowSize::FollowHeight(360.0))
            .min_size(Size::new(200.0, 200.0))
            .content(move || growing(more))
    });
    let window = machine(&app).expect("open");
    app.settle().await;
    assert!(about(height_of(&app, window), 200.0), "{:?}", app.ui().core().window_size(window));

    more.set(true);
    app.settle().await;
    assert!(about(height_of(&app, window), 240.0), "{:?}", app.ui().core().window_size(window));

    more.set(false);
    app.settle().await;
    assert!(about(height_of(&app, window), 200.0), "{:?}", app.ui().core().window_size(window));
}

/// One the user can't resize follows its content too: AppKit calls every
/// such window zoomed, and a zoomed one keeps its size.
#[mitsuami_test::test]
async fn follows_its_content_height_when_not_resizable(app: TestApp) {
    let more = signal(false);
    app.mount(move || {
        Window::new("Machine").size(WindowSize::FollowHeight(360.0)).resizable(false).content(move || growing(more))
    });
    let window = machine(&app).expect("open");
    app.settle().await;
    assert!(about(height_of(&app, window), 140.0), "{:?}", app.ui().core().window_size(window));

    more.set(true);
    app.settle().await;
    assert!(about(height_of(&app, window), 240.0), "grew: {:?}", app.ui().core().window_size(window));

    more.set(false);
    app.settle().await;
    assert!(about(height_of(&app, window), 140.0), "shrank: {:?}", app.ui().core().window_size(window));
}

/// One the user can't resize takes the app's size, isn't maximized until
/// the app says so, and goes back to its size after.
#[mitsuami_test::test]
async fn maximizes_when_not_resizable(app: TestApp) {
    let maximized = signal(false);
    app.mount(move || {
        Window::new("Machine")
            .size(Size::new(360.0, 200.0))
            .resizable(false)
            .maximized(maximized)
            .content(|| Text::new("Screen"))
    });
    let window = machine(&app).expect("open");
    app.settle().await;
    assert!(!maximized.get_untracked());
    app.ui().core().set_window_size(window, Size::new(400.0, 240.0));
    app.settle().await;
    assert_eq!(app.ui().core().window_size(window), Some(Size::new(400.0, 240.0)));

    maximized.set(true);
    app.settle().await;
    assert!(maximized.get_untracked());
    if app.backend_name() == "appkit" {
        let size = app.ui().core().window_size(window).expect("sized");
        assert!(size.width > 400.0 && size.height > 240.0, "{size:?}");
    }
    maximized.set(false);
    app.settle().await;
    assert!(!maximized.get_untracked());
    assert_eq!(app.ui().core().window_size(window), Some(Size::new(400.0, 240.0)));
}

/// `FollowHeightUntilResized` follows until the user changes its height,
/// and keeps following while they change only its width.
#[mitsuami_test::test]
async fn follows_its_content_height_until_the_user_resizes_it(app: TestApp) {
    let more = signal(false);
    app.mount(move || {
        Window::new("Machine").size(WindowSize::FollowHeightUntilResized(360.0)).content(move || growing(more))
    });
    let window = machine(&app).expect("open");
    assert!(!native_props(&app, window).contains(&Prop::HeightFollowsContent(true)));
    let height = height_of(&app, window);
    assert!(about(height, 140.0), "{:?}", app.ui().core().window_size(window));

    app.resize_window(window, Size::new(480.0, height)).await;
    more.set(true);
    app.settle().await;
    assert!(about(height_of(&app, window), 240.0), "still follows: {:?}", app.ui().core().window_size(window));

    app.resize_window(window, Size::new(480.0, 400.0)).await;
    more.set(false);
    app.settle().await;
    assert_eq!(app.ui().core().window_size(window), Some(Size::new(480.0, 400.0)), "the user's size stays");
}

/// Its controls work, and share the app's state with the other windows.
#[mitsuami_test::test]
async fn shares_state_with_the_other_windows(app: TestApp) {
    let count = signal(0);
    app.mount(move || {
        Column::new().children((
            Text::new(move || format!("Clicked {} times", count.get())),
            Window::new("Machine").content(move || Button::new("Click").on_click(move || count.update(|c| *c += 1))),
        ))
    });

    app.get_by_role(Role::Button, "Click").click().await;
    app.get_by_role(Role::Button, "Click").click().await;
    app.expect(by_text("Clicked 2 times")).to_exist().await;
}

/// The modal prop, as the native window carries it.
fn modal(app: &TestApp, window: NodeId) -> Option<Prop> {
    let native = app.ui().core().native_state(window).expect("a native window");
    native.props.into_iter().find(|p| matches!(p, Prop::Modal { .. }))
}

/// A modal window belongs to the window it's declared in; a plain one
/// belongs to none. How it's shown (a sheet, a modal loop, a modal dialog)
/// is the platform's, and needs a window on screen, which tests don't
/// have.
#[mitsuami_test::test]
async fn a_modal_window_belongs_to_the_window_it_is_declared_in(app: TestApp) {
    app.mount(|| {
        Column::new().children((
            Window::new("Sheet").modal(Modality::Window).content(|| Text::new("In the sheet")),
            Window::new("Dialog").modal(Modality::Application).content(|| {
                // Declared inside the dialog: it belongs to the dialog.
                Window::new("Nested").modal(Modality::Window).content(|| Text::new("Deeper"))
            }),
            Window::new("Plain").content(|| Text::new("Free")),
        ))
    });
    let (sheet, dialog, nested, plain) = (
        app.window_titled("Sheet").expect("open"),
        app.window_titled("Dialog").expect("open"),
        app.window_titled("Nested").expect("open"),
        app.window_titled("Plain").expect("open"),
    );

    assert_eq!(modal(&app, sheet), Some(Prop::Modal { owner: Some(app.window()), modality: Modality::Window }));
    assert_eq!(modal(&app, dialog), Some(Prop::Modal { owner: Some(app.window()), modality: Modality::Application }));
    assert_eq!(modal(&app, nested), Some(Prop::Modal { owner: Some(dialog), modality: Modality::Window }));
    assert_eq!(modal(&app, plain), None);
}

/// The app destroys windows: a dialog still open as its window goes stays,
/// and works, until the app destroys it too.
#[mitsuami_test::test]
async fn a_dialog_outlives_its_window(app: TestApp) {
    let ui = app.ui();
    for modality in [Modality::Window, Modality::Application] {
        let owner = ui.create_window("Owner", Size::new(300.0, 200.0));
        let dialog = ui.create_window("Dialog", Size::new(200.0, 100.0));
        ui.set_prop(dialog, Prop::Modal { owner: Some(owner), modality });
        let text = ui.create(WidgetKind::Text, vec![Prop::Text("Still here".into())]);
        ui.append_child(dialog, text);
        app.settle().await;

        ui.destroy(owner);
        app.settle().await;
        assert_eq!(app.window_titled("Dialog"), Some(dialog));
        app.expect(by_text("Still here")).to_be_visible().await;
        ui.set_prop(text, Prop::Text("Changed".into()));
        app.expect(by_text("Changed")).to_be_visible().await;

        ui.destroy(dialog);
        app.settle().await;
        assert_eq!(app.window_titled("Dialog"), None);
    }
}

/// A modal window that closes gives the app back.
#[mitsuami_test::test]
async fn a_modal_window_closes_like_any_other(app: TestApp) {
    let open = signal(true);
    let count = signal(0);
    app.mount(move || {
        Column::new().children((
            Button::new("Count").on_click(move || count.update(|c| *c += 1)),
            Window::new("Sheet")
                .modal(Modality::Window)
                .bind(open)
                .content(move || Button::new("Done").role(ButtonRole::Cancel).on_click(move || open.set(false))),
        ))
    });

    app.get_by_role(Role::Button, "Done").click().await;
    assert_eq!(app.window_titled("Sheet"), None);
    app.get_by_role(Role::Button, "Count").click().await;
    assert_eq!(count.get_untracked(), 1);
}

/// Escape asks a dialog (a modal window) to close, as the close button
/// does, whichever modality; a plain window ignores it, as on every
/// platform. The app-modal dialog goes first: while it shows, it blocks
/// the other windows (Qt doesn't give them keys).
#[mitsuami_test::test]
async fn escape_asks_a_modal_window_to_close(app: TestApp) {
    let (sheet, dialog, plain) = (signal(true), signal(true), signal(true));
    app.mount(move || {
        let field = |name: &'static str| move || TextInput::new().a11y_label(name);
        Column::new().children((
            Window::new("Sheet").modal(Modality::Window).bind(sheet).content(field("In the sheet")),
            Window::new("Dialog").modal(Modality::Application).bind(dialog).content(field("In the dialog")),
            Window::new("Plain").bind(plain).content(field("In the window")),
        ))
    });

    app.get_by_label("In the dialog").press(Key::Escape).await;
    assert!(!dialog.get_untracked());
    app.get_by_label("In the sheet").press(Key::Escape).await;
    assert!(!sheet.get_untracked());
    app.get_by_label("In the window").press(Key::Escape).await;
    assert!(plain.get_untracked());
}

/// Escape closes a dialog with nothing in it to focus: on AppKit the
/// focus is then the window itself, which no view turns Escape into
/// `cancelOperation:` for.
#[mitsuami_test::test]
async fn escape_closes_a_dialog_with_nothing_focused(app: TestApp) {
    let dialog = signal(true);
    app.mount(move || {
        Window::new("Dialog").modal(Modality::Application).bind(dialog).content(|| Text::new("Nothing to focus"))
    });

    app.get_by_text("Nothing to focus").press(Key::Escape).await;
    assert!(!dialog.get_untracked());
}

/// A key handler round a field takes Escape before the dialog does, as
/// it takes any key the field doesn't use: one Escape cancels what the
/// field is for, a second closes the dialog. GTK's and WinUI's drivers
/// run the window's Escape directly (they can't send the key), so only
/// a real key shows it there.
#[mitsuami_test::test]
async fn escape_goes_to_a_key_handler_round_a_field_first(app: TestApp) {
    let (dialog, cancelled) = (signal(true), signal(false));
    app.mount(move || {
        Window::new("Dialog").modal(Modality::Application).bind(dialog).content(move || {
            Column::new().on_key(Key::Escape, move || cancelled.set(true)).child(TextInput::new().a11y_label("Label"))
        })
    });
    if matches!(app.backend_name(), "gtk" | "winui") {
        return;
    }

    app.get_by_label("Label").press(Key::Escape).await;
    assert!(cancelled.get_untracked());
    assert!(dialog.get_untracked());
}

/// AppKit gives Escape to a Cancel button first (its key equivalent), as a
/// Win32 dialog does (Escape is its Cancel button's); the other platforms'
/// Cancel buttons are ordinary, so the window takes it.
#[mitsuami_test::test]
async fn escape_presses_the_cancel_button_on_appkit(app: TestApp) {
    let by = Rc::new(Cell::new(""));
    let (button, request) = (by.clone(), by.clone());
    app.mount(move || {
        let (button, request) = (button.clone(), request.clone());
        Window::new("Sheet").modal(Modality::Window).on_close_request(move || request.set("request")).content(
            move || {
                let button = button.clone();
                Column::new().children((
                    TextInput::new().a11y_label("Name"),
                    Button::new("Cancel").role(ButtonRole::Cancel).on_click(move || button.set("button")),
                ))
            },
        )
    });

    app.get_by_label("Name").press(Key::Escape).await;
    assert_eq!(by.get(), if matches!(app.backend_name(), "appkit" | "win32") { "button" } else { "request" });
}

/// In `view!`, the title is an attribute, wherever it's written, and the
/// children are the content, built at each opening.
#[mitsuami_test::test]
async fn works_in_view_macros(app: TestApp) {
    let open = signal(true);
    let memory = signal(64);
    app.mount(move || {
        view! {
            <Column>
                <Text>"Launcher"</Text>
                <Window bind=open modal=Modality::Window title="Machine">
                    <Text>{move || format!("{} MB", memory.get())}</Text>
                </Window>
            </Column>
        }
    });
    let window = machine(&app).expect("the window opened");
    assert_eq!(modal(&app, window), Some(Prop::Modal { owner: Some(app.window()), modality: Modality::Window }));
    app.expect(by_text("64 MB")).to_be_visible().await;

    app.close_window(window).await;
    assert!(!open.get_untracked());
    app.expect(by_text("64 MB")).not_to_exist().await;

    memory.set(128);
    open.set(true);
    app.settle().await;
    app.expect(by_text("128 MB")).to_be_visible().await;
}

/// A dialog nested in a window, as apps nest them: it edits a draft of the
/// window's form, started at each opening, which OK applies and Cancel or
/// the close button drops.
#[mitsuami_test::test]
async fn a_nested_dialog_applies_or_drops_its_changes(app: TestApp) {
    let open = signal(true);
    let form = signal(2);
    let dialog = signal(false);
    app.mount(move || {
        let draft = signal(0);
        view! {
            <Window title="Machine" bind=open>
                <Column>
                    <Text>{move || format!("{} CPUs", form.get())}</Text>
                    <Button @click=move || dialog.set(true)>"Advanced…"</Button>
                    <Window title="Advanced" modal=Modality::Window bind=dialog @open=move || draft.set(form.get_untracked())>
                        <Column>
                            <NumberInput label="Processors" bind=draft/>
                            <Button role=ButtonRole::Cancel @click=move || dialog.set(false)>"Cancel"</Button>
                            <Button role=ButtonRole::Default @click=move || {
                                form.set(draft.get_untracked());
                                dialog.set(false);
                            }>"OK"</Button>
                        </Column>
                    </Window>
                </Column>
            </Window>
        }
    });
    let owner = machine(&app).expect("open");
    let processors = || by_role(Role::SpinButton, "Processors");

    app.get_by_role(Role::Button, "Advanced…").click().await;
    let advanced = app.window_titled("Advanced").expect("the dialog opened");
    assert_eq!(modal(&app, advanced), Some(Prop::Modal { owner: Some(owner), modality: Modality::Window }));
    app.expect(processors()).to_have_value("2").await;
    app.get(processors()).set_number(4.0).await;
    app.get_by_role(Role::Button, "Cancel").click().await;
    assert_eq!(app.window_titled("Advanced"), None);
    app.expect(by_text("2 CPUs")).to_be_visible().await;

    // Each opening starts from the form, not from the dropped draft.
    app.get_by_role(Role::Button, "Advanced…").click().await;
    app.expect(processors()).to_have_value("2").await;
    app.get(processors()).set_number(4.0).await;
    app.get_by_role(Role::Button, "OK").click().await;
    app.expect(by_text("4 CPUs")).to_be_visible().await;

    app.get_by_role(Role::Button, "Advanced…").click().await;
    app.close_window(app.window_titled("Advanced").expect("open")).await;
    assert_eq!(app.window_titled("Advanced"), None);
    assert!(!dialog.get_untracked());

    // It closes with the window it's nested in.
    app.get_by_role(Role::Button, "Advanced…").click().await;
    open.set(false);
    app.settle().await;
    assert_eq!(app.window_titled("Advanced"), None);
    assert_eq!(machine(&app), None);
}

fn native_props(app: &TestApp, window: NodeId) -> Vec<Prop> {
    app.ui().core().native_state(window).expect("a native window").props
}

/// Full screen follows the app, and the window comes back to its size.
/// A window shows it the platform's way: headless fills its screen;
/// AppKit waits for the window to be shown, which tests don't do, and
/// the mirror check compares what it will show.
#[mitsuami_test::test]
async fn full_screen_follows_the_app(app: TestApp) {
    let full = signal(false);
    app.mount(move || {
        Window::new("Machine").size(Size::new(400.0, 300.0)).full_screen(full).content(|| Text::new("Screen"))
    });
    let window = machine(&app).expect("open");
    let windowed = app.ui().core().window_size(window).expect("sized");

    full.set(true);
    app.settle().await;
    assert!(native_props(&app, window).contains(&Prop::FullScreen(true)));
    if app.is_headless() {
        assert_eq!(app.ui().core().window_size(window), Some(app.headless().screen()));
    }
    assert!(full.get_untracked());

    full.set(false);
    app.settle().await;
    assert!(native_props(&app, window).contains(&Prop::FullScreen(false)));
    assert_eq!(app.ui().core().window_size(window), Some(windowed));
}

/// The user puts it in full screen, or takes it out, the platform's way
/// (the title bar's button, the window manager's key): the app's signal
/// follows.
#[mitsuami_test::test(headless)]
async fn the_user_changes_full_screen_too(app: TestApp) {
    let full = signal(false);
    app.mount(move || Window::new("Machine").full_screen(full).content(|| Text::new("Screen")));
    let window = machine(&app).expect("open");

    app.headless().set_full_screen(window, true);
    app.settle().await;
    assert!(full.get_untracked());
    assert_eq!(app.ui().core().window_size(window), Some(app.headless().screen()));

    app.headless().set_full_screen(window, false);
    app.settle().await;
    assert!(!full.get_untracked());
}

/// The app hears its window become active and stop being it, and so does a surface in it, which
/// keeps its focus. Other windows' surfaces hear nothing.
#[mitsuami_test::test(headless)]
async fn the_active_window_is_reported(app: TestApp) {
    let heard = signal(Vec::<bool>::new());
    let surface = signal(Vec::<bool>::new());
    let elsewhere = signal(Vec::<bool>::new());
    app.mount(move || {
        Column::new().children((
            Window::new("Machine").on_active_changed(move |active| heard.update(|h| h.push(active))).content(
                move || {
                    GpuSurface::new().label("here").on_window_active(move |active| surface.update(|s| s.push(active)))
                },
            ),
            GpuSurface::new().label("there").on_window_active(move |active| elsewhere.update(|e| e.push(active))),
        ))
    });
    let window = machine(&app).expect("open");

    app.headless().set_window_active(window, false);
    app.settle().await;
    app.headless().set_window_active(window, true);
    app.settle().await;
    assert_eq!(heard.get_untracked(), [false, true]);
    assert_eq!(surface.get_untracked(), [false, true]);
    assert!(elsewhere.get_untracked().is_empty());
}

/// A window smaller than its minimum grows to it, whenever the minimum
/// changes, and the app's sizes go no smaller.
#[mitsuami_test::test]
async fn grows_to_its_minimum_size(app: TestApp) {
    let min = signal(Size::new(400.0, 250.0));
    app.mount(move || {
        Window::new("Machine").size(Size::new(300.0, 200.0)).min_size(min).content(|| Text::new("Screen"))
    });
    let window = machine(&app).expect("open");
    app.settle().await;
    assert_eq!(app.ui().core().window_size(window), Some(Size::new(400.0, 250.0)));
    assert!(native_props(&app, window).contains(&Prop::MinSize(Size::new(400.0, 250.0))));

    min.set(Size::new(500.0, 200.0));
    app.settle().await;
    assert_eq!(app.ui().core().window_size(window), Some(Size::new(500.0, 250.0)));

    app.ui().core().set_window_size(window, Size::new(200.0, 400.0));
    app.settle().await;
    assert_eq!(app.ui().core().window_size(window), Some(Size::new(500.0, 400.0)));
}

/// The user can't make it smaller than its minimum either.
#[mitsuami_test::test]
async fn the_user_goes_no_smaller_than_its_minimum(app: TestApp) {
    app.mount(|| {
        Window::new("Machine")
            .size(Size::new(400.0, 300.0))
            .min_size(Size::new(320.0, 240.0))
            .content(|| Text::new("Screen"))
    });
    let window = machine(&app).expect("open");

    app.resize_window(window, Size::new(100.0, 100.0)).await;
    assert_eq!(app.ui().core().window_size(window), Some(Size::new(320.0, 240.0)));
}

/// The app resizes it as it likes, and the content follows.
#[mitsuami_test::test]
async fn the_app_resizes_it(app: TestApp) {
    app.mount(|| {
        Window::new("Machine")
            .size(Size::new(400.0, 300.0))
            .content(|| Column::new().child(Row::new().test_id("fill").size(100.vw(), 100.vh())))
    });
    let window = machine(&app).expect("open");

    app.ui().core().set_window_size(window, Size::new(640.0, 480.0));
    app.settle().await;
    assert_eq!(app.ui().core().window_size(window), Some(Size::new(640.0, 480.0)));
    app.expect(by_test_id("fill")).to_have_frame(Rect::new(0.0, 0.0, 640.0, 480.0)).await;
}

/// Resized while its content is built, before it's first shown: it opens
/// at that size, and the content is laid out at it.
#[mitsuami_test::test(core)]
async fn the_app_resizes_it_before_it_shows(app: TestApp) {
    app.mount(|| {
        let ui = inject::<Ui>().expect("a window's content");
        let CurrentWindow(window) = inject::<CurrentWindow>().expect("a window's content");
        ui.core().set_window_size(window, Size::new(640.0, 300.0));
        Column::new().child(Row::new().test_id("fill").size(100.vw(), 100.vh()))
    });

    app.settle().await;
    app.expect(by_test_id("fill")).to_have_frame(Rect::new(0.0, 0.0, 640.0, 300.0)).await;
}

/// Resized as the focus comes back to it: a Wayland compositor's message
/// on its way then carries the size it had, and doesn't undo the app's
/// (bemtvi's, on KWin). Only a real compositor sends one, and not in time
/// at every turn, so it's tried a few times.
#[mitsuami_test::test]
async fn a_size_holds_as_the_focus_comes_back(app: TestApp) {
    let open = signal(false);
    app.mount(move || Window::new("Machine").open(open).content(|| Text::new("Machine settings")));
    // Time for the compositor to answer, without its answer being read.
    let answer = || std::thread::sleep(std::time::Duration::from_millis(100));
    for _ in 0..6 {
        app.ui().core().set_window_size(app.window(), Size::new(700.0, 500.0));
        open.set(true);
        app.settle().await;
        answer();
        app.settle().await;

        open.set(false);
        app.ui().core().tick();
        answer();
        app.ui().core().set_window_size(app.window(), Size::new(640.0, 320.0));
        app.settle().await;
        answer();
        app.settle().await;
        assert_eq!(app.ui().core().window_size(app.window()), Some(Size::new(640.0, 320.0)));
    }
}

/// `view!` takes them as attributes.
#[mitsuami_test::test]
async fn full_screen_and_minimum_size_in_view_macros(app: TestApp) {
    let full = signal(false);
    app.mount(move || {
        view! {
            <Window title="Machine" full_screen=full min_size=Size::new(320.0, 240.0)>
                <Text>"Screen"</Text>
            </Window>
        }
    });
    let window = machine(&app).expect("open");
    assert!(native_props(&app, window).contains(&Prop::MinSize(Size::new(320.0, 240.0))));
}

/// A minimum larger than the screen goes no larger than the screen: a
/// window grows to fit it at most (headless's screen is 1280 × 800).
#[mitsuami_test::test]
async fn its_minimum_goes_no_larger_than_the_screen(app: TestApp) {
    app.mount(|| {
        Window::new("Machine")
            .size(Size::new(400.0, 300.0))
            .min_size(Size::new(10_000.0, 10_000.0))
            .content(|| Text::new("Screen"))
    });
    let window = machine(&app).expect("open");
    app.settle().await;

    let size = app.ui().core().window_size(window).expect("sized");
    assert!(size.width > 400.0 && size.height > 300.0, "it grew: {size:?}");
    assert!(size.width < 10_000.0 && size.height < 10_000.0, "to the screen at most: {size:?}");
    if app.is_headless() {
        assert_eq!(size, app.headless().screen());
    }
}

/// Maximized follows the app, and the window comes back to its size. A
/// window shows it the platform's way: headless fills its work area,
/// AppKit zooms it to its screen's. Windows maximizes a window by showing
/// it, so WinUI and Win32 keep the state until the window shows (test
/// windows never do), and the size meanwhile.
#[mitsuami_test::test]
async fn maximized_follows_the_app(app: TestApp) {
    let zoomed = signal(false);
    app.mount(move || {
        Window::new("Machine").size(Size::new(400.0, 300.0)).maximized(zoomed).content(|| Text::new("Screen"))
    });
    let window = machine(&app).expect("open");
    let restored = app.ui().core().window_size(window).expect("sized");

    zoomed.set(true);
    app.settle().await;
    assert!(native_props(&app, window).contains(&Prop::Maximized(true)));
    let size = app.ui().core().window_size(window).expect("sized");
    if matches!(app.backend_name(), "winui" | "win32") {
        assert_eq!(size, restored);
    } else {
        assert!(size.width > restored.width && size.height > restored.height, "{size:?} from {restored:?}");
    }
    if app.is_headless() {
        assert_eq!(size, app.headless().work_area());
    }
    assert!(zoomed.get_untracked());

    zoomed.set(false);
    app.settle().await;
    assert!(native_props(&app, window).contains(&Prop::Maximized(false)));
    assert_eq!(app.ui().core().window_size(window), Some(restored));
}

/// A window asked to open maximized stays asked: the sizing it goes
/// through on its way to the screen isn't the user restoring it. (An app
/// that remembers how its window was left opens it this way.) WinUI
/// maximizes a window as it shows, and test windows never do, so there
/// the asked-for state is what it will show.
#[mitsuami_test::test]
async fn opens_maximized(app: TestApp) {
    let zoomed = signal(true);
    app.mount(move || {
        Window::new("Machine").size(Size::new(400.0, 300.0)).maximized(zoomed).content(|| Text::new("Screen"))
    });
    let window = machine(&app).expect("open");
    app.settle().await;
    assert!(zoomed.get_untracked(), "still maximized");
    assert!(native_props(&app, window).contains(&Prop::Maximized(true)));
}

/// A frame it opens at places and sizes it: the content is laid out at
/// its size, and the frame stays the app's. Where the platform can't place
/// windows (GTK), the size still holds.
#[mitsuami_test::test]
async fn opens_at_its_frame(app: TestApp) {
    let at = WindowFrame { position: Some(Point::new(200.0, 150.0)), size: Size::new(500.0, 400.0) };
    let frame = signal(Some(at));
    app.mount(move || {
        Window::new("Machine")
            .size(Size::new(300.0, 200.0))
            .frame(frame)
            .content(|| Column::new().child(Row::new().test_id("fill").size(100.vw(), 100.vh())))
    });
    let window = machine(&app).expect("open");
    app.settle().await;
    assert_eq!(app.ui().core().window_size(window), Some(Size::new(500.0, 400.0)));
    app.expect(by_test_id("fill")).to_have_frame(Rect::new(0.0, 0.0, 500.0, 400.0)).await;
    assert_eq!(frame.get_untracked().map(|f| f.size), Some(Size::new(500.0, 400.0)));
    if app.is_headless() {
        assert_eq!(frame.get_untracked(), Some(at));
        assert_eq!(native_props(&app, window).iter().find(|p| matches!(p, Prop::Frame(_))), Some(&Prop::Frame(at)));
    }
}

/// Opened with no frame, the platform says where it put it: the app hears
/// its frame, at its size, and keeps it to open it there next time.
#[mitsuami_test::test]
async fn says_where_it_opened(app: TestApp) {
    let frame = signal(None::<WindowFrame>);
    app.mount(move || {
        Window::new("Machine").size(Size::new(400.0, 300.0)).frame(frame).content(|| Text::new("Screen"))
    });
    machine(&app).expect("open");
    app.settle().await;
    let heard = frame.get_untracked().expect("a frame");
    assert_eq!(heard.size, Size::new(400.0, 300.0));
    if app.is_headless() {
        assert_eq!(heard.position, Some(app.headless().new_window_at()));
    }
}

/// The user moving or resizing it changes its frame; maximizing it
/// doesn't, and restoring it brings back the frame it had.
#[mitsuami_test::test(headless)]
async fn the_user_moves_and_resizes_its_frame(app: TestApp) {
    let frame = signal(None::<WindowFrame>);
    let zoomed = signal(false);
    app.mount(move || {
        Window::new("Machine")
            .size(Size::new(400.0, 300.0))
            .frame(frame)
            .maximized(zoomed)
            .content(|| Text::new("Screen"))
    });
    let window = machine(&app).expect("open");
    app.settle().await;

    app.headless().move_window(window, Point::new(300.0, 200.0));
    app.settle().await;
    assert_eq!(frame.get_untracked().and_then(|f| f.position), Some(Point::new(300.0, 200.0)));

    app.headless().resize_window(window, Size::new(500.0, 350.0));
    app.settle().await;
    let left = WindowFrame { position: Some(Point::new(300.0, 200.0)), size: Size::new(500.0, 350.0) };
    assert_eq!(frame.get_untracked(), Some(left));

    app.headless().set_maximized(window, true);
    app.settle().await;
    assert_eq!(frame.get_untracked(), Some(left), "maximizing keeps the frame to go back to");
    app.headless().set_maximized(window, false);
    app.settle().await;
    assert_eq!(app.ui().core().window_size(window), Some(Size::new(500.0, 350.0)));
}

/// A frame on a screen that isn't there any more (a display unplugged since
/// it was saved) comes back onto the screen, no larger than it.
#[mitsuami_test::test(headless)]
async fn a_frame_off_the_screen_comes_back(app: TestApp) {
    let frame =
        signal(Some(WindowFrame { position: Some(Point::new(4000.0, 3000.0)), size: Size::new(5000.0, 300.0) }));
    app.mount(move || Window::new("Machine").frame(frame).content(|| Text::new("Screen")));
    let window = machine(&app).expect("open");
    app.settle().await;
    let area = app.ui().core().work_area(Some(window)).expect("a work area");
    let now = frame.get_untracked().expect("a frame");
    assert_eq!(now.size, Size::new(area.width, 300.0));
    let at = now.position.expect("placed");
    assert!(at.x + now.size.width <= app.headless().screen().width, "on the screen: {at:?}");
    assert!(at.y + now.size.height <= app.headless().screen().height, "on the screen: {at:?}");
}

/// Placed centred when no frame says where, and centred again when the
/// app asks; the user can still move it.
#[mitsuami_test::test]
async fn opens_centred(app: TestApp) {
    let frame = signal(None::<WindowFrame>);
    app.mount(move || {
        Window::new("Machine")
            .size(Size::new(400.0, 300.0))
            .placement(Placement::Centred)
            .frame(frame)
            .content(|| Text::new("Screen"))
    });
    let window = machine(&app).expect("open");
    app.settle().await;
    assert!(native_props(&app, window).contains(&Prop::Placement(Placement::Centred)));
    if !app.is_headless() {
        return;
    }
    let centred = frame.get_untracked().and_then(|f| f.position).expect("placed");
    let screen = app.headless().screen();
    assert_eq!(centred.x, (screen.width - 400.0) / 2.0);

    app.headless().move_window(window, Point::new(10.0, 40.0));
    app.settle().await;
    assert_eq!(frame.get_untracked().and_then(|f| f.position), Some(Point::new(10.0, 40.0)));
    app.ui().core().centre_window(window);
    app.settle().await;
    assert_eq!(frame.get_untracked().and_then(|f| f.position), Some(centred));
}

/// A size in fractions of the screen's work area.
#[mitsuami_test::test]
async fn opens_at_a_fraction_of_the_screen(app: TestApp) {
    app.mount(|| {
        Window::new("Machine").size(WindowSize::Screen { width: 0.5, height: 0.25 }).content(|| Text::new("Screen"))
    });
    let window = machine(&app).expect("open");
    app.settle().await;
    let area = app.ui().core().work_area(None).expect("a work area");
    let size = app.ui().core().window_size(window).expect("sized");
    assert_eq!(size, Size::new((area.width * 0.5).round(), (area.height * 0.25).round()));
}

/// Centred as it's made (in the same turn, before it's shown): centred as it shows.
#[mitsuami_test::test(headless, core)]
async fn centred_as_it_is_made(app: TestApp) {
    let frame = signal(None::<WindowFrame>);
    app.mount(move || {
        Window::new("Machine")
            .size(Size::new(400.0, 300.0))
            .frame(frame)
            .on_open(|| {
                let ui = inject::<Ui>().expect("in the app");
                let CurrentWindow(window) = inject::<CurrentWindow>().expect("its window");
                ui.core().centre_window(window);
            })
            .content(|| Text::new("Screen"))
    });
    machine(&app).expect("open");
    app.settle().await;
    let at = frame.get_untracked().and_then(|f| f.position).expect("placed");
    assert_eq!(at.x, (app.headless().screen().width - 400.0) / 2.0);
}

/// A window that follows its content's height and opens at a frame it was left at
/// still follows its content: the frame gives its width (and where it is), not a
/// fixed height.
#[mitsuami_test::test(headless)]
async fn a_following_window_opened_at_its_frame_still_follows(app: TestApp) {
    let frame = signal(Some(WindowFrame { position: Some(Point::new(200.0, 150.0)), size: Size::new(500.0, 333.0) }));
    let rows = signal(1usize);
    app.mount(move || {
        Window::new("Machine").size(WindowSize::FollowHeight(300.0)).frame(frame).content(move || {
            Column::new().children(For::new(
                move || (0..rows.get()).collect::<Vec<_>>(),
                |i| *i,
                |i| Text::new(format!("Row {i}")),
            ))
        })
    });
    let window = machine(&app).expect("open");
    app.settle().await;
    assert_eq!(app.ui().core().window_size(window).map(|s| s.width), Some(500.0));
    assert!(native_props(&app, window).contains(&Prop::HeightFollowsContent(true)));
    let before = app.ui().core().window_size(window).unwrap().height;
    assert!(before < 100.0, "as tall as its one row, not the frame's 333: {before}");
    rows.set(5);
    app.settle().await;
    let grown = app.ui().core().window_size(window).unwrap().height;
    assert!(grown > before, "it grew with its content");
    // A frame set while it's open moves it and gives its width; its height stays its
    // content's.
    frame.set(Some(WindowFrame { position: Some(Point::new(100.0, 100.0)), size: Size::new(450.0, 600.0) }));
    app.settle().await;
    assert_eq!(app.ui().core().window_size(window), Some(Size::new(450.0, grown)));
}

/// A frame set while it's in full screen is the frame it comes back to: kept, not
/// dropped for the size it had before.
#[mitsuami_test::test(headless)]
async fn a_frame_set_in_full_screen_is_where_it_comes_back(app: TestApp) {
    let frame = signal(None::<WindowFrame>);
    let full = signal(false);
    app.mount(move || {
        Window::new("Machine")
            .size(Size::new(400.0, 300.0))
            .frame(frame)
            .full_screen(full)
            .content(|| Text::new("Screen"))
    });
    let window = machine(&app).expect("open");
    app.settle().await;
    full.set(true);
    app.settle().await;
    let asked = WindowFrame { position: Some(Point::new(200.0, 150.0)), size: Size::new(500.0, 350.0) };
    frame.set(Some(asked));
    app.settle().await;
    assert_eq!(frame.get_untracked(), Some(asked), "kept while in full screen");
    full.set(false);
    app.settle().await;
    assert_eq!(app.ui().core().window_size(window), Some(Size::new(500.0, 350.0)));
    assert_eq!(frame.get_untracked(), Some(asked));
}

/// The user maximizes it, or restores it, the platform's way (the title
/// bar's button, a double-click on it): the app's signal follows.
#[mitsuami_test::test(headless)]
async fn the_user_maximizes_it_too(app: TestApp) {
    let zoomed = signal(false);
    app.mount(move || Window::new("Machine").maximized(zoomed).content(|| Text::new("Screen")));
    let window = machine(&app).expect("open");

    app.headless().set_maximized(window, true);
    app.settle().await;
    assert!(zoomed.get_untracked());
    assert_eq!(app.ui().core().window_size(window), Some(app.headless().work_area()));

    app.headless().set_maximized(window, false);
    app.settle().await;
    assert!(!zoomed.get_untracked());
}

/// The user can't resize a window that isn't resizable; the app still
/// sizes it, and can make it resizable again.
#[mitsuami_test::test]
async fn a_fixed_window_keeps_its_size(app: TestApp) {
    let resizable = signal(false);
    app.mount(move || {
        Window::new("Machine").size(Size::new(400.0, 300.0)).resizable(resizable).content(|| Text::new("Screen"))
    });
    let window = machine(&app).expect("open");
    assert!(native_props(&app, window).contains(&Prop::Resizable(false)));

    app.resize_window(window, Size::new(500.0, 400.0)).await;
    assert_eq!(app.ui().core().window_size(window), Some(Size::new(400.0, 300.0)));

    app.ui().core().set_window_size(window, Size::new(480.0, 360.0));
    app.settle().await;
    assert_eq!(app.ui().core().window_size(window), Some(Size::new(480.0, 360.0)));

    resizable.set(true);
    app.settle().await;
    assert!(native_props(&app, window).contains(&Prop::Resizable(true)));
    app.resize_window(window, Size::new(500.0, 400.0)).await;
    assert_eq!(app.ui().core().window_size(window), Some(Size::new(500.0, 400.0)));
}

/// What the backend was asked to bring forward since the last call.
fn presented(app: &TestApp) -> Vec<NodeId> {
    let log = app.take_command_log();
    log.iter()
        .filter_map(|command| match command {
            mitsuami::core::Command::Present { window } => Some(*window),
            _ => None,
        })
        .collect()
}

/// Buttons in the main window that ask, as a tray menu's items would.
async fn press(app: &TestApp, name: &str) {
    app.get_by_role(Role::Button, name).click().await;
}

/// A window's ref brings it forward: a closed one opens forward, an open one comes in front of
/// the app's others, and a node's ref brings its window. Asked while the window is closed, it's
/// done once the window opens.
#[mitsuami_test::test]
async fn present_brings_a_window_forward(app: TestApp) {
    let (machine_ref, tools_ref, field) = (node_ref(), node_ref(), node_ref());
    let open = signal(false);
    app.mount(move || {
        Column::new().children((
            Button::new("Open tools").on_click(move || {
                open.set(true);
                tools_ref.present();
            }),
            Button::new("Ask for tools").on_click(move || tools_ref.present()),
            Button::new("Show the name").on_click(move || field.present()),
            Window::new("Machine")
                .node_ref(machine_ref)
                .content(move || TextInput::new().a11y_label("Name").node_ref(field)),
            Window::new("Tools").bind(open).node_ref(tools_ref).content(|| Text::new("Tools")),
        ))
    });
    app.settle().await;
    let machine = machine(&app).expect("open");
    assert_eq!(machine_ref.get_untracked(), Some(machine));
    assert_eq!(tools_ref.get_untracked(), None, "closed");
    app.take_command_log();

    press(&app, "Open tools").await;
    let tools = app.window_titled("Tools").expect("opened");
    assert_eq!(tools_ref.get_untracked(), Some(tools));
    assert_eq!(presented(&app), [tools]);

    // Open already, it comes forward again: setting the flag alone wouldn't.
    press(&app, "Open tools").await;
    assert_eq!(presented(&app), [tools]);

    press(&app, "Show the name").await;
    assert_eq!(presented(&app), [machine], "a node brings its window");

    // Closed, the ref lets go; asked then, it waits for the window to open.
    app.close_window(tools).await;
    assert_eq!(tools_ref.get_untracked(), None);
    press(&app, "Ask for tools").await;
    assert!(presented(&app).is_empty());
    open.set(true);
    app.settle().await;
    let tools = app.window_titled("Tools").expect("opened");
    assert_eq!(presented(&app), [tools]);
}

/// The window presented becomes the one taking keys, and the one that was says it isn't.
/// Headless: whether a test process may take the focus from the user's apps is up to the
/// platform.
#[mitsuami_test::test(headless)]
async fn the_window_presented_becomes_active(app: TestApp) {
    let (machine_ref, tools_ref) = (node_ref(), node_ref());
    let heard = signal(Vec::<(&str, bool)>::new());
    app.mount(move || {
        Column::new().children((
            Button::new("Machine forward").on_click(move || machine_ref.present()),
            Button::new("Tools forward").on_click(move || tools_ref.present()),
            Window::new("Machine")
                .node_ref(machine_ref)
                .on_active_changed(move |active| heard.update(|h| h.push(("Machine", active))))
                .content(|| Text::new("Machine")),
            Window::new("Tools")
                .node_ref(tools_ref)
                .on_active_changed(move |active| heard.update(|h| h.push(("Tools", active))))
                .content(|| Text::new("Tools")),
        ))
    });
    app.settle().await;
    press(&app, "Tools forward").await;
    press(&app, "Machine forward").await;
    press(&app, "Machine forward").await;
    assert_eq!(heard.get_untracked(), [("Tools", true), ("Tools", false), ("Machine", true)]);
    assert_eq!(app.headless().active_window(), machine_ref.get_untracked());
}

/// A window as high as its content, and a dialog, are never tabs of
/// another window: with "Prefer tabs" at Always, macOS made them the main
/// window's, which took their height. The rest follow the user's setting.
#[cfg(target_os = "macos")]
#[mitsuami_test::test(core)]
async fn sized_by_its_content_it_is_no_windows_tab(app: TestApp) {
    use mitsuami::appkit::objc2::rc::Retained;
    use mitsuami::appkit::objc2_app_kit::{NSTextField, NSWindowTabbingMode};
    use std::cell::RefCell;
    let shown: Rc<RefCell<Vec<Retained<NSTextField>>>> = Rc::default();
    let keep = shown.clone();
    let text = move |name: &'static str| {
        let keep = keep.clone();
        move || {
            let keep = keep.clone();
            Text::new(name).native(mitsuami::appkit::tweak(move |l: &NSTextField| {
                if !keep.borrow().iter().any(|kept| std::ptr::eq(&**kept, l)) {
                    keep.borrow_mut().push(Retained::from(l));
                }
            }))
        }
    };
    app.mount(move || {
        Column::new().children((
            Window::new("Main").size(Size::new(400.0, 300.0)).content(text("main")),
            Window::new("Editor").size(WindowSize::FollowHeight(300.0)).content(text("follows")),
            Window::new("Settings").size(Size::new(300.0, 200.0)).modal(Modality::Window).content(text("dialog")),
        ))
    });
    app.settle().await;
    if app.is_headless() {
        return;
    }
    let mode = |name: &str| {
        let shown = shown.borrow();
        let label = shown.iter().find(|l| l.stringValue().to_string() == name).expect("the label");
        label.window().expect("in its window").tabbingMode()
    };
    assert_eq!(mode("main"), NSWindowTabbingMode::Automatic);
    assert_eq!(mode("follows"), NSWindowTabbingMode::Disallowed);
    assert_eq!(mode("dialog"), NSWindowTabbingMode::Disallowed);
}

/// A capture asked for as the window's size changes under it, as a
/// compositor that tiles windows changes one as it opens, has the size it
/// ends at: GTK's failed, for the size it was asked at (gomitsuami's, on
/// sway).
#[cfg(all(target_os = "linux", not(feature = "kde")))]
#[mitsuami_test::test(core)]
async fn a_capture_has_the_size_its_window_ends_at(app: TestApp) {
    use mitsuami::gtk::gtk::{self, prelude::*};
    if app.backend_name() != "gtk" {
        return;
    }
    let label: Rc<std::cell::RefCell<Option<gtk::Label>>> = Rc::default();
    let seen = label.clone();
    let tweak = mitsuami::gtk::tweak(move |l: &gtk::Label| *seen.borrow_mut() = Some(l.clone()));
    app.mount(move || Text::new("Screen").native(tweak));
    app.settle().await;
    let root = label.borrow().as_ref().and_then(|l| l.root()).expect("in a window");
    let window = root.downcast::<gtk::Window>().expect("a window");

    let capture = app.ui().core().capture(app.window());
    window.set_default_size(500, 300);
    let image = capture.await.expect("captured");
    app.settle().await;
    let shown = app.ui().core().window_size(app.window()).expect("sized");
    let whole = |points: f32| (points * image.scale_factor).round() as u32;
    assert_eq!((image.width, image.height), (whole(shown.width), whole(shown.height)));
    // A Wayland compositor's answer can put the size back.
    if !WidgetExt::display(&window).type_().name().contains("Wayland") {
        assert_ne!(shown, Size::new(800.0, 600.0), "it was resized");
    }
}

mitsuami_test::main!();
