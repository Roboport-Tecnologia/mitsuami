//! The C ABI drives the same `Ui` the builder API does: nodes made through
//! it are laid out, found, clicked and typed into as any others, and their
//! events come back through the callback.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, Ordering};

use mitsuami::core::services::{Launch, MenuRole, Shortcut};
use mitsuami::core::{
    Color, FileLookup, ImageSource, Modality, NodeId, Pixels, Prop, Size, TextStyle, Ui, VectorIcon, View, WidgetKind,
};
use mitsuami_ffi::*;
use mitsuami_test::prelude::*;

thread_local! {
    static HEARD: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn record(_user: *mut c_void, _node: u32, event: *const MitsuamiEvent) {
    let event = unsafe { &*event };
    let heard = match event.kind {
        0 => "click".to_string(),
        1 if event.value_kind == MitsuamiValueKind::Text as u32 => {
            let text = unsafe { std::slice::from_raw_parts(event.text, event.text_len) };
            format!("changed {}", std::str::from_utf8(text).unwrap())
        }
        1 if event.value_kind == MitsuamiValueKind::Bool as u32 => format!("changed {}", event.flag),
        1 if event.value_kind == MitsuamiValueKind::Number as u32 => format!("changed {}", event.number),
        1 if event.value_kind == MitsuamiValueKind::Color as u32 => format!("changed #{:06x}", event.index),
        6 => {
            let text = unsafe { std::slice::from_raw_parts(event.text, event.text_len) };
            format!("search {}", std::str::from_utf8(text).unwrap())
        }
        1 if event.value_kind == MitsuamiValueKind::Index as u32 => format!("chose {}", event.index),
        7 => format!("close {}", event.index),
        8 => format!("moved {} to {}", event.index, event.to),
        9 => "new tab".to_string(),
        10 => format!("menu {}", event.index),
        11 => format!("hover {}", event.flag),
        12 => {
            let text = unsafe { std::slice::from_raw_parts(event.text, event.text_len) };
            let paths: Vec<&str> = std::str::from_utf8(text).unwrap().split_terminator('\0').collect();
            let names: Vec<&str> = paths.iter().map(|p| p.rsplit(['/', '\\']).next().unwrap()).collect();
            format!("dropped {}", names.join(","))
        }
        13 => format!("pointer {} at {},{}", if event.flag { "down" } else { "up" }, event.x, event.y),
        14 if event.value_kind == MitsuamiValueKind::Text as u32 => {
            let text = unsafe { std::slice::from_raw_parts(event.text, event.text_len) };
            format!("action {} {}", event.index, std::str::from_utf8(text).unwrap())
        }
        14 => format!("action {}", event.index),
        15 => format!("item {}", event.index),
        16 => format!("popover shown {}", event.flag),
        17 => format!("suggestion {}", event.index),
        18 => format!("key {}", event.index),
        19 => format!("pointer over {}", event.flag),
        20 => format!("sidebar shown {}", event.flag),
        21 => format!("activated {}", event.index),
        22 => format!("scrolled to {}", event.y),
        23 => "double-click".to_string(),
        26 => format!("full screen {}", event.flag),
        27 => format!("maximized {}", event.flag),
        // Where focus goes on a click, and the sizes, frames and activation
        // windows get, differ per platform.
        3 | 4 | 24 | 25 | 33 => return,
        kind => format!("event {kind}"),
    };
    HEARD.with(|h| h.borrow_mut().push(heard));
}

fn heard() -> Vec<String> {
    HEARD.with(|h| std::mem::take(&mut *h.borrow_mut()))
}

/// A node the C ABI made, mounted as a view.
struct Adopt(u32);

impl View for Adopt {
    fn build(self, _: &Ui) -> NodeId {
        NodeId::from_raw(self.0.into())
    }
}

fn set_text(id: u32, prop: MitsuamiTextProp, text: &str) {
    assert!(unsafe { mitsuami_set_text(id, prop as u32, text.as_ptr(), text.len()) });
}

fn px(points: f32) -> MitsuamiLength {
    MitsuamiLength { unit: 1, value: points }
}

fn auto() -> MitsuamiLength {
    MitsuamiLength { unit: 0, value: 0.0 }
}

fn create(kind: MitsuamiKind) -> u32 {
    let id = mitsuami_create(kind as u32);
    assert_ne!(id, 0);
    id
}

/// Clone's form, as a binding would build it.
fn clone_form() -> u32 {
    let column = create(MitsuamiKind::Container);
    assert!(mitsuami_set_padding(column, px(16.0), px(16.0), px(16.0), px(16.0)));
    assert!(mitsuami_set_gap(column, px(8.0)));
    assert!(mitsuami_set_align_items(column, 1));

    let title = create(MitsuamiKind::Text);
    set_text(title, MitsuamiTextProp::Text, "Clone a repository");
    assert!(mitsuami_set_enum(title, MitsuamiEnumProp::TextStyle as u32, 2));
    assert!(mitsuami_set_enum(title, MitsuamiEnumProp::FontWeight as u32, 3));

    let url = create(MitsuamiKind::TextInput);
    set_text(url, MitsuamiTextProp::Placeholder, "https://");
    set_text(url, MitsuamiTextProp::A11yLabel, "Repository URL");
    assert!(mitsuami_on_event(url, record, std::ptr::null_mut()));

    let bare = create(MitsuamiKind::Checkbox);
    set_text(bare, MitsuamiTextProp::Label, "Bare");
    assert!(mitsuami_on_event(bare, record, std::ptr::null_mut()));

    let clone = create(MitsuamiKind::Button);
    set_text(clone, MitsuamiTextProp::Label, "Clone");
    assert!(mitsuami_set_enum(clone, MitsuamiEnumProp::ButtonRole as u32, 1));
    assert!(mitsuami_on_event(clone, record, std::ptr::null_mut()));

    for child in [title, url, bare, clone] {
        assert!(mitsuami_append_child(column, child));
    }
    column
}

#[mitsuami_test::test]
async fn nodes_it_makes_are_laid_out_and_found(app: TestApp) {
    attach(app.ui());
    let column = app.mount(|| Adopt(clone_form()));

    let title = app.get_by_text("Clone a repository").frame();
    let url = app.get_by_role(Role::TextField, "Repository URL").frame();
    let clone = app.get_by_role(Role::Button, "Clone").frame();
    assert_eq!(title.origin.x, 16.0);
    assert_eq!(title.origin.y, 16.0);
    assert_eq!(url.y(), title.max_y() + 8.0);
    // Colours and the least and most sizes.
    let title = app.get_by_text("Clone a repository").id();
    assert!(mitsuami_set_color(title.raw() as u32, MitsuamiColorProp::TextColor as u32, 1, 0, 0, 0, 0));
    assert!(app.ui().props(title).contains(&Prop::TextColor(Color::SecondaryLabel)));
    assert!(mitsuami_set_color(title.raw() as u32, MitsuamiColorProp::TextColor as u32, 9, 255, 0, 0, 255));
    assert!(app.ui().props(title).contains(&Prop::TextColor(Color::rgb(255, 0, 0))));
    assert!(mitsuami_set_color(title.raw() as u32, MitsuamiColorProp::TextColor as u32, 10, 0, 0, 0, 0));
    assert!(app.ui().props(title).contains(&Prop::TextColor(Color::Placeholder)));
    assert!(mitsuami_set_color(title.raw() as u32, MitsuamiColorProp::TextColor as u32, 11, 0, 0, 0, 0));
    assert!(app.ui().props(title).contains(&Prop::TextColor(Color::OnAccent)));
    assert!(!mitsuami_set_color(title.raw() as u32, MitsuamiColorProp::TextColor as u32, 12, 0, 0, 0, 0));
    assert!(mitsuami_set_min_size(column.raw() as u32, px(600.0), auto()));
    app.expect(by_text("Clone a repository")).to_be_visible().await;
    assert!(app.ui().frame(column).unwrap().width() >= 600.0);
    assert!(mitsuami_set_max_size(title.raw() as u32, px(50.0), auto()));
    app.settle().await;
    assert!(app.ui().frame(title).unwrap().width() <= 50.0);
    // A narrower title wraps, moving what's under it: back as it was.
    assert!(mitsuami_set_max_size(title.raw() as u32, auto(), auto()));
    app.settle().await;
    // At least its natural size, its one line, which beats a smaller most.
    let natural = app.ui().frame(title).unwrap().width();
    let content = MitsuamiLength { unit: 6, value: 0.0 };
    assert!(mitsuami_set_max_size(title.raw() as u32, px(50.0), auto()));
    assert!(mitsuami_set_min_size(title.raw() as u32, content, auto()));
    app.settle().await;
    assert_eq!(app.ui().frame(title).unwrap().width(), natural);
    assert!(mitsuami_set_min_size(title.raw() as u32, auto(), auto()));
    assert!(mitsuami_set_max_size(title.raw() as u32, auto(), auto()));
    // Grid rows that grow from nothing up to what's in them.
    let share = MitsuamiTrack { min: px(0.0), max: MitsuamiLength { unit: 6, value: 0.0 } };
    let rows = [MitsuamiTrack { min: auto(), max: auto() }, share];
    let grid = create(MitsuamiKind::Container);
    assert!(unsafe { mitsuami_set_grid_rows(grid, rows.as_ptr(), rows.len()) });
    assert!(unsafe { mitsuami_set_grid_columns(grid, std::ptr::null(), 0) });
    let bad = [MitsuamiTrack { min: MitsuamiLength { unit: 8, value: 0.0 }, max: auto() }];
    assert!(!unsafe { mitsuami_set_grid_rows(grid, bad.as_ptr(), bad.len()) });
    // A basis: where its size starts before the room is shared.
    assert!(mitsuami_set_basis(title.raw() as u32, px(0.0)));
    assert!(mitsuami_set_basis(title.raw() as u32, auto()));
    assert!(!mitsuami_set_basis(title.raw() as u32, MitsuamiLength { unit: 8, value: 0.0 }));
    assert!(!mitsuami_set_max_size(title.raw() as u32, MitsuamiLength { unit: 8, value: 0.0 }, auto()));
    app.settle().await;

    // Lengths in the platform's tokens: a tree's indentation, say.
    let token = |t: f32| MitsuamiLength { unit: 2, value: t };
    assert!(mitsuami_set_padding(column.raw() as u32, token(6.0), px(16.0), px(16.0), px(16.0)));
    app.settle().await;
    let indent = app.ui().metrics().spacing.indent;
    assert_eq!(app.get_by_text("Clone a repository").frame().y(), indent.round());
    assert!(mitsuami_set_padding(column.raw() as u32, px(16.0), px(16.0), px(16.0), px(16.0)));
    assert!(!mitsuami_set_gap(column.raw() as u32, token(7.0)));

    // A header is a prop: the core lays it out as any container.
    assert!(mitsuami_set_bool(column.raw() as u32, MitsuamiBoolProp::Header as u32, true));
    assert!(mitsuami_set_enum(column.raw() as u32, MitsuamiEnumProp::HeaderEdge as u32, 2));
    app.settle().await;
    assert!(app.ui().props(column).contains(&Prop::Header(true)));
    assert!(mitsuami_set_bool(column.raw() as u32, MitsuamiBoolProp::SidebarPane as u32, true));
    assert!(app.ui().props(column).contains(&Prop::SidebarPane(true)));

    // A hidden node takes no room, and is back where it was when shown.
    let field = app.get_by_role(Role::TextField, "Repository URL").id().raw() as u32;
    assert!(mitsuami_set_hidden(field, true));
    app.expect(by_role(Role::TextField, "Repository URL")).to_be_hidden().await;
    assert!(mitsuami_set_hidden(field, false));
    app.expect(by_role(Role::TextField, "Repository URL")).to_have_frame(url).await;
    // Aligned to the start, the button keeps its own width.
    assert!(clone.width() < url.width() || url.width() < 100.0);
}

#[mitsuami_test::test]
async fn events_come_back_through_the_callback(app: TestApp) {
    attach(app.ui());
    heard();
    app.mount(|| Adopt(clone_form()));

    app.get_by_role(Role::Button, "Clone").click().await;
    app.get_by_role(Role::TextField, "Repository URL").fill("https://example.com/a.git").await;
    app.get_by_role(Role::Checkbox, "Bare").click().await;

    assert_eq!(heard(), ["click", "changed https://example.com/a.git", "changed true"]);
}

#[mitsuami_test::test]
async fn search_fields_search_when_their_platform_does(app: TestApp) {
    attach(app.ui());
    heard();
    let search = create(MitsuamiKind::SearchInput);
    set_text(search, MitsuamiTextProp::A11yLabel, "Search repositories");
    assert!(mitsuami_on_event(search, record, std::ptr::null_mut()));
    app.mount(|| Adopt(search));

    app.get_by_role(Role::SearchField, "Search repositories").fill("mitsu").await;
    app.expect(by_role(Role::SearchField, "Search repositories")).to_exist().await;

    let heard = heard();
    assert!(heard.contains(&"changed mitsu".to_string()), "{heard:?}");
    assert!(heard.contains(&"search mitsu".to_string()), "{heard:?}");
}

#[mitsuami_test::test]
async fn document_tabs_are_data_the_caller_keeps(app: TestApp) {
    attach(app.ui());
    heard();
    let tabs = create(MitsuamiKind::DocumentTabs);
    let titles = strs(&["Welcome", "mitsuami", "sourcegit"]);
    assert!(unsafe {
        mitsuami_set_strings(tabs, MitsuamiStringsProp::TabTitles as u32, titles.as_ptr(), titles.len())
    });
    assert!(mitsuami_set_index(tabs, MitsuamiIndexProp::SelectedIndex as u32, 0));
    assert!(mitsuami_set_bool(tabs, MitsuamiBoolProp::TabsClosable as u32, true));
    assert!(mitsuami_set_bool(tabs, MitsuamiBoolProp::TabsReorderable as u32, true));
    assert!(mitsuami_set_enum(tabs, MitsuamiEnumProp::DocumentTabsStyle as u32, 1));
    assert!(mitsuami_on_event(tabs, record, std::ptr::null_mut()));
    app.mount(|| Adopt(tabs));

    app.get_by_role(Role::Tab, "mitsuami").select().await;
    app.get_by_role(Role::Tab, "sourcegit").close().await;
    app.get_by_role(Role::Tab, "Welcome").move_to(2).await;

    let heard = heard();
    assert!(heard.contains(&"chose 1".to_string()), "{heard:?}");
    assert!(heard.contains(&"close 2".to_string()), "{heard:?}");
    assert!(heard.contains(&"moved 0 to 2".to_string()), "{heard:?}");
    // A close only asks: the tab stays until the caller takes it away.
    app.expect(by_role(Role::Tab, "sourcegit")).to_exist().await;
}

#[mitsuami_test::test]
async fn dialogs_are_modal_to_their_window(app: TestApp) {
    attach(app.ui());
    heard();
    let title = "Clone";
    let dialog = unsafe { mitsuami_create_window(title.as_ptr(), title.len(), 400.0, -1.0) };
    assert_ne!(dialog, 0);
    assert!(mitsuami_set_modal(dialog, app.window().raw() as u32, 0));
    assert!(mitsuami_on_event(dialog, record, std::ptr::null_mut()));
    let text = create(MitsuamiKind::Text);
    set_text(text, MitsuamiTextProp::Text, "Clone a repository");
    assert!(mitsuami_append_child(dialog, text));
    app.settle().await;

    let dialog = app.window_titled("Clone").expect("the dialog is open");
    let modal = app.ui().props(dialog).into_iter().find_map(|p| match p {
        Prop::Modal { owner, modality } => Some((owner, modality)),
        _ => None,
    });
    assert_eq!(modal, Some((Some(app.window()), Modality::Window)));

    // Closing it (Escape, on a sheet) destroys it, and the caller hears.
    app.close_window(dialog).await;
    assert!(app.window_titled("Clone").is_none());
    assert_eq!(heard(), ["event 5"]);
}

/// A window whose app decides stays up, and goes when the app destroys it.
#[mitsuami_test::test]
async fn an_app_can_decide_whether_a_window_closes(app: TestApp) {
    attach(app.ui());
    heard();
    let title = "Unsaved";
    let window = unsafe { mitsuami_create_window(title.as_ptr(), title.len(), 400.0, 300.0) };
    assert!(mitsuami_set_asks_before_closing(window, true));
    assert!(mitsuami_on_event(window, record, std::ptr::null_mut()));
    app.settle().await;
    let found = app.window_titled("Unsaved").expect("it opened");

    app.close_window(found).await;
    assert_eq!(heard(), ["event 5"]);
    assert!(app.window_titled("Unsaved").is_some(), "it only asked");

    assert!(mitsuami_set_asks_before_closing(window, false));
    app.close_window(found).await;
    assert!(app.window_titled("Unsaved").is_none(), "it no longer asks");
    assert_eq!(heard(), ["event 5"]);
}

extern "C" fn alert_answer(_user: *mut c_void, index: usize) {
    HEARD.with(|h| h.borrow_mut().push(format!("button {index}")));
}

extern "C" fn open_answer(_user: *mut c_void, paths: *const MitsuamiStr, count: usize) {
    let paths: Vec<String> = (0..count)
        .map(|i| {
            let p = unsafe { &*paths.add(i) };
            String::from_utf8(unsafe { std::slice::from_raw_parts(p.ptr, p.len) }.to_vec()).unwrap()
        })
        .collect();
    HEARD.with(|h| h.borrow_mut().push(format!("paths {}", paths.join(","))));
}

fn str(s: &str) -> MitsuamiStr {
    MitsuamiStr { ptr: s.as_ptr(), len: s.len() }
}

#[mitsuami_test::test]
async fn alerts_and_folder_dialogs_answer_through_callbacks(app: TestApp) {
    attach(app.ui());
    heard();
    let buttons = strs(&["Delete", "Cancel"]);
    let window = app.window().raw() as u32;
    assert!(unsafe {
        mitsuami_alert(
            window,
            str("Delete the group?"),
            str(""),
            buttons.as_ptr(),
            2,
            2,
            0,
            alert_answer,
            std::ptr::null_mut(),
        )
    });
    assert!(unsafe {
        mitsuami_open_file(window, str("Parent folder"), true, false, str("/tmp"), open_answer, std::ptr::null_mut())
    });
    app.settle().await;

    let alert = app.services().take_alert().expect("an alert is showing");
    assert_eq!(alert.request.title, "Delete the group?");
    assert_eq!(alert.request.buttons, ["Delete", "Cancel"]);
    assert_eq!(alert.request.destructive, Some(0));
    alert.respond(1);
    let open = app.services().take_open_file().expect("a folder dialog is showing");
    assert!(open.request.directories && !open.request.multiple);
    assert_eq!(open.request.start_folder, Some("/tmp".into()));
    open.respond(Some(vec!["/tmp/repos".into()]));
    app.settle().await;

    assert_eq!(heard(), ["button 1", "paths /tmp/repos"]);
}

#[mitsuami_test::test]
async fn save_dialogs_answer_with_the_path_or_none(app: TestApp) {
    attach(app.ui());
    heard();
    let window = app.window().raw() as u32;
    for _ in 0..2 {
        assert!(unsafe {
            mitsuami_save_file(window, str("Archive"), str("main.zip"), str("/tmp"), open_answer, std::ptr::null_mut())
        });
    }
    app.settle().await;

    let save = app.services().take_save_file().expect("a save dialog is showing");
    assert_eq!(save.request.title.as_deref(), Some("Archive"));
    assert_eq!(save.request.default_name.as_deref(), Some("main.zip"));
    assert_eq!(save.request.start_folder, Some("/tmp".into()));
    save.respond(Some("/tmp/main.zip".into()));
    app.services().take_save_file().expect("a second save dialog").respond(None);
    app.settle().await;

    assert_eq!(heard(), ["paths /tmp/main.zip", "paths "]);
}

#[mitsuami_test::test]
async fn drop_downs_report_the_option_chosen(app: TestApp) {
    attach(app.ui());
    heard();
    let select = create(MitsuamiKind::Select);
    set_text(select, MitsuamiTextProp::Label, "Group");
    let options = strs(&["None", "Work", "Personal"]);
    assert!(unsafe { mitsuami_set_strings(select, MitsuamiStringsProp::Options as u32, options.as_ptr(), 3) });
    assert!(mitsuami_set_index(select, MitsuamiIndexProp::SelectedIndex as u32, 0));
    assert!(mitsuami_on_event(select, record, std::ptr::null_mut()));
    app.mount(|| Adopt(select));

    app.get_by_role(Role::ComboBox, "Group").select_option("Personal").await;
    assert_eq!(heard(), ["chose 2"]);
}

/// Keys a list doesn't use itself reach it, a letter included (AppKit's
/// table would take it to select a row by typing).
#[mitsuami_test::test]
async fn lists_take_keys_their_control_passes_on(app: TestApp) {
    attach(app.ui());
    heard();
    let list = mitsuami_create_list(MitsuamiListCallbacks {
        build_row,
        release_row,
        selection_changed,
        activated,
        user: std::ptr::null_mut(),
        moves: 0,
        moved,
        still: 1,
    });
    assert!(mitsuami_set_size(list, px(300.0), px(200.0)));
    let keys = strs(&["a", "b"]);
    assert!(unsafe { mitsuami_list_set_keys(list, keys.as_ptr(), keys.len()) });
    let shortcut = |key: MitsuamiKey, ch: char, primary| MitsuamiShortcut {
        key: key as u32,
        ch: ch as u32,
        primary,
        shift: false,
        alt: false,
    };
    let taken = [
        shortcut(MitsuamiKey::Char, 'p', false),
        shortcut(MitsuamiKey::F, '\u{2}', false),
        shortcut(MitsuamiKey::Char, 'd', true),
    ];
    assert!(unsafe { mitsuami_set_keys(list, taken.as_ptr(), taken.len()) });
    assert!(mitsuami_on_event(list, record, std::ptr::null_mut()));
    set_text(list, MitsuamiTextProp::A11yLabel, "Commits");
    app.mount(|| Adopt(list));
    app.expect(by_role(Role::ListItem, "Repository b")).to_be_visible().await;
    heard();

    let commits = app.get_by_role(Role::List, "Commits");
    commits.press('p').await;
    commits.press(Key::F(2)).await;
    commits.press(Shortcut::primary('d')).await;
    assert_eq!(heard(), ["key 0", "key 1", "key 2"]);

    let bad = [MitsuamiShortcut { key: 99, ch: 0, primary: false, shift: false, alt: false }];
    assert!(!unsafe { mitsuami_set_keys(list, bad.as_ptr(), 1) });
    assert!(last_error().starts_with("unknown key 99"), "{}", last_error());
}

#[mitsuami_test::test]
async fn radio_groups_report_the_option_chosen(app: TestApp) {
    attach(app.ui());
    heard();
    let group = create(MitsuamiKind::RadioGroup);
    set_text(group, MitsuamiTextProp::Label, "Local changes");
    let options = strs(&["Do nothing", "Stash and reapply", "Discard"]);
    assert!(unsafe { mitsuami_set_strings(group, MitsuamiStringsProp::Options as u32, options.as_ptr(), 3) });
    assert!(mitsuami_set_index(group, MitsuamiIndexProp::SelectedIndex as u32, 0));
    assert!(mitsuami_on_event(group, record, std::ptr::null_mut()));
    app.mount(|| Adopt(group));

    assert!(app.get_by_role(Role::RadioButton, "Do nothing").is_checked());
    app.get_by_role(Role::RadioButton, "Discard").click().await;
    assert_eq!(heard(), ["chose 2"]);
    assert!(app.get_by_role(Role::RadioButton, "Discard").is_checked());
}

#[mitsuami_test::test]
async fn icon_buttons_show_the_apps_own_icon(app: TestApp) {
    attach(app.ui());
    heard();
    let button = create(MitsuamiKind::Button);
    set_text(button, MitsuamiTextProp::Label, "Clone");
    set_text(button, MitsuamiTextProp::Tooltip, "Clone a repository");
    let plus = "M10 0H14V10H24V14H14V24H10V14H0V10H10Z";
    assert!(unsafe { mitsuami_set_vector_icon(button, str(plus), 0.0, 0.0, 0.0, 0.0) });
    assert!(mitsuami_set_bool(button, MitsuamiBoolProp::IconOnly as u32, true));
    assert!(mitsuami_on_event(button, record, std::ptr::null_mut()));
    app.mount(|| Adopt(button));

    let props = app.ui().props(NodeId::from_raw(u64::from(button)));
    assert!(props.contains(&Prop::VectorIcon(Some(VectorIcon::new(plus).unwrap()))));
    assert!(props.contains(&Prop::Tooltip("Clone a repository".into())));
    // Alone, its caption is still its name.
    app.get_by_role(Role::Button, "Clone").click().await;
    assert_eq!(heard(), ["click"]);

    let mut bounds = [0.0; 4];
    assert!(unsafe { mitsuami_vector_icon_bounds(str(plus), bounds.as_mut_ptr()) });
    assert_eq!(bounds, [0.0, 0.0, 24.0, 24.0]);

    assert!(!unsafe { mitsuami_set_vector_icon(button, str("M10 X"), 0.0, 0.0, 0.0, 0.0) });
    assert!(last_error().starts_with("bad path data"), "{}", last_error());
}

extern "C" fn captured(_user: *mut c_void, ok: bool) {
    HEARD.with(|h| h.borrow_mut().push(format!("captured {ok}")));
}

#[mitsuami_test::test]
async fn windows_capture_to_png_files(app: TestApp) {
    attach(app.ui());
    heard();
    let text = create(MitsuamiKind::Text);
    set_text(text, MitsuamiTextProp::Text, "Captured");
    app.mount(|| Adopt(text));
    let path = std::env::temp_dir().join(format!("mitsuami-ffi-capture-{}.png", std::process::id()));
    let path_str = path.to_string_lossy().into_owned();

    assert!(unsafe { mitsuami_capture_png(app.window().raw() as u32, str(&path_str), captured, std::ptr::null_mut()) });
    app.expect(by_text("Captured")).to_exist().await;
    // In real time: WinUI renders asynchronously, and GTK captures at its
    // next frame, which on a display nobody watches can be most of a
    // second away.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while HEARD.with(|h| h.borrow().is_empty()) && std::time::Instant::now() < deadline {
        app.settle().await;
        std::thread::sleep(std::time::Duration::from_millis(2));
    }

    // Headless has no pixels to capture.
    let ok = !app.is_headless();
    assert_eq!(heard(), [format!("captured {ok}")]);
    if ok {
        let png = std::fs::read(&path).unwrap();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        std::fs::remove_file(&path).unwrap();
    }
}

