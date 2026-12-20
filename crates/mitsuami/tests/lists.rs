//! `List`: the rows the platform shows are mounted, and only those; rows
//! keep their identity and state across data changes; selection,
//! activation, keyboard navigation and scrolling to a row.
//!
//! Rows here are 20px high, in a 100px list: 5 rows show. Which others the
//! platform prepares is its business (headless prepares none, AppKit a
//! few, GTK about 200), so the suite checks what every platform does: the
//! rows in view are mounted, and rows far away aren't. It runs natively as well, so it only
//! relies on sizes the rows set themselves.

use mitsuami::core::UiCore;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use mitsuami::core::{Command, Prop};
use mitsuami::prelude::*;
use mitsuami_test::prelude::*;

#[derive(Clone, PartialEq, Debug)]
struct Item {
    id: u32,
    name: String,
}

fn items(n: u32) -> Vec<Item> {
    (0..n).map(|id| Item { id, name: format!("Item {id}") }).collect()
}

fn names(app: &TestApp) -> Vec<String> {
    app.a11y_tree().walk().into_iter().filter(|n| n.role == Role::ListItem).filter_map(|n| n.name.clone()).collect()
}

fn mounted(app: &TestApp, id: u32) -> bool {
    names(app).contains(&format!("Item {id}"))
}

/// The rows in view, top to bottom.
fn in_view(app: &TestApp) -> Vec<u32> {
    app.a11y_tree()
        .walk()
        .into_iter()
        .filter(|n| n.role == Role::ListItem && app.ui().visible_rect(n.id).is_some_and(|r| !r.size.is_empty()))
        .filter_map(|n| n.name.as_deref()?.strip_prefix("Item ")?.parse().ok())
        .collect()
}

/// Mounted, and in view.
fn shows(app: &TestApp, id: u32) -> bool {
    mounted(app, id) && app.get_by_role(Role::ListItem, format!("Item {id}")).is_visible()
}

fn row(name: String, height: f32) -> Container {
    Container::new().height(height).child(Text::new(name))
}

fn simple_list(data: Signal<Vec<Item>>) -> List<Item, u32> {
    List::new(data, |i: &Item| i.id, |i| row(i.name, 20.0)).height(100).test_id("list")
}

/// Where a row is, leaving out its width: the platform's scroll bars may
/// take some from the rows.
fn place(app: &TestApp, name: &str) -> (f32, f32, f32) {
    let frame = app.get_by_role(Role::ListItem, name).frame();
    (frame.x(), frame.y(), frame.height())
}

#[mitsuami_test::test]
async fn only_the_rows_near_the_viewport_are_mounted(app: TestApp) {
    let data = signal(items(1000));
    app.mount(move || simple_list(data));
    app.settle().await;

    assert!((0..5).all(|id| shows(&app, id)), "the 5 rows in view");
    assert!(!shows(&app, 5));
    assert!(names(&app).len() < 250, "{} rows mounted", names(&app).len());
    assert!(!mounted(&app, 500));
    assert_eq!(place(&app, "Item 3"), (0.0, 60.0, 20.0));
}

