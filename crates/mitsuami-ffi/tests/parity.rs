//! The seam's parity test: views built on a `Ui` over the C calls
//! (mitsuami-calls), in the same process as the core they run on, checked
//! as the core's own views are. A view that behaves on the core and not
//! here has found a gap in the C API (DESIGN.md §14, "Proving it").

use std::cell::Cell;
use std::ffi::c_char;
use std::rc::Rc;

use mitsuami::core::{NodeId, Ui, UiCore, View};
use mitsuami::prelude::*;
use mitsuami_calls::Calls;
use mitsuami_ffi::*;
use mitsuami_test::prelude::*;

mitsuami_ffi::extensions![];

/// The C API's functions, as a plug-in has them: from the lookup the
/// library hands it.
fn api() -> &'static mitsuami_sys::Api {
    thread_local! {
        static API: &'static mitsuami_sys::Api = {
            type Lookup = unsafe extern "C" fn(MimiInstance, *const c_char, *mut PFN_mimiVoidFunction) -> MimiResult;
            type SysLookup = unsafe extern "C" fn(
                mitsuami_sys::MimiInstance,
                *const c_char,
                *mut mitsuami_sys::PFN_mimiVoidFunction,
            ) -> mitsuami_sys::MimiResult;
            // The same function: the two crates declare one ABI.
            let lookup = unsafe { std::mem::transmute::<Lookup, SysLookup>(host::proc_addr) };
            Box::leak(Box::new(unsafe { mitsuami_sys::Api::load(Some(lookup)) }.expect("every function")))
        };
    }
    API.with(|api| *api)
}

/// The app's callback: this app is the test, which hears its views.
unsafe extern "C" fn ignore(_: *const MimiEventDataBaseHeader, _: *mut std::ffi::c_void) {}

/// An instance attached to the test's core, and a `Ui` over its calls.
struct Plugin {
    instance: MimiInstance,
    ui: Ui,
}

impl Plugin {
    fn attach(app: &TestApp) -> Plugin {
        let info = MimiInstanceCreateInfo {
            r#type: MIMI_TYPE_INSTANCE_CREATE_INFO,
            next: std::ptr::null(),
            flags: 0,
            applicationInfo: MimiApplicationInfo {
                id: c"com.example.Parity".as_ptr(),
                name: c"Parity".as_ptr(),
                apiVersion: mimiGetApiVersion(),
            },
            iconName: std::ptr::null(),
            iconFile: std::ptr::null(),
            enabledExtensionCount: 0,
            enabledExtensionNames: std::ptr::null(),
            pfnEventCallback: Some(ignore),
            userData: std::ptr::null_mut(),
        };
        let mut instance = MimiInstance(0);
        assert_eq!(unsafe { mimiCreateInstance(&info, &mut instance) }, MIMI_SUCCESS);
        assert_eq!(host::attach(instance, app.ui()), MIMI_SUCCESS);
        let ui = Calls::start(api(), mitsuami_sys::MimiInstance(instance.0));
        Plugin { instance, ui }
    }

    /// Builds `view` through the calls.
    fn build(&self, view: impl View) -> NodeId {
        view.build(&self.ui)
    }

    fn gaps(&self) -> Vec<String> {
        self.ui.host::<Calls>().expect("the calls' side").gaps()
    }
}

impl Drop for Plugin {
    fn drop(&mut self) {
        assert_eq!(mimiDestroyInstance(self.instance), MIMI_SUCCESS);
    }
}

/// A node the calls made, mounted in the test's window.
struct Adopt(NodeId);

impl View for Adopt {
    fn build(self, _: &Ui) -> NodeId {
        self.0
    }
}

#[mitsuami_test::test]
async fn controls_built_on_the_calls_show_and_answer(app: TestApp) {
    let plugin = Plugin::attach(&app);
    let clicks = Rc::new(Cell::new(0));
    let (on, name) = (signal(false), signal(String::new()));
    let counted = clicks.clone();
    let column = plugin.build(
        Column::new()
            .child(Text::new("Hello from the calls"))
            .child(Button::new("Press").on_click(move || counted.set(counted.get() + 1)))
            .child(Checkbox::new("Agree").bind(on))
            .child(TextInput::new().placeholder("Name").bind(name)),
    );
    app.mount(move || Adopt(column));
    app.settle().await;

    assert!(app.get_by_text("Hello from the calls").exists());
    app.get_by_role(Role::Button, "Press").click().await;
    assert_eq!(clicks.get(), 1);
    app.get_by_role(Role::Checkbox, "Agree").click().await;
    assert!(on.get_untracked());
    app.get_by_role(Role::TextField, "Name").fill("Ana").await;
    assert_eq!(name.get_untracked(), "Ana");

    // What the C API set is what the signals say, both ways.
    on.set(false);
    app.settle().await;
    assert!(!app.get_by_role(Role::Checkbox, "Agree").is_checked());
    assert_eq!(plugin.gaps(), Vec::<String>::new());
}