fn menu_entry(kind: u32, id: u32, title: &str, check: u32) -> MitsuamiMenuEntry {
    MitsuamiMenuEntry {
        kind,
        id,
        title: str(title),
        enabled: true,
        check,
        role: 0,
        has_shortcut: false,
        shortcut: MitsuamiShortcut { key: 0, ch: 0, primary: false, shift: false, alt: false },
    }
}

#[mitsuami_test::test]
async fn context_menus_report_the_item_chosen(app: TestApp) {
    attach(app.ui());
    heard();
    let text = create(MitsuamiKind::Text);
    set_text(text, MitsuamiTextProp::Text, "sourcegit");
    let entries = [
        menu_entry(0, 1, "Open", 0),
        menu_entry(1, 0, "", 0),
        menu_entry(2, 0, "Bookmark", 0),
        menu_entry(0, 2, "None", 4),
        menu_entry(0, 3, "Red", 3),
        menu_entry(3, 0, "", 0),
        menu_entry(0, 4, "Delete", 0),
    ];
    assert!(unsafe { mitsuami_set_context_menu(text, entries.as_ptr(), entries.len()) });
    assert!(mitsuami_on_event(text, record, std::ptr::null_mut()));
    app.mount(|| Adopt(text));

    app.get_by_text("sourcegit").choose_menu_item(&["Bookmark", "Red"]).await;
    app.get_by_text("sourcegit").choose_menu_item(&["Delete"]).await;
    assert_eq!(heard(), ["menu 3", "menu 4"]);

    let unended = [menu_entry(2, 0, "Bookmark", 0)];
    assert!(!unsafe { mitsuami_set_context_menu(text, unended.as_ptr(), 1) });
}

#[mitsuami_test::test]
async fn menu_buttons_report_the_item_chosen(app: TestApp) {
    attach(app.ui());
    heard();
    let button = create(MitsuamiKind::MenuButton);
    set_text(button, MitsuamiTextProp::Label, "Open in Browser");
    let entries = [menu_entry(0, 1, "GitHub", 0), menu_entry(0, 2, "Gitee", 0)];
    assert!(unsafe { mitsuami_set_menu(button, entries.as_ptr(), entries.len()) });
    assert!(mitsuami_on_event(button, record, std::ptr::null_mut()));
    app.mount(|| Adopt(button));

    app.get_by_role(Role::MenuButton, "Open in Browser").choose_menu_item(&["Gitee"]).await;
    assert_eq!(heard(), ["item 2"]);
}

#[mitsuami_test::test]
async fn split_buttons_report_clicks_and_the_item_chosen(app: TestApp) {
    attach(app.ui());
    heard();
    let button = create(MitsuamiKind::SplitButton);
    set_text(button, MitsuamiTextProp::Label, "Continue");
    let entries = [menu_entry(0, 1, "Commit to Edit", 0)];
    assert!(unsafe { mitsuami_set_menu(button, entries.as_ptr(), entries.len()) });
    assert!(mitsuami_on_event(button, record, std::ptr::null_mut()));
    app.mount(|| Adopt(button));

    app.get_by_role(Role::Button, "Continue").click().await;
    app.get_by_role(Role::Button, "Continue").choose_menu_item(&["Commit to Edit"]).await;
    assert_eq!(heard(), ["click", "item 1"]);
}