#[mitsuami_test::test]
async fn items_sharing_a_key_each_get_a_row(app: TestApp) {
    // A key that comes twice gets a second row, as `For` does, and keeps it
    // through later updates instead of the two sharing one.
    let data = signal(vec![(1u32, "a"), (1, "b"), (2, "c")]);
    app.mount(move || {
        List::new(data, |i: &(u32, &'static str)| i.0, |i| Container::new().height(20).child(Text::new(i.1)))
            .height(100)
    });
    app.settle().await;
    assert_eq!(names(&app), ["a", "b", "c"]);
    data.set(vec![(1, "a"), (1, "b"), (2, "c"), (3, "d")]);
    app.settle().await;
    assert_eq!(names(&app), ["a", "b", "c", "d"]);
}

#[mitsuami_test::test]
async fn scrolling_mounts_the_rows_coming_into_view_and_drops_the_rest(app: TestApp) {
    let data = signal(items(1000));
    app.mount(move || simple_list(data));
    app.settle().await;

    // Far down: which rows exactly depends on the platform's guesses for
    // the rows it skipped (AppKit approximates long tables).
    app.get_by_test_id("list").scroll_by(0.0, 10_000.0).await;

    let rows = in_view(&app);
    assert!(rows.len() >= 5 && rows[0] > 400, "rows in view: {rows:?}");
    assert!(rows.windows(2).all(|w| w[1] == w[0] + 1), "rows in view: {rows:?}");
    let top = app.get_by_role(Role::ListItem, format!("Item {}", rows[0])).frame();
    assert!(top.y() <= 0.0 && top.y() + top.height() > 0.0, "the first covers the top edge, in window coordinates");
    // Far from the view, gone with its native widgets. (Not row 0: GTK
    // keeps its cursor row, and selected rows, bound wherever it scrolls.)
    assert!(!mounted(&app, 250), "gone, with its native widgets");

    // To the end: the last row sits on the list's bottom edge. (The offset
    // is the platform's: it depends on its guesses for the rows skipped.)
    app.get_by_test_id("list").scroll_by(0.0, 1e6).await;
    assert!((995..1000).all(|id| shows(&app, id)));
    let (list, last) = (app.get_by_test_id("list").frame(), app.get_by_role(Role::ListItem, "Item 999").frame());
    assert_eq!(last.y() + last.height(), list.y() + list.height());
}

/// A row with local state (its checkbox) and a cleanup counter.
fn stateful_list(data: Signal<Vec<Item>>, disposed: Rc<Cell<u32>>) -> List<Item, u32> {
    List::new(
        data,
        |i: &Item| i.id,
        move |i| {
            let done = signal(false);
            let disposed = disposed.clone();
            on_cleanup(move || disposed.set(disposed.get() + 1));
            Row::new().height(20).child(Checkbox::new(i.name).bind(done))
        },
    )
    .height(100)
}

#[mitsuami_test::test]
async fn rows_keep_their_state_when_the_data_changes(app: TestApp) {
    let data = signal(items(20));
    let disposed = Rc::new(Cell::new(0));
    let d = disposed.clone();
    app.mount(move || stateful_list(data, d));
    app.get_by_role(Role::Checkbox, "Item 2").click().await;
    let checkbox = app.get_by_role(Role::Checkbox, "Item 2").id();

    data.update(|items| items.insert(0, Item { id: 100, name: "New".into() }));
    app.settle().await;

    // The same row, with its state. (Where it is now is the platform's
    // call: GTK keeps the rows in view where they were.)
    let item_2 = app.get_by_role(Role::Checkbox, "Item 2");
    assert_eq!(item_2.id(), checkbox);
    assert!(item_2.is_checked());

    let before = disposed.get();
    data.update(|items| items.retain(|i| i.id != 2));
    app.settle().await;
    app.expect(by_role(Role::Checkbox, "Item 2")).not_to_exist().await;
    // Its row was disposed (with any others the platform let go).
    assert!(disposed.get() > before, "its row was disposed");
}

/// The rows commands sent to the platform's list: whole orders and splices.
fn rows_sent(app: &TestApp) -> Vec<Command> {
    app.take_command_log()
        .into_iter()
        .filter(|c| matches!(c, Command::SpliceRows { .. } | Command::SetProp { prop: Prop::Rows(_), .. }))
        .collect()
}

#[mitsuami_test::test]
async fn a_store_s_rows_change_by_splices_and_keep_their_state(app: TestApp) {
    let store = RowStore::from(items(20));
    let disposed = Rc::new(Cell::new(0));
    let (s, d) = (store.clone(), disposed.clone());
    app.mount(move || {
        List::from_store(
            s,
            |i: &Item| i.id,
            move |i| {
                let done = signal(false);
                let disposed = d.clone();
                on_cleanup(move || disposed.set(disposed.get() + 1));
                Row::new().height(20).child(Checkbox::new(i.name).bind(done))
            },
        )
        .height(100)
    });
    app.get_by_role(Role::Checkbox, "Item 2").click().await;
    let checkbox = app.get_by_role(Role::Checkbox, "Item 2").id();
    rows_sent(&app);

    // A row at the top: the platform gets that one row, not twenty-one, and
    // the rows that stay keep theirs, with their state.
    store.insert(0, Item { id: 100, name: "New".into() });
    app.settle().await;
    let sent = rows_sent(&app);
    assert!(
        matches!(sent.as_slice(), [Command::SpliceRows { at: 0, remove: 0, insert, .. }] if insert.len() == 1),
        "{sent:?}"
    );
    let item_2 = app.get_by_role(Role::Checkbox, "Item 2");
    assert_eq!(item_2.id(), checkbox);
    assert!(item_2.is_checked());

    // One last.
    store.push(Item { id: 200, name: "Last".into() });
    app.settle().await;
    let sent = rows_sent(&app);
    assert!(
        matches!(sent.as_slice(), [Command::SpliceRows { at: 21, remove: 0, insert, .. }] if insert.len() == 1),
        "{sent:?}"
    );

    // An item replaced by one with its key keeps its row: nothing to send.
    assert_eq!(store.get(3).map(|i| i.id), Some(2));
    store.replace(3, Item { id: 2, name: "Item 2".into() });
    app.settle().await;
    assert_eq!(rows_sent(&app), []);
    assert_eq!(app.get_by_role(Role::Checkbox, "Item 2").id(), checkbox);

    // One gone: its row goes with it.
    let before = disposed.get();
    store.remove(3);
    app.settle().await;
    let sent = rows_sent(&app);
    assert!(
        matches!(sent.as_slice(), [Command::SpliceRows { at: 3, remove: 1, insert, .. }] if insert.is_empty()),
        "{sent:?}"
    );
    app.expect(by_role(Role::Checkbox, "Item 2")).not_to_exist().await;
    assert!(disposed.get() > before, "its row was disposed");
    assert_eq!(store.len(), 21);
}

#[mitsuami_test::test]
async fn a_store_s_row_that_goes_leaves_the_selection(app: TestApp) {
    let store = RowStore::from(items(10));
    let selected = signal(vec![4u32]);
    let s = store.clone();
    app.mount(move || {
        List::from_store(s, |i: &Item| i.id, |i| row(i.name, 20.0)).selected(selected).height(100).test_id("list")
    });
    app.settle().await;
    assert!(app.get_by_role(Role::ListItem, "Item 4").node().selected == Some(true));
    // Removing it deselects it, and the app hears so; the others go on.
    store.remove(4);
    store.push(Item { id: 50, name: "Item 50".into() });
    app.settle().await;
    assert_eq!(selected.get(), Vec::<u32>::new());
    selected.set(vec![5]);
    app.settle().await;
    assert!(app.get_by_role(Role::ListItem, "Item 5").node().selected == Some(true));
    // The keys move through the rows as they are after the splices: with
    // a row put in before the selected one and one right after it, Down
    // goes to the one after, which the rows before the splices didn't have.
    store.insert(4, Item { id: 60, name: "Item 60".into() });
    store.insert(6, Item { id: 70, name: "Item 70".into() });
    app.settle().await;
    app.get_by_test_id("list").press(Key::Down).await;
    assert_eq!(selected.get(), [70]);
}

/// Many rows spliced in at once keep the rows selected, shown and heard:
/// WinUI replaces all its items past a few dozen, which clears the view's
/// selection, so the backend shows it again. The mirror check after each
/// settle compares it with what the platform shows.
#[mitsuami_test::test]
async fn many_rows_spliced_in_keep_the_selection(app: TestApp) {
    let store = RowStore::from(items(10));
    let selected = signal(vec![2u32, 7]);
    let s = store.clone();
    app.mount(move || {
        List::from_store(s, |i: &Item| i.id, |i| row(i.name, 20.0))
            .selected(selected)
            .selection_mode(SelectionMode::Multiple)
            .height(100)
    });
    app.settle().await;
    store.splice(5..5, (100..300).map(|id| Item { id, name: format!("Item {id}") }));
    app.settle().await;
    assert_eq!(store.len(), 210);
    assert_eq!(selected.get(), [2, 7]);
    assert!(app.get_by_role(Role::ListItem, "Item 2").node().selected == Some(true));
}

#[mitsuami_test::test]
async fn unmounting_releases_every_row(app: TestApp) {
    let data = signal(items(1000));
    let disposed = Rc::new(Cell::new(0));
    let d = disposed.clone();
    app.mount(move || stateful_list(data, d));
    app.settle().await;
    let rows = app.a11y_tree().walk().into_iter().filter(|n| n.role == Role::ListItem).count() as u32;
    assert!(rows < 250, "{rows} rows mounted");

    app.unmount();

    assert_eq!(app.native_node_count(), 0);
    assert_eq!(disposed.get(), rows, "every mounted row, and only those, had state");
}

#[mitsuami_test::test]
async fn a_row_that_removes_its_own_item_goes(app: TestApp) {
    // Item 3's row takes its item out of the data as it's built, before
    // the list has put it in place.
    let data = signal(items(20));
    let disposed = Rc::new(Cell::new(0));
    let d = disposed.clone();
    app.mount(move || {
        List::new(
            data,
            |i: &Item| i.id,
            move |i| {
                if i.id == 3 {
                    untrack(|| data.update(|items| items.retain(|i| i.id != 3)));
                    let d = d.clone();
                    on_cleanup(move || d.set(d.get() + 1));
                }
                row(i.name, 20.0)
            },
        )
        .height(100)
    });
    app.settle().await;

    assert!(!mounted(&app, 3));
    assert_eq!(disposed.get(), 1, "its row was disposed");
    assert!(shows(&app, 4));

    data.update(|items| {
        items.remove(0);
    });
    app.settle().await;
    assert!(!mounted(&app, 0));
    assert!(shows(&app, 5));
}

#[mitsuami_test::test]
async fn the_selection_binds_both_ways(app: TestApp) {
    let data = signal(items(1000));
    let selected = signal(Vec::<u32>::new());
    app.mount(move || simple_list(data).selected(selected));

    app.get_by_role(Role::ListItem, "Item 3").select().await;
    assert_eq!(selected.get(), [3]);
    assert!(app.get_by_role(Role::ListItem, "Item 3").node().selected == Some(true));

    selected.set(vec![1]);
    app.settle().await;
    assert!(app.get_by_role(Role::ListItem, "Item 1").node().selected == Some(true));
    assert!(app.get_by_role(Role::ListItem, "Item 3").node().selected == Some(false));

    // Removing a selected row deselects it, as native lists do.
    data.update(|items| items.retain(|i| i.id != 1));
    app.settle().await;
    assert_eq!(selected.get(), Vec::<u32>::new());
}

/// Adding a row keeps the rows selected, as a Ctrl or Cmd click does; a
/// list that selects one row at a time doesn't take it. The selection's
/// order is the platform's (row order on most, the row added first on
/// Kirigami), so it's compared as a set.
#[mitsuami_test::test]
async fn a_row_added_to_the_selection_keeps_the_others(app: TestApp) {
    let data = signal(items(10));
    let selected = signal(Vec::<u32>::new());
    let mode = signal(SelectionMode::Multiple);
    app.mount(move || simple_list(data).selected(selected).selection_mode(mode));
    let sorted = || {
        let mut ids = selected.get();
        ids.sort();
        ids
    };

    app.get_by_role(Role::ListItem, "Item 1").select().await;
    app.get_by_role(Role::ListItem, "Item 4").add_to_selection().await;
    assert_eq!(sorted(), [1, 4]);
    app.get_by_role(Role::ListItem, "Item 2").add_to_selection().await;
    assert_eq!(sorted(), [1, 2, 4]);
    for id in [1, 2, 4] {
        assert!(app.get_by_role(Role::ListItem, format!("Item {id}")).node().selected == Some(true));
    }
    // A row already selected stays so, and the others too.
    app.get_by_role(Role::ListItem, "Item 4").add_to_selection().await;
    assert_eq!(sorted(), [1, 2, 4]);
    // Selecting replaces them all again.
    app.get_by_role(Role::ListItem, "Item 3").select().await;
    assert_eq!(selected.get(), [3]);

    mode.set(SelectionMode::Single);
    app.settle().await;
    let row = app.get_by_role(Role::ListItem, "Item 0").id();
    let refused = Err(mitsuami::core::ActionError::Unsupported);
    assert_eq!(app.ui().core().perform(row, &A11yAction::AddToSelection), refused);
}

#[mitsuami_test::test]
async fn lists_without_a_selection_cant_select(app: TestApp) {
    let data = signal(items(10));
    app.mount(move || simple_list(data));
    app.settle().await;
    let row = app.get_by_role(Role::ListItem, "Item 1").id();
    assert_eq!(app.ui().core().perform(row, &A11yAction::Select), Err(mitsuami::core::ActionError::Unsupported));
}

#[mitsuami_test::test]
async fn changing_the_selection_mode_keeps_what_it_can_hold(app: TestApp) {
    let data = signal(items(10));
    let selected = signal(vec![1]);
    let mode = signal(SelectionMode::Single);
    app.mount(move || simple_list(data).selected(selected).selection_mode(mode));
    app.settle().await;
    let is_selected = |id: u32| app.get_by_role(Role::ListItem, format!("Item {id}")).node().selected == Some(true);

    // A mode that holds more keeps the selection, except on WinUI: XAML
    // clears it on every mode change.
    mode.set(SelectionMode::Multiple);
    app.settle().await;
    let kept = selected.get();
    assert!(kept == [1] || kept.is_empty(), "kept {kept:?}");
    selected.set(vec![1, 3]);
    app.settle().await;
    assert!(is_selected(1) && is_selected(3));

    // One that holds fewer keeps what the platform keeps: AppKit the row
    // selected last, GTK, Qt and headless the first, WinUI none.
    mode.set(SelectionMode::Single);
    app.settle().await;
    let kept = selected.get();
    assert!(kept.is_empty() || kept == [1] || kept == [3], "kept {kept:?}");
    for id in [1, 3] {
        assert_eq!(is_selected(id), kept.contains(&id));
    }

    selected.set(vec![2]);
    mode.set(SelectionMode::None);
    app.settle().await;
    assert_eq!(selected.get(), Vec::<u32>::new());
    assert!(!is_selected(2));
    let row = app.get_by_role(Role::ListItem, "Item 2").id();
    assert_eq!(app.ui().core().perform(row, &A11yAction::Select), Err(mitsuami::core::ActionError::Unsupported));
}

#[mitsuami_test::test]
async fn activating_a_row_reports_its_key(app: TestApp) {
    let data = signal(items(1000));
    let activated = Rc::new(RefCell::new(Vec::new()));
    let a = activated.clone();
    app.mount(move || simple_list(data).on_activate(move |id| a.borrow_mut().push(id)));

    app.get_by_role(Role::ListItem, "Item 3").click().await;

    assert_eq!(*activated.borrow(), [3]);
}

#[mitsuami_test::test]
async fn the_keyboard_moves_the_selection_and_shows_it(app: TestApp) {
    let data = signal(items(1000));
    let selected = signal(Vec::<u32>::new());
    let activated = Rc::new(RefCell::new(Vec::new()));
    let a = activated.clone();
    app.mount(move || simple_list(data).selected(selected).on_activate(move |id| a.borrow_mut().push(id)));
    let list = app.get_by_test_id("list");

    list.press(Key::Down).await;
    list.press(Key::Down).await;
    assert_eq!(selected.get(), [1]);
    list.press(Key::Enter).await;
    assert_eq!(*activated.borrow(), [1]);

    assert!(list.is_focused());

    // Whether Home and End also select is the platform's call (AppKit's
    // lists only scroll); they always go to the end and back.
    list.press(Key::End).await;
    assert!(app.get_by_role(Role::ListItem, "Item 999").is_visible());
    list.press(Key::Home).await;
    assert!(app.get_by_role(Role::ListItem, "Item 0").is_visible());
}

#[mitsuami_test::test]
async fn an_app_that_always_has_a_row_keeps_the_one_chosen(app: TestApp) {
    // The app chooses the first row whenever none is (2ksbox's machines).
    // Win32's list view moves a selection as two changes, all rows cleared
    // and then the new one set: reported one by one, the app answered the
    // empty one, and the list showed the first row while the app had the
    // one chosen.
    let data = signal(items(10));
    let selected = signal(vec![0u32]);
    app.mount(move || {
        effect(move || {
            if selected.get().is_empty() {
                selected.set(vec![0]);
            }
        });
        simple_list(data).selected(selected).selection_mode(SelectionMode::Single)
    });
    let list = app.get_by_test_id("list");

    list.press(Key::Down).await;
    assert_eq!(selected.get(), [1]);
    list.press(Key::Down).await;
    assert_eq!(selected.get(), [2]);
}

#[mitsuami_test::test]
async fn a_handle_scrolls_to_rows_that_arent_mounted(app: TestApp) {
    let data = signal(items(1000));
    let handle = ListHandle::new();
    let h = handle.clone();
    app.mount(move || simple_list(data).handle(h));
    app.settle().await;

    handle.scroll_to(&500);
    app.settle().await;

    let row = app.get_by_role(Role::ListItem, "Item 500");
    assert!(row.is_visible());
    // Scrolled just enough: it's the last row in view (to within float
    // rounding, ten thousand points down).
    assert!((row.frame().y() - 80.0).abs() < 0.01, "at {}", row.frame().y());
}

#[mitsuami_test::test]
async fn a_handle_scrolls_to_rows_coming_in_the_same_change(app: TestApp) {
    let data = signal(items(10));
    let handle = ListHandle::new();
    let h = handle.clone();
    app.mount(move || simple_list(data).handle(h));
    app.settle().await;

    // Before the list's effect takes the items, as an app's effect
    // reacting to the same change can be.
    batch(|| {
        data.set(items(1000));
        handle.scroll_to(&500);
    });
    app.settle().await;
    let row = app.get_by_role(Role::ListItem, "Item 500");
    assert!(row.is_visible());
    assert!((row.frame().y() - 80.0).abs() < 0.01, "at {}", row.frame().y());
}

#[mitsuami_test::test]
async fn rows_are_as_high_as_their_content(app: TestApp) {
    // Every third row is twice as high.
    let data = signal(items(30));
    app.mount(move || {
        List::new(data, |i: &Item| i.id, |i| row(i.name, if i.id.is_multiple_of(3) { 40.0 } else { 20.0 }))
            .height(200)
            .test_id("list")
    });
    app.settle().await;

    assert_eq!(place(&app, "Item 0"), (0.0, 0.0, 40.0));
    // A Win32 list view's rows are all one height: the highest row's, the
    // lower ones centred in it.
    if app.backend_name() == "win32" {
        assert_eq!(place(&app, "Item 1"), (0.0, 50.0, 20.0));
        assert_eq!(place(&app, "Item 3"), (0.0, 120.0, 40.0));
        return;
    }
    assert_eq!(place(&app, "Item 1"), (0.0, 40.0, 20.0));
    assert_eq!(place(&app, "Item 3"), (0.0, 80.0, 40.0));

    // At the end, the last row sits on the list's bottom edge, however
    // high the platform guessed the rows it skipped.
    app.get_by_test_id("list").scroll_by(0.0, 1e6).await;
    let list = app.get_by_test_id("list").frame();
    let last = app.get_by_role(Role::ListItem, "Item 29").frame();
    assert_eq!((last.height(), last.y() + last.height()), (20.0, list.y() + list.height()));
}

#[mitsuami_test::test]
async fn rows_mount_in_view_macro_form(app: TestApp) {
    let data = signal(items(100));
    let selected = signal(Vec::<u32>::new());
    app.mount(move || {
        view! {
            <List each=data key=|i: &Item| i.id selected=selected height=100 let:item>
                <Container height=20><Text>{item.name}</Text></Container>
            </List>
        }
    });
    app.get_by_role(Role::ListItem, "Item 2").select().await;
    assert_eq!(selected.get(), [2]);
    assert!((0..5).all(|id| shows(&app, id)));
}

#[mitsuami_test::test]
async fn the_a11y_tree_shows_a_list_of_rows(app: TestApp) {
    let data = signal(items(3));
    let selected = signal(vec![1u32]);
    app.mount(move || simple_list(data).selected(selected));
    app.assert_a11y_snapshot("list");
}

/// A frame takes room from the rows (on platforms that draw one), and rows
/// are laid out at what's left.
#[mitsuami_test::test]
async fn a_framed_lists_rows_fit_inside_it(app: TestApp) {
    let data = signal(items(3));
    app.mount(move || simple_list(data).list_style(ListStyle::Framed));
    app.settle().await;

    let list = app.get_by_test_id("list").frame();
    let row = app.get_by_role(Role::ListItem, "Item 0").frame();
    assert!(row.width() <= list.width(), "a {}px row in a {}px list", row.width(), list.width());
}

/// A list shorter than the platform's scroll bar is as high as the core
/// made it: GTK's scroll bar is at least 58 px high, and its scrolled window
/// had been as high, over what's under the list (SourceGit's sidebar, with
/// one branch). It scrolls without a scroll bar there.
#[mitsuami_test::test(core)]
async fn a_list_shorter_than_a_scroll_bar_keeps_its_height(app: TestApp) {
    let data = signal(items(1));
    #[cfg(all(target_os = "linux", not(feature = "kde")))]
    let seen: Rc<RefCell<Option<mitsuami::gtk::gtk::ListView>>> = Rc::default();
    #[cfg(all(target_os = "linux", not(feature = "kde")))]
    let tweak = {
        let seen = seen.clone();
        mitsuami::gtk::tweak(move |v: &mitsuami::gtk::gtk::ListView| *seen.borrow_mut() = Some(v.clone()))
    };
    #[cfg(not(all(target_os = "linux", not(feature = "kde"))))]
    let tweak = Tweak::none();
    app.mount(move || {
        Column::new().children((
            List::new(data, |i: &Item| i.id, |i| row(i.name, 20.0)).height(20).native(tweak).test_id("list"),
            Text::new("Below").test_id("below"),
        ))
    });
    app.settle().await;

    let (list, below) = (app.get_by_test_id("list").frame(), app.get_by_test_id("below").frame());
    assert_eq!(list.height(), 20.0);
    assert_eq!(below.y(), list.max_y());
    #[cfg(all(target_os = "linux", not(feature = "kde")))]
    if app.backend_name() == "gtk" {
        use mitsuami::gtk::gtk::prelude::*;
        let view = seen.borrow().clone().expect("tweaked");
        let scrolled = view.parent().expect("in its scrolled window");
        assert_eq!(scrolled.height(), 20, "the scrolled window is as high as the list");
    }
}

/// Logs how many rows the native list view has, each time the tweak runs.
fn log_rows(log: Rc<RefCell<Vec<usize>>>) -> Tweak<List> {
    platform! {
        macos => mitsuami::appkit::tweak(move |t: &mitsuami::appkit::objc2_app_kit::NSTableView| {
            log.borrow_mut().push(t.numberOfRows() as usize)
        }),
        gtk => mitsuami::gtk::tweak(move |v: &mitsuami::gtk::gtk::ListView| {
            use mitsuami::gtk::gtk::prelude::*;
            log.borrow_mut().push(v.model().map_or(0, |m| m.n_items() as usize))
        }),
        kde => mitsuami::kirigami::tweak(move |v: &mitsuami::kirigami::QmlObject| log.borrow_mut().push(v.int("count") as usize)),
        winui => mitsuami::winui::tweak(move |v: &mitsuami::winui::bindings::ListView| {
            use mitsuami::winui::windows_core::Interface;
            let items = v.cast::<mitsuami::winui::bindings::IItemsControl>()?.Items()?;
            log.borrow_mut().push(items.Size()? as usize);
            Ok(())
        }),
        // `LVM_GETITEMCOUNT`.
        win32 => mitsuami::win32::tweak(move |v: &mitsuami::win32::Control| log.borrow_mut().push(v.send(0x1004, 0, 0) as usize)),
    }
}

/// The tweak runs on the list view (not the scroll view around it), after
/// the rows, and again when they change.
#[mitsuami_test::test(core)]
async fn a_tweak_runs_on_the_native_list_view_after_its_rows(app: TestApp) {
    let log = Rc::new(RefCell::new(Vec::new()));
    let data = signal(items(3));
    let tweak = log_rows(log.clone());
    app.mount(move || simple_list(data).native(tweak));

    let props = app.get_by_test_id("list").native_state().props;
    assert!(props.iter().any(|p| matches!(p, mitsuami::core::Prop::Tweak(_))));
    if app.is_headless() {
        assert!(log.borrow().is_empty());
        return;
    }
    assert_eq!(log.borrow().last(), Some(&3));
    data.update(|d| d.push(Item { id: 3, name: "Item 3".into() }));
    app.settle().await;
    assert_eq!(log.borrow().last(), Some(&4));
}

/// WinUI's list view animates rows in; an app can turn that off for one
/// list, and the others keep theirs. The other platforms' lists don't
/// animate rows in.
#[mitsuami_test::test(core)]
async fn winui_item_animations_can_be_turned_off(app: TestApp) {
    let log = Rc::new(RefCell::new(Vec::new()));
    let (still, animated) = (signal(items(3)), signal(items(3)));
    let transitions = |log: Rc<RefCell<Vec<(&'static str, u32)>>>, list: &'static str, off: bool| -> Tweak<List> {
        platform! {
            winui => mitsuami::winui::tweak(move |v: &mitsuami::winui::bindings::ListView| {
                use mitsuami::winui::windows_core::Interface;
                if off {
                    mitsuami::winui::remove_item_animations(v)?;
                }
                let items = v.cast::<mitsuami::winui::bindings::IItemsControl>()?;
                log.borrow_mut().push((list, items.ItemContainerTransitions()?.Size()?));
                Ok(())
            }),
            _ => {
                let _ = (log, list, off);
                Tweak::none()
            }
        }
    };
    let (a, b) = (transitions(log.clone(), "still", true), transitions(log.clone(), "animated", false));
    app.mount(move || {
        Column::new().children((
            List::new(still, |i: &Item| i.id, |i| row(i.name, 20.0)).height(100).native(a),
            List::new(animated, |i: &Item| i.id, |i| row(i.name, 20.0)).height(100).native(b),
        ))
    });
    app.settle().await;
    if app.backend_name() != "winui" {
        return;
    }
    // Read again once the lists are in the window, with their style's
    // transitions: the tweaks run again as the rows change.
    for list in [still, animated] {
        list.update(|d| d.push(Item { id: 3, name: "Item 3".into() }));
    }
    app.settle().await;
    let last = |list| log.borrow().iter().rev().find(|(l, _)| *l == list).map(|(_, n)| *n);
    assert_eq!(last("still"), Some(0));
    assert!(last("animated").is_some_and(|n| n > 0), "{:?}", log.borrow());
}

/// A list that grows taller than itself gets its vertical scroll bar. Where
/// the platform's scroll bars take room (AppKit's legacy scrollers, with no
/// trackpad), the rows get narrower though the list's frame doesn't change:
/// the mirror check after each settle compares the rows' frames.
#[mitsuami_test::test]
async fn rows_make_room_for_a_scroll_bar_that_comes_later(app: TestApp) {
    let data = signal(items(2));
    app.mount(move || simple_list(data));
    app.settle().await;
    data.set(items(50));
    app.settle().await;

    let list = app.get_by_test_id("list").frame();
    let row = app.get_by_role(Role::ListItem, "Item 0").frame();
    assert!(row.width() <= list.width(), "row {row:?} in list {list:?}");
}

/// Rows follow the list's width as the window gets narrower, as well as
/// wider: they never hold the list at a width it had.
#[mitsuami_test::test]
async fn rows_follow_the_list_as_the_window_narrows(app: TestApp) {
    let data = signal(items(3));
    app.mount(move || List::new(data, |i: &Item| i.id, |i| row(i.name, 20.0)).height(100).test_id("list"));
    app.resize(600.0, 300.0).await;
    app.resize(300.0, 300.0).await;

    let list = app.get_by_test_id("list").frame();
    let row = app.get_by_role(Role::ListItem, "Item 0").frame();
    let native = app.get_by_test_id("list").native_state().frame;
    assert!(list.width() <= 300.0, "list {list:?}");
    assert_eq!(native.size, list.size);
    assert!(row.width() <= list.width(), "row {row:?} in list {list:?}");
}

/// A list the app doesn't size is as high as its rows, as a scroll view's
/// content is: what the platform puts around and between them is its own,
/// so it's at least the rows' 20 px each, and more rows make it higher.
#[mitsuami_test::test]
async fn a_list_without_a_height_is_as_high_as_its_rows(app: TestApp) {
    let data = signal(items(3));
    app.mount(move || {
        Column::new().children((
            List::new(data, |i: &Item| i.id, |i| row(i.name, 20.0)).test_id("list"),
            Text::new("Below").test_id("below"),
        ))
    });
    app.settle().await;
    let three = app.get_by_test_id("list").frame();
    assert!(three.height() >= 60.0, "three rows in {three:?}");
    assert!(three.height() < 120.0, "three rows in {three:?}");
    assert_eq!(app.get_by_test_id("below").frame().y(), three.max_y());
    assert!(in_view(&app) == [0, 1, 2], "{:?} in view", in_view(&app));

    data.set(items(6));
    app.settle().await;
    let six = app.get_by_test_id("list").frame();
    assert!(six.height() >= three.height() + 60.0, "six rows in {six:?}, three in {three:?}");
    assert_eq!(app.get_by_test_id("below").frame().y(), six.max_y());
    assert!(in_view(&app) == [0, 1, 2, 3, 4, 5], "{:?} in view", in_view(&app));

    data.set(items(2));
    app.settle().await;
    let two = app.get_by_test_id("list").frame();
    assert!(two.height() < three.height(), "two rows in {two:?}, three in {three:?}");
}

/// With less room than its rows take, a list that isn't sized shrinks to
/// the room, as flexbox shrinks any node, and scrolls. Its rows don't hold
/// up what's around it.
#[mitsuami_test::test]
async fn a_list_without_a_height_shrinks_to_the_room_and_scrolls(app: TestApp) {
    let (data, handle) = (signal(items(50)), ListHandle::new());
    let h = handle.clone();
    app.mount(move || {
        Column::new().height(100).test_id("room").children((
            List::new(data, |i: &Item| i.id, |i| row(i.name, 20.0)).handle(h).test_id("list"),
            Text::new("Below").test_id("below"),
        ))
    });
    app.settle().await;
    let (room, list) = (app.get_by_test_id("room").frame(), app.get_by_test_id("list").frame());
    let below = app.get_by_test_id("below").frame();
    assert!(list.height() > 0.0, "{list:?}");
    assert_eq!(below.y(), list.max_y());
    assert!(below.max_y() <= room.max_y(), "{below:?} in {room:?}");
    assert!(!shows(&app, 49));

    handle.scroll_to(&49);
    app.settle().await;
    assert!(shows(&app, 49));
}

/// `max_height` stops a list that isn't sized, as it does any node.
#[mitsuami_test::test]
async fn a_list_without_a_height_stops_at_its_max_height(app: TestApp) {
    let data = signal(items(50));
    app.mount(move || {
        Column::new().child(List::new(data, |i: &Item| i.id, |i| row(i.name, 20.0)).max_height(50).test_id("list"))
    });
    app.settle().await;
    assert_eq!(app.get_by_test_id("list").frame().height(), 50.0);
}

/// A list that isn't sized and grows takes the room left, as before it had
/// a height of its own; the room is more than its rows'.
#[mitsuami_test::test]
async fn a_list_that_grows_takes_the_room_left(app: TestApp) {
    let data = signal(items(2));
    app.mount(move || {
        Column::new().height(300).test_id("room").children((
            List::new(data, |i: &Item| i.id, |i| row(i.name, 20.0)).grow(1.0).test_id("list"),
            Text::new("Below").test_id("below"),
        ))
    });
    app.settle().await;
    let (room, below) = (app.get_by_test_id("room").frame(), app.get_by_test_id("below").frame());
    assert_eq!(below.max_y(), room.max_y());
    assert_eq!(app.get_by_test_id("list").frame().max_y(), below.y());
}

/// Lists that share a grid's height, each in a row track that grows from
/// nothing up to its rows (`minmax(0, max-content)`): together as high as
/// their rows while they fit; when they don't, a list whose rows fit in its
/// share keeps them and the other takes the rest, and two that don't share
/// it evenly. The grid gives up its room after a list that shrinks first
/// (SourceGit's local and remote branches above its tags, as upstream
/// shares them).
#[mitsuami_test::test]
async fn lists_in_rows_that_grow_to_them_share_a_grid(app: TestApp) {
    let (few, many, tags) = (signal(items(2)), signal(items(50)), signal(items(3)));
    let list =
        |data: Signal<Vec<Item>>, id: &'static str| List::new(data, |i: &Item| i.id, |i| row(i.name, 20.0)).test_id(id);
    let share = Track::MinMax(Length::Px(0.0), Length::MaxContent);
    app.mount(move || {
        Column::new().height(300).test_id("room").children((
            Container::new()
                .rows([Track::Size(Length::Auto), share, Track::Size(Length::Auto), share])
                .test_id("branches")
                .children((Text::new("Local"), list(few, "few"), Text::new("Remote"), list(many, "many"))),
            list(tags, "tags").shrink(1000.0).min_height(40),
        ))
    });
    app.settle().await;
    let height = |id: &str| app.get_by_test_id(id).frame().height();
    let room = height("room");
    // The tags gave up their room first, down to their least.
    assert_eq!(height("tags"), 40.0);
    assert_eq!(height("branches") + height("tags"), room);
    // The few rows fit in half: they keep them.
    assert!(height("few") >= 40.0 && height("few") < height("many"), "{} {}", height("few"), height("many"));

    few.set(items(50));
    app.settle().await;
    assert_eq!(height("few"), height("many"));

    few.set(items(2));
    many.set(items(3));
    tags.set(items(1));
    app.settle().await;
    // Everything fits: each as high as its rows, the room left below.
    assert!(height("few") >= 40.0 && height("many") >= 60.0);
    assert!(height("few") < height("many"));
    assert!(height("branches") + height("tags") < room);
}

/// Keys are meant to be unique, but rows sharing one all go when their
/// items do: none stays mounted with no item.
#[mitsuami_test::test]
async fn a_store_s_rows_sharing_a_key_all_go(app: TestApp) {
    let same = |name: &str| Item { id: 1, name: name.into() };
    let store = RowStore::from(vec![same("Item A"), same("Item B"), Item { id: 2, name: "Item C".into() }]);
    let s = store.clone();
    app.mount(move || List::from_store(s, |i: &Item| i.id, |i| row(i.name, 20.0)).height(100));
    app.settle().await;
    assert_eq!(names(&app), ["Item A", "Item B", "Item C"]);
    store.clear();
    app.settle().await;
    assert_eq!(names(&app), Vec::<String>::new());
}

/// A row's cleanup is the app's code: it can read the list it was in, as
/// its rows go with their items or scroll out.
#[mitsuami_test::test]
async fn a_row_s_cleanup_can_read_its_list(app: TestApp) {
    let store = RowStore::from(items(3));
    let handle = ListHandle::new();
    let seen = Rc::new(RefCell::new(Vec::new()));
    let (s, h, log) = (store.clone(), handle.clone(), seen.clone());
    app.mount(move || {
        let h2 = h.clone();
        List::from_store(
            s,
            |i: &Item| i.id,
            move |i| {
                let (handle, log, id) = (h2.clone(), log.clone(), i.id);
                on_cleanup(move || {
                    log.borrow_mut().push((id, handle.row_key(&id).is_some()));
                    handle.scroll_to(&0);
                });
                row(i.name, 20.0)
            },
        )
        .handle(h)
        .height(100)
    });
    app.settle().await;
    store.remove(1);
    app.settle().await;
    assert_eq!(*seen.borrow(), [(1, false)]);
    assert_eq!(names(&app), ["Item 0", "Item 2"]);
}

/// Rows added one at a time in a turn reach the platform as one change:
/// some platforms lay their list out again for each.
#[mitsuami_test::test]
async fn a_store_s_rows_added_in_a_turn_are_one_splice(app: TestApp) {
    let store = RowStore::from(items(3));
    let selected = signal(vec![1u32]);
    let s = store.clone();
    app.mount(move || List::from_store(s, |i: &Item| i.id, |i| row(i.name, 20.0)).selected(selected).height(100));
    app.settle().await;
    rows_sent(&app);
    for id in 3..6 {
        store.push(Item { id, name: format!("Item {id}") });
    }
    store.insert(4, Item { id: 9, name: "Item 9".into() });
    app.settle().await;
    let sent = rows_sent(&app);
    assert!(
        matches!(sent.as_slice(), [Command::SpliceRows { at: 3, remove: 0, insert, .. }] if insert.len() == 4),
        "{sent:?}"
    );
    // The rows in view, not all mounted: AppKit mounts rows past its view.
    assert_eq!(in_view(&app), [0, 1, 2, 3, 9]);
    assert!(app.get_by_role(Role::ListItem, "Item 1").node().selected == Some(true));
}

mitsuami_test::main!();