#[mitsuami_test::test]
async fn choices_ranges_and_progress_built_on_the_calls(app: TestApp) {
    let plugin = Plugin::attach(&app);
    let (level, choice, on) = (signal(10.0), signal(1usize), signal(true));
    let row = plugin.build(
        Row::new()
            .gap(Spacing::Md)
            .padding(Spacing::Sm)
            .child(Slider::new("Level").range(0.0, 50.0).bind(level))
            .child(Select::new("Fruit").options(vec!["Apple".to_owned(), "Pear".to_owned()]).bind(choice))
            .child(Switch::new("Wi-Fi").bind(on))
            .child(Progress::new("Upload").value(0.5))
            .child(Separator::new()),
    );
    app.mount(move || Adopt(row));
    app.settle().await;

    app.get_by_role(Role::Slider, "Level").set_number(30.0).await;
    assert_eq!(level.get_untracked(), 30.0);
    app.get_by_role(Role::ComboBox, "Fruit").select_option("Apple").await;
    assert_eq!(choice.get_untracked(), 0);
    app.get_by_role(Role::Switch, "Wi-Fi").click().await;
    assert!(!on.get_untracked());
    assert!(app.get_by_role(Role::ProgressBar, "Upload").exists());
    // The calls' side sees the platform the core does.
    assert_eq!(plugin.ui.toolkit(), app.ui().toolkit());
    assert_eq!(plugin.ui.metrics(), app.ui().metrics());
    assert_eq!(plugin.gaps(), Vec::<String>::new());
}

/// A reversed row built on the calls lays its children out from the end,
/// as on the core.
#[mitsuami_test::test]
async fn a_reversed_row_on_the_calls(app: TestApp) {
    use mitsuami::core::style::FlexDirection;
    let plugin = Plugin::attach(&app);
    let row = plugin.build(
        Container::new().flex_direction(FlexDirection::RowReverse).children((Text::new("First"), Text::new("Second"))),
    );
    app.mount(move || Adopt(row));
    app.settle().await;
    let x = |name: &str| app.get_by_text(name).frame().origin.x;
    assert!(x("First") > x("Second"), "the first child goes at the end");
    assert_eq!(plugin.gaps(), Vec::<String>::new());
}