#[mitsuami_test::test]
async fn containers_take_dropped_folders(app: TestApp) {
    attach(app.ui());
    heard();
    let dir = std::env::temp_dir().join(format!("mitsuami-ffi-drop-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("repo")).unwrap();
    std::fs::write(dir.join("notes.txt"), b"").unwrap();

    let zone = create(MitsuamiKind::Container);
    assert!(mitsuami_set_size(zone, px(200.0), px(100.0)));
    set_text(zone, MitsuamiTextProp::TestId, "repositories");
    assert!(unsafe { mitsuami_set_file_drop(zone, true, false, std::ptr::null(), 0) });
    assert!(mitsuami_on_event(zone, record, std::ptr::null_mut()));
    app.mount(|| Adopt(zone));

    // Folders only: the file is left out.
    app.get(by_test_id("repositories")).drop_files(&[dir.join("repo"), dir.join("notes.txt")]).await;
    let heard = heard();
    assert!(heard.contains(&"dropped repo".to_string()), "{heard:?}");
    std::fs::remove_dir_all(&dir).unwrap();
}

static POSTED_TO: AtomicU32 = AtomicU32::new(0);

extern "C" fn show_posted(_user: *mut c_void) {
    set_text(POSTED_TO.load(Ordering::SeqCst), MitsuamiTextProp::Text, "Posted from a thread");
}

#[mitsuami_test::test]
async fn other_threads_post_to_the_ui_thread(app: TestApp) {
    attach(app.ui());
    let text = create(MitsuamiKind::Text);
    set_text(text, MitsuamiTextProp::Text, "Waiting");
    POSTED_TO.store(text, Ordering::SeqCst);
    app.mount(|| Adopt(text));

    std::thread::spawn(|| mitsuami_post(show_posted, std::ptr::null_mut())).join().unwrap();

    app.expect(by_text("Posted from a thread")).to_exist().await;
}

fn last_error() -> String {
    let mut ptr = std::ptr::null();
    let len = unsafe { mitsuami_last_error(&mut ptr) };
    String::from_utf8(unsafe { std::slice::from_raw_parts(ptr, len) }.to_vec()).unwrap()
}

#[mitsuami_test::test]
async fn failures_are_returned_not_panicked(app: TestApp) {
    attach(app.ui());
    assert_eq!(mitsuami_create(99), 0);
    assert_eq!(last_error(), "unknown kind 99");

    let text = create(MitsuamiKind::Text);
    let bad = [0xff, 0xfe];
    assert!(!unsafe { mitsuami_set_text(text, MitsuamiTextProp::Text as u32, bad.as_ptr(), bad.len()) });
    assert_eq!(last_error(), "string isn't UTF-8");

    // A destroyed node is never another one: calls on it do nothing.
    assert!(mitsuami_destroy(text));
    set_text(text, MitsuamiTextProp::Text, "Gone");
}

extern "C" fn build_row(_user: *mut c_void, _list: u32, key: *const u8, len: usize) -> u32 {
    let key = std::str::from_utf8(unsafe { std::slice::from_raw_parts(key, len) }).unwrap();
    let text = create(MitsuamiKind::Text);
    set_text(text, MitsuamiTextProp::Text, &format!("Repository {key}"));
    text
}

extern "C" fn release_row(_user: *mut c_void, _list: u32, _row: u32) {
    HEARD.with(|h| h.borrow_mut().push("released".to_string()));
}

extern "C" fn selection_changed(_user: *mut c_void, list: u32) {
    let keys: Vec<String> = (0..mitsuami_list_selected_count(list))
        .map(|i| {
            let mut ptr = std::ptr::null();
            let len = unsafe { mitsuami_list_selected_key(list, i, &mut ptr) };
            String::from_utf8(unsafe { std::slice::from_raw_parts(ptr, len) }.to_vec()).unwrap()
        })
        .collect();
    HEARD.with(|h| h.borrow_mut().push(format!("selected {}", keys.join(","))));
}

extern "C" fn moved(
    _user: *mut c_void,
    _list: u32,
    keys: *const MitsuamiStr,
    count: usize,
    to: u32,
    key: *const u8,
    len: usize,
) {
    let text = |ptr, len| std::str::from_utf8(unsafe { std::slice::from_raw_parts(ptr, len) }).unwrap().to_string();
    let keys: Vec<String> = (0..count).map(|i| unsafe { &*keys.add(i) }).map(|k| text(k.ptr, k.len)).collect();
    let to = match to {
        0 => format!("onto {}", text(key, len)),
        1 => format!("before {}", text(key, len)),
        _ => "at the end".to_string(),
    };
    HEARD.with(|h| h.borrow_mut().push(format!("moved {} {to}", keys.join(","))));
}

extern "C" fn activated(_user: *mut c_void, _list: u32, key: *const u8, len: usize) {
    let key = std::str::from_utf8(unsafe { std::slice::from_raw_parts(key, len) }).unwrap();
    HEARD.with(|h| h.borrow_mut().push(format!("activated {key}")));
}

fn strs(keys: &[&str]) -> Vec<MitsuamiStr> {
    keys.iter().map(|k| MitsuamiStr { ptr: k.as_ptr(), len: k.len() }).collect()
}

#[mitsuami_test::test]
async fn lists_ask_for_rows_and_report_the_selection(app: TestApp) {
    attach(app.ui());
    heard();
    let list = mitsuami_create_list(MitsuamiListCallbacks {
        build_row,
        release_row,
        selection_changed,
        activated,
        user: std::ptr::null_mut(),
        moves: 1,
        moved,
        still: 1,
    });
    assert_ne!(list, 0);
    assert!(mitsuami_set_size(list, px(300.0), px(200.0)));
    let keys = strs(&["a", "b", "c"]);
    assert!(unsafe { mitsuami_list_set_keys(list, keys.as_ptr(), keys.len()) });
    app.mount(|| Adopt(list));
    app.expect(by_role(Role::ListItem, "Repository c")).to_be_visible().await;

    // The caller's own selection isn't reported back as the user's.
    let selected = strs(&["a"]);
    assert!(unsafe { mitsuami_list_set_selected(list, selected.as_ptr(), selected.len()) });
    app.settle().await;
    assert!(app.get_by_role(Role::ListItem, "Repository a").node().selected == Some(true));
    assert_eq!(heard(), Vec::<String>::new());

    app.get_by_role(Role::ListItem, "Repository c").select().await;
    app.get_by_role(Role::ListItem, "Repository b").click().await;
    let heard_now = heard();
    assert!(heard_now.contains(&"selected c".to_string()), "{heard_now:?}");
    assert!(heard_now.contains(&"activated b".to_string()), "{heard_now:?}");

    // The user picking again what the caller selected is the user's.
    assert!(unsafe { mitsuami_list_set_selected(list, selected.as_ptr(), selected.len()) });
    app.settle().await;
    app.get_by_role(Role::ListItem, "Repository c").select().await;
    app.get_by_role(Role::ListItem, "Repository a").select().await;
    assert_eq!(heard(), ["selected c", "selected a"]);

    // Rows dragged onto another (the list takes drops onto rows).
    app.get_by_role(Role::ListItem, "Repository a").drag_onto(&app.get_by_role(Role::ListItem, "Repository b")).await;
    assert_eq!(heard(), ["moved a onto b"]);

    // Rows that go are let go, and the caller hears it.
    let keys = strs(&["a"]);
    assert!(unsafe { mitsuami_list_set_keys(list, keys.as_ptr(), keys.len()) });
    app.expect(by_role(Role::ListItem, "Repository c")).not_to_exist().await;
    assert!(heard().contains(&"released".to_string()));
}

extern "C" fn expanded_changed(_user: *mut c_void, tree: u32) {
    let keys: Vec<String> = (0..mitsuami_tree_expanded_count(tree))
        .map(|i| {
            let mut ptr = std::ptr::null();
            let len = unsafe { mitsuami_tree_expanded_key(tree, i, &mut ptr) };
            String::from_utf8(unsafe { std::slice::from_raw_parts(ptr, len) }.to_vec()).unwrap()
        })
        .collect();
    HEARD.with(|h| h.borrow_mut().push(format!("open {}", keys.join(","))));
}

fn tree_node(key: &'static str, parent: &'static str, opens: bool) -> MitsuamiTreeNode {
    MitsuamiTreeNode { key: str(key), parent: str(parent), opens: opens as u32 }
}

#[mitsuami_test::test]
async fn trees_show_open_nodes_children_and_report_the_open_rows(app: TestApp) {
    attach(app.ui());
    heard();
    let tree = mitsuami_create_tree(MitsuamiTreeCallbacks {
        build_row,
        release_row,
        selection_changed,
        activated,
        expanded_changed,
        user: std::ptr::null_mut(),
        still: 1,
        moves: 1,
        moved,
    });
    assert_ne!(tree, 0);
    assert!(mitsuami_set_size(tree, px(300.0), px(200.0)));
    // A folder whose children aren't read yet opens all the same.
    let nodes = [tree_node("a", "", true), tree_node("b", "", false)];
    assert!(unsafe { mitsuami_tree_set_nodes(tree, nodes.as_ptr(), nodes.len()) });
    app.mount(|| Adopt(tree));
    app.expect(by_role(Role::TreeItem, "Repository b")).to_be_visible().await;
    app.expect(by_role(Role::TreeItem, "Repository a")).to_be_collapsed().await;

    // The user opens it; the caller hears it and gives its children.
    app.get_by_role(Role::TreeItem, "Repository a").expand().await;
    assert_eq!(heard(), ["open a"]);
    // It shows its spinner while the caller reads it, after half a second.
    let loading = strs(&["a"]);
    assert!(unsafe { mitsuami_tree_set_loading(tree, loading.as_ptr(), loading.len()) });
    app.settle().await;
    app.advance(std::time::Duration::from_millis(500)).await;
    app.expect(by_role(Role::TreeItem, "Repository a")).to_be_busy().await;
    let nodes = [tree_node("a", "", true), tree_node("a/1", "a", false), tree_node("b", "", false)];
    assert!(unsafe { mitsuami_tree_set_nodes(tree, nodes.as_ptr(), nodes.len()) });
    assert!(unsafe { mitsuami_tree_set_loading(tree, std::ptr::null(), 0) });
    app.expect(by_role(Role::TreeItem, "Repository a/1")).to_have_level(2).await;
    app.expect(by_role(Role::TreeItem, "Repository a")).not_to_be_busy().await;

    // The caller's own opening and closing isn't reported back.
    assert!(unsafe { mitsuami_tree_set_expanded(tree, std::ptr::null(), 0) });
    app.expect(by_role(Role::TreeItem, "Repository a/1")).not_to_exist().await;
    assert!(heard().iter().all(|h| !h.starts_with("open")));

    // Selection is the list functions'.
    let selected = strs(&["b"]);
    assert!(unsafe { mitsuami_list_set_selected(tree, selected.as_ptr(), selected.len()) });
    app.settle().await;
    assert_eq!(app.get_by_role(Role::TreeItem, "Repository b").node().selected, Some(true));

    // Rows dragged onto a folder (the tree takes drops onto rows).
    heard();
    app.get_by_role(Role::TreeItem, "Repository b").drag_onto(&app.get_by_role(Role::TreeItem, "Repository a")).await;
    assert_eq!(heard(), ["moved b onto a"]);
}

/// Two bookmark swatches, the chosen one framed: what a binding's drawn
/// widget draws.
extern "C" fn draw_swatches(_user: *mut c_void, _node: u32, canvas: *mut MitsuamiCanvas, width: f32, height: f32) {
    HEARD.with(|h| h.borrow_mut().push(format!("draw {width}x{height}")));
    let accent = MitsuamiColor { semantic: 2, r: 0, g: 0, b: 0, a: 0 };
    let red = MitsuamiColor { semantic: 9, r: 255, g: 0, b: 0, a: 255 };
    let blue = MitsuamiColor { semantic: 9, r: 0, g: 0, b: 255, a: 255 };
    let bookmark = str("M0 0H10V14L5 10L0 14Z");
    unsafe {
        assert!(mitsuami_canvas_rect(canvas, 0.0, 2.0, 18.0, 20.0, 3.0, 1.0, accent));
        assert!(mitsuami_canvas_path(canvas, bookmark, 0.0, 0.0, 0.0, 0.0, 2.0, 5.0, 14.0, 0.0, red));
        assert!(mitsuami_canvas_path(canvas, bookmark, 0.0, 0.0, 0.0, 0.0, 28.0, 5.0, 14.0, 0.0, blue));
        assert!(!mitsuami_canvas_ellipse(canvas, 0.0, 0.0, 4.0, 4.0, 0.0, MitsuamiColor { semantic: 42, ..red }));
    }
}

#[mitsuami_test::test]
async fn drawn_widgets_are_drawn_by_the_caller(app: TestApp) {
    attach(app.ui());
    heard();
    let callbacks = MitsuamiDrawnCallbacks { draw: draw_swatches, user: std::ptr::null_mut() };
    let picker = unsafe { mitsuami_create_drawn(str("Bookmarks"), callbacks, 52.0, 24.0) };
    assert_ne!(picker, 0);
    set_text(picker, MitsuamiTextProp::A11yLabel, "Bookmark");
    let actions = MitsuamiDrawnAction::SetValue as u32 | MitsuamiDrawnAction::Increment as u32;
    assert!(unsafe { mitsuami_drawn_set_semantics(picker, 3, str("Red"), actions) });
    assert!(mitsuami_on_event(picker, record, std::ptr::null_mut()));
    let column = create(MitsuamiKind::Container);
    assert!(mitsuami_set_align_items(column, 1));
    assert!(mitsuami_append_child(column, picker));
    app.mount(|| Adopt(column));

    let slider = app.get_by_role(Role::Slider, "Bookmark");
    assert_eq!(slider.frame().size, Size::new(52.0, 24.0));
    assert_eq!(slider.value().as_deref(), Some("Red"));
    let drawing = app.ui().props(NodeId::from_raw(u64::from(picker))).into_iter().find_map(|p| match p {
        Prop::Drawing(d) => Some(d),
        _ => None,
    });
    // The ellipse in a colour that isn't one was refused.
    assert_eq!(drawing.unwrap().ops().len(), 3);
    assert_eq!(heard(), ["draw 52x24"]);

    // The caller decides what pointers and actions mean.
    slider.click_at(30.0, 12.0).await;
    assert_eq!(heard(), ["pointer down at 30,12", "pointer up at 30,12"]);
    slider.select_option("Blue").await;
    slider.increment().await;
    assert_eq!(heard(), ["action 2 Blue", "action 4"]);

    // Its state is the caller's: it says when to draw again.
    assert!(unsafe { mitsuami_drawn_set_semantics(picker, 3, str("Blue"), actions) });
    assert!(mitsuami_drawn_redraw(picker));
    app.settle().await;
    assert_eq!(slider.value().as_deref(), Some("Blue"));
    assert_eq!(heard(), ["draw 52x24"]);
}

#[mitsuami_test::test]
async fn splits_lay_out_their_panes_and_report_the_divider(app: TestApp) {
    attach(app.ui());
    heard();
    let split = create(MitsuamiKind::Split);
    let (first, second) = (create(MitsuamiKind::Container), create(MitsuamiKind::Container));
    set_text(first, MitsuamiTextProp::TestId, "first");
    set_text(second, MitsuamiTextProp::TestId, "second");
    set_text(split, MitsuamiTextProp::TestId, "split");
    assert!(mitsuami_set_min_size(first, px(120.0), auto()));
    assert!(mitsuami_append_child(split, first));
    assert!(mitsuami_append_child(split, second));
    assert!(mitsuami_set_number(split, MitsuamiNumberProp::Number as u32, 200.0));
    assert!(mitsuami_set_enum(split, MitsuamiEnumProp::Orientation as u32, 0));
    assert!(mitsuami_on_event(split, record, std::ptr::null_mut()));
    // Its panes are empty: it's as high as the window lets it grow.
    assert!(mitsuami_set_grow(split, 1.0));
    app.mount(|| Adopt(split));
    app.resize(800.0, 400.0).await;

    let divider = app.ui().metrics().split_divider;
    assert_eq!(app.get_by_test_id("first").frame().width(), 200.0);
    assert_eq!(app.get_by_test_id("second").frame().x(), 200.0 + divider);

    // The user's move is reported; the least width stops it.
    app.get_by_test_id("split").set_number(40.0).await;
    assert_eq!(heard(), ["changed 120"]);
    assert_eq!(app.get_by_test_id("first").frame().width(), 120.0);
}

#[mitsuami_test::test]
async fn containers_report_clicks_when_asked(app: TestApp) {
    attach(app.ui());
    heard();
    let header = create(MitsuamiKind::Container);
    let label = create(MitsuamiKind::Text);
    set_text(label, MitsuamiTextProp::Text, "LOCAL BRANCHES");
    set_text(header, MitsuamiTextProp::TestId, "header");
    assert!(mitsuami_append_child(header, label));
    assert!(mitsuami_set_bool(header, MitsuamiBoolProp::Clickable as u32, true));
    assert!(mitsuami_on_event(header, record, std::ptr::null_mut()));
    app.mount(|| Adopt(header));

    app.get_by_test_id("header").click().await;
    assert_eq!(heard(), ["click"]);
}

extern "C" fn build_cell(_user: *mut c_void, _table: u32, key: *const u8, len: usize, column: usize) -> u32 {
    let key = std::str::from_utf8(unsafe { std::slice::from_raw_parts(key, len) }).unwrap();
    let text = create(MitsuamiKind::Text);
    let shown = if column == 0 { format!("Commit {key}") } else { format!("{key}@example.com") };
    set_text(text, MitsuamiTextProp::Text, &shown);
    // A subject on one line, as history views show it.
    assert!(mitsuami_set_number(text, MitsuamiNumberProp::MaxLines as u32, 1.0));
    text
}

extern "C" fn sorted(_user: *mut c_void, _table: u32, column: usize, descending: bool) {
    let order = if descending { "descending" } else { "ascending" };
    HEARD.with(|h| h.borrow_mut().push(format!("sorted {column} {order}")));
}

#[mitsuami_test::test]
async fn tables_ask_for_cells_and_report_the_sort(app: TestApp) {
    attach(app.ui());
    heard();
    let column = |title: &'static str, width: f32, expand: bool| MitsuamiTableColumn {
        title: str(title),
        width,
        expand,
        sortable: true,
        fills_row: false,
    };
    let columns = [column("Subject", 0.0, true), column("Author", 120.0, false)];
    let callbacks = MitsuamiTableCallbacks {
        build_cell,
        release_cell: release_row,
        selection_changed,
        activated,
        sorted,
        user: std::ptr::null_mut(),
        still: 1,
    };
    let table = unsafe { mitsuami_create_table(callbacks, columns.as_ptr(), columns.len()) };
    assert_ne!(table, 0);
    assert!(mitsuami_set_size(table, px(400.0), px(200.0)));
    assert!(mitsuami_set_enum(table, MitsuamiEnumProp::SelectionMode as u32, 2));
    let keys = strs(&["a", "b", "c"]);
    assert!(unsafe { mitsuami_list_set_keys(table, keys.as_ptr(), keys.len()) });
    app.mount(|| Adopt(table));
    app.expect(by_role(Role::Row, "Commit c c@example.com")).to_be_visible().await;

    let subject = app.get_by_text("Commit b").id();
    assert!(app.ui().props(subject).contains(&Prop::MaxLines(Some(1))));

    // A row's cells side by side, in column order.
    let (subject, author) =
        (app.get_by_role(Role::Cell, "Commit b").frame(), app.get_by_role(Role::Cell, "b@example.com").frame());
    assert!(subject.max_x() <= author.x(), "{subject:?} {author:?}");

    app.get_by_role(Role::Cell, "Commit b").select().await;
    app.get_by_role(Role::Cell, "Commit c").click().await;
    let heard_now = heard();
    assert!(heard_now.contains(&"selected b".to_string()), "{heard_now:?}");
    assert!(heard_now.contains(&"activated c".to_string()), "{heard_now:?}");

    // The user picking again what the caller selected is the user's.
    let selected = strs(&["a"]);
    assert!(unsafe { mitsuami_list_set_selected(table, selected.as_ptr(), selected.len()) });
    app.settle().await;
    app.get_by_role(Role::Cell, "Commit c").select().await;
    app.get_by_role(Role::Cell, "Commit a").select().await;
    assert_eq!(heard(), ["selected c", "selected a"]);

    // The caller's sort isn't reported back; the user's is, as the
    // platform sorts (another column ascending, the same one reversed).
    assert!(mitsuami_table_set_sort(table, 1, true));
    app.settle().await;
    assert_eq!(heard(), Vec::<String>::new());
    app.get_by_role(Role::ColumnHeader, "Subject").click().await;
    app.get_by_role(Role::ColumnHeader, "Subject").click().await;
    assert_eq!(heard(), ["sorted 0 ascending", "sorted 0 descending"]);

    // Rows that go let their cells go.
    let keys = strs(&["a"]);
    assert!(unsafe { mitsuami_list_set_keys(table, keys.as_ptr(), keys.len()) });
    app.expect(by_role(Role::Row, "Commit c c@example.com")).not_to_exist().await;
    assert!(heard().contains(&"released".to_string()));
}

extern "C" fn draw_nothing(_user: *mut c_void, _node: u32, _canvas: *mut MitsuamiCanvas, _width: f32, _height: f32) {}

#[mitsuami_test::test]
async fn absolute_nodes_sit_over_the_others(app: TestApp) {
    attach(app.ui());
    // A branch's label: a drawn backdrop filling it, behind its name.
    let badge = create(MitsuamiKind::Container);
    assert!(mitsuami_set_direction(badge, true));
    assert!(mitsuami_set_align_self(badge, 1));
    assert!(mitsuami_set_padding(badge, px(0.0), px(4.0), px(0.0), px(20.0)));
    let callbacks = MitsuamiDrawnCallbacks { draw: draw_nothing, user: std::ptr::null_mut() };
    let backdrop = unsafe { mitsuami_create_drawn(str("Backdrop"), callbacks, 0.0, 0.0) };
    set_text(backdrop, MitsuamiTextProp::TestId, "backdrop");
    assert!(mitsuami_set_position(backdrop, true, px(0.0), px(0.0), px(0.0), px(0.0)));
    let name = create(MitsuamiKind::Text);
    set_text(name, MitsuamiTextProp::Text, "main");
    assert!(mitsuami_append_child(badge, backdrop));
    assert!(mitsuami_append_child(badge, name));
    set_text(badge, MitsuamiTextProp::TestId, "badge");
    let column = create(MitsuamiKind::Container);
    assert!(mitsuami_append_child(column, badge));
    app.mount(|| Adopt(column));
    app.settle().await;

    // The backdrop takes the badge's frame; the name is laid out as if it
    // weren't there.
    let (frame, behind) = (app.get_by_test_id("badge").frame(), app.get_by_test_id("backdrop").frame());
    assert_eq!(behind, frame);
    let label = app.get_by_text("main").frame();
    assert_eq!(label.x(), frame.x() + 20.0);
    assert_eq!(frame.width(), label.width() + 24.0);

    // Back in the flow, it takes room again.
    assert!(mitsuami_set_position(backdrop, false, auto(), auto(), auto(), auto()));
    app.settle().await;
    assert!(app.get_by_text("main").frame().x() >= frame.x() + 20.0);
}

#[mitsuami_test::test]
async fn tabs_show_one_page_and_report_the_user_s_pick(app: TestApp) {
    attach(app.ui());
    heard();
    let tabs = create(MitsuamiKind::Tabs);
    let titles = strs(&["Information", "Changes"]);
    assert!(unsafe {
        mitsuami_set_strings(tabs, MitsuamiStringsProp::TabTitles as u32, titles.as_ptr(), titles.len())
    });
    assert!(mitsuami_set_enum(tabs, MitsuamiEnumProp::TabsStyle as u32, 1));
    for text in ["Author", "Files changed"] {
        let page = create(MitsuamiKind::Container);
        let label = create(MitsuamiKind::Text);
        set_text(label, MitsuamiTextProp::Text, text);
        assert!(mitsuami_append_child(page, label));
        assert!(mitsuami_append_child(tabs, page));
    }
    assert!(mitsuami_set_index(tabs, MitsuamiIndexProp::SelectedIndex as u32, 0));
    assert!(mitsuami_set_size(tabs, px(400.0), px(200.0)));
    assert!(mitsuami_on_event(tabs, record, std::ptr::null_mut()));
    app.mount(|| Adopt(tabs));
    app.expect(by_text("Author")).to_be_visible().await;

    app.get_by_role(Role::Tab, "Changes").select().await;
    assert_eq!(heard(), ["chose 1"]);
    app.expect(by_text("Files changed")).to_be_visible().await;

    // The caller's pick isn't reported back.
    assert!(mitsuami_set_index(tabs, MitsuamiIndexProp::SelectedIndex as u32, 0));
    app.expect(by_text("Author")).to_be_visible().await;
    assert_eq!(heard(), Vec::<String>::new());
}

/// Tabs whose caller chooses none show their first page, and a select its
/// first option, as GTK's can show nothing else: WinUI's selector bar
/// showed no page (SourceGit's statistics). Choosing none is refused while
/// there are tabs or options.
#[mitsuami_test::test]
async fn tabs_and_selects_chosen_by_nobody_show_their_first(app: TestApp) {
    attach(app.ui());
    let tabs = create(MitsuamiKind::Tabs);
    let titles = strs(&["Overview", "This month", "This week"]);
    assert!(unsafe {
        mitsuami_set_strings(tabs, MitsuamiStringsProp::TabTitles as u32, titles.as_ptr(), titles.len())
    });
    for text in ["Everything", "October", "This week's"] {
        let page = create(MitsuamiKind::Container);
        let label = create(MitsuamiKind::Text);
        set_text(label, MitsuamiTextProp::Text, text);
        assert!(mitsuami_append_child(page, label));
        assert!(mitsuami_append_child(tabs, page));
    }
    assert!(mitsuami_set_size(tabs, px(400.0), px(200.0)));
    let select = create(MitsuamiKind::Select);
    set_text(select, MitsuamiTextProp::Label, "Branch");
    let options = strs(&["All", "main"]);
    assert!(unsafe { mitsuami_set_strings(select, MitsuamiStringsProp::Options as u32, options.as_ptr(), 2) });
    let column = create(MitsuamiKind::Container);
    assert!(mitsuami_append_child(column, select));
    assert!(mitsuami_append_child(column, tabs));
    app.mount(move || Adopt(column));
    app.expect(by_text("Everything")).to_be_visible().await;
    let (tabs, select) = (NodeId::from_raw(u64::from(tabs)), NodeId::from_raw(u64::from(select)));
    assert!(app.ui().props(tabs).contains(&Prop::SelectedIndex(Some(0))));
    assert!(app.ui().props(select).contains(&Prop::SelectedIndex(Some(0))));

    // None, or one past the end, is the first.
    assert!(mitsuami_set_index(tabs.raw() as u32, MitsuamiIndexProp::SelectedIndex as u32, 2));
    app.expect(by_text("This week's")).to_be_visible().await;
    assert!(mitsuami_set_index(tabs.raw() as u32, MitsuamiIndexProp::SelectedIndex as u32, -1));
    app.expect(by_text("Everything")).to_be_visible().await;
    assert!(mitsuami_set_index(select.raw() as u32, MitsuamiIndexProp::SelectedIndex as u32, 5));
    app.settle().await;
    assert!(app.ui().props(select).contains(&Prop::SelectedIndex(Some(0))));
}

#[mitsuami_test::test]
async fn scroll_views_scroll_their_content(app: TestApp) {
    attach(app.ui());
    let mut content = 0;
    let scroll = unsafe { mitsuami_create_scroll_view(0, &mut content) };
    assert_ne!(scroll, 0);
    assert_ne!(content, 0);
    for i in 0..60 {
        let line = create(MitsuamiKind::Text);
        set_text(line, MitsuamiTextProp::Text, &format!("Line {i}"));
        assert!(mitsuami_append_child(content, line));
    }
    set_text(scroll, MitsuamiTextProp::TestId, "scroll");
    assert!(mitsuami_set_size(scroll, px(300.0), px(120.0)));
    app.mount(|| Adopt(scroll));
    app.settle().await;

    // Its frame as laid out, for the caller's own sizing.
    let mut frame = [0f32; 4];
    assert!(unsafe { mitsuami_frame(scroll, frame.as_mut_ptr()) });
    assert_eq!(frame[2..], [300.0, 120.0]);

    // The content is as wide as the viewport (the view, less scroll bars
    // that take room, as AppKit's legacy scrollers do), and longer: it
    // scrolls.
    let viewport = app.ui().viewport(app.get_by_test_id("scroll").id()).unwrap();
    assert_eq!(app.get_by_text("Line 0").frame().width(), viewport.width());
    app.get_by_test_id("scroll").scroll_by(0.0, 1e6).await;
    app.expect(by_text("Line 59")).to_be_visible().await;

    // The caller scrolls it too, clamped to its content.
    assert!(mitsuami_scroll_to(scroll, 0.0, 0.0));
    app.settle().await;
    app.expect(by_text("Line 0")).to_be_visible().await;
    assert!(mitsuami_scroll_to(scroll, 0.0, f32::MAX));
    app.settle().await;
    app.expect(by_text("Line 59")).to_be_visible().await;
    assert!(!mitsuami_scroll_to(content, 0.0, 0.0));
}

mitsuami_test::main!();

#[mitsuami_test::test]
async fn images_show_the_callers_pixels(app: TestApp) {
    attach(app.ui());
    let image = create(MitsuamiKind::Image);
    // 4 × 2 pixels at 2 to a point: 2 × 1 points.
    let rgba: Vec<u8> = (0..8).flat_map(|i| [i * 30, 0, 0, 255]).collect();
    assert!(unsafe { mitsuami_set_image(image, 4, 2, 2.0, rgba.as_ptr(), rgba.len()) });
    assert!(mitsuami_set_align_self(image, 1));
    app.mount(|| Adopt(image));
    app.settle().await;

    let pixels = Pixels::new(4, 2, rgba.clone()).scale(2.0);
    assert!(app.ui().props(NodeId::from_raw(u64::from(image))).contains(&Prop::Image(ImageSource::Pixels(pixels))));
    assert_eq!(app.ui().frame(NodeId::from_raw(u64::from(image))).map(|f| f.size), Some(Size::new(2.0, 1.0)));

    assert!(!unsafe { mitsuami_set_image(image, 4, 4, 2.0, rgba.as_ptr(), rgba.len()) });
    assert!(last_error().contains("RGBA8"), "{}", last_error());
}

#[mitsuami_test::test]
async fn texts_can_be_selectable(app: TestApp) {
    attach(app.ui());
    let text = create(MitsuamiKind::Text);
    set_text(text, MitsuamiTextProp::Text, "Fix the graph's curves");
    assert!(mitsuami_set_bool(text, MitsuamiBoolProp::Selectable as u32, true));
    app.mount(|| Adopt(text));
    app.settle().await;
    assert!(app.ui().props(NodeId::from_raw(u64::from(text))).contains(&Prop::Selectable(true)));
}

#[mitsuami_test::test]
async fn the_clipboard_and_links_go_to_the_platform(app: TestApp) {
    attach(app.ui());
    heard();
    assert!(unsafe { mitsuami_set_clipboard_text(str("1a2b3c")) });
    app.settle().await;
    assert_eq!(app.services().clipboard().as_deref(), Some("1a2b3c"));
    assert!(mitsuami_clipboard_text(open_answer, std::ptr::null_mut()));
    app.settle().await;
    assert_eq!(heard(), ["paths 1a2b3c"]);

    let window = app.window().raw() as u32;
    assert!(unsafe { mitsuami_launch(window, str("https://example.com/commit/1a2b3c"), true) });
    app.settle().await;
    let launch = app.services().take_launch().expect("a request to open the link");
    assert_eq!(launch.request, Launch::Url("https://example.com/commit/1a2b3c".into()));
    assert_eq!(launch.parent, Some(app.window()));
    launch.respond(Ok(()));
}

/// Children that don't fit give up room by their shrink: one that never
/// shrinks keeps its height, one at its least height stops there.
#[mitsuami_test::test]
async fn children_shrink_as_told(app: TestApp) {
    attach(app.ui());
    let column = create(MitsuamiKind::Container);
    assert!(mitsuami_set_size(column, auto(), px(300.0)));
    let (kept, floor, rest) =
        (create(MitsuamiKind::Container), create(MitsuamiKind::Container), create(MitsuamiKind::Container));
    for (child, height) in [(kept, 100.0), (floor, 400.0), (rest, 200.0)] {
        assert!(mitsuami_set_size(child, auto(), px(height)));
        assert!(mitsuami_append_child(column, child));
    }
    assert!(mitsuami_set_shrink(kept, 0.0));
    assert!(mitsuami_set_min_size(floor, auto(), px(120.0)));
    assert!(mitsuami_set_shrink(floor, 1000.0));
    app.mount(|| Adopt(column));
    app.settle().await;

    let height = |id| app.ui().frame(NodeId::from_raw(u64::from(id))).unwrap().height();
    assert_eq!((height(kept), height(floor)), (100.0, 120.0));
    assert_eq!(height(rest), 80.0);
    assert!(!mitsuami_set_shrink(kept, -1.0));
}

#[mitsuami_test::test]
async fn lists_scroll_to_a_row(app: TestApp) {
    attach(app.ui());
    let list = mitsuami_create_list(MitsuamiListCallbacks {
        build_row,
        release_row,
        selection_changed,
        activated,
        user: std::ptr::null_mut(),
        moves: 0,
        moved,
        still: 0,
    });
    assert!(mitsuami_set_size(list, px(300.0), px(200.0)));
    let names: Vec<String> = (0..500).map(|i| format!("r{i}")).collect();
    let keys: Vec<MitsuamiStr> = names.iter().map(|k| MitsuamiStr { ptr: k.as_ptr(), len: k.len() }).collect();
    assert!(unsafe { mitsuami_list_set_keys(list, keys.as_ptr(), keys.len()) });
    app.mount(|| Adopt(list));
    app.settle().await;
    app.expect(by_role(Role::ListItem, "Repository r400")).not_to_exist().await;

    assert!(unsafe { mitsuami_list_scroll_to(list, str("r400")) });
    app.settle().await;
    assert!(app.get_by_role(Role::ListItem, "Repository r400").is_visible());
    assert!(!unsafe { mitsuami_list_scroll_to(create(MitsuamiKind::Text), str("r400")) });
}

thread_local! {
    static OPENED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// A menu that says how many times it was built.
extern "C" fn build_counted_menu(_user: *mut c_void, node: u32) {
    let times = OPENED.with(|o| {
        o.set(o.get() + 1);
        o.get()
    });
    let title = format!("Opened {times}");
    let entries = [menu_entry(0, times, &title, 0)];
    assert!(unsafe { mitsuami_set_context_menu(node, entries.as_ptr(), entries.len()) });
}

#[mitsuami_test::test]
async fn context_menus_can_be_built_as_they_open(app: TestApp) {
    attach(app.ui());
    heard();
    OPENED.with(|o| o.set(0));
    let text = create(MitsuamiKind::Text);
    set_text(text, MitsuamiTextProp::Text, "commit");
    assert!(mitsuami_set_context_menu_on_open(text, Some(build_counted_menu), std::ptr::null_mut()));
    assert!(mitsuami_on_event(text, record, std::ptr::null_mut()));
    app.mount(|| Adopt(text));
    app.settle().await;
    assert_eq!(OPENED.with(|o| o.get()), 0, "built before it opens");

    app.get_by_text("commit").choose_menu_item(&["Opened 1"]).await;
    app.get_by_text("commit").choose_menu_item(&["Opened 2"]).await;
    assert_eq!(heard(), ["menu 1", "menu 2"]);
}

extern "C" fn build_counted_button_menu(_user: *mut c_void, node: u32) {
    let times = OPENED.with(|o| {
        o.set(o.get() + 1);
        o.get()
    });
    let title = format!("Opened {times}");
    let entries = [menu_entry(0, times, &title, 0)];
    assert!(unsafe { mitsuami_set_menu(node, entries.as_ptr(), entries.len()) });
}

#[mitsuami_test::test]
async fn menu_buttons_menus_can_be_built_as_they_open(app: TestApp) {
    attach(app.ui());
    heard();
    OPENED.with(|o| o.set(0));
    let button = create(MitsuamiKind::MenuButton);
    set_text(button, MitsuamiTextProp::Label, "Git-Flow");
    assert!(mitsuami_set_menu_on_open(button, Some(build_counted_button_menu), std::ptr::null_mut()));
    assert!(mitsuami_on_event(button, record, std::ptr::null_mut()));
    app.mount(|| Adopt(button));
    app.settle().await;
    assert_eq!(OPENED.with(|o| o.get()), 0, "built before it opens");

    app.get_by_role(Role::MenuButton, "Git-Flow").choose_menu_item(&["Opened 1"]).await;
    app.get_by_role(Role::MenuButton, "Git-Flow").choose_menu_item(&["Opened 2"]).await;
    assert_eq!(heard(), ["item 1", "item 2"]);
}

/// A row that wraps puts what doesn't fit on another line.
#[mitsuami_test::test]
async fn rows_wrap_when_told(app: TestApp) {
    attach(app.ui());
    let row = create(MitsuamiKind::Container);
    assert!(mitsuami_set_direction(row, true));
    assert!(mitsuami_set_wrap(row, true));
    assert!(mitsuami_set_size(row, px(250.0), auto()));
    assert!(mitsuami_set_align_self(row, 1));
    let chips: Vec<u32> = (0..3).map(|_| create(MitsuamiKind::Container)).collect();
    for &chip in &chips {
        assert!(mitsuami_set_size(chip, px(100.0), px(20.0)));
        assert!(mitsuami_append_child(row, chip));
    }
    app.mount(|| Adopt(row));
    app.settle().await;

    let frame = |id| app.ui().frame(NodeId::from_raw(u64::from(id))).unwrap();
    assert_eq!((frame(chips[0]).y(), frame(chips[1]).y()), (0.0, 0.0));
    assert_eq!((frame(chips[2]).x(), frame(chips[2]).y()), (0.0, 20.0));
    assert_eq!(frame(row).height(), 40.0);
}

#[mitsuami_test::test]
async fn popovers_show_and_report_their_dismissal(app: TestApp) {
    attach(app.ui());
    heard();
    let anchor = create(MitsuamiKind::Container);
    let button = create(MitsuamiKind::Button);
    set_text(button, MitsuamiTextProp::Label, "Contains in");
    let popover = create(MitsuamiKind::Popover);
    let branch = create(MitsuamiKind::Text);
    set_text(branch, MitsuamiTextProp::Text, "develop");
    assert!(mitsuami_append_child(popover, branch));
    assert!(mitsuami_append_child(anchor, button));
    assert!(mitsuami_append_child(anchor, popover));
    assert!(mitsuami_on_event(popover, record, std::ptr::null_mut()));
    app.mount(|| Adopt(anchor));
    app.settle().await;
    app.expect(by_text("develop")).to_be_hidden().await;

    assert!(mitsuami_set_bool(popover, MitsuamiBoolProp::PopoverShown as u32, true));
    app.expect(by_text("develop")).to_be_visible().await;
    app.get_by_text("develop").press(Key::Escape).await;
    app.expect(by_text("develop")).to_be_hidden().await;
    assert_eq!(heard(), ["popover shown false"]);
}

#[mitsuami_test::test]
async fn search_fields_suggest_and_report_the_pick(app: TestApp) {
    attach(app.ui());
    heard();
    let field = create(MitsuamiKind::SearchInput);
    set_text(field, MitsuamiTextProp::A11yLabel, "Path");
    let (titles, details) = (strs(&["App.cs", "Program.cs"]), strs(&["mitsuami", ""]));
    assert!(unsafe { mitsuami_set_suggestions(field, titles.as_ptr(), details.as_ptr(), 2) });
    assert!(mitsuami_on_event(field, record, std::ptr::null_mut()));
    app.mount(|| Adopt(field));

    app.get_by_label("Path").choose_suggestion("Program.cs").await;
    assert_eq!(heard(), ["suggestion 1"]);
}

#[mitsuami_test::test]
async fn text_areas_can_be_logs(app: TestApp) {
    attach(app.ui());
    let log = create(MitsuamiKind::TextArea);
    set_text(log, MitsuamiTextProp::A11yLabel, "Log");
    assert!(mitsuami_set_bool(log, MitsuamiBoolProp::ReadOnly as u32, true));
    assert!(mitsuami_set_bool(log, MitsuamiBoolProp::LineWrap as u32, false));
    assert!(mitsuami_set_bool(log, MitsuamiBoolProp::FollowsEnd as u32, true));
    assert!(mitsuami_set_enum(log, MitsuamiEnumProp::TextStyle as u32, 6));
    app.mount(|| Adopt(log));
    app.settle().await;
    let props = app.get_by_label("Log").native_state().props;
    for prop in
        [Prop::ReadOnly(true), Prop::LineWrap(false), Prop::FollowsEnd(true), Prop::TextStyle(TextStyle::Monospace)]
    {
        assert!(props.contains(&prop), "{prop:?}");
    }
}

static MENU_BAR_CHOSEN: AtomicU32 = AtomicU32::new(0);

extern "C" fn menu_bar_chosen(_: *mut c_void, id: u32) {
    MENU_BAR_CHOSEN.store(id, Ordering::SeqCst);
}

#[mitsuami_test::test]
async fn the_menu_bar_reports_the_item_chosen(app: TestApp) {
    attach(app.ui());
    app.mount(|| Adopt(create(MitsuamiKind::Text)));
    let mut settings = menu_entry(0, 7, "Settings…", 0);
    settings.role = 2;
    settings.has_shortcut = true;
    settings.shortcut = MitsuamiShortcut { key: 0, ch: ',' as u32, primary: true, shift: false, alt: false };
    let entries = [menu_entry(2, 0, "SourceGit", 0), settings, menu_entry(3, 0, "", 0)];
    assert!(unsafe { mitsuami_set_menu_bar(entries.as_ptr(), entries.len(), menu_bar_chosen, std::ptr::null_mut()) });
    app.settle().await;
    let item = app.services().menu_item(&["SourceGit", "Settings…"]).expect("the item");
    assert_eq!(item.role, MenuRole::Settings);
    assert_eq!(item.shortcut, Some(Shortcut::primary(',')));
    assert!(app.services().choose_menu_item(&["SourceGit", "Settings…"]));
    app.settle().await;
    assert_eq!(MENU_BAR_CHOSEN.load(Ordering::SeqCst), 7);

    // A bar holds menus, not items.
    let loose = [menu_entry(0, 1, "Loose", 0)];
    assert!(!unsafe { mitsuami_set_menu_bar(loose.as_ptr(), loose.len(), menu_bar_chosen, std::ptr::null_mut()) });
}

/// A window's own menus, as SourceGit's launcher has them where each
/// window shows its menus: they're that window's, not the app's.
#[mitsuami_test::test]
async fn a_window_takes_menus_of_its_own(app: TestApp) {
    attach(app.ui());
    app.mount(|| Adopt(create(MitsuamiKind::Text)));
    let entries = [menu_entry(2, 0, "Repository", 0), menu_entry(0, 9, "Fetch", 0), menu_entry(3, 0, "", 0)];
    let window = app.window().raw() as u32;
    assert!(unsafe {
        mitsuami_set_window_menu_bar(window, entries.as_ptr(), entries.len(), menu_bar_chosen, window as *mut c_void)
    });
    app.settle().await;
    let own = app.services().window_menu(app.window()).expect("the window's menus");
    assert_eq!(own.menus[0].title, "Repository");
}

#[mitsuami_test::test]
async fn sliders_and_number_fields_report_the_number(app: TestApp) {
    attach(app.ui());
    let column = create(MitsuamiKind::Container);
    let slider = create(MitsuamiKind::Slider);
    set_text(slider, MitsuamiTextProp::Label, "Subject guide length");
    assert!(mitsuami_set_range(slider, 50.0, 200.0, 10.0));
    assert!(mitsuami_set_number(slider, MitsuamiNumberProp::Number as u32, 70.0));
    let number = create(MitsuamiKind::NumberInput);
    set_text(number, MitsuamiTextProp::Label, "Tab width");
    assert!(mitsuami_set_range(number, 1.0, 16.0, 0.0));
    assert!(mitsuami_set_number(number, MitsuamiNumberProp::Number as u32, 4.0));
    assert!(mitsuami_on_event(number, record, std::ptr::null_mut()));
    assert!(mitsuami_append_child(column, slider));
    assert!(mitsuami_append_child(column, number));
    app.mount(|| Adopt(column));
    app.settle().await;
    let props = app.get_by_label("Subject guide length").native_state().props;
    assert!(props.contains(&Prop::Number(70.0)));
    assert!(props.contains(&Prop::Range { min: 50.0, max: 200.0 }));
    assert!(app.get_by_label("Tab width").native_state().props.contains(&Prop::Number(4.0)));

    heard();
    app.get_by_label("Tab width").increment().await;
    assert_eq!(heard(), ["changed 5"]);
    assert!(!mitsuami_set_range(number, 3.0, 1.0, 0.0));
}

#[mitsuami_test::test]
async fn color_wells_report_the_colour_picked(app: TestApp) {
    attach(app.ui());
    let well = create(MitsuamiKind::ColorWell);
    set_text(well, MitsuamiTextProp::Label, "Workspace colour");
    assert!(mitsuami_set_color(well, MitsuamiColorProp::ColorValue as u32, 9, 0, 120, 215, 255));
    assert!(mitsuami_on_event(well, record, std::ptr::null_mut()));
    app.mount(|| Adopt(well));
    app.settle().await;
    let picked = app.get_by_role(Role::ColorWell, "Workspace colour");
    assert!(picked.native_state().props.contains(&Prop::ColorValue(Color::rgb(0, 120, 215))));

    heard();
    picked.set_color(Color::rgb(255, 140, 0)).await;
    assert_eq!(heard(), ["changed #ff8c00"]);
    // A well's colour is fixed: no semantic colour.
    assert!(!mitsuami_set_color(well, MitsuamiColorProp::ColorValue as u32, 2, 0, 0, 0, 0));
}

#[mitsuami_test::test]
async fn file_icons_show_their_files_icon(app: TestApp) {
    attach(app.ui());
    let icon = create(MitsuamiKind::FileIcon);
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    set_text(icon, MitsuamiTextProp::File, file.to_str().unwrap());
    set_text(icon, MitsuamiTextProp::TestId, "icon");
    assert!(mitsuami_set_number(icon, MitsuamiNumberProp::IconSize as u32, 24.0));
    assert!(mitsuami_set_align_self(icon, 1));
    app.mount(|| Adopt(icon));
    app.settle().await;
    let shown = app.get_by_test_id("icon");
    assert!(shown.native_state().props.contains(&Prop::File(file)));
    // A square of the size given, on every platform.
    assert_eq!((shown.frame().width(), shown.frame().height()), (24.0, 24.0));

    // By name: a file that isn't there.
    set_text(icon, MitsuamiTextProp::File, "report.pdf");
    assert!(mitsuami_set_enum(icon, MitsuamiEnumProp::FileLookup as u32, 1));
    app.settle().await;
    let props = app.get_by_test_id("icon").native_state().props;
    assert!(props.contains(&Prop::FileLookup(FileLookup::FileName)), "{props:?}");
    assert!(!mitsuami_set_enum(icon, MitsuamiEnumProp::FileLookup as u32, 3));
}

#[mitsuami_test::test]
async fn containers_report_the_pointer_over_them(app: TestApp) {
    attach(app.ui());
    heard();
    let row = create(MitsuamiKind::Container);
    let text = create(MitsuamiKind::Text);
    set_text(text, MitsuamiTextProp::Text, "main");
    assert!(mitsuami_append_child(row, text));
    assert!(mitsuami_set_bool(row, MitsuamiBoolProp::Hover as u32, true));
    assert!(mitsuami_on_event(row, record, std::ptr::null_mut()));
    app.mount(|| Adopt(row));

    app.get_by_text("main").hover().await;
    assert_eq!(heard(), ["pointer over true"]);
    app.move_pointer_away().await;
    assert_eq!(heard(), ["pointer over false"]);
}

fn no_str() -> MitsuamiStr {
    MitsuamiStr { ptr: std::ptr::null(), len: 0 }
}

fn sidebar_item(title: &'static str, menu: &[MitsuamiMenuEntry]) -> MitsuamiSidebarItem {
    MitsuamiSidebarItem {
        title: str(title),
        icon: no_str(),
        subtitle: no_str(),
        menu: menu.as_ptr(),
        menu_count: menu.len(),
    }
}

/// A settings window's sidebar, made as a C app makes one: General on its
/// own, then a Network section, whose Wi-Fi has a context menu.
fn settings_sidebar(window: u32, wifi_menu: &[MitsuamiMenuEntry]) -> u32 {
    let sidebar = create(MitsuamiKind::Sidebar);
    assert!(mitsuami_append_child(window, sidebar));
    let general = [sidebar_item("General", &[])];
    let network = [sidebar_item("Wi-Fi", wifi_menu), sidebar_item("Bluetooth", &[])];
    let sections = [
        MitsuamiSidebarSection { title: no_str(), items: general.as_ptr(), count: 1 },
        MitsuamiSidebarSection { title: str("Network"), items: network.as_ptr(), count: 2 },
    ];
    assert!(unsafe { mitsuami_sidebar_set_sections(sidebar, sections.as_ptr(), sections.len()) });
    assert!(mitsuami_set_index(sidebar, MitsuamiIndexProp::SelectedIndex as u32, 0));
    assert!(mitsuami_on_event(sidebar, record, std::ptr::null_mut()));
    sidebar
}

#[mitsuami_test::test]
async fn a_sidebar_reports_the_item_the_user_picks(app: TestApp) {
    attach(app.ui());
    heard();
    let page = create(MitsuamiKind::Text);
    set_text(page, MitsuamiTextProp::Text, "Settings");
    app.mount(move || Adopt(page));
    let sidebar = settings_sidebar(app.window().raw() as u32, &[]);
    app.expect(by_role(Role::ListItem, "Bluetooth")).to_be_visible().await;
    assert!(app.ui().props(NodeId::from_raw(u64::from(sidebar))).contains(&Prop::SelectedIndex(Some(0))));

    app.get_by_role(Role::ListItem, "Bluetooth").select().await;
    assert_eq!(heard(), ["chose 2"]);

    // The caller's pick isn't reported back.
    assert!(mitsuami_set_index(sidebar, MitsuamiIndexProp::SelectedIndex as u32, 1));
    app.settle().await;
    assert_eq!(heard(), Vec::<String>::new());
    let tree = app.a11y_tree();
    let selected = tree.walk().into_iter().find(|n| n.role == Role::ListItem && n.selected == Some(true));
    assert_eq!(selected.and_then(|n| n.name.clone()).as_deref(), Some("Wi-Fi"));
}

#[mitsuami_test::test]
async fn a_sidebar_s_items_have_menus_and_activate(app: TestApp) {
    attach(app.ui());
    heard();
    let page = create(MitsuamiKind::Text);
    set_text(page, MitsuamiTextProp::Text, "Settings");
    app.mount(move || Adopt(page));
    let menu = [menu_entry(0, 7, "Forget", 0)];
    settings_sidebar(app.window().raw() as u32, &menu);
    app.expect(by_role(Role::ListItem, "Wi-Fi")).to_be_visible().await;

    app.get_by_role(Role::ListItem, "Wi-Fi").choose_menu_item(&["Forget"]).await;
    assert_eq!(heard(), ["menu 7"]);
    app.get_by_role(Role::ListItem, "Bluetooth").double_click().await;
    assert_eq!(heard(), ["chose 2", "activated 2"]);
}

/// Shown or hidden by the app, and by the user, which is reported.
#[mitsuami_test::test(headless)]
async fn a_sidebar_is_shown_and_hidden(app: TestApp) {
    attach(app.ui());
    heard();
    let page = create(MitsuamiKind::Text);
    set_text(page, MitsuamiTextProp::Text, "Settings");
    app.mount(move || Adopt(page));
    let sidebar = settings_sidebar(app.window().raw() as u32, &[]);
    let id = NodeId::from_raw(u64::from(sidebar));

    assert!(mitsuami_set_bool(sidebar, MitsuamiBoolProp::SidebarShown as u32, false));
    app.settle().await;
    assert!(app.ui().native_state(id).unwrap().props.contains(&Prop::SidebarShown(false)));
    assert_eq!(heard(), Vec::<String>::new());

    app.headless().set_sidebar_shown(id, true);
    app.settle().await;
    assert_eq!(heard(), ["sidebar shown true"]);
}

/// Sections set again replace the items; a node that isn't a sidebar
/// refuses them.
#[mitsuami_test::test]
async fn a_sidebar_s_sections_are_set_again(app: TestApp) {
    attach(app.ui());
    let page = create(MitsuamiKind::Text);
    set_text(page, MitsuamiTextProp::Text, "Machines");
    app.mount(move || Adopt(page));
    let sidebar = settings_sidebar(app.window().raw() as u32, &[]);
    app.expect(by_role(Role::ListItem, "Wi-Fi")).to_be_visible().await;

    let mut item = sidebar_item("Alpha", &[]);
    item.subtitle = str("Stopped");
    let items = [item];
    let sections = [MitsuamiSidebarSection { title: str("Machines"), items: items.as_ptr(), count: 1 }];
    assert!(unsafe { mitsuami_sidebar_set_sections(sidebar, sections.as_ptr(), 1) });
    app.expect(by_role(Role::ListItem, "Alpha")).to_be_visible().await;
    app.expect(by_role(Role::ListItem, "Wi-Fi")).not_to_exist().await;

    assert!(!unsafe { mitsuami_sidebar_set_sections(page, sections.as_ptr(), 1) });
    assert!(last_error().contains("isn't a sidebar"), "{}", last_error());
}

/// A form's grid: labels as wide as the widest, fields sharing the rest
/// (`1fr`), with a column gap wider than the row gap.
#[mitsuami_test::test]
async fn grids_share_free_space_by_fractions_with_their_own_gaps(app: TestApp) {
    attach(app.ui());
    let grid = create(MitsuamiKind::Container);
    let fr = MitsuamiLength { unit: 7, value: 1.0 };
    let content = MitsuamiLength { unit: 6, value: 0.0 };
    let columns = [MitsuamiTrack { min: content, max: content }, MitsuamiTrack { min: fr, max: fr }];
    assert!(unsafe { mitsuami_set_grid_columns(grid, columns.as_ptr(), 2) });
    assert!(mitsuami_set_gaps(grid, px(4.0), px(20.0)));
    assert!(mitsuami_set_size(grid, px(400.0), auto()));
    for (label, field) in [("Name", "Name field"), ("Repository URL", "URL field")] {
        let text = create(MitsuamiKind::Text);
        set_text(text, MitsuamiTextProp::Text, label);
        let input = create(MitsuamiKind::TextInput);
        set_text(input, MitsuamiTextProp::A11yLabel, field);
        assert!(mitsuami_append_child(grid, text));
        assert!(mitsuami_append_child(grid, input));
    }
    app.mount(move || Adopt(grid));
    app.expect(by_text("Repository URL")).to_be_visible().await;

    let label = app.get_by_text("Repository URL").frame();
    let (name, url) =
        (app.get_by_role(Role::TextField, "Name field").frame(), app.get_by_role(Role::TextField, "URL field").frame());
    assert_eq!(url.x(), label.max_x() + 20.0, "{label:?} {url:?}");
    assert_eq!(url.max_x(), 400.0, "{url:?}");
    assert_eq!(url.y(), name.max_y() + 4.0, "{name:?} {url:?}");
}

/// A mixed checkbox: the app sets it and clears it once the user clicks.
#[mitsuami_test::test]
async fn checkboxes_show_the_mixed_state(app: TestApp) {
    attach(app.ui());
    heard();
    let all = create(MitsuamiKind::Checkbox);
    set_text(all, MitsuamiTextProp::Label, "All fruit");
    assert!(mitsuami_set_bool(all, MitsuamiBoolProp::Mixed as u32, true));
    assert!(mitsuami_on_event(all, record, std::ptr::null_mut()));
    app.mount(move || Adopt(all));
    app.expect(by_role(Role::Checkbox, "All fruit")).to_be_visible().await;
    let id = NodeId::from_raw(u64::from(all));
    assert!(app.ui().native_state(id).unwrap().props.contains(&Prop::Mixed(true)));

    app.get_by_role(Role::Checkbox, "All fruit").click().await;
    assert_eq!(heard().len(), 1);
    assert!(mitsuami_set_bool(all, MitsuamiBoolProp::Mixed as u32, false));
    app.settle().await;
    assert!(!app.ui().props(id).contains(&Prop::Mixed(true)));
}

/// A number field that wraps round, from its maximum to its minimum.
#[mitsuami_test::test]
async fn number_fields_wrap_round_when_asked(app: TestApp) {
    attach(app.ui());
    let field = create(MitsuamiKind::NumberInput);
    set_text(field, MitsuamiTextProp::Label, "Hour");
    assert!(mitsuami_set_range(field, 0.0, 23.0, 1.0));
    assert!(mitsuami_set_number(field, MitsuamiNumberProp::Number as u32, 23.0));
    assert!(mitsuami_set_bool(field, MitsuamiBoolProp::WrapAround as u32, true));
    app.mount(move || Adopt(field));
    app.expect(by_role(Role::SpinButton, "Hour")).to_be_visible().await;
    let id = NodeId::from_raw(u64::from(field));
    assert!(app.ui().native_state(id).unwrap().props.contains(&Prop::WrapAround(true)));
}

/// A paragraph's italics, cut-off, alignment and direction: the alignment
/// follows the direction, so right to left its start is the right.
#[mitsuami_test::test]
async fn texts_take_italics_truncation_alignment_and_direction(app: TestApp) {
    attach(app.ui());
    let text = create(MitsuamiKind::Text);
    set_text(text, MitsuamiTextProp::Text, "A paragraph long enough to wrap onto a second line and be cut off there");
    assert!(mitsuami_set_number(text, MitsuamiNumberProp::MaxLines as u32, 1.0));
    assert!(mitsuami_set_bool(text, MitsuamiBoolProp::Italic as u32, true));
    assert!(mitsuami_set_enum(text, MitsuamiEnumProp::Truncation as u32, 1));
    assert!(mitsuami_set_enum(text, MitsuamiEnumProp::TextAlign as u32, 0));
    assert!(mitsuami_set_enum(text, MitsuamiEnumProp::Direction as u32, 2));
    assert!(mitsuami_set_size(text, px(200.0), auto()));
    app.mount(move || Adopt(text));
    app.settle().await;

    let props = app.ui().native_state(NodeId::from_raw(u64::from(text))).unwrap().props;
    assert!(props.contains(&Prop::Italic(true)), "{props:?}");
    assert!(props.contains(&Prop::Truncation(mitsuami::core::Truncation::Middle)), "{props:?}");
    assert!(props.contains(&Prop::TextAlign(mitsuami::core::HorizontalAlign::Right)), "{props:?}");
    assert!(props.contains(&Prop::LayoutDirection(mitsuami::core::LayoutDirection::RightToLeft)), "{props:?}");
    assert!(!mitsuami_set_enum(text, MitsuamiEnumProp::Direction as u32, 3));
}

/// A field for an email address says so, for the platform's keyboard and
/// autofill.
#[mitsuami_test::test]
async fn text_fields_say_what_they_are_for(app: TestApp) {
    attach(app.ui());
    let field = create(MitsuamiKind::TextInput);
    set_text(field, MitsuamiTextProp::A11yLabel, "Email");
    assert!(mitsuami_set_enum(field, MitsuamiEnumProp::InputPurpose as u32, 1));
    app.mount(move || Adopt(field));
    app.expect(by_role(Role::TextField, "Email")).to_be_visible().await;
    let props = app.ui().native_state(NodeId::from_raw(u64::from(field))).unwrap().props;
    assert!(props.contains(&Prop::InputPurpose(mitsuami::core::InputPurpose::Email)), "{props:?}");
    assert!(!mitsuami_set_enum(field, MitsuamiEnumProp::InputPurpose as u32, 4));
}

thread_local! {
    static TICKS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

extern "C" fn tick(_user: *mut c_void) {
    TICKS.with(|t| t.set(t.get() + 1));
}

fn ticks() -> u32 {
    TICKS.with(|t| t.replace(0))
}

/// Timers call back on the UI thread's clock: once, or every interval
/// until they're cancelled.
#[mitsuami_test::test]
async fn timers_call_back_once_or_until_cancelled(app: TestApp) {
    attach(app.ui());
    ticks();
    let once = mitsuami_set_timer(100, false, tick, std::ptr::null_mut());
    let every = mitsuami_set_timer(250, true, tick, std::ptr::null_mut());
    assert!(once != 0 && every != 0 && once != every);

    app.advance(std::time::Duration::from_millis(99)).await;
    assert_eq!(ticks(), 0);
    app.advance(std::time::Duration::from_millis(1)).await;
    assert_eq!(ticks(), 1);
    // Fired, so there's nothing to cancel.
    assert!(!mitsuami_cancel_timer(once));
    for _ in 0..3 {
        app.advance(std::time::Duration::from_millis(250)).await;
    }
    assert_eq!(ticks(), 3);
    assert!(mitsuami_cancel_timer(every));
    app.advance(std::time::Duration::from_millis(1000)).await;
    assert_eq!(ticks(), 0);
    assert!(!mitsuami_cancel_timer(every));
}

/// A text area's height in lines.
#[mitsuami_test::test]
async fn text_areas_are_as_tall_as_their_lines(app: TestApp) {
    attach(app.ui());
    let area = create(MitsuamiKind::TextArea);
    set_text(area, MitsuamiTextProp::A11yLabel, "Message");
    assert!(mitsuami_set_number(area, MitsuamiNumberProp::Lines as u32, 5.0));
    assert!(!mitsuami_set_number(area, MitsuamiNumberProp::Lines as u32, 0.0));
    app.mount(move || Adopt(area));
    app.expect(by_role(Role::TextArea, "Message")).to_be_visible().await;
    assert!(app.ui().native_state(NodeId::from_raw(u64::from(area))).unwrap().props.contains(&Prop::Lines(5)));
}

/// A bar's progress, known or not, and a spinner stopped and started.
#[mitsuami_test::test]
async fn progress_bars_and_spinners_show_their_state(app: TestApp) {
    attach(app.ui());
    let bar = create(MitsuamiKind::Progress);
    set_text(bar, MitsuamiTextProp::Label, "Download");
    assert!(mitsuami_set_number(bar, MitsuamiNumberProp::Progress as u32, 0.25));
    let spinner = create(MitsuamiKind::Spinner);
    set_text(spinner, MitsuamiTextProp::Label, "Loading");
    assert!(mitsuami_set_bool(spinner, MitsuamiBoolProp::Running as u32, false));
    let column = create(MitsuamiKind::Container);
    assert!(mitsuami_append_child(column, bar));
    assert!(mitsuami_append_child(column, spinner));
    app.mount(move || Adopt(column));
    app.settle().await;
    let (bar_id, spinner_id) = (NodeId::from_raw(u64::from(bar)), NodeId::from_raw(u64::from(spinner)));
    assert!(app.ui().native_state(bar_id).unwrap().props.contains(&Prop::Progress(Some(0.25))));
    assert!(app.ui().native_state(spinner_id).unwrap().props.contains(&Prop::Running(false)));

    assert!(mitsuami_set_number(bar, MitsuamiNumberProp::Progress as u32, f64::NAN));
    assert!(mitsuami_set_bool(spinner, MitsuamiBoolProp::Running as u32, true));
    app.settle().await;
    assert!(app.ui().native_state(bar_id).unwrap().props.contains(&Prop::Progress(None)));
    assert!(app.ui().native_state(spinner_id).unwrap().props.contains(&Prop::Running(true)));
    assert!(mitsuami_set_number(bar, MitsuamiNumberProp::Progress as u32, 3.0));
    app.settle().await;
    assert!(app.ui().props(bar_id).contains(&Prop::Progress(Some(1.0))));
}

/// A scroll view without scroll bars still scrolls, and reports where to.
#[mitsuami_test::test]
async fn scroll_views_report_their_offset_with_or_without_bars(app: TestApp) {
    attach(app.ui());
    heard();
    let mut content = 0;
    let scroll = unsafe { mitsuami_create_scroll_view(0, &mut content) };
    for i in 0..40 {
        let line = create(MitsuamiKind::Text);
        set_text(line, MitsuamiTextProp::Text, &format!("Row {i}"));
        assert!(mitsuami_append_child(content, line));
    }
    assert!(mitsuami_set_bool(scroll, MitsuamiBoolProp::ScrollBars as u32, false));
    assert!(mitsuami_set_size(scroll, px(200.0), px(120.0)));
    assert!(mitsuami_on_event(scroll, record, std::ptr::null_mut()));
    app.mount(move || Adopt(scroll));
    app.settle().await;
    let id = NodeId::from_raw(u64::from(scroll));
    assert!(app.ui().native_state(id).unwrap().props.contains(&Prop::ScrollBars(false)));

    assert!(mitsuami_scroll_to(scroll, 0.0, 50.0));
    app.settle().await;
    assert!(heard().contains(&"scrolled to 50".to_string()));
}

/// Tabs with an icon each, where the platform's tabs show one.
#[mitsuami_test::test]
async fn tabs_take_an_icon_each(app: TestApp) {
    attach(app.ui());
    let tabs = create(MitsuamiKind::Tabs);
    let titles = strs(&["General", "Advanced"]);
    let icons = strs(&["emblem-system-symbolic", ""]);
    assert!(unsafe { mitsuami_set_strings(tabs, MitsuamiStringsProp::TabTitles as u32, titles.as_ptr(), 2) });
    assert!(unsafe { mitsuami_set_strings(tabs, MitsuamiStringsProp::TabIcons as u32, icons.as_ptr(), 2) });
    for text in ["Name", "Logging"] {
        let page = create(MitsuamiKind::Container);
        let label = create(MitsuamiKind::Text);
        set_text(label, MitsuamiTextProp::Text, text);
        assert!(mitsuami_append_child(page, label));
        assert!(mitsuami_append_child(tabs, page));
    }
    assert!(mitsuami_set_size(tabs, px(400.0), px(200.0)));
    app.mount(move || Adopt(tabs));
    app.expect(by_text("Name")).to_be_visible().await;
    let want = Prop::TabIcons(vec!["emblem-system-symbolic".to_string(), String::new()]);
    assert!(app.ui().native_state(NodeId::from_raw(u64::from(tabs))).unwrap().props.contains(&want));
}

/// A row that's renamed in place reports a double-click; a text area's
/// insets are the platform's.
#[mitsuami_test::test]
async fn containers_report_double_clicks(app: TestApp) {
    attach(app.ui());
    heard();
    let row = create(MitsuamiKind::Container);
    let name = create(MitsuamiKind::Text);
    set_text(name, MitsuamiTextProp::Text, "Windows 98");
    assert!(mitsuami_append_child(row, name));
    assert!(mitsuami_set_bool(row, MitsuamiBoolProp::DoubleClick as u32, true));
    assert!(mitsuami_on_event(row, record, std::ptr::null_mut()));
    set_text(row, MitsuamiTextProp::TestId, "row");
    app.mount(move || Adopt(row));
    app.get(by_test_id("row")).double_click().await;
    assert_eq!(heard(), ["double-click"]);

    let mut insets = [0f32; 4];
    assert!(unsafe { mitsuami_text_area_insets(insets.as_mut_ptr()) });
    let want = app.ui().metrics().text_area_insets;
    assert_eq!(insets, [want.top, want.right, want.bottom, want.left]);
}

/// A group: the platform's box under its heading, its children inside.
#[mitsuami_test::test]
async fn groups_box_their_children_under_a_heading(app: TestApp) {
    attach(app.ui());
    let group = create(MitsuamiKind::Group);
    set_text(group, MitsuamiTextProp::Title, "CD drive");
    for text in ["Total Annihilation (1997)", "In the drive"] {
        let line = create(MitsuamiKind::Text);
        set_text(line, MitsuamiTextProp::Text, text);
        assert!(mitsuami_append_child(group, line));
    }
    app.mount(move || Adopt(group));
    app.expect(by_text("In the drive")).to_be_visible().await;
    let id = NodeId::from_raw(u64::from(group));
    assert!(app.ui().native_state(id).unwrap().props.contains(&Prop::Title("CD drive".into())));
    // A column, inside the box's insets.
    let (first, second) =
        (app.get_by_text("Total Annihilation (1997)").frame(), app.get_by_text("In the drive").frame());
    assert!(second.y() >= first.max_y(), "{first:?} {second:?}");
    let frame = app.ui().frame(id).unwrap();
    assert!(first.y() > frame.y() && first.x() > frame.x(), "{frame:?} {first:?}");
}

/// An image from a file, fitted to a frame of another shape; a file
/// icon's preview.
#[mitsuami_test::test]
async fn images_show_files_fitted_and_file_icons_previews(app: TestApp) {
    attach(app.ui());
    let image = create(MitsuamiKind::Image);
    set_text(image, MitsuamiTextProp::Label, "A PNG file");
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../mitsuami/tests/assets/blue-red-20x10.png");
    assert!(unsafe { mitsuami_set_image_file(image, str(path)) });
    assert!(mitsuami_set_enum(image, MitsuamiEnumProp::ImageFit as u32, 1));
    assert!(!mitsuami_set_enum(image, MitsuamiEnumProp::ImageFit as u32, 2));
    assert!(mitsuami_set_size(image, px(240.0), px(80.0)));
    let icon = create(MitsuamiKind::FileIcon);
    set_text(icon, MitsuamiTextProp::File, path);
    assert!(mitsuami_set_bool(icon, MitsuamiBoolProp::Thumbnail as u32, true));
    let column = create(MitsuamiKind::Container);
    assert!(mitsuami_append_child(column, image));
    assert!(mitsuami_append_child(column, icon));
    app.mount(move || Adopt(column));
    app.settle().await;
    let props = app.ui().props(NodeId::from_raw(u64::from(image)));
    assert!(props.contains(&Prop::Image(ImageSource::File(path.into()))), "{props:?}");
    assert!(props.contains(&Prop::ImageFit(mitsuami::core::ImageFit::Stretch)), "{props:?}");
    assert!(app.ui().props(NodeId::from_raw(u64::from(icon))).contains(&Prop::Thumbnail(true)));
}

thread_local! {
    static OUTCOMES: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn launched(_user: *mut c_void, outcome: u32, _message: *const u8, _len: usize) {
    OUTCOMES.with(|o| o.borrow_mut().push(outcome));
}

/// A launch reports how it went; an open dialog offers kinds of file.
#[mitsuami_test::test]
async fn launches_report_back_and_open_dialogs_filter(app: TestApp) {
    attach(app.ui());
    heard();
    let window = app.window().raw() as u32;
    assert!(unsafe {
        mitsuami_launch_then(window, str("/tmp/Mystery.unknown"), false, launched, std::ptr::null_mut())
    });
    assert!(unsafe { mitsuami_launch_then(window, str("https://example.com"), true, launched, std::ptr::null_mut()) });
    app.settle().await;
    app.services().take_launch().expect("the file").respond(Err(mitsuami::core::services::ServiceError::Unavailable));
    app.services().take_launch().expect("the link").respond(Ok(()));
    app.settle().await;
    assert_eq!(OUTCOMES.with(|o| o.take()), [2, 0]);

    let extensions = strs(&["iso", "cue"]);
    let filters = [
        MitsuamiFileFilter { name: str("Disc images"), extensions: extensions.as_ptr(), count: 2 },
        MitsuamiFileFilter { name: str("All files"), extensions: std::ptr::null(), count: 0 },
    ];
    assert!(unsafe {
        mitsuami_open_file_filtered(
            window,
            str("Add disc images"),
            false,
            true,
            str(""),
            filters.as_ptr(),
            2,
            open_answer,
            std::ptr::null_mut(),
        )
    });
    app.settle().await;
    let open = app.services().take_open_file().expect("an open dialog");
    assert_eq!(open.request.filters.len(), 2);
    assert_eq!(open.request.filters[0].name, "Disc images");
    assert_eq!(open.request.filters[0].extensions, ["iso", "cue"]);
    assert!(open.request.filters[1].extensions.is_empty() && open.request.multiple);
    open.respond(Some(vec!["/tmp/a.iso".into()]));
    app.settle().await;
    assert_eq!(heard(), ["paths /tmp/a.iso"]);
}

/// A form focuses the field left empty, and a rename selects the name
/// without its extension; trashing reports back.
#[mitsuami_test::test]
async fn fields_take_focus_and_selections_and_files_go_to_the_trash(app: TestApp) {
    attach(app.ui());
    let column = create(MitsuamiKind::Container);
    let (name, file) = (create(MitsuamiKind::TextInput), create(MitsuamiKind::TextInput));
    set_text(name, MitsuamiTextProp::A11yLabel, "Name");
    set_text(file, MitsuamiTextProp::A11yLabel, "File name");
    set_text(file, MitsuamiTextProp::Value, "🌅 Sunrise.jpeg");
    assert!(mitsuami_append_child(column, name));
    assert!(mitsuami_append_child(column, file));
    app.mount(move || Adopt(column));
    app.expect(by_role(Role::TextField, "Name")).to_be_visible().await;

    assert!(mitsuami_focus(name));
    app.expect(by_role(Role::TextField, "Name")).to_be_focused().await;
    // The emoji is one character, as people see it.
    assert!(mitsuami_select_text(file, 0, 9));
    app.expect(by_role(Role::TextField, "File name")).to_be_focused().await;
    assert_eq!(app.get_by_role(Role::TextField, "File name").text_selection(), Some(0..9));
    assert!(!mitsuami_select_text(file, 3, 1));

    let paths = strs(&["/tmp/Draft.md"]);
    assert!(unsafe { mitsuami_trash(app.window().raw() as u32, paths.as_ptr(), 1, launched, std::ptr::null_mut()) });
    app.settle().await;
    let trash = app.services().take_trash().expect("a request to trash");
    assert_eq!(trash.request, [std::path::PathBuf::from("/tmp/Draft.md")]);
    trash.respond(Err(mitsuami::core::services::ServiceError::Cancelled));
    app.settle().await;
    assert_eq!(OUTCOMES.with(|o| o.take()), [1]);
}

extern "C" fn plain_row(_user: *mut c_void, _list: u32, key: *const u8, len: usize) -> u32 {
    let key = unsafe { std::str::from_utf8(std::slice::from_raw_parts(key, len)).unwrap() };
    let text = mitsuami_create(MitsuamiKind::Text as u32);
    set_text(text, MitsuamiTextProp::Text, key);
    text
}

extern "C" fn no_release(_user: *mut c_void, _list: u32, _row: u32) {}
extern "C" fn no_selection(_user: *mut c_void, _list: u32) {}
extern "C" fn no_activation(_user: *mut c_void, _list: u32, _key: *const u8, _len: usize) {}
extern "C" fn no_moves(_: *mut c_void, _: u32, _: *const MitsuamiStr, _: usize, _: u32, _: *const u8, _: usize) {}

/// Rows that drag their files out of the app; a row without one doesn't.
#[mitsuami_test::test]
async fn lists_rows_drag_their_files_out(app: TestApp) {
    attach(app.ui());
    let list = mitsuami_create_list(MitsuamiListCallbacks {
        build_row: plain_row,
        release_row: no_release,
        selection_changed: no_selection,
        activated: no_activation,
        user: std::ptr::null_mut(),
        moves: 0,
        moved: no_moves,
        still: 0,
    });
    assert!(mitsuami_set_size(list, px(300.0), px(150.0)));
    let keys = strs(&["Report.txt", "Notes (no file)"]);
    assert!(unsafe { mitsuami_list_set_keys(list, keys.as_ptr(), 2) });
    let (file_keys, paths) = (strs(&["Report.txt"]), strs(&["/tmp/drag/Report.txt"]));
    assert!(unsafe { mitsuami_list_set_row_files(list, file_keys.as_ptr(), paths.as_ptr(), 1) });
    app.mount(move || Adopt(list));
    app.expect(by_text("Notes (no file)")).to_be_visible().await;

    let props = app.ui().native_state(NodeId::from_raw(u64::from(list))).unwrap().props;
    let files = props.iter().find_map(|p| match p {
        Prop::RowFiles(files) => Some(files.clone()),
        _ => None,
    });
    let files = files.expect("the rows' files");
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].1, std::path::PathBuf::from("/tmp/drag/Report.txt"));
    let text = create(MitsuamiKind::Text);
    assert!(!unsafe { mitsuami_list_set_row_files(text, file_keys.as_ptr(), paths.as_ptr(), 1) });
}

/// A toolbar item in the window's bar: its content is laid out, and it
/// goes when it's destroyed.
#[mitsuami_test::test]
async fn toolbar_items_go_in_the_windows_bar(app: TestApp) {
    attach(app.ui());
    heard();
    let content = create(MitsuamiKind::Text);
    set_text(content, MitsuamiTextProp::Text, "No machines yet.");
    app.mount(move || Adopt(content));
    let item = create(MitsuamiKind::ToolbarItem);
    let button = create(MitsuamiKind::Button);
    set_text(button, MitsuamiTextProp::Label, "New machine");
    assert!(mitsuami_on_event(button, record, std::ptr::null_mut()));
    assert!(mitsuami_append_child(item, button));
    assert!(mitsuami_append_child(app.window().raw() as u32, item));
    app.expect(by_role(Role::Button, "New machine")).to_be_visible().await;
    app.get_by_role(Role::Button, "New machine").click().await;
    assert_eq!(heard(), ["click"]);
    let kinds = |app: &TestApp| {
        let ui = app.ui();
        ui.native_children(app.window()).into_iter().filter(|c| ui.kind(*c) == Some(WidgetKind::ToolbarItem)).count()
    };
    assert_eq!(kinds(&app), 1);
    assert!(mitsuami_destroy(item));
    app.settle().await;
    assert_eq!(kinds(&app), 0);
    app.expect(by_role(Role::Button, "New machine")).not_to_exist().await;
}

/// A window the app maximizes, keeps from resizing or puts in full screen,
/// and the user's own changes reported back.
#[mitsuami_test::test(headless)]
async fn windows_maximize_and_report_the_users_changes(app: TestApp) {
    attach(app.ui());
    heard();
    let title = "Windows 98";
    let window = unsafe { mitsuami_create_window(title.as_ptr(), title.len(), 360.0, 260.0) };
    assert!(mitsuami_on_event(window, record, std::ptr::null_mut()));
    assert!(mitsuami_set_bool(window, MitsuamiBoolProp::Maximized as u32, true));
    assert!(mitsuami_set_bool(window, MitsuamiBoolProp::Resizable as u32, false));
    app.settle().await;
    let id = NodeId::from_raw(u64::from(window));
    let props = app.ui().native_state(id).unwrap().props;
    assert!(props.contains(&Prop::Maximized(true)) && props.contains(&Prop::Resizable(false)), "{props:?}");
    // The app's own change isn't reported back.
    assert_eq!(heard(), Vec::<String>::new());

    app.headless().set_maximized(id, false);
    app.headless().set_full_screen(id, true);
    app.settle().await;
    let heard = heard();
    assert!(heard.contains(&"maximized false".to_string()), "{heard:?}");
    assert!(heard.contains(&"full screen true".to_string()), "{heard:?}");
    assert!(mitsuami_destroy(window));
}

extern "C" fn sizes(user: *mut c_void, _node: u32, event: *const MitsuamiEvent) {
    let event = unsafe { &*event };
    if event.kind == MitsuamiEventKind::WindowResized as u32 {
        unsafe { *(user as *mut (f32, f32)) = (event.x, event.y) };
    }
}

/// A window's new size, as the user or the platform gives it.
#[mitsuami_test::test(headless)]
async fn windows_report_their_new_size(app: TestApp) {
    attach(app.ui());
    let title = "Resized";
    let window = unsafe { mitsuami_create_window(title.as_ptr(), title.len(), 360.0, 260.0) };
    let mut size = Box::new((0f32, 0f32));
    assert!(mitsuami_on_event(window, sizes, &mut *size as *mut (f32, f32) as *mut c_void));
    app.settle().await;
    app.headless().resize_window(NodeId::from_raw(u64::from(window)), Size::new(500.0, 400.0));
    app.settle().await;
    assert_eq!(*size, (500.0, 400.0));
    assert!(mitsuami_destroy(window));
}

/// A status line cut off at one line, first in the bar before a button.
#[mitsuami_test::test]
async fn a_toolbar_status_shows_first_in_the_bar(app: TestApp) {
    attach(app.ui());
    let content = create(MitsuamiKind::Text);
    set_text(content, MitsuamiTextProp::Text, "No machines yet.");
    app.mount(move || Adopt(content));
    settings_sidebar(app.window().raw() as u32, &[]);
    let status = create(MitsuamiKind::Text);
    set_text(status, MitsuamiTextProp::Text, "Ready");
    assert!(mitsuami_set_number(status, MitsuamiNumberProp::MaxLines as u32, 1.0));
    assert!(mitsuami_set_max_size(status, px(320.0), auto()));
    let button = create(MitsuamiKind::Button);
    set_text(button, MitsuamiTextProp::Label, "New machine");
    for child in [status, button] {
        let item = create(MitsuamiKind::ToolbarItem);
        assert!(mitsuami_append_child(item, child));
        assert!(mitsuami_append_child(app.window().raw() as u32, item));
    }
    app.expect(by_role(Role::Button, "New machine")).to_be_visible().await;
    let frame = app.ui().frame(NodeId::from_raw(u64::from(status))).unwrap();
    assert!(frame.width() > 0.0, "{frame:?}");
    app.expect(by_text("Ready")).to_be_visible().await;
}

thread_local! {
    static SIZES: RefCell<Vec<(f32, f32)>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn sized(_user: *mut c_void, _node: u32, width: f32, height: f32) {
    SIZES.with(|s| s.borrow_mut().push((width, height)));
}

/// A node's size, now and as it changes: a container query; a window's,
/// its content's.
#[mitsuami_test::test]
async fn sizes_are_observed_as_they_change(app: TestApp) {
    attach(app.ui());
    let panel = create(MitsuamiKind::Container);
    assert!(mitsuami_set_size(panel, px(300.0), px(100.0)));
    app.mount(move || Adopt(panel));
    app.settle().await;
    let observer = mitsuami_observe_size(panel, sized, std::ptr::null_mut());
    assert_ne!(observer, 0);
    assert_eq!(SIZES.with(|s| s.take()), [(300.0, 100.0)]);

    assert!(mitsuami_set_size(panel, px(480.0), px(100.0)));
    app.settle().await;
    assert_eq!(SIZES.with(|s| s.take()), [(480.0, 100.0)]);
    assert!(mitsuami_unobserve(observer));
    assert!(!mitsuami_unobserve(observer));
    assert!(mitsuami_set_size(panel, px(200.0), px(100.0)));
    app.settle().await;
    assert_eq!(SIZES.with(|s| s.take()), Vec::<(f32, f32)>::new());

    let window = mitsuami_observe_size(app.window().raw() as u32, sized, std::ptr::null_mut());
    let size = app.ui().window_size(app.window()).unwrap();
    assert_eq!(SIZES.with(|s| s.take()), [(size.width, size.height)]);
    assert!(mitsuami_unobserve(window));
    assert_eq!(mitsuami_observe_size(9_999_999, sized, std::ptr::null_mut()), 0);
}

const EN: &str =
    "files = { $count ->\n    [one] One file\n   *[other] { $count } files\n}\ngreeting = Hello, { $name }!\n";
const DE: &str =
    "files = { $count ->\n    [one] Eine Datei\n   *[other] { $count } Dateien\n}\ngreeting = Hallo, { $name }!\n";

thread_local! {
    static LANGUAGES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn language_changed(_user: *mut c_void, language: *const u8, len: usize) {
    let language = unsafe { std::str::from_utf8(std::slice::from_raw_parts(language, len)).unwrap() };
    LANGUAGES.with(|l| l.borrow_mut().push(language.to_string()));
}

fn tr(id: &str, args: &[MitsuamiArg]) -> String {
    let mut ptr = std::ptr::null();
    let len = unsafe { mitsuami_tr(str(id), args.as_ptr(), args.len(), &mut ptr) };
    unsafe { std::str::from_utf8(std::slice::from_raw_parts(ptr, len)).unwrap().to_string() }
}

/// Translations the app gives, a language it picks, messages with their
/// plural forms, and the language's changes reported.
#[mitsuami_test::test]
async fn messages_are_translated_into_the_apps_language(app: TestApp) {
    attach(app.ui());
    let locales = [
        MitsuamiLocale { language: str("en-US"), source: str(EN) },
        MitsuamiLocale { language: str("de"), source: str(DE) },
    ];
    assert!(unsafe { mitsuami_set_locales(locales.as_ptr(), 2, str("en-US")) });
    let observer = mitsuami_on_language_changed(language_changed, std::ptr::null_mut());
    assert_ne!(observer, 0);
    assert!(unsafe { mitsuami_set_language(str("en-US")) });
    app.settle().await;
    let count = |n: f64| MitsuamiArg { name: str("count"), kind: 1, text: no_str(), number: n };
    assert_eq!(tr("files", &[count(1.0)]), "One file");
    assert_eq!(tr("files", &[count(3.0)]), "\u{2068}3\u{2069} files");
    let name = MitsuamiArg { name: str("name"), kind: 0, text: str("Ada"), number: 0.0 };
    assert_eq!(tr("greeting", &[name]), "Hello, \u{2068}Ada\u{2069}!");

    assert!(unsafe { mitsuami_set_language(str("de")) });
    app.settle().await;
    assert_eq!(tr("files", &[count(1.0)]), "Eine Datei");
    let mut ptr = std::ptr::null();
    let len = unsafe { mitsuami_language(&mut ptr) };
    assert_eq!(unsafe { std::slice::from_raw_parts(ptr, len) }, b"de");
    assert_eq!(LANGUAGES.with(|l| l.take()).last().map(String::as_str), Some("de"));
    assert!(mitsuami_unobserve(observer));

    let bad = [MitsuamiLocale { language: str("not a tag!"), source: str(EN) }];
    assert!(!unsafe { mitsuami_set_locales(bad.as_ptr(), 1, str("")) });
    assert!(unsafe { mitsuami_set_language(str("")) });
}

/// As the C showcase's Toolbar page makes it: the status made empty, then
/// set, with its tooltip, the items added once the window has settled.
#[mitsuami_test::test]
async fn a_toolbar_status_set_after_its_made_shows_first(app: TestApp) {
    attach(app.ui());
    let content = create(MitsuamiKind::Text);
    set_text(content, MitsuamiTextProp::Text, "No machines yet.");
    app.mount(move || Adopt(content));
    settings_sidebar(app.window().raw() as u32, &[]);
    app.settle().await;
    let status = create(MitsuamiKind::Text);
    set_text(status, MitsuamiTextProp::Text, "");
    assert!(mitsuami_set_number(status, MitsuamiNumberProp::MaxLines as u32, 1.0));
    assert!(mitsuami_set_max_size(status, px(320.0), auto()));
    set_text(status, MitsuamiTextProp::Text, "Ready");
    set_text(status, MitsuamiTextProp::Tooltip, "Ready");
    let button = create(MitsuamiKind::Button);
    set_text(button, MitsuamiTextProp::Label, "New machine");
    for child in [status, button] {
        let item = create(MitsuamiKind::ToolbarItem);
        assert!(mitsuami_append_child(item, child));
        assert!(mitsuami_append_child(app.window().raw() as u32, item));
    }
    app.expect(by_role(Role::Button, "New machine")).to_be_visible().await;
    let frame = app.ui().frame(NodeId::from_raw(u64::from(status))).unwrap();
    assert!(frame.width() > 0.0, "{frame:?}");
    app.expect(by_text("Ready")).to_be_visible().await;
}

thread_local! {
    static SURFACE: std::cell::Cell<(u64, f32, f32)> = const { std::cell::Cell::new((0, 0.0, 0.0)) };
}

extern "C" fn surface_events(_user: *mut c_void, _node: u32, event: *const MitsuamiEvent) {
    let event = unsafe { &*event };
    if event.kind == MitsuamiEventKind::SurfaceReady as u32 {
        SURFACE.with(|s| s.set((event.index, 0.0, 0.0)));
    } else if event.kind == MitsuamiEventKind::SurfaceResized as u32 {
        SURFACE.with(|s| s.set((s.get().0, event.x, event.y)));
    }
}

/// A GPU surface hands out its handle once it's there, then its size in
/// pixels; the handle is read from any thread until it's let go. Headless
/// and the private displays Linux tests run on have no native surface, so
/// no raw handles; a native one has.
#[mitsuami_test::test]
async fn gpu_surfaces_hand_out_their_handle_and_size(app: TestApp) {
    attach(app.ui());
    let gpu = create(MitsuamiKind::GpuSurface);
    assert!(mitsuami_set_size(gpu, px(200.0), px(100.0)));
    assert!(mitsuami_on_event(gpu, surface_events, std::ptr::null_mut()));
    app.mount(move || Adopt(gpu));
    app.settle().await;
    let (handle, width, height) = SURFACE.with(|s| s.get());
    assert_ne!(handle, 0);
    assert!(width > 0.0 && height > 0.0, "{width}x{height}");

    // From another thread, as a render thread reads it.
    let size = std::thread::spawn(move || {
        let mut size = [0f32; 3];
        assert!(unsafe { mitsuami_surface_size(handle, size.as_mut_ptr()) });
        size
    })
    .join()
    .unwrap();
    assert_eq!((size[0], size[1]), (width, height));
    let mut handles = MitsuamiSurfaceHandles {
        platform: 0,
        display: std::ptr::null_mut(),
        window: std::ptr::null_mut(),
        window_id: 0,
    };
    let described = unsafe { mitsuami_surface_handles(handle, &mut handles) };
    assert_eq!(described, app.has_surface_handles());
    if described {
        assert!(handles.platform != 0 && (!handles.window.is_null() || handles.window_id != 0));
    }
    assert!(mitsuami_surface_release(handle));
    assert!(!mitsuami_surface_release(handle));
}

thread_local! {
    static NOTICED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn notification_clicked(_user: *mut c_void, id: *const u8, len: usize) {
    let id = unsafe { std::str::from_utf8(std::slice::from_raw_parts(id, len)).unwrap() };
    NOTICED.with(|n| n.borrow_mut().push(format!("clicked {id}")));
}

extern "C" fn reopened(
    _user: *mut c_void,
    args: *const MitsuamiStr,
    count: usize,
    files: *const MitsuamiStr,
    file_count: usize,
) {
    let read = |all: *const MitsuamiStr, n: usize| -> Vec<String> {
        (0..n)
            .map(|i| unsafe {
                let s = &*all.add(i);
                std::str::from_utf8(std::slice::from_raw_parts(s.ptr, s.len)).unwrap().to_string()
            })
            .collect()
    };
    NOTICED.with(|n| n.borrow_mut().push(format!("reopened {:?} {:?}", read(args, count), read(files, file_count))));
}

/// Notifications shown, replaced by id, clicked and withdrawn; a relaunch
/// of a single-instance app heard; a window's least size; quitting.
#[mitsuami_test::test(headless)]
async fn notifications_relaunches_least_sizes_and_quitting(app: TestApp) {
    attach(app.ui());
    let clicks = mitsuami_on_notification_activated(notification_clicked, std::ptr::null_mut());
    let reopens = mitsuami_on_reopen(reopened, std::ptr::null_mut());
    assert!(clicks != 0 && reopens != 0);
    for body in ["Downloading", "Done"] {
        assert!(unsafe { mitsuami_notify(str("build"), str("Build"), str(body), launched, std::ptr::null_mut()) });
    }
    assert!(unsafe { mitsuami_notify(str("other"), str("Other"), no_str(), launched, std::ptr::null_mut()) });
    app.settle().await;
    let shown = app.services().notifications();
    assert_eq!(shown.len(), 2, "{shown:?}");
    assert_eq!(shown[0].body.as_deref(), Some("Done"));
    assert_eq!(OUTCOMES.with(|o| o.take()), [0, 0, 0]);
    assert!(unsafe { mitsuami_withdraw_notification(str("other")) });
    assert!(app.services().click_notification("build"));
    app.settle().await;
    assert!(app.services().notifications().is_empty());

    app.reopen(mitsuami::core::services::Reopen::new(vec!["--new".into()], None, vec!["/tmp/a.txt".into()])).await;
    assert_eq!(NOTICED.with(|n| n.take()), ["clicked build", r#"reopened ["--new"] ["/tmp/a.txt"]"#]);
    assert!(mitsuami_unobserve(clicks) && mitsuami_unobserve(reopens));

    assert!(mitsuami_set_window_min_size(app.window().raw() as u32, 320.0, 240.0));
    assert!(!mitsuami_set_window_min_size(app.window().raw() as u32, -1.0, 240.0));
    app.settle().await;
    assert!(app.ui().props(app.window()).contains(&Prop::MinSize(Size::new(320.0, 240.0))));
    assert!(!app.ui().should_end());
    assert!(mitsuami_quit());
    assert!(app.ui().should_end());
}

thread_local! {
    static INPUTS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn surface_input(_user: *mut c_void, _node: u32, event: *const MitsuamiEvent) {
    let event = unsafe { &*event };
    if event.kind != MitsuamiEventKind::SurfaceInput as u32 {
        return;
    }
    let input = unsafe { &*event.surface_input };
    // An empty string may be a null pointer.
    let text = |s: MitsuamiStr| match s.len {
        0 => "",
        len => unsafe { std::str::from_utf8(std::slice::from_raw_parts(s.ptr, len)).unwrap() },
    };
    let heard = match input.kind {
        0 => format!("key {} {} {:?}", text(input.code), input.pressed, text(input.text)),
        6 => format!("button {} {} at {},{}", input.button, input.pressed, input.x, input.y),
        4 => return,
        kind => format!("input {kind}"),
    };
    INPUTS.with(|i| i.borrow_mut().push(heard));
}

/// A GPU surface that takes input reports the pointer's buttons and the
/// keys, and what they type; its cursor and caret are the app's.
#[mitsuami_test::test]
async fn gpu_surfaces_take_the_pointer_and_keys(app: TestApp) {
    attach(app.ui());
    let gpu = create(MitsuamiKind::GpuSurface);
    set_text(gpu, MitsuamiTextProp::A11yLabel, "Screen");
    set_text(gpu, MitsuamiTextProp::TestId, "screen");
    assert!(mitsuami_set_size(gpu, px(200.0), px(100.0)));
    assert!(mitsuami_set_bool(gpu, MitsuamiBoolProp::TakesInput as u32, true));
    assert!(mitsuami_set_bool(gpu, MitsuamiBoolProp::TextInput as u32, true));
    assert!(mitsuami_on_event(gpu, surface_input, std::ptr::null_mut()));
    app.mount(move || Adopt(gpu));
    app.settle().await;

    app.get(by_test_id("screen")).click_at(30.0, 40.0).await;
    app.get(by_test_id("screen")).press(Key::Char('a')).await;
    let heard = INPUTS.with(|i| i.take());
    assert!(heard.contains(&"button 0 true at 30,40".to_string()), "{heard:?}");
    assert!(heard.contains(&r#"key KeyA true "a""#.to_string()), "{heard:?}");

    let id = NodeId::from_raw(u64::from(gpu));
    assert!(mitsuami_set_enum(gpu, MitsuamiEnumProp::Cursor as u32, 6));
    assert!(!mitsuami_set_enum(gpu, MitsuamiEnumProp::Cursor as u32, 14));
    assert!(mitsuami_set_text_cursor(gpu, 10.0, 20.0, 1.0, 16.0));
    app.settle().await;
    let props = app.ui().props(id);
    assert!(props.contains(&Prop::Cursor(mitsuami::core::Cursor::System(mitsuami::core::SystemCursor::Crosshair))));
    assert!(props.contains(&Prop::TextCursor(Some(mitsuami::core::Rect::new(10.0, 20.0, 1.0, 16.0)))));
    let cross = [255u8; 4 * 4];
    assert!(unsafe { mitsuami_set_cursor_image(gpu, 2, 2, 1.0, cross.as_ptr(), cross.len(), 1.0, 1.0) });
    assert!(!unsafe { mitsuami_set_cursor_image(gpu, 3, 2, 1.0, cross.as_ptr(), cross.len(), 1.0, 1.0) });
}

thread_local! {
    static TRAY_CHOSEN: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn tray_chosen(_user: *mut c_void, id: u32) {
    TRAY_CHOSEN.with(|t| t.borrow_mut().push(id));
}

/// A window's frame set and read back, as the user leaves it; where it
/// opens; and the tray icon with its menu.
#[mitsuami_test::test(headless)]
async fn window_frames_placement_and_the_tray(app: TestApp) {
    attach(app.ui());
    heard();
    let window = app.window().raw() as u32;
    assert!(mitsuami_on_event(window, record, std::ptr::null_mut()));
    assert!(mitsuami_set_window_frame(window, true, 40.0, 60.0, 500.0, 400.0));
    assert!(!mitsuami_set_window_frame(window, false, 0.0, 0.0, 0.0, 400.0));
    assert!(mitsuami_set_enum(window, MitsuamiEnumProp::Placement as u32, 1));
    app.settle().await;
    app.headless().move_window(app.window(), mitsuami::core::Point::new(100.0, 120.0));
    app.settle().await;
    let (mut has_position, mut frame) = (false, [0f32; 4]);
    assert!(unsafe { mitsuami_window_frame(window, &mut has_position, frame.as_mut_ptr()) });
    assert!(has_position);
    assert_eq!(frame[..2], [100.0, 120.0]);

    let menu = [menu_entry(0, 1, "Open Player", 0), menu_entry(1, 0, "", 0), menu_entry(0, 2, "Quit", 0)];
    assert!(unsafe {
        mitsuami_set_tray(
            str("Player"),
            str("player-symbolic"),
            no_str(),
            str("3 songs"),
            menu.as_ptr(),
            3,
            tray_chosen,
            std::ptr::null_mut(),
        )
    });
    app.settle().await;
    let tray = app.services().tray().expect("a tray icon");
    assert_eq!((tray.title.as_str(), tray.tooltip.as_str()), ("Player", "3 songs"));
    assert!(app.services().choose_tray_item(&["Open Player"]));
    app.settle().await;
    assert_eq!(TRAY_CHOSEN.with(|t| t.take()), [1]);
    assert!(mitsuami_remove_tray());
    app.settle().await;
    assert!(app.services().tray().is_none());
    assert!(!mitsuami_remove_tray());
}

/// A save dialog offers kinds of file to save as, as an open one does.
#[mitsuami_test::test]
async fn save_dialogs_offer_kinds_of_file(app: TestApp) {
    attach(app.ui());
    heard();
    let extensions = strs(&["zip"]);
    let filters = [MitsuamiFileFilter { name: str("ZIP archives"), extensions: extensions.as_ptr(), count: 1 }];
    assert!(unsafe {
        mitsuami_save_file_filtered(
            app.window().raw() as u32,
            str("Archive"),
            str("main.zip"),
            no_str(),
            filters.as_ptr(),
            1,
            open_answer,
            std::ptr::null_mut(),
        )
    });
    app.settle().await;
    let save = app.services().take_save_file().expect("a save dialog");
    assert_eq!(save.request.filters.len(), 1);
    assert_eq!(save.request.filters[0].extensions, ["zip"]);
    save.respond(Some("/tmp/main.zip".into()));
    app.settle().await;
    assert_eq!(heard(), ["paths /tmp/main.zip"]);
}

extern "C" fn tweaked(_user: *mut c_void, native: *mut c_void) {
    assert!(!native.is_null());
    #[cfg(all(target_os = "linux", not(feature = "kde")))]
    {
        use mitsuami::gtk::gtk::{self, glib::translate::from_glib_none, prelude::*};
        let widget: gtk::Widget = unsafe { from_glib_none(native.cast::<gtk::ffi::GtkWidget>()) };
        assert_eq!(widget.type_().name(), "GtkButton");
        widget.add_css_class("tweaked");
    }
    HEARD.with(|h| h.borrow_mut().push("tweaked".into()));
}

/// A native tweak gets the node's own view, after its props and again
/// when they change.
#[mitsuami_test::test]
async fn native_tweaks_run_on_the_view_after_props(app: TestApp) {
    attach(app.ui());
    heard();
    let button = create(MitsuamiKind::Button);
    app.mount(move || Adopt(button));
    set_text(button, MitsuamiTextProp::Label, "Share");
    assert!(mitsuami_set_native_tweak(button, tweaked, std::ptr::null_mut()));
    app.settle().await;
    let first = heard();
    if app.is_headless() {
        // Headless has no views to tweak.
        assert!(first.is_empty());
        return;
    }
    assert_eq!(first, ["tweaked"]);
    set_text(button, MitsuamiTextProp::Label, "Share again");
    app.settle().await;
    assert_eq!(heard(), ["tweaked"]);
}

thread_local! {
    static NATIVE_LABEL: Cell<usize> = const { Cell::new(0) };
    #[cfg(all(target_os = "linux", feature = "kde"))]
    static NATIVE_ITEM: Cell<Option<mitsuami::kirigami::QmlObject>> = const { Cell::new(None) };
}

extern "C" fn make_native(_user: *mut c_void) -> *mut c_void {
    HEARD.with(|h| h.borrow_mut().push("created".into()));
    #[cfg(all(target_os = "linux", not(feature = "kde")))]
    {
        // As C makes it: a floating reference.
        let text = c"native";
        let label = unsafe { mitsuami::gtk::gtk::ffi::gtk_label_new(text.as_ptr()) };
        NATIVE_LABEL.with(|l| l.set(label as usize));
        label.cast()
    }
    #[cfg(all(target_os = "linux", feature = "kde"))]
    {
        let item = unsafe { mitsuami_qml_load(str("Text { text: \"native\" }")) };
        NATIVE_ITEM.with(|i| i.set(unsafe { mitsuami::kirigami::QmlObject::from_ptr(item) }));
        item
    }
    #[cfg(not(target_os = "linux"))]
    {
        std::ptr::null_mut()
    }
}

/// A native view hosts what the app made, once the backend makes the
/// node, and lets it go with the node.
#[mitsuami_test::test]
async fn native_views_host_the_apps_own_view(app: TestApp) {
    attach(app.ui());
    heard();
    let view = mitsuami_create_native_view(make_native, std::ptr::null_mut());
    assert_ne!(view, 0);
    let column = create(MitsuamiKind::Container);
    assert!(mitsuami_append_child(column, view));
    app.mount(move || Adopt(column));
    app.settle().await;
    if app.is_headless() {
        assert!(heard().is_empty());
    } else {
        assert_eq!(heard(), ["created"]);
    }
    // The node holds the only reference: destroying it frees the label.
    #[cfg(all(target_os = "linux", not(feature = "kde")))]
    let label = (!app.is_headless()).then(|| {
        use mitsuami::gtk::gtk::{self, glib::translate::from_glib_none, prelude::*};
        let ptr = NATIVE_LABEL.with(|l| l.get()) as *mut gtk::ffi::GtkWidget;
        let label: gtk::Widget = unsafe { from_glib_none(ptr) };
        label.downgrade()
    });
    assert!(mitsuami_destroy(view));
    app.settle().await;
    #[cfg(all(target_os = "linux", not(feature = "kde")))]
    if let Some(label) = label {
        assert!(label.upgrade().is_none(), "the native view outlived its node");
    }
    #[cfg(all(target_os = "linux", feature = "kde"))]
    if !app.is_headless() {
        let item = NATIVE_ITEM.with(|i| i.get()).expect("the item");
        assert!(!item.is_alive(), "the native view outlived its node");
    }
}

/// QML items are Qt's: elsewhere loading one fails with a reason, and
/// QML that doesn't load fails on Qt too.
#[mitsuami_test::test]
async fn qml_loads_only_on_qt(app: TestApp) {
    attach(app.ui());
    #[cfg(not(all(target_os = "linux", feature = "kde")))]
    {
        assert!(unsafe { mitsuami_qml_load(str("Item {}")) }.is_null());
        assert_eq!(last_error(), "QML views are only on Qt");
    }
    #[cfg(all(target_os = "linux", feature = "kde"))]
    if !app.is_headless() {
        assert!(!unsafe { mitsuami_qml_load(str("Item {}")) }.is_null());
        assert!(unsafe { mitsuami_qml_load(str("Not QML {")) }.is_null());
        let error = last_error();
        assert!(error.contains("QML error"), "{error}");
    }
}

/// Windows open at the size their mode says, and are resized and read
/// back by the app.
#[mitsuami_test::test]
async fn windows_are_sized_by_mode_and_resized(app: TestApp) {
    attach(app.ui());
    let title = "Sized";
    let window = unsafe {
        mitsuami_create_window_sized(title.as_ptr(), title.len(), MitsuamiWindowSize::Fixed as u32, 400.0, 300.0)
    };
    assert_ne!(window, 0);
    app.settle().await;
    let mut size = [0.0f32; 2];
    assert!(unsafe { mitsuami_window_size(window, size.as_mut_ptr()) });
    assert_eq!(size, [400.0, 300.0]);
    assert!(mitsuami_set_window_size(window, 500.0, 350.0));
    app.settle().await;
    assert!(unsafe { mitsuami_window_size(window, size.as_mut_ptr()) });
    assert_eq!(size, [500.0, 350.0]);

    // Only windows have a window size; an unknown mode is an error.
    let text = create(MitsuamiKind::Text);
    assert!(!mitsuami_set_window_size(text, 1.0, 1.0));
    assert!(!unsafe { mitsuami_window_size(text, size.as_mut_ptr()) });
    assert_eq!(unsafe { mitsuami_create_window_sized(title.as_ptr(), title.len(), 9, 1.0, 1.0) }, 0);
    assert_eq!(last_error(), "unknown window size 9");

    // A width-only mode opens at that width.
    let fit = unsafe {
        mitsuami_create_window_sized(title.as_ptr(), title.len(), MitsuamiWindowSize::FitHeight as u32, 320.0, -1.0)
    };
    assert_ne!(fit, 0);
    app.settle().await;
    assert!(unsafe { mitsuami_window_size(fit, size.as_mut_ptr()) });
    assert_eq!(size[0], 320.0);
}

/// The app reads the tree it made, orders Tab, finds the focus, and
/// scrolls a node into view.
#[mitsuami_test::test]
async fn the_tree_focus_and_scrolling_are_queried(app: TestApp) {
    attach(app.ui());
    let column = create(MitsuamiKind::Container);
    let first = create(MitsuamiKind::TextInput);
    let second = create(MitsuamiKind::TextInput);
    set_text(first, MitsuamiTextProp::A11yLabel, "First");
    set_text(second, MitsuamiTextProp::A11yLabel, "Second");
    let mut content = 0;
    let scroll = unsafe { mitsuami_create_scroll_view(0, &mut content) };
    let mut lines = Vec::new();
    for i in 0..60 {
        let line = create(MitsuamiKind::Text);
        set_text(line, MitsuamiTextProp::Text, &format!("Line {i}"));
        assert!(mitsuami_append_child(content, line));
        lines.push(line);
    }
    assert!(mitsuami_set_size(scroll, px(300.0), px(120.0)));
    for child in [first, second, scroll] {
        assert!(mitsuami_append_child(column, child));
    }
    app.mount(move || Adopt(column));
    app.settle().await;

    // The tree.
    assert!(mitsuami_exists(first));
    assert!(!mitsuami_exists(999_999));
    assert_eq!(mitsuami_parent(first), column);
    let mut children = [0u32; 2];
    assert_eq!(unsafe { mitsuami_children(column, children.as_mut_ptr(), 2) }, 3);
    assert_eq!(children, [first, second]);
    assert_eq!(unsafe { mitsuami_children(column, std::ptr::null_mut(), 0) }, 3);

    // Tab order and focus.
    let window = app.window().raw() as u32;
    assert!(mitsuami_set_tab_index(second, 0));
    let order = app.ui().focus_order(app.window());
    assert_eq!(order.first().map(|id| id.raw() as u32), Some(second));
    assert!(mitsuami_set_tab_index(second, -1));
    assert_eq!(app.ui().focus_order(app.window()).first().map(|id| id.raw() as u32), Some(first));
    assert!(mitsuami_focus(second));
    app.settle().await;
    assert_eq!(mitsuami_focused(window), second);

    // Scrolling the last line into view moves the scroll view down.
    let mut offset = [0f32; 2];
    assert!(unsafe { mitsuami_scroll_offset(scroll, offset.as_mut_ptr()) });
    assert_eq!(offset, [0.0, 0.0]);
    assert!(!unsafe { mitsuami_scroll_offset(first, offset.as_mut_ptr()) });
    assert!(mitsuami_scroll_into_view(*lines.last().unwrap()));
    app.settle().await;
    assert!(unsafe { mitsuami_scroll_offset(scroll, offset.as_mut_ptr()) });
    assert!(offset[1] > 0.0, "{offset:?}");
    let mut rect = [0f32; 4];
    assert!(unsafe { mitsuami_visible_rect(*lines.last().unwrap(), rect.as_mut_ptr()) });
    assert!(!unsafe { mitsuami_visible_rect(lines[0], rect.as_mut_ptr()) });

    // Windows come forward and centre; the work area is the platform's to
    // know, but asking doesn't fail on a window.
    assert!(mitsuami_present(first));
    assert!(mitsuami_centre_window(window));
    assert!(!mitsuami_present(999_999));
    let mut area = [0f32; 2];
    if unsafe { mitsuami_work_area(window, area.as_mut_ptr()) } {
        assert!(area[0] > 0.0 && area[1] > 0.0);
    }
}

/// A control composed of others reads out as one: its own role, name,
/// value and description, with its parts left out.
#[mitsuami_test::test]
async fn composed_controls_read_out_as_one(app: TestApp) {
    attach(app.ui());
    let rating = create(MitsuamiKind::Container);
    for _ in 0..5 {
        let star = create(MitsuamiKind::Text);
        set_text(star, MitsuamiTextProp::Text, "*");
        assert!(mitsuami_set_bool(star, MitsuamiBoolProp::A11yHidden as u32, true));
        assert!(mitsuami_append_child(rating, star));
    }
    assert!(mitsuami_set_a11y_role(rating, MitsuamiRole::Slider as i32));
    set_text(rating, MitsuamiTextProp::A11yLabel, "Rating");
    set_text(rating, MitsuamiTextProp::A11yValue, "3 of 5");
    set_text(rating, MitsuamiTextProp::A11yDescription, "How much you liked it");
    let caption = create(MitsuamiKind::Text);
    set_text(caption, MitsuamiTextProp::Text, "Volume");
    let level = create(MitsuamiKind::Container);
    assert!(mitsuami_set_a11y_role(level, MitsuamiRole::ProgressBar as i32));
    assert!(mitsuami_set_a11y_labelled_by(level, caption));
    let column = create(MitsuamiKind::Container);
    for child in [rating, caption, level] {
        assert!(mitsuami_append_child(column, child));
    }
    app.mount(move || Adopt(column));
    app.settle().await;

    let node = app.get_by_role(Role::Slider, "Rating").node();
    assert_eq!(node.value.as_deref(), Some("3 of 5"));
    assert_eq!(node.description.as_deref(), Some("How much you liked it"));
    assert!(!app.get_by_text("*").exists());
    assert!(app.get_by_role(Role::ProgressBar, "Volume").exists());

    // Back to what the widget is; an unknown role is an error.
    assert!(mitsuami_set_a11y_role(rating, -1));
    app.settle().await;
    assert!(!app.get_by_role(Role::Slider, "Rating").exists());
    assert!(!mitsuami_set_a11y_role(rating, 99));
    assert_eq!(last_error(), "unknown role 99");
}

fn frame_of(id: u32) -> [f32; 4] {
    let mut frame = [0f32; 4];
    assert!(unsafe { mitsuami_frame(id, frame.as_mut_ptr()) });
    frame
}

/// Children go in at a place, margins keep room around a node, and a row
/// spreads its children as `justify` says.
#[mitsuami_test::test]
async fn children_are_placed_margined_and_spread(app: TestApp) {
    attach(app.ui());
    let row = create(MitsuamiKind::Container);
    assert!(mitsuami_set_direction(row, true));
    assert!(mitsuami_set_size(row, px(300.0), auto()));
    let callbacks = MitsuamiDrawnCallbacks { draw: draw_nothing, user: std::ptr::null_mut() };
    let block = |name: &str| unsafe { mitsuami_create_drawn(str(name), callbacks, 40.0, 20.0) };
    let (a, b, c) = (block("a"), block("b"), block("c"));
    assert!(mitsuami_append_child(row, a));
    assert!(mitsuami_append_child(row, c));
    // In between, and past the end is last.
    assert!(mitsuami_insert_child(row, b, 1));
    let last = block("last");
    assert!(mitsuami_insert_child(row, last, 99));
    let mut children = [0u32; 4];
    assert_eq!(unsafe { mitsuami_children(row, children.as_mut_ptr(), 4) }, 4);
    assert_eq!(children, [a, b, c, last]);
    assert!(mitsuami_destroy(last));
    app.mount(move || Adopt(row));
    app.settle().await;
    assert_eq!(frame_of(b)[0], 40.0);

    // A margin moves the node and what follows it.
    assert!(mitsuami_set_margin(b, px(0.0), px(10.0), px(0.0), px(5.0)));
    app.settle().await;
    assert_eq!(frame_of(b)[0], 45.0);
    assert_eq!(frame_of(c)[0], 95.0);

    // Spread evenly: the space left (300 - 120 - 15 of margin) goes between.
    assert!(mitsuami_set_margin(b, px(0.0), px(0.0), px(0.0), px(0.0)));
    assert!(mitsuami_set_justify(row, 5));
    app.settle().await;
    assert_eq!(frame_of(a)[0], 0.0);
    assert_eq!(frame_of(c)[0], 260.0);
    assert!(!mitsuami_set_justify(row, 99));

    // A drawn widget takes a new size.
    assert!(mitsuami_drawn_set_size(a, 60.0, 30.0));
    app.settle().await;
    assert_eq!(frame_of(a)[2..], [60.0, 30.0]);
}

/// The odds and ends: the library's version, where WinUI puts menus, the
/// tray before there is one, and an icon made to show the app's own.
#[mitsuami_test::test]
async fn version_menu_place_tray_and_vector_icons(app: TestApp) {
    attach(app.ui());
    let version = unsafe { std::ffi::CStr::from_ptr(mitsuami_version()) };
    assert_eq!(version.to_str().unwrap(), env!("CARGO_PKG_VERSION"));
    for place in 0..4 {
        assert!(mitsuami_set_menu_bar_place(place));
    }
    assert!(!mitsuami_set_menu_bar_place(9));
    assert_eq!(last_error(), "unknown menu bar place 9");
    assert!(!mitsuami_tray_shown());

    let plus = "M10 0H14V10H24V14H14V24H10V14H0V10H10Z";
    let icon = unsafe { mitsuami_create_vector_icon(str(plus), 0.0, 0.0, 0.0, 0.0) };
    assert_ne!(icon, 0);
    app.mount(move || Adopt(icon));
    app.settle().await;
    let props = app.ui().props(NodeId::from_raw(u64::from(icon)));
    assert!(props.contains(&Prop::VectorIcon(Some(VectorIcon::new(plus).unwrap()))), "{props:?}");
    assert_eq!(unsafe { mitsuami_create_vector_icon(str("not a path"), 0.0, 0.0, 0.0, 0.0) }, 0);
}

/// The props of each kind, as the header numbers them: `(NAME, number)`.
fn header_props(kind: &str) -> Vec<(String, u32)> {
    let header = include_str!("../include/mitsuami/mitsuami.h");
    let prefix = format!("MITSUAMI_{kind}_PROP_");
    header
        .lines()
        .filter_map(|line| {
            let (name, number) = line.trim().strip_prefix(&prefix)?.split_once(" = ")?;
            Some((name.to_string(), number.trim_end_matches(',').parse().ok()?))
        })
        .collect()
}

/// `ESTIMATED_ROW_HEIGHT` as the core names it: `EstimatedRowHeight`.
fn camel(name: &str) -> String {
    name.split('_').map(|w| w[..1].to_string() + &w[1..].to_lowercase()).collect()
}

/// Each prop the header numbers reaches the core as the prop it names: a
/// match arm out of step with the header would set another.
#[mitsuami_test::test]
async fn every_prop_number_sets_the_prop_it_names(app: TestApp) {
    // The mapping is the ABI's, whatever the backend; and a native text
    // shows only a text's props, not every enum's.
    if !app.is_headless() {
        return;
    }
    attach(app.ui());
    // Never shown: every prop at once is no node a platform would show.
    // Window and GPU surface props go only on those.
    let node = create(MitsuamiKind::Container);
    let title = "Props";
    let window = unsafe { mitsuami_create_window(title.as_ptr(), title.len(), 200.0, 100.0) };
    let surface = create(MitsuamiKind::GpuSurface);
    let target = |name: &str| match name {
        "FullScreen" | "Maximized" | "Resizable" | "Placement" => window,
        "TakesInput" | "PointerLock" | "KeyboardGrab" | "TextInput" | "InputMethod" | "Transparent" | "Cursor" => {
            surface
        }
        _ => node,
    };
    let props_of =
        |id: u32| app.ui().props(NodeId::from_raw(u64::from(id))).iter().map(|p| format!("{p:?}")).collect::<Vec<_>>();
    let has_on = |id: u32, name: &str| props_of(id).iter().any(|p| p.starts_with(&format!("{name}(")));
    let props = || props_of(node);
    let has = |name: &str| has_on(target(name), name);
    // The header's name where the core's differs.
    let core_name = |name: String| match name.as_str() {
        "Clickable" => "Click".to_string(),
        "Direction" => "LayoutDirection".to_string(),
        _ => name,
    };
    // Kept outside the node's props: its semantics, and what tests find it by.
    let elsewhere = ["A11yLabel", "A11yDescription", "A11yValue", "A11yHidden", "TestId"];
    let mut checked = 0;
    for (name, number) in header_props("BOOL") {
        let name = core_name(camel(&name));
        assert!(mitsuami_set_bool(target(&name), number, true), "{name}: {}", last_error());
        assert!(elsewhere.contains(&name.as_str()) || has(&name), "bool {number} set no {name}: {:?}", props());
        checked += 1;
    }
    for (name, number) in header_props("NUMBER") {
        let name = core_name(camel(&name));
        assert!(mitsuami_set_number(node, number, 2.0), "{name}: {}", last_error());
        assert!(has(&name), "number {number} set no {name}: {:?}", props());
        checked += 1;
    }
    for (name, number) in header_props("TEXT") {
        let name = core_name(camel(&name));
        let value = if name == "File" { "/tmp" } else { "x" };
        assert!(unsafe { mitsuami_set_text(node, number, value.as_ptr(), value.len()) }, "{name}: {}", last_error());
        assert!(elsewhere.contains(&name.as_str()) || has(&name), "text {number} set no {name}: {:?}", props());
        checked += 1;
    }
    // Text alignment and direction are style, which the core resolves into
    // props as it commits: on a node that's shown.
    let text = create(MitsuamiKind::Text);
    app.mount(move || Adopt(text));
    let enums = header_props("ENUM");
    for (name, number) in &enums {
        // Right to left: left to right is the default, which sends nothing.
        let value = if name == "DIRECTION" { 2 } else { 1 };
        let on = match target(&camel(name)) {
            id if id == node => text,
            id => id,
        };
        assert!(mitsuami_set_enum(on, *number, value), "enum {number}: {}", last_error());
    }
    app.settle().await;
    for (name, number) in enums {
        let name = core_name(camel(&name));
        let on = match target(&name) {
            id if id == node => text,
            id => id,
        };
        let shown = props_of(on);
        assert!(shown.iter().any(|p| p.starts_with(&format!("{name}("))), "enum {number} set no {name}: {shown:?}");
        checked += 1;
    }
    assert!(checked > 60, "read {checked} props from the header");
}

fn find_a11y(node: &mitsuami::core::a11y::A11yNode, id: NodeId) -> Option<mitsuami::core::a11y::A11yNode> {
    if node.id == id {
        return Some(node.clone());
    }
    node.children.iter().find_map(|child| find_a11y(child, id))
}

/// Each role the header numbers reads out as the role it names.
#[mitsuami_test::test]
async fn every_role_number_reads_out_as_the_role_it_names(app: TestApp) {
    attach(app.ui());
    let node = create(MitsuamiKind::Container);
    set_text(node, MitsuamiTextProp::A11yLabel, "Composed");
    app.mount(move || Adopt(node));
    let header = include_str!("../include/mitsuami/mitsuami.h");
    let roles: Vec<(String, i32)> = header
        .lines()
        .filter_map(|line| {
            let (name, number) = line.trim().strip_prefix("MITSUAMI_ROLE_")?.split_once(" = ")?;
            Some((camel(name), number.trim_end_matches(',').parse().ok()?))
        })
        .collect();
    assert!(roles.len() > 30, "read {} roles from the header", roles.len());
    for (name, number) in roles {
        // A node with no role isn't read out at all.
        if name == "None" {
            continue;
        }
        assert!(mitsuami_set_a11y_role(node, number), "{name}: {}", last_error());
        app.settle().await;
        let tree = app.ui().a11y_tree(app.window()).unwrap();
        let read = find_a11y(&tree, NodeId::from_raw(u64::from(node))).map(|n| format!("{:?}", n.role));
        assert_eq!(read.as_deref(), Some(name.as_str()), "role {number}");
    }
}

/// Called from another thread, a call fails and says where to call from;
/// it changes nothing on the UI thread.
#[mitsuami_test::test]
async fn calls_from_another_thread_fail_and_say_why(app: TestApp) {
    attach(app.ui());
    let (node, error) =
        std::thread::spawn(|| (mitsuami_create(MitsuamiKind::Text as u32), last_error())).join().unwrap();
    assert_eq!(node, 0);
    assert!(error.starts_with("no Ui on this thread"), "{error}");
    assert!(error.contains("mitsuami_post"), "{error}");
    // The UI thread is as it was.
    assert_ne!(create(MitsuamiKind::Text), 0);
}

extern "C" fn sized_nothing(_user: *mut c_void, _node: u32, _width: f32, _height: f32) {}

/// A small deterministic generator for the random calls below.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) as u32
    }
    fn below(&mut self, n: u32) -> u32 {
        self.next() % n.max(1)
    }
}

fn log(line: String) {
    if std::env::var_os("FUZZ_LOG").is_some() {
        eprintln!("FUZZ {line}");
    }
}

async fn random_calls(app: &TestApp, seed: u64, steps: u32) {
    let mut rng = Lcg(seed);
    let root = create(MitsuamiKind::Container);
    app.mount(move || Adopt(root));
    let mut nodes = vec![root];
    let mut lists: Vec<u32> = Vec::new();
    let mut trees: Vec<u32> = Vec::new();
    for step in 0..steps {
        let pick = |rng: &mut Lcg, nodes: &Vec<u32>| nodes[rng.below(nodes.len() as u32) as usize];
        match rng.below(22) {
            0 | 1 => {
                // Kinds that need no callbacks; a few ids past the end too.
                let kind = rng.below(34);
                let id = mitsuami_create(kind);
                log(format!("create {kind} -> {id}"));
                if id != 0 {
                    nodes.push(id);
                }
            }
            2 | 3 => {
                let (parent, child) = (pick(&mut rng, &nodes), pick(&mut rng, &nodes));
                let ok = mitsuami_append_child(parent, child);
                log(format!("append {parent} {child} -> {ok}"));
            }
            4 => {
                let (parent, child) = (pick(&mut rng, &nodes), pick(&mut rng, &nodes));
                let at = rng.below(5) as usize;
                let ok = mitsuami_insert_child(parent, child, at);
                log(format!("insert {parent} {child} {at} -> {ok}"));
            }
            5 => {
                let id = pick(&mut rng, &nodes);
                if id != root {
                    let ok = mitsuami_destroy(id);
                    log(format!("destroy {id} -> {ok}"));
                    nodes.retain(|n| *n != id);
                }
            }
            6 => {
                let (id, prop, on) = (pick(&mut rng, &nodes), rng.below(36), rng.below(2) == 1);
                let ok = mitsuami_set_bool(id, prop, on);
                log(format!("bool {id} {prop} {on} -> {ok}"));
            }
            7 => {
                let value = [0.0, 1.0, -1.0, 2.5, 100.0, f64::NAN, 1e9][rng.below(7) as usize];
                mitsuami_set_number(pick(&mut rng, &nodes), rng.below(8), value);
            }
            8 => {
                let text = ["", "x", "A longer text with words", "é\u{301}", "/tmp"][rng.below(5) as usize];
                unsafe { mitsuami_set_text(pick(&mut rng, &nodes), rng.below(14), text.as_ptr(), text.len()) };
            }
            9 => {
                mitsuami_set_enum(pick(&mut rng, &nodes), rng.below(20), rng.below(6));
            }
            10 => {
                // Odd ones too: they're refused, or (negative) laid out.
                let length = [
                    auto(),
                    px(0.0),
                    px(40.0),
                    px(400.0),
                    MitsuamiLength { unit: 3, value: 50.0 },
                    px(f32::NAN),
                    px(f32::INFINITY),
                    px(-30.0),
                    MitsuamiLength { unit: 3, value: f32::NAN },
                ];
                let n = length.len() as u32;
                let mut l = || length[rng.below(n) as usize];
                let (a, b, c, d) = (l(), l(), l(), l());
                let id = pick(&mut rng, &nodes);
                match rng.below(6) {
                    0 => mitsuami_set_size(id, a, b),
                    1 => mitsuami_set_min_size(id, a, b),
                    2 => mitsuami_set_max_size(id, a, b),
                    3 => mitsuami_set_padding(id, a, b, c, d),
                    4 => mitsuami_set_margin(id, a, b, c, d),
                    _ => mitsuami_set_gap(id, a),
                };
            }
            11 => {
                mitsuami_set_grow(pick(&mut rng, &nodes), rng.below(3) as f32);
                let (id, hide) = (pick(&mut rng, &nodes), rng.below(4) == 0);
                mitsuami_set_hidden(id, hide);
                log(format!("hidden {id} {hide}"));
            }
            12 => {
                let track = |rng: &mut Lcg| {
                    let l = [
                        auto(),
                        px(60.0),
                        MitsuamiLength { unit: 7, value: 1.0 },
                        MitsuamiLength { unit: 6, value: 0.0 },
                    ][rng.below(4) as usize];
                    MitsuamiTrack { min: l, max: l }
                };
                let tracks: Vec<MitsuamiTrack> = (0..rng.below(4)).map(|_| track(&mut rng)).collect();
                let id = pick(&mut rng, &nodes);
                unsafe { mitsuami_set_grid_columns(id, tracks.as_ptr(), tracks.len()) };
            }
            13 => {
                let words = [str("a"), str(""), str("Longer option"), str("d")];
                let n = rng.below(5) as usize;
                let values: Vec<MitsuamiStr> = (0..n).map(|i| words[i % 4]).collect();
                unsafe { mitsuami_set_strings(pick(&mut rng, &nodes), rng.below(4), values.as_ptr(), n) };
            }
            14 => {
                mitsuami_set_index(pick(&mut rng, &nodes), rng.below(2), rng.below(8) as isize - 2);
            }
            15 => {
                let id = pick(&mut rng, &nodes);
                mitsuami_set_color(id, rng.below(4), rng.below(12), 10, 200, 30, 255);
            }
            16 => {
                let entries = [
                    menu_entry(0, 1, "Open", 0),
                    menu_entry(1, 0, "", 0),
                    menu_entry(2, 0, "More", 0),
                    menu_entry(0, 2, "Inner", 1),
                    menu_entry(3, 0, "", 0),
                ];
                let n = rng.below(6) as usize;
                unsafe { mitsuami_set_menu(pick(&mut rng, &nodes), entries.as_ptr(), n) };
            }
            18 => {
                let list = mitsuami_create_list(MitsuamiListCallbacks {
                    build_row,
                    release_row,
                    selection_changed,
                    activated,
                    user: std::ptr::null_mut(),
                    moves: rng.below(4),
                    moved,
                    still: rng.below(2),
                });
                if list != 0 {
                    nodes.push(list);
                    lists.push(list);
                }
            }
            20 => {
                let tree = mitsuami_create_tree(MitsuamiTreeCallbacks {
                    build_row,
                    release_row,
                    selection_changed,
                    activated,
                    expanded_changed,
                    user: std::ptr::null_mut(),
                    still: 1,
                    moves: rng.below(4),
                    moved,
                });
                if tree != 0 {
                    nodes.push(tree);
                    trees.push(tree);
                }
            }
            21 if !trees.is_empty() => {
                let tree = trees[rng.below(trees.len() as u32) as usize];
                // Parents that loop, are missing or are the node itself.
                let pool = ["a", "b", "c", "d", ""];
                let pairs: Vec<(&str, &str, bool)> = (0..rng.below(7))
                    .map(|_| (pool[rng.below(4) as usize], pool[rng.below(5) as usize], rng.below(2) == 0))
                    .collect();
                let given: Vec<MitsuamiTreeNode> = pairs.iter().map(|(k, p, o)| tree_node(k, p, *o)).collect();
                let keys = strs(&pairs.iter().map(|(k, _, _)| *k).collect::<Vec<_>>());
                match rng.below(3) {
                    0 => unsafe { mitsuami_tree_set_nodes(tree, given.as_ptr(), given.len()) },
                    1 => unsafe { mitsuami_tree_set_expanded(tree, keys.as_ptr(), keys.len()) },
                    _ => unsafe { mitsuami_tree_set_loading(tree, keys.as_ptr(), keys.len()) },
                };
            }
            19 if !lists.is_empty() => {
                let list = lists[rng.below(lists.len() as u32) as usize];
                let pool = ["a", "b", "c", "d", "e", ""];
                let keys: Vec<&str> = (0..rng.below(7)).map(|_| pool[rng.below(6) as usize]).collect();
                let keys = strs(&keys);
                match rng.below(3) {
                    0 => unsafe { mitsuami_list_set_keys(list, keys.as_ptr(), keys.len()) },
                    1 => unsafe { mitsuami_list_set_selected(list, keys.as_ptr(), keys.len()) },
                    _ => unsafe { mitsuami_list_scroll_to(list, keys.first().copied().unwrap_or(str("a"))) },
                };
            }
            _ => {
                let id = pick(&mut rng, &nodes);
                let observer = mitsuami_observe_size(id, sized_nothing, std::ptr::null_mut());
                if observer != 0 && rng.below(2) == 0 {
                    mitsuami_unobserve(observer);
                }
            }
        }
        if step % 50 == 49 {
            log("settle".into());
            app.settle().await;
        }
    }
    app.settle().await;
}

/// Thousands of random calls (nodes made, moved, destroyed, every prop
/// set to odd values) leave a tree the backend holds: each call the tree
/// can't take fails instead. Headless, whose backend checks its protocol;
/// `FUZZ_SEED` and `FUZZ_STEPS` run one seed longer.
#[mitsuami_test::test]
async fn random_calls_keep_the_tree_whole(app: TestApp) {
    // Natively too with FUZZ_NATIVE: slower, and a desync there may be the
    // platform's own way of showing an odd tree.
    if !app.is_headless() && std::env::var_os("FUZZ_NATIVE").is_none() {
        return;
    }
    attach(app.ui());
    let one: Option<u64> = std::env::var("FUZZ_SEED").ok().and_then(|s| s.parse().ok());
    let steps: u32 = std::env::var("FUZZ_STEPS").ok().and_then(|s| s.parse().ok()).unwrap_or(1000);
    for seed in one.map_or(1..=20, |s| s..=s) {
        random_calls(&app, seed, steps).await;
    }
}

/// A window's state and a GPU surface's input are theirs alone: set on
/// another node, the call fails and says so.
#[mitsuami_test::test]
async fn window_and_surface_props_go_only_on_theirs(app: TestApp) {
    attach(app.ui());
    let text = create(MitsuamiKind::Text);
    assert!(!mitsuami_set_bool(text, MitsuamiBoolProp::FullScreen as u32, true));
    assert!(last_error().contains("only a window takes that prop"), "{}", last_error());
    assert!(!mitsuami_set_bool(text, MitsuamiBoolProp::PointerLock as u32, true));
    assert!(last_error().contains("only a GPU surface"), "{}", last_error());
    assert!(!mitsuami_set_enum(text, MitsuamiEnumProp::Placement as u32, 1));
    assert!(
        app.ui().props(NodeId::from_raw(u64::from(text))).iter().all(|p| !format!("{p:?}").starts_with("FullScreen"))
    );
}

/// A child goes only where the tree can hold it, and in its place there:
/// a window's content before its toolbar items, those before its sidebar.
#[mitsuami_test::test]
async fn children_go_only_where_they_fit(app: TestApp) {
    attach(app.ui());
    let window = app.window().raw() as u32;
    let column = create(MitsuamiKind::Container);
    let text = create(MitsuamiKind::Text);
    let fails = |ok: bool, says: &str| {
        assert!(!ok);
        assert!(last_error().contains(says), "{}", last_error());
    };
    // Leaves hold nothing; nothing goes inside itself; windows go nowhere.
    fails(mitsuami_append_child(text, column), "holds no nodes");
    assert!(mitsuami_append_child(column, text));
    let inner = create(MitsuamiKind::Container);
    assert!(mitsuami_append_child(column, inner));
    fails(mitsuami_append_child(inner, column), "inside itself");
    fails(mitsuami_append_child(column, window), "a window goes in no node");
    // A scroll view holds its content only; a tab view, page containers.
    let mut content = 0;
    let scroll = unsafe { mitsuami_create_scroll_view(0, &mut content) };
    fails(mitsuami_append_child(scroll, create(MitsuamiKind::Text)), "a scroll view holds one node");
    let tabs = create(MitsuamiKind::Tabs);
    fails(mitsuami_append_child(tabs, create(MitsuamiKind::Text)), "page containers");
    // Sidebars and toolbar items go in windows; popovers not in windows.
    fails(mitsuami_append_child(column, create(MitsuamiKind::ToolbarItem)), "go in windows");
    fails(mitsuami_append_child(window, create(MitsuamiKind::Popover)), "not a window");

    // In a window, appended in any order, they land in theirs.
    let sidebar = create(MitsuamiKind::Sidebar);
    let item = create(MitsuamiKind::ToolbarItem);
    assert!(mitsuami_append_child(window, sidebar));
    assert!(mitsuami_append_child(window, item));
    assert!(mitsuami_append_child(window, column));
    let mut children = [0u32; 3];
    assert_eq!(unsafe { mitsuami_children(window, children.as_mut_ptr(), 3) }, 3);
    assert_eq!(children, [column, item, sidebar]);
    fails(mitsuami_append_child(window, create(MitsuamiKind::Sidebar)), "one sidebar");
    // An index past its place is clamped into it.
    let first = create(MitsuamiKind::Container);
    assert!(mitsuami_insert_child(window, first, 99));
    assert_eq!(unsafe { mitsuami_children(window, children.as_mut_ptr(), 3) }, 4);
    assert_eq!(children, [column, first, item]);
    app.settle().await;
}

/// A number prop takes a finite number, but for a progress bar, where NaN
/// means it doesn't know.
#[mitsuami_test::test]
async fn number_props_take_finite_numbers(app: TestApp) {
    attach(app.ui());
    let slider = create(MitsuamiKind::Slider);
    assert!(!mitsuami_set_number(slider, MitsuamiNumberProp::Number as u32, f64::NAN));
    assert!(last_error().contains("finite"), "{}", last_error());
    assert!(!mitsuami_set_number(slider, MitsuamiNumberProp::Number as u32, f64::INFINITY));
    let bar = create(MitsuamiKind::Progress);
    assert!(mitsuami_set_number(bar, MitsuamiNumberProp::Progress as u32, f64::NAN));
    assert!(app.ui().props(NodeId::from_raw(u64::from(bar))).contains(&Prop::Progress(None)));
}

/// A tab view has a title per page and shows one of them, whatever order
/// the app adds pages, sets titles and chooses a page in.
#[mitsuami_test::test]
async fn tab_views_keep_a_title_per_page(app: TestApp) {
    attach(app.ui());
    let tabs = create(MitsuamiKind::Tabs);
    let props = || app.ui().props(NodeId::from_raw(u64::from(tabs)));
    let titles = || {
        props().iter().find_map(|p| match p {
            Prop::TabTitles(t) => Some(t.clone()),
            _ => None,
        })
    };
    let shown = || {
        props().iter().find_map(|p| match p {
            Prop::SelectedIndex(i) => Some(*i),
            _ => None,
        })
    };
    // Titles first, then pages: each page takes its title as it comes.
    let given = [str("General"), str("Advanced"), str("About")];
    assert!(unsafe { mitsuami_set_strings(tabs, MitsuamiStringsProp::TabTitles as u32, given.as_ptr(), 3) });
    assert_eq!(titles(), Some(vec![]));
    let pages: Vec<u32> = (0..2).map(|_| create(MitsuamiKind::Container)).collect();
    for page in &pages {
        assert!(mitsuami_append_child(tabs, *page));
    }
    assert_eq!(titles(), Some(vec!["General".to_string(), "Advanced".to_string()]));
    assert_eq!(shown(), Some(Some(0)));
    // A page chosen past the pages shows the first; one gone, its title too.
    assert!(mitsuami_set_index(tabs, MitsuamiIndexProp::SelectedIndex as u32, 5));
    assert_eq!(shown(), Some(Some(0)));
    assert!(mitsuami_set_index(tabs, MitsuamiIndexProp::SelectedIndex as u32, 1));
    assert!(mitsuami_destroy(pages[1]));
    assert_eq!(titles(), Some(vec!["General".to_string()]));
    assert_eq!(shown(), Some(Some(0)));
    app.mount(move || Adopt(tabs));
    app.settle().await;
}

/// Positions and sizes are numbers: NaN or an infinity, which would reach
/// the layout and the platform, is refused.
#[mitsuami_test::test]
async fn positions_and_sizes_take_finite_numbers(app: TestApp) {
    attach(app.ui());
    let column = create(MitsuamiKind::Container);
    let refused = |ok: bool| {
        assert!(!ok);
        assert!(last_error().contains("finite"), "{}", last_error());
    };
    refused(mitsuami_set_size(column, px(f32::NAN), auto()));
    refused(mitsuami_set_padding(column, px(1.0), px(f32::INFINITY), px(1.0), px(1.0)));
    refused(mitsuami_set_grow(column, f32::NAN));
    refused(mitsuami_scroll_to(column, f32::NAN, 0.0));
    refused(mitsuami_set_window_size(app.window().raw() as u32, f32::INFINITY, 300.0));
    let title = "Window";
    assert_eq!(unsafe { mitsuami_create_window(title.as_ptr(), title.len(), f32::NAN, 300.0) }, 0);
    // A frame without a position ignores the position it's given.
    assert!(mitsuami_set_window_frame(app.window().raw() as u32, false, f32::NAN, f32::NAN, 400.0, 300.0));
    // Negative margins are lengths still.
    assert!(mitsuami_set_margin(column, px(-4.0), px(0.0), px(0.0), px(0.0)));
}

/// A sidebar's selection is one of its items, or none: past them it's
/// refused, and sections that no longer reach it clear it.
#[mitsuami_test::test]
async fn a_sidebars_selection_is_one_of_its_items(app: TestApp) {
    attach(app.ui());
    let sidebar = settings_sidebar(app.window().raw() as u32, &[]);
    // General, Wi-Fi, Bluetooth.
    assert!(mitsuami_set_index(sidebar, MitsuamiIndexProp::SelectedIndex as u32, 2));
    assert!(!mitsuami_set_index(sidebar, MitsuamiIndexProp::SelectedIndex as u32, 3));
    assert!(last_error().contains("3 items"), "{}", last_error());
    let general = [sidebar_item("General", &[])];
    let one = [MitsuamiSidebarSection { title: no_str(), items: general.as_ptr(), count: 1 }];
    assert!(unsafe { mitsuami_sidebar_set_sections(sidebar, one.as_ptr(), 1) });
    assert!(app.ui().props(NodeId::from_raw(u64::from(sidebar))).contains(&Prop::SelectedIndex(None)));
    app.settle().await;
}

/// A GPU surface that takes a keyboard grab before it's in a window has
/// nothing to focus then: shown later, the core and the backend agree.
#[mitsuami_test::test]
async fn a_grab_outside_a_window_focuses_nothing(app: TestApp) {
    attach(app.ui());
    let column = create(MitsuamiKind::Container);
    let surface = create(MitsuamiKind::GpuSurface);
    assert!(mitsuami_append_child(column, surface));
    assert!(mitsuami_set_size(surface, px(100.0), px(100.0)));
    assert!(mitsuami_set_bool(surface, MitsuamiBoolProp::TakesInput as u32, true));
    assert!(mitsuami_set_bool(surface, MitsuamiBoolProp::KeyboardGrab as u32, true));
    app.settle().await;
    app.mount(move || Adopt(column));
    // The test kit checks the core and the backend agree on the focus.
    app.settle().await;
}

extern "C" fn language_heard(_user: *mut c_void, _language: *const u8, _len: usize) {}

/// Translations from text the app gives: broken Fluent, odd language tags,
/// missing messages and arguments of every kind fail or fall back, and
/// never take the app down.
#[mitsuami_test::test]
async fn odd_translations_fail_or_fall_back(app: TestApp) {
    attach(app.ui());
    assert_ne!(mitsuami_on_language_changed(language_heard, std::ptr::null_mut()), 0);
    let sources = [
        "hello = Hello, { $name }!\nfiles = { $count ->\n [one] one file\n *[other] { $count } files\n}\n",
        "broken = { $name\n",
        "= no id\n",
        "",
        "today = Today is { DATETIME($date) }.\nnum = { NUMBER($n, minimumFractionDigits: 99) }\n",
        "loop = { loop }\nself-ref = { -term }\n-term = { -term }\n",
    ];
    let tags = ["en", "pt-BR", "", "not a tag", "x-private", "ar", "zz-ZZZZ-1"];
    let mut rng = Lcg(7);
    for _ in 0..300 {
        let n = rng.below(3) as usize;
        let given: Vec<(&str, &str)> =
            (0..n).map(|_| (tags[rng.below(7) as usize], sources[rng.below(6) as usize])).collect();
        let locales: Vec<MitsuamiLocale> =
            given.iter().map(|(t, s)| MitsuamiLocale { language: str(t), source: str(s) }).collect();
        unsafe { mitsuami_set_locales(locales.as_ptr(), locales.len(), str(tags[rng.below(7) as usize])) };
        unsafe { mitsuami_set_language(str(tags[rng.below(7) as usize])) };
        let ids = ["hello", "files", "today", "num", "loop", "self-ref", "missing", "", "hello.attr"];
        let names = ["name", "count", "date", "n", ""];
        let args: Vec<MitsuamiArg> = (0..rng.below(4))
            .map(|_| MitsuamiArg {
                name: str(names[rng.below(5) as usize]),
                kind: rng.below(4),
                text: str("Ada"),
                number: [1.0, 0.0, -3.5, f64::NAN, 1e300][rng.below(5) as usize],
            })
            .collect();
        let mut out = std::ptr::null();
        let id = ids[rng.below(9) as usize];
        unsafe { mitsuami_tr(str(id), args.as_ptr(), args.len(), &mut out) };
        if rng.below(20) == 0 {
            app.settle().await;
            // Missing messages are expected here.
            app.take_l10n_errors();
        }
    }
    app.settle().await;
    app.take_l10n_errors();
}

thread_local! {
    static REENTRY: Cell<(u32, u64, u32)> = const { Cell::new((0, 0, 0)) };
}

/// Destroys the node clicked, and its parent, from its own handler.
extern "C" fn destroy_on_click(user: *mut c_void, node: u32, event: *const MitsuamiEvent) {
    if unsafe { &*event }.kind == MitsuamiEventKind::Click as u32 {
        let parent = user as usize as u32;
        let ok = mitsuami_destroy(node) && mitsuami_destroy(parent);
        HEARD.with(|h| h.borrow_mut().push(format!("destroyed from its click {ok}")));
    }
}

/// Cancels itself, and counts its runs.
extern "C" fn cancel_self(_user: *mut c_void) {
    REENTRY.with(|r| {
        let (runs, timer, n) = r.get();
        let ok = mitsuami_cancel_timer(timer);
        HEARD.with(|h| h.borrow_mut().push(format!("cancelled from itself {ok}")));
        r.set((runs + 1, timer, n));
    });
}

/// Makes the node it watches wider each time, until it's done.
extern "C" fn grow_observed(_user: *mut c_void, node: u32, width: f32, _height: f32) {
    REENTRY.with(|r| {
        let (runs, timer, n) = r.get();
        r.set((runs, timer, n + 1));
    });
    if width < 400.0 && !mitsuami_set_size(node, px(width + 50.0), px(20.0)) {
        HEARD.with(|h| h.borrow_mut().push("resize from the observer failed".into()));
    }
}

/// What a C app does from inside its callbacks, changing what called
/// them: a button destroys itself and its parent from its click, a timer
/// cancels itself, a size observer resizes what it watches.
#[mitsuami_test::test]
async fn callbacks_can_change_what_called_them(app: TestApp) {
    attach(app.ui());
    let root = create(MitsuamiKind::Container);
    let row = create(MitsuamiKind::Container);
    let button = create(MitsuamiKind::Button);
    set_text(button, MitsuamiTextProp::Label, "Remove me");
    assert!(mitsuami_append_child(row, button));
    assert!(mitsuami_append_child(root, row));
    assert!(mitsuami_on_event(button, destroy_on_click, row as usize as *mut c_void));
    let watched = create(MitsuamiKind::Container);
    assert!(mitsuami_set_size(watched, px(100.0), px(20.0)));
    assert!(mitsuami_append_child(root, watched));
    app.mount(move || Adopt(root));
    app.settle().await;

    heard();
    app.get_by_role(Role::Button, "Remove me").click().await;
    app.settle().await;
    assert_eq!(heard(), ["destroyed from its click true"]);
    assert!(!mitsuami_exists(button) && !mitsuami_exists(row));

    let timer = mitsuami_set_timer(1, true, cancel_self, std::ptr::null_mut());
    REENTRY.with(|r| r.set((0, timer, 0)));
    for _ in 0..5 {
        app.advance(std::time::Duration::from_millis(1)).await;
    }
    assert_eq!(heard(), ["cancelled from itself true"]);
    assert_eq!(REENTRY.with(|r| r.get().0), 1, "the timer ran once, then cancelled itself");

    let observer = mitsuami_observe_size(watched, grow_observed, std::ptr::null_mut());
    assert_ne!(observer, 0);
    for _ in 0..10 {
        app.settle().await;
    }
    assert!(frame_of(watched)[2] >= 400.0, "{:?}", frame_of(watched));
    assert!(mitsuami_unobserve(observer));
}

/// Builds a row, and changes the list's keys while it does, once.
extern "C" fn build_row_and_change_keys(_user: *mut c_void, list: u32, key: *const u8, len: usize) -> u32 {
    let key = std::str::from_utf8(unsafe { std::slice::from_raw_parts(key, len) }).unwrap().to_string();
    if key == "b" {
        let keys = strs(&["a", "c"]);
        let ok = unsafe { mitsuami_list_set_keys(list, keys.as_ptr(), keys.len()) };
        HEARD.with(|h| h.borrow_mut().push(format!("keys from a row {ok}")));
    }
    let text = create(MitsuamiKind::Text);
    set_text(text, MitsuamiTextProp::Text, &format!("Row {key}"));
    text
}

/// Destroys the list whose selection changed.
extern "C" fn destroy_on_selection(_user: *mut c_void, list: u32) {
    let ok = mitsuami_destroy(list);
    HEARD.with(|h| h.borrow_mut().push(format!("destroyed from its selection {ok}")));
}

/// A list's callbacks change the list: a row builder changes its keys, a
/// selection handler destroys it. Each works, or fails and says so, and
/// the app goes on.
#[mitsuami_test::test]
async fn list_callbacks_can_change_their_list(app: TestApp) {
    attach(app.ui());
    heard();
    let callbacks = |build_row, selection_changed| MitsuamiListCallbacks {
        build_row,
        release_row,
        selection_changed,
        activated,
        user: std::ptr::null_mut(),
        moves: 0,
        moved,
        still: 1,
    };
    let list = mitsuami_create_list(callbacks(build_row_and_change_keys, selection_changed));
    assert!(mitsuami_set_size(list, px(200.0), px(200.0)));
    let keys = strs(&["a", "b", "c"]);
    assert!(unsafe { mitsuami_list_set_keys(list, keys.as_ptr(), keys.len()) });
    let other = mitsuami_create_list(callbacks(build_row, destroy_on_selection));
    assert!(mitsuami_set_size(other, px(200.0), px(200.0)));
    assert!(unsafe { mitsuami_list_set_keys(other, keys.as_ptr(), keys.len()) });
    let column = create(MitsuamiKind::Container);
    assert!(mitsuami_append_child(column, list));
    assert!(mitsuami_append_child(column, other));
    app.mount(move || Adopt(column));
    app.settle().await;
    app.settle().await;
    assert_eq!(heard(), ["keys from a row true", "released"]);
    assert!(app.get_by_role(Role::ListItem, "Row c").exists());

    app.get_by_role(Role::ListItem, "Repository a").select().await;
    app.settle().await;
    assert_eq!(heard(), ["destroyed from its selection true", "released", "released", "released"]);
    assert!(!mitsuami_exists(other));
}

thread_local! {
    static DRAWS: Cell<u32> = const { Cell::new(0) };
}

/// Draws, and while it draws resizes itself and retitles another node.
extern "C" fn draw_and_change(user: *mut c_void, node: u32, canvas: *mut MitsuamiCanvas, width: f32, height: f32) {
    let n = DRAWS.with(|d| d.replace(d.get() + 1)) + 1;
    let black = MitsuamiColor { semantic: 0, r: 0, g: 0, b: 0, a: 255 };
    unsafe { mitsuami_canvas_rect(canvas, 0.0, 0.0, width, height, 0.0, 0.0, black) };
    if n < 4 {
        let ok = mitsuami_drawn_set_size(node, 40.0 + n as f32 * 10.0, 20.0);
        let label = user as usize as u32;
        let text = format!("drawn {n}");
        let ok = ok && unsafe { mitsuami_set_text(label, MitsuamiTextProp::Text as u32, text.as_ptr(), text.len()) };
        HEARD.with(|h| {
            h.borrow_mut().push(format!("changed from draw {ok} {}", if ok { String::new() } else { last_error() }))
        });
    }
}

/// A drawn widget's draw callback can't change the tree while the platform
/// draws: those calls fail and say why, and the widget goes on drawing.
/// (Reaching the core from there broke its reactive runtime: the widget
/// never drew again.)
#[mitsuami_test::test]
async fn a_draw_callback_cant_change_the_tree(app: TestApp) {
    attach(app.ui());
    heard();
    DRAWS.with(|d| d.set(0));
    let label = create(MitsuamiKind::Text);
    set_text(label, MitsuamiTextProp::Text, "not drawn");
    let callbacks = MitsuamiDrawnCallbacks { draw: draw_and_change, user: label as usize as *mut c_void };
    let drawn = unsafe { mitsuami_create_drawn(str("Changing"), callbacks, 40.0, 20.0) };
    let column = create(MitsuamiKind::Container);
    assert!(mitsuami_append_child(column, drawn));
    assert!(mitsuami_append_child(column, label));
    app.mount(move || Adopt(column));
    for _ in 0..6 {
        app.settle().await;
        assert!(mitsuami_drawn_redraw(drawn));
    }
    app.settle().await;
    assert_eq!(DRAWS.with(|d| d.get()), 7, "a draw, then one per redraw");
    let refused = heard();
    assert_eq!(refused.len(), 3);
    assert!(
        refused.iter().all(|r| r.starts_with("changed from draw false called from a draw callback")),
        "{refused:?}"
    );
    assert_eq!(frame_of(drawn)[3], 20.0);
}

/// Releases a row by destroying it, and notes it on another node.
extern "C" fn release_and_destroy(user: *mut c_void, _list: u32, row: u32) {
    let note = user as usize as u32;
    let text = "released";
    let ok = mitsuami_destroy(row)
        && unsafe { mitsuami_set_text(note, MitsuamiTextProp::Text as u32, text.as_ptr(), text.len()) };
    HEARD.with(|h| h.borrow_mut().push(format!("release {ok} {}", if ok { String::new() } else { last_error() })));
}

/// A release callback can destroy the row it's given and change other
/// nodes, as a C app frees what it made.
#[mitsuami_test::test]
async fn release_callbacks_can_destroy_their_rows(app: TestApp) {
    attach(app.ui());
    heard();
    let note = create(MitsuamiKind::Text);
    let list = mitsuami_create_list(MitsuamiListCallbacks {
        build_row,
        release_row: release_and_destroy,
        selection_changed,
        activated,
        user: note as usize as *mut c_void,
        moves: 0,
        moved,
        still: 1,
    });
    assert!(mitsuami_set_size(list, px(200.0), px(200.0)));
    let keys = strs(&["a", "b", "c"]);
    assert!(unsafe { mitsuami_list_set_keys(list, keys.as_ptr(), keys.len()) });
    let column = create(MitsuamiKind::Container);
    assert!(mitsuami_append_child(column, list));
    assert!(mitsuami_append_child(column, note));
    app.mount(move || Adopt(column));
    app.settle().await;
    let fewer = strs(&["a"]);
    assert!(unsafe { mitsuami_list_set_keys(list, fewer.as_ptr(), fewer.len()) });
    app.settle().await;
    assert_eq!(heard(), ["release true ", "release true "]);
    assert!(mitsuami_destroy(list));
    app.settle().await;
    assert_eq!(heard(), ["release true "]);
}

/// Rewrites the field's own text in upper case, as an input mask does.
extern "C" fn upper_case_on_change(_user: *mut c_void, node: u32, event: *const MitsuamiEvent) {
    let event = unsafe { &*event };
    if event.kind != MitsuamiEventKind::Changed as u32 {
        return;
    }
    let text = std::str::from_utf8(unsafe { std::slice::from_raw_parts(event.text, event.text_len) }).unwrap();
    HEARD.with(|h| h.borrow_mut().push(format!("changed {text}")));
    let upper = text.to_uppercase();
    if upper != text {
        unsafe { mitsuami_set_text(node, MitsuamiTextProp::Value as u32, upper.as_ptr(), upper.len()) };
    }
}

/// A field's change handler can set the field's own text: it isn't told of
/// its own change, so it doesn't loop.
#[mitsuami_test::test]
async fn a_change_handler_can_set_its_own_field(app: TestApp) {
    attach(app.ui());
    heard();
    let field = create(MitsuamiKind::TextInput);
    set_text(field, MitsuamiTextProp::A11yLabel, "Code");
    assert!(mitsuami_on_event(field, upper_case_on_change, std::ptr::null_mut()));
    app.mount(move || Adopt(field));
    app.settle().await;
    app.get_by_label("Code").fill("abc").await;
    app.settle().await;
    assert_eq!(app.get_by_label("Code").value().as_deref(), Some("ABC"));
    let heard = heard();
    assert!(heard.len() <= 3, "the handler wasn't told of its own changes: {heard:?}");
}

/// A dialog's window closed before it was answered: the answer still comes
/// to the callback (a C app frees what it gave), and nothing breaks.
#[mitsuami_test::test]
async fn dialogs_answer_after_their_window_is_gone(app: TestApp) {
    attach(app.ui());
    heard();
    let title = "Doomed";
    let window = unsafe { mitsuami_create_window(title.as_ptr(), title.len(), 300.0, 200.0) };
    let buttons = strs(&["OK"]);
    assert!(unsafe {
        mitsuami_alert(window, str("Sure?"), str(""), buttons.as_ptr(), 1, 0, -1, alert_answer, std::ptr::null_mut())
    });
    assert!(unsafe {
        mitsuami_open_file(window, str("Open"), false, false, str(""), open_answer, std::ptr::null_mut())
    });
    app.settle().await;
    assert!(mitsuami_destroy(window));
    app.settle().await;
    if let Some(alert) = app.services().take_alert() {
        alert.respond(0);
    }
    if let Some(open) = app.services().take_open_file() {
        open.respond(None);
    }
    app.settle().await;
    assert_eq!(heard(), ["button 0", "paths "]);
}

/// A render thread reads a GPU surface's size while the UI thread destroys
/// the surface's node: the handle answers until it's released, then says
/// it's unknown; nothing in between breaks.
#[mitsuami_test::test]
async fn a_surface_handle_outlives_its_node_until_released(app: TestApp) {
    attach(app.ui());
    let gpu = create(MitsuamiKind::GpuSurface);
    assert!(mitsuami_set_size(gpu, px(120.0), px(80.0)));
    assert!(mitsuami_on_event(gpu, surface_events, std::ptr::null_mut()));
    app.mount(move || Adopt(gpu));
    app.settle().await;
    let (handle, _, _) = SURFACE.with(|s| s.get());
    assert_ne!(handle, 0);

    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let reader = {
        let stop = stop.clone();
        std::thread::spawn(move || {
            let (mut answered, mut unknown) = (0u32, 0u32);
            while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                let mut size = [0f32; 3];
                if unsafe { mitsuami_surface_size(handle, size.as_mut_ptr()) } {
                    answered += 1;
                } else {
                    unknown += 1;
                }
            }
            (answered, unknown)
        })
    };
    std::thread::sleep(std::time::Duration::from_millis(5));
    assert!(mitsuami_destroy(gpu));
    app.settle().await;
    std::thread::sleep(std::time::Duration::from_millis(5));
    // Still known after its node went, until released.
    let mut size = [0f32; 3];
    assert!(unsafe { mitsuami_surface_size(handle, size.as_mut_ptr()) });
    assert!(mitsuami_surface_release(handle));
    std::thread::sleep(std::time::Duration::from_millis(5));
    stop.store(true, std::sync::atomic::Ordering::Relaxed);
    let (answered, unknown) = reader.join().unwrap();
    assert!(answered > 0 && unknown > 0, "{answered} answered, {unknown} unknown");
    assert!(!unsafe { mitsuami_surface_size(handle, size.as_mut_ptr()) });
    assert!(!mitsuami_surface_release(handle));
}