/// Every core event C carries reaches a view on the calls as it left the
/// core: mitsuami-calls' events table, both ways. Rows', sorts' and a drawn
/// node's go out only from their own kinds of node, which their own tests
/// build.
#[mitsuami_test::test]
async fn every_event_crosses_the_calls_as_it_left(app: TestApp) {
    use mitsuami::core::services::Shortcut;
    use mitsuami::core::{EventValue, Key, Prop, UiEvent};
    use mitsuami_calls::events::{EventCarried, carried, samples};
    let plugin = Plugin::attach(&app);
    let column = plugin.build(Column::new().child(Text::new("Events")));
    let surface = plugin.build(GpuSurface::new().label("Screen").on_input(|_| {}));
    app.mount(move || Adopt(column));
    plugin.ui.append_child(column, surface);
    plugin.ui.set_prop(column, Prop::Keys(vec![Shortcut::new(Key::Enter)]));
    app.settle().await;
    let heard = Rc::new(std::cell::RefCell::new(Vec::new()));
    for id in [column, surface] {
        let heard = heard.clone();
        plugin.ui.on_event(id, move |event| heard.borrow_mut().push(event.clone()));
    }

    let elsewhere = |e: &UiEvent| {
        matches!(
            e,
            UiEvent::Changed(EventValue::Rows(_) | EventValue::Sort(_))
                | UiEvent::RowActivated(_)
                | UiEvent::RowsMoved { .. }
                | UiEvent::RowExpanded(..)
                | UiEvent::Pointer(_)
        )
    };
    let mut wrong = Vec::new();
    for event in samples().into_iter().filter(|e| !elsewhere(e)) {
        assert!(matches!(carried(&event), EventCarried::Node(_)), "{event:?}");
        let on_surface = matches!(
            event,
            UiEvent::SurfaceInput(_)
                | UiEvent::SurfaceResized(_)
                | UiEvent::PointerLockEnded
                | UiEvent::KeyboardGrabEnded
        );
        heard.borrow_mut().clear();
        let to = if on_surface { surface } else { column };
        // Straight to the node's C listeners: through the core, a popover
        // shown or a focus moved would be the core's, and not the
        // platform's, and the test kit would say so.
        mitsuami_ffi::send_to_listeners(MimiNode(to.raw()), &event);
        app.settle().await;
        if !heard.borrow().contains(&event) {
            wrong.push(format!("{event:?} came back as {:?}", heard.borrow()));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert_eq!(plugin.gaps(), Vec::<String>::new());
}

/// Props set by a call of their own reach the core from the calls as
/// they were set.
#[mitsuami_test::test]
async fn props_set_by_their_own_calls_on_the_calls(app: TestApp) {
    use mitsuami::core::{
        FileDrop, ImageSource, Modality, Pixels, Prop, RowKey, SidebarItemData, SidebarSectionData, Suggestion,
        VectorIcon, WidgetKind, WindowFrame,
    };
    let plugin = Plugin::attach(&app);
    let window = plugin.ui.create_window("Owner", Size::new(300.0, 200.0));
    let dialog = plugin.ui.create_window("Dialog", Size::new(200.0, 100.0));
    let icon = VectorIcon::with_view_box("F0 M0 0 L24 0 L12 24 Z", Rect::new(0.0, 0.0, 24.0, 24.0)).expect("a path");
    let cases: Vec<(NodeId, Prop)> = vec![
        (plugin.ui.create(WidgetKind::Container, Vec::new()), Prop::FileDrop(Some(FileDrop::files()))),
        (
            plugin.ui.create(WidgetKind::Container, Vec::new()),
            Prop::FileDrop(Some(FileDrop { extensions: Some(vec!["png".into()]), folders: true })),
        ),
        (
            plugin.ui.create(WidgetKind::SearchInput, Vec::new()),
            Prop::Suggestions(vec![
                Suggestion { title: "One".into(), detail: None },
                Suggestion { title: "Two".into(), detail: Some("second".into()) },
            ]),
        ),
        (plugin.ui.create(WidgetKind::Icon, Vec::new()), Prop::VectorIcon(Some(icon))),
        (
            plugin.ui.create(WidgetKind::Image, Vec::new()),
            Prop::Image(ImageSource::Pixels(Pixels::new(1, 1, vec![1u8, 2, 3, 255]).scale(2.0))),
        ),
        (
            plugin.ui.create(WidgetKind::Sidebar, Vec::new()),
            Prop::Sections(vec![SidebarSectionData {
                title: Some("Places".into()),
                items: vec![SidebarItemData {
                    title: "Home".into(),
                    icon: Some("go-home".into()),
                    ..Default::default()
                }],
            }]),
        ),
        (
            plugin.ui.create(WidgetKind::List, vec![Prop::Rows(vec![RowKey(1)])]),
            Prop::RowFiles(vec![(RowKey(1), "/tmp/a.txt".into())]),
        ),
        (window, Prop::MinSize(Size::new(120.0, 80.0))),
        (window, Prop::Frame(WindowFrame { position: Some(Point::new(10.0, 20.0)), size: Size::new(300.0, 200.0) })),
        (dialog, Prop::Modal { owner: Some(window), modality: Modality::Window }),
    ];
    // As set: after a turn, a window's frame is the platform's.
    for (id, prop) in cases {
        plugin.ui.set_prop(id, prop.clone());
        assert!(app.ui().props(id).contains(&prop), "{prop:?} on the core: {:?}", app.ui().props(id));
    }
    app.settle().await;
    assert_eq!(plugin.gaps(), Vec::<String>::new());
}

/// A role and a labelling node set from the calls reach the core, and a
/// window sized by its content is made so.
#[mitsuami_test::test]
async fn roles_labels_and_window_sizing_on_the_calls(app: TestApp) {
    use mitsuami::core::{A11yProps, Prop, WidgetKind, WindowSize};
    let plugin = Plugin::attach(&app);
    let label = plugin.ui.create(WidgetKind::Text, vec![Prop::Text("Name".into())]);
    let field = plugin.ui.create(WidgetKind::TextInput, Vec::new());
    let a11y = A11yProps { role: Some(Role::SearchField), labelled_by: Some(label), ..Default::default() };
    plugin.ui.set_a11y(field, a11y.clone());
    assert_eq!(app.ui().a11y(field), Some(a11y));

    let window = plugin.ui.create_window("Follows", WindowSize::FollowHeight(250.0));
    assert!(app.ui().props(window).contains(&Prop::HeightFollowsContent(true)));
    assert_eq!(app.ui().core().window_size(window).map(|s| s.width), Some(250.0));
    assert_eq!(plugin.gaps(), Vec::<String>::new());
}

/// A scroll view built on the calls is the platform's, laid out as on
/// the core: its content scrolls, and the tree is the core's own.
#[mitsuami_test::test]
async fn a_scroll_view_on_the_calls(app: TestApp) {
    use mitsuami::core::{Length, WidgetKind};
    let plugin = Plugin::attach(&app);
    let built = plugin.build(
        ScrollView::new()
            .child(Column::new().children((0..30).map(|i| Text::new(format!("Line {i}"))).collect::<Vec<_>>()))
            .height(Length::Px(100.0)),
    );
    let core = ScrollView::new()
        .child(Column::new().children((0..30).map(|i| Text::new(format!("Line {i}"))).collect::<Vec<_>>()))
        .height(Length::Px(100.0))
        .build(app.ui());
    app.mount(move || Column::new().children((Adopt(built), Adopt(core))));
    app.settle().await;
    assert_eq!(app.ui().kind(built), Some(WidgetKind::ScrollView));
    let shape = |id: NodeId| {
        let content = app.ui().children(id);
        (content.len(), content.first().map(|c| app.ui().children(*c).len()), app.ui().frame(id).map(|f| f.size))
    };
    assert_eq!(shape(built), shape(core));
    assert_eq!(plugin.gaps(), Vec::<String>::new());
}

/// A tree built on the calls is the platform's: its folders open and
/// close, one level at a time, as on the core.
#[mitsuami_test::test]
async fn a_tree_built_on_the_calls(app: TestApp) {
    #[derive(Clone, PartialEq, Debug)]
    struct Item {
        name: &'static str,
        kids: Option<Vec<Item>>,
    }
    let file = |name| Item { name, kids: None };
    let folder = |name, kids| Item { name, kids: Some(kids) };
    let plugin = Plugin::attach(&app);
    let roots = signal(vec![
        folder("src", vec![file("main.rs"), folder("ui", vec![file("button.rs")])]),
        folder("docs", vec![]),
        file("README"),
    ]);
    let open = signal(Vec::<&'static str>::new());
    let owner = Owner::new_root();
    let tree = owner.with(|| {
        mitsuami::core::task::with_current(&plugin.ui, || {
            plugin.build(
                Tree::new(
                    roots,
                    |i: &Item| i.name,
                    |i| i.kids.clone(),
                    |i| Container::new().height(20).child(Text::new(i.name)),
                )
                .expanded(open)
                .height(200)
                .width(300),
            )
        })
    });
    app.mount(move || Adopt(tree));
    app.settle().await;
    let names = |app: &TestApp| -> Vec<String> {
        app.a11y_tree().walk().into_iter().filter(|n| n.role == Role::TreeItem).filter_map(|n| n.name.clone()).collect()
    };
    assert_eq!(names(&app), ["src", "docs", "README"]);
    assert_eq!(app.get_by_role(Role::TreeItem, "README").node().expanded, None);

    app.get_by_role(Role::TreeItem, "src").expand().await;
    assert_eq!(names(&app), ["src", "main.rs", "ui", "docs", "README"]);
    assert_eq!(open.get_untracked(), ["src"], "the user's opening is in the view's set");
    app.get_by_role(Role::TreeItem, "ui").expand().await;
    assert_eq!(names(&app), ["src", "main.rs", "ui", "button.rs", "docs", "README"]);
    app.expect(by_role(Role::TreeItem, "button.rs")).to_have_level(3).await;

    // The view opens and closes rows too.
    open.set(vec!["docs"]);
    app.settle().await;
    assert_eq!(names(&app), ["src", "docs", "README"]);
    app.expect(by_role(Role::TreeItem, "docs")).to_be_expanded().await;
    assert_eq!(plugin.gaps(), Vec::<String>::new());
    owner.dispose();
}

/// A window's own menus, declared from the calls, show with it and run
/// their items' handlers; their reactive parts follow; they go with the
/// scope that set them.
#[mitsuami_test::test]
async fn a_windows_menus_on_the_calls(app: TestApp) {
    let plugin = Plugin::attach(&app);
    app.mount(|| Text::new("Window"));
    app.settle().await;
    let window = app.window();
    let (ran, title) = (signal(0), signal("Run".to_string()));
    let owner = Owner::new_root();
    owner.with(|| {
        mitsuami::core::task::with_current(&plugin.ui, || {
            plugin.ui.set_window_menu(
                window,
                MenuBar::new().menu(
                    Menu::new("Tools")
                        .item(MenuItem::new(move || title.get()).on_select(move || ran.update(|n| *n += 1))),
                ),
            )
        })
    });
    app.settle().await;
    assert!(app.services().choose_menu_item(&["Tools", "Run"]));
    app.settle().await;
    assert_eq!(ran.get_untracked(), 1);
    title.set("Run Again".to_string());
    app.settle().await;
    assert!(app.services().menu_item(&["Tools", "Run Again"]).is_some());
    assert!(app.services().choose_menu_item(&["Tools", "Run Again"]));
    app.settle().await;
    assert_eq!(ran.get_untracked(), 2);
    owner.dispose();
    app.settle().await;
    assert!(app.services().menu_item(&["Tools", "Run Again"]).is_none(), "gone with its scope");
    assert_eq!(plugin.gaps(), Vec::<String>::new());
}

/// The app's menus and the tray, declared from the calls, show and run
/// their items' handlers, which the plug-in hears in the app's place
/// (`mimiSetMenuListener`); they follow their reactive parts and go with
/// their scope.
#[mitsuami_test::test]
async fn the_app_menus_and_tray_on_the_calls(app: TestApp) {
    use mitsuami::core::services::TrayIcon;
    let plugin = Plugin::attach(&app);
    app.mount(|| Text::new("Window"));
    app.settle().await;
    let (ran, shown, title) = (signal(0), signal(0), signal("Counter".to_string()));
    let owner = Owner::new_root();
    owner.with(|| {
        mitsuami::core::task::with_current(&plugin.ui, || {
            plugin.ui.set_menu(
                MenuBar::new()
                    .menu(Menu::new("Tools").item(MenuItem::new("Count").on_select(move || ran.update(|n| *n += 1)))),
            );
            plugin.ui.set_tray(
                TrayIcon::new(move || title.get())
                    .menu(Menu::new("").item(MenuItem::new("Show").on_select(move || shown.update(|n| *n += 1)))),
            );
        })
    });
    app.settle().await;
    assert!(app.services().choose_menu_item(&["Tools", "Count"]));
    assert!(app.services().choose_tray_item(&["Show"]));
    app.settle().await;
    assert_eq!((ran.get_untracked(), shown.get_untracked()), (1, 1));
    assert_eq!(plugin.ui.tray_shown().get_untracked(), app.ui().tray_shown().get_untracked());
    title.set("Counting".to_string());
    app.settle().await;
    assert_eq!(app.services().tray().map(|t| t.title), Some("Counting".to_string()));
    owner.dispose();
    app.settle().await;
    assert!(app.services().menu_item(&["Tools", "Count"]).is_none(), "gone with its scope");
    assert!(app.services().tray().is_none(), "gone with its scope");
    assert_eq!(plugin.gaps(), Vec::<String>::new());
}

/// Styles with what C took last: lengths that are shares of the window,
/// a track of its least content and one of its most, a wrapped flex's
/// line alignment, block layout and a grid with no tracks. Set through the
/// calls, the core has them as they were.
#[mitsuami_test::test]
async fn every_style_crosses_the_calls(app: TestApp) {
    use mitsuami::core::style::{Display, Style, Track};
    use mitsuami::core::{Justify, Length, WidgetKind};
    let plugin = Plugin::attach(&app);
    let styles = [
        Style { width: Length::Vw(50.0), height: Length::Vh(20.0), ..Style::default() },
        Style { min_width: Length::Vmin(10.0), max_width: Length::Vmax(90.0), ..Style::default() },
        Style {
            display: Display::Grid,
            grid_template_columns: vec![Track::MinContent, Track::MaxContent, Track::Size(Length::Fr(1.0))],
            ..Style::default()
        },
        Style { display: Display::Grid, ..Style::default() },
        Style { flex_wrap: true, align_content: Some(Justify::SpaceBetween), ..Style::default() },
        Style { display: Display::Block, ..Style::default() },
    ];
    for style in styles {
        let node = plugin.ui.create(WidgetKind::Container, Vec::new());
        plugin.ui.set_style(node, style.clone());
        assert_eq!(app.ui().style(node), Some(style));
    }
    assert_eq!(plugin.gaps(), Vec::<String>::new());
}

/// What C took last, through the calls: a table's sort taken away, a
/// scroll view's axes changed, a tray icon from an image's bytes with one
/// for dark backgrounds, and the app's own events (a notification clicked,
/// the app launched again), which views hear with the app.
#[mitsuami_test::test]
async fn the_last_gaps_on_the_calls(app: TestApp) {
    use mitsuami::core::services::{Notification, Reopen, TrayIcon};
    use mitsuami::core::{AppIcon, ColumnSort, Prop, ScrollAxes, SortOrder, WidgetKind};
    let plugin = Plugin::attach(&app);
    app.mount(|| Text::new("Window"));
    app.settle().await;

    // A table sorted, then not.
    let table = plugin.ui.create(
        WidgetKind::Table,
        vec![Prop::Columns(vec![mitsuami::core::ColumnData {
            title: "Name".into(),
            width: None,
            expand: false,
            sortable: true,
            fills_row: false,
        }])],
    );
    let sorted = ColumnSort { column: 0, order: SortOrder::Descending };
    plugin.ui.set_prop(table, Prop::Sort(Some(sorted)));
    plugin.ui.set_prop(table, Prop::Sort(None));
    app.settle().await;
    assert!(app.ui().props(table).contains(&Prop::Sort(None)), "{:?}", app.ui().props(table));

    // A scroll view's axes, changed: its layout follows.
    let scroll = plugin.ui.create(WidgetKind::ScrollView, vec![Prop::ScrollAxes(ScrollAxes::Vertical)]);
    plugin.ui.set_prop(scroll, Prop::ScrollAxes(ScrollAxes::Horizontal));
    assert!(app.ui().props(scroll).contains(&Prop::ScrollAxes(ScrollAxes::Horizontal)));
    let style = app.ui().style(scroll).expect("a style");
    assert_eq!((style.scroll_x, style.scroll_y), (true, false));

    // A tray icon from bytes, with a dark one; the app's events heard.
    let (clicked, reopened) = (signal(String::new()), signal(None::<Reopen>));
    let owner = Owner::new_root();
    let icon = AppIcon::bytes(vec![1u8, 2, 3]).dark(AppIcon::file("/tmp/dark.png"));
    owner.with(|| {
        mitsuami::core::task::with_current(&plugin.ui, || {
            plugin.ui.set_tray(TrayIcon::new("Tray").icon(icon.clone()));
            plugin.ui.on_notification_activated(move |id: &str| clicked.set(id.to_string()));
            plugin.ui.on_reopen(move |r: &Reopen| reopened.set(Some(r.clone())));
            mitsuami::core::task::spawn_local({
                let ui = plugin.ui.clone();
                async move {
                    let _ = ui.notify(Notification::new("Done").id("n1")).await;
                }
            });
        })
    });
    app.settle().await;
    assert_eq!(app.services().tray().and_then(|t| t.icon), Some(icon));
    assert!(app.services().click_notification("n1"));
    app.settle().await;
    assert_eq!(clicked.get_untracked(), "n1");
    // An argument that isn't UTF-8 crosses as it is, as a path does.
    #[cfg(unix)]
    let odd: std::ffi::OsString = std::os::unix::ffi::OsStringExt::from_vec(b"caf\xe9.txt".to_vec());
    #[cfg(windows)]
    let odd: std::ffi::OsString = std::os::windows::ffi::OsStringExt::from_wide(&[0x61, 0xD800, 0x62]);
    let again = Reopen::new(vec!["--open".into(), odd], Some("/tmp".into()), vec!["/tmp/a.txt".into()]);
    app.ui().core().reopen(again.clone());
    app.settle().await;
    assert_eq!(reopened.get_untracked(), Some(again));
    assert_eq!(plugin.gaps(), Vec::<String>::new());
    owner.dispose();
}

#[mitsuami_test::test]
async fn sizes_and_a_widgets_own_events_on_the_calls(app: TestApp) {
    use mitsuami::core::{AnyValue, Length, UiEvent};
    let plugin = Plugin::attach(&app);
    // A size watched from a view built on the calls follows the node.
    let owner = Owner::new_root();
    let sized = node_ref();
    let (column, size) = owner.with(|| {
        mitsuami::core::task::with_current(&plugin.ui, || {
            let column = plugin.build(
                Column::new()
                    .node_ref(sized)
                    .width(Length::Px(200.0))
                    .height(Length::Px(40.0))
                    .child(Text::new("Sized")),
            );
            (column, use_size(sized))
        })
    });
    app.mount(move || Adopt(column));
    app.settle().await;
    assert_eq!(size.get_untracked(), Size::new(200.0, 40.0));

    // A composed widget's own event reaches its handlers on the calls'
    // side, in the next turn, as on the core.
    let got = Rc::new(Cell::new(0u8));
    let seen = got.clone();
    plugin.ui.on_event(column, move |event| {
        if let UiEvent::Custom(value) = event {
            seen.set(*value.downcast_ref::<u8>().expect("a u8"));
        }
    });
    plugin.ui.emit(column, UiEvent::Custom(AnyValue::new(7u8)));
    assert_eq!(got.get(), 0);
    app.settle().await;
    assert_eq!(got.get(), 7);
    assert_eq!(plugin.gaps(), Vec::<String>::new());
    owner.dispose();
}

#[mitsuami_test::test]
async fn a_surface_and_services_on_the_calls(app: TestApp) {
    use mitsuami::core::{KeyCode, MouseButton, Rect, SurfaceInput, UiEvent};
    let plugin = Plugin::attach(&app);
    // One Ui per instance, however often a plug-in asks.
    let again = Calls::start(api(), mitsuami_sys::MimiInstance(plugin.instance.0));
    assert!(std::ptr::eq(again.host::<Calls>().unwrap(), plugin.ui.host::<Calls>().unwrap()));

    // A GPU surface hears keys, clicks and its window going inactive.
    let input = Rc::new(std::cell::RefCell::new(Vec::new()));
    let active = Rc::new(Cell::new(None));
    let (heard, seen_active) = (input.clone(), active.clone());
    let surface = plugin.build(
        GpuSurface::new()
            .label("Screen")
            .size(200.px(), 100.px())
            .on_input(move |i| heard.borrow_mut().push(i))
            .on_window_active(move |a| seen_active.set(Some(a))),
    );
    plugin.ui.set_prop(surface, mitsuami::core::Prop::TextCursor(Some(Rect::new(4.0, 6.0, 1.0, 16.0))));
    app.mount(move || Adopt(surface));
    app.settle().await;
    let screen = app.get_by_role(Role::Image, "Screen");
    screen.click_at(30.0, 40.0).await;
    screen.press(Key::Char('a')).await;
    let keys: Vec<(KeyCode, bool)> = input
        .borrow()
        .iter()
        .filter_map(|i| match i {
            SurfaceInput::Key { code, pressed, .. } => Some((*code, *pressed)),
            _ => None,
        })
        .collect();
    assert_eq!(keys, [(KeyCode::KeyA, true), (KeyCode::KeyA, false)]);
    assert!(input.borrow().iter().any(|i| matches!(i, SurfaceInput::Button { button: MouseButton::Primary, .. })));
    app.ui().core().events().emit(app.window(), UiEvent::WindowActiveChanged(false));
    app.settle().await;
    assert_eq!(active.get(), Some(false));

    // An open dialog and the clipboard answer the plug-in's futures.
    let opened = Rc::new(std::cell::RefCell::new(None));
    let got = opened.clone();
    let ui = plugin.ui.clone();
    plugin.ui.spawn_local(async move {
        *got.borrow_mut() = Some(ui.open_file(None, OpenFile::new()).await);
    });
    app.settle().await;
    let asked = app.services().take_open_file().expect("an open dialog");
    asked.respond(Some(vec!["/tmp/a.txt".into()]));
    app.settle().await;
    assert_eq!(*opened.borrow(), Some(Some(vec![std::path::PathBuf::from("/tmp/a.txt")])));
    app.services().set_clipboard("pasted");
    let pasted = Rc::new(std::cell::RefCell::new(None));
    let got = pasted.clone();
    let ui = plugin.ui.clone();
    plugin.ui.spawn_local(async move {
        *got.borrow_mut() = Some(ui.clipboard_text().await);
    });
    app.settle().await;
    assert_eq!(*pasted.borrow(), Some(Some("pasted".to_owned())));
    // This test's instance enabled no surface extension: the surface has no
    // handles, which is the host's choice, said as a warning, not a gap.
    assert_eq!(plugin.gaps(), Vec::<String>::new());
}

#[mitsuami_test::test]
async fn a_list_built_on_the_calls(app: TestApp) {
    let plugin = Plugin::attach(&app);
    let data = signal((1..=20u32).map(|i| (i, format!("Item {i}"))).collect::<Vec<_>>());
    let owner = Owner::new_root();
    let list = owner.with(|| {
        mitsuami::core::task::with_current(&plugin.ui, || {
            plugin.build(
                List::new(
                    data,
                    |i: &(u32, String)| i.0,
                    |i| {
                        let done = signal(false);
                        Row::new().height(20).child(Checkbox::new(i.1.clone()).bind(done))
                    },
                )
                .height(100),
            )
        })
    });
    app.mount(move || Adopt(list));
    app.settle().await;

    // The library builds the rows it shows, each through the model's List.
    app.get_by_role(Role::Checkbox, "Item 2").click().await;
    let checkbox = app.get_by_role(Role::Checkbox, "Item 2");
    assert!(checkbox.is_checked());
    let row = checkbox.id();

    // The data changes: rows stay with their state, new ones come, gone
    // ones go.
    data.update(|items| items.insert(0, (100, "New".to_owned())));
    app.settle().await;
    assert_eq!(app.get_by_role(Role::Checkbox, "Item 2").id(), row);
    assert!(app.get_by_role(Role::Checkbox, "Item 2").is_checked());
    assert!(app.get_by_role(Role::Checkbox, "New").exists());
    data.update(|items| items.retain(|i| i.0 != 2));
    app.settle().await;
    app.expect(by_role(Role::Checkbox, "Item 2")).not_to_exist().await;
    assert_eq!(plugin.gaps(), Vec::<String>::new());
    owner.dispose();
}

#[mitsuami_test::test]
async fn every_service_on_the_calls(app: TestApp) {
    use mitsuami::core::services::{Alert, Launch, Notification, ServiceError};
    let plugin = Plugin::attach(&app);
    type Got<T> = Rc<std::cell::RefCell<Option<T>>>;
    fn wait<T: 'static>(ui: &Ui, future: impl std::future::Future<Output = T> + 'static) -> Got<T> {
        let got: Got<T> = Rc::default();
        let into = got.clone();
        ui.spawn_local(async move { *into.borrow_mut() = Some(future.await) });
        got
    }
    let ui = plugin.ui.clone();

    let chosen = wait(&ui, ui.alert(None, Alert::new("Delete?").button("Keep").destructive_button("Delete")));
    app.settle().await;
    let asked = app.services().take_alert().expect("an alert");
    assert_eq!(asked.request.title, "Delete?");
    assert_eq!(asked.request.destructive, Some(1));
    asked.respond(1);
    app.settle().await;
    assert_eq!(*chosen.borrow(), Some(1));

    let trashed = wait(&ui, ui.trash(None, vec!["/tmp/old.txt".into()]));
    app.settle().await;
    let asked = app.services().take_trash().expect("the trash");
    assert_eq!(asked.request, [std::path::PathBuf::from("/tmp/old.txt")]);
    asked.respond(Err(ServiceError::Cancelled));
    app.settle().await;
    assert_eq!(*trashed.borrow(), Some(Err(ServiceError::Cancelled)));

    let launched = wait(&ui, ui.launch(None, Launch::Url("https://example.com".into())));
    app.settle().await;
    let asked = app.services().take_launch().expect("a launch");
    assert_eq!(asked.request, Launch::Url("https://example.com".into()));
    asked.respond(Ok(()));
    app.settle().await;
    assert_eq!(*launched.borrow(), Some(Ok(())));

    let copied = wait(&ui, ui.set_clipboard_text("copied"));
    let shown = wait(&ui, ui.notify(Notification::new("Done").body("All saved").id("saved")));
    app.settle().await;
    assert_eq!(app.services().clipboard().as_deref(), Some("copied"));
    assert_eq!(*copied.borrow(), Some(Ok(())));
    assert_eq!(*shown.borrow(), Some(Ok(())));
    assert_eq!(app.services().notifications().iter().map(|n| n.title.clone()).collect::<Vec<_>>(), ["Done"]);
    ui.withdraw_notification("saved");
    app.settle().await;
    assert!(app.services().notifications().is_empty());
    assert_eq!(plugin.gaps(), Vec::<String>::new());
}

#[mitsuami_test::test]
async fn a_context_menu_on_the_calls(app: TestApp) {
    let plugin = Plugin::attach(&app);
    let chosen = signal(String::new());
    let choose = move |what: &'static str| move || chosen.set(what.into());
    let owner = Owner::new_root();
    let column = owner.with(|| {
        mitsuami::core::task::with_current(&plugin.ui, || {
            plugin.build(
                Column::new().children((
                    Text::new("notes.txt").context_menu((
                        MenuItem::new("Open").on_select(choose("open")),
                        MenuSeparator,
                        Menu::new("Sort By")
                            .item(MenuItem::new("Name").on_select(choose("by name")))
                            .item(MenuItem::new("Date").on_select(choose("by date"))),
                    )),
                    Text::new(chosen).test_id("chosen"),
                )),
            )
        })
    });
    app.mount(move || Adopt(column));
    app.settle().await;

    app.get(by_text("notes.txt")).choose_menu_item(&["Open"]).await;
    assert_eq!(app.get(by_test_id("chosen")).text().as_deref(), Some("open"));
    app.get(by_text("notes.txt")).choose_menu_item(&["Sort By", "Date"]).await;
    assert_eq!(app.get(by_test_id("chosen")).text().as_deref(), Some("by date"));
    assert_eq!(plugin.gaps(), Vec::<String>::new());
    owner.dispose();
}

#[mitsuami_test::test]
async fn a_table_built_on_the_calls(app: TestApp) {
    #[derive(Clone)]
    struct File {
        id: u32,
        name: String,
        size: u32,
    }
    let files =
        |n: u32| (0..n).map(|id| File { id, name: format!("File {id}"), size: id * 37 % 100 }).collect::<Vec<_>>();
    let rows = |app: &TestApp| -> Vec<String> {
        app.a11y_tree().walk().into_iter().filter(|n| n.role == Role::Row).filter_map(|n| n.name.clone()).collect()
    };
    let plugin = Plugin::attach(&app);
    let data = signal(files(3));
    let owner = Owner::new_root();
    let table = owner.with(|| {
        mitsuami::core::task::with_current(&plugin.ui, || {
            plugin.build(
                Table::new(data, |f: &File| f.id)
                    .column(TableColumn::new("Name", |f: File| Text::new(f.name)).expand())
                    .column(TableColumn::new("Size", |f: File| Text::new(format!("{} KB", f.size))).width(80))
                    .width(400)
                    .height(200),
            )
        })
    });
    app.mount(move || Adopt(table));
    app.settle().await;

    // Headers, then rows of cells, each cell built through the model.
    let tree = app.a11y_tree();
    let node = tree.walk().into_iter().find(|n| n.role == Role::Table).expect("a table").clone();
    let headers: Vec<_> =
        node.children.iter().filter(|n| n.role == Role::ColumnHeader).filter_map(|n| n.name.clone()).collect();
    assert_eq!(headers, ["Name", "Size"]);
    assert_eq!(rows(&app), ["File 0 0 KB", "File 1 37 KB", "File 2 74 KB"]);

    data.update(|f| f.retain(|f| f.id != 1));
    app.settle().await;
    assert_eq!(rows(&app), ["File 0 0 KB", "File 2 74 KB"]);
    assert_eq!(plugin.gaps(), Vec::<String>::new());
    owner.dispose();
}

mitsuami_test::main!();
