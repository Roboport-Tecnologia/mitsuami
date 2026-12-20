//! ScrollView options: scroll bars, shown as the platform shows them or
//! not at all, and raw platform settings. How scroll views lay out and
//! scroll is in the conformance suite.

use mitsuami::core::UiCore;
use std::cell::RefCell;
use std::rc::Rc;

use mitsuami::core::{Insets, Prop, ScrollAxes, WidgetKind};
use mitsuami::prelude::*;
use mitsuami_test::prelude::*;

fn rows(count: usize) -> Vec<Container> {
    (0..count).map(|i| Container::new().height(20).test_id(format!("row{i}"))).collect()
}

fn shows(app: &TestApp, prop: Prop) -> bool {
    app.get_by_test_id("scroller").native_state().props.contains(&prop)
}

/// Without scroll bars, it still scrolls, along the same axes.
#[mitsuami_test::test]
async fn without_scroll_bars_it_still_scrolls(app: TestApp) {
    app.mount(|| ScrollView::new().scroll_bars(false).height(100).test_id("scroller").children(rows(20)));
    assert!(shows(&app, Prop::ScrollBars(false)));
    assert!(shows(&app, Prop::ScrollAxes(ScrollAxes::Vertical)));

    app.get_by_test_id("scroller").scroll_by(0.0, 50.0).await;

    let scroller = app.get_by_test_id("scroller").id();
    assert_eq!(app.ui().core().scroll_offset(scroller), Some(Point::new(0.0, 50.0)));
}

#[mitsuami_test::test]
async fn a_horizontal_scroll_view_without_scroll_bars_scrolls_sideways_only(app: TestApp) {
    app.mount(|| {
        ScrollView::horizontal()
            .scroll_bars(false)
            .width(100)
            .height(40)
            .test_id("scroller")
            .children((0..10).map(|_| Container::new().width(30)).collect::<Vec<_>>())
    });
    assert!(shows(&app, Prop::ScrollAxes(ScrollAxes::Horizontal)));

    app.get_by_test_id("scroller").scroll_by(1000.0, 1000.0).await;

    let scroller = app.get_by_test_id("scroller").id();
    assert_eq!(app.ui().core().scroll_offset(scroller), Some(Point::new(200.0, 0.0)));
}

/// Scroll bars come and go, and the scroll view keeps its offset.
#[mitsuami_test::test]
async fn scroll_bars_follow_their_signal(app: TestApp) {
    let bars = signal(true);
    app.mount(move || ScrollView::new().scroll_bars(bars).height(100).test_id("scroller").children(rows(20)));
    assert!(shows(&app, Prop::ScrollBars(true)));
    app.get_by_test_id("scroller").scroll_by(0.0, 30.0).await;

    bars.set(false);
    app.settle().await;
    assert!(shows(&app, Prop::ScrollBars(false)));
    assert!(shows(&app, Prop::ScrollAxes(ScrollAxes::Vertical)));
    let scroller = app.get_by_test_id("scroller").id();
    assert_eq!(app.ui().core().scroll_offset(scroller), Some(Point::new(0.0, 30.0)));

    bars.set(true);
    app.settle().await;
    assert!(shows(&app, Prop::ScrollBars(true)));
}

/// The content is laid out in the viewport the platform leaves it: all of
/// the scroll view where scroll bars overlay the content (GTK's and
/// AppKit's by default, WinUI's), less a column where they don't
/// (Breeze's on Kirigami, legacy scrollers on AppKit, GTK without overlay
/// scrolling). Either way no row reaches under a bar.
#[mitsuami_test::test]
async fn content_fills_the_viewport_the_scroll_bars_leave(app: TestApp) {
    app.mount(|| ScrollView::new().width(200).height(100).test_id("scroller").children(rows(20)));
    let scroller = app.get_by_test_id("scroller").id();
    let viewport = app.ui().core().viewport(scroller).unwrap();
    let frame = app.get_by_test_id("scroller").frame();
    assert!(viewport.width() <= frame.width() && viewport.height() <= frame.height());
    let row = app.get_by_test_id("row0").frame();
    assert_eq!((row.x(), row.width()), (viewport.x(), viewport.width()));

    // Scrolled to the end, the last row's bottom is the viewport's.
    app.get_by_test_id("scroller").scroll_by(0.0, 1000.0).await;
    assert_eq!(app.ui().core().scroll_offset(scroller), Some(Point::new(0.0, 400.0 - viewport.height())));
    assert_eq!(app.get_by_test_id("row19").frame().max_y(), viewport.max_y());
}

/// Where scroll bars take room (simulated headless, as classic scroll bars
/// on the right and below), the content is narrower, the end of the scroll
/// is further, and a right-to-left platform's bar on the left moves the
/// content over.
#[mitsuami_test::test]
async fn scroll_bars_that_take_room_narrow_the_content(app: TestApp) {
    if !app.is_headless() {
        return;
    }
    app.mount(|| ScrollView::new().width(200).height(100).test_id("scroller").children(rows(20)));
    let scroller = app.get_by_test_id("scroller").id();
    app.headless().set_viewport_insets(scroller, Insets::new(0.0, 15.0, 0.0, 0.0));
    app.settle().await;
    assert_eq!(app.ui().core().viewport(scroller), Some(Rect::new(0.0, 0.0, 185.0, 100.0)));
    assert_eq!(app.get_by_test_id("row0").frame(), Rect::new(0.0, 0.0, 185.0, 20.0));

    app.headless().set_viewport_insets(scroller, Insets::new(0.0, 0.0, 15.0, 15.0));
    app.settle().await;
    assert_eq!(app.get_by_test_id("row0").frame(), Rect::new(15.0, 0.0, 185.0, 20.0));
    app.get_by_test_id("scroller").scroll_by(0.0, 1000.0).await;
    assert_eq!(app.ui().core().scroll_offset(scroller), Some(Point::new(0.0, 315.0)));
    assert_eq!(app.get_by_test_id("row19").frame().max_y(), 85.0);

    // Overlay scroll bars again: the content takes the whole view.
    app.headless().set_viewport_insets(scroller, Insets::ZERO);
    app.settle().await;
    assert_eq!(app.get_by_test_id("row0").frame().width(), 200.0);
}

fn wide_rows(count: usize) -> Vec<Container> {
    (0..count).map(|i| Container::new().min_width(100).height(20).test_id(format!("row{i}"))).collect()
}

/// A scroll view's natural size counts room for the classic scroll bars it
/// may show, whether they show or not, as GTK's scrolled window measures:
/// they don't resize it as they come and go. Its content takes the whole
/// viewport they leave (simulated headless, as Win32's bars, shown as the
/// content needs them).
#[mitsuami_test::test]
async fn classic_scroll_bars_keep_their_room_while_hidden(app: TestApp) {
    if !app.is_headless() {
        return;
    }
    let height = signal(100.0);
    app.mount(move || {
        Row::new()
            .width(300)
            .height(move || Length::Px(height.get()))
            .children((ScrollView::new().test_id("scroller").children(wide_rows(3)), Column::new().grow(1.0)))
    });
    let scroller = app.get_by_test_id("scroller").id();
    assert_eq!(app.get_by_test_id("scroller").frame().width(), 100.0);
    app.headless().set_classic_scroll_bars(scroller, Some(Size::new(15.0, 15.0)));
    app.settle().await;
    // Hidden, as the rows fit: the room's counted, and the rows have it.
    assert_eq!(app.ui().core().viewport_insets(scroller), Some(Insets::ZERO));
    assert_eq!(app.get_by_test_id("scroller").frame().width(), 115.0);
    assert_eq!(app.get_by_test_id("row0").frame().width(), 115.0);

    // Shown, as they don't: the scroll view keeps its size, the rows give
    // the bar its room.
    height.set(40.0);
    app.settle().await;
    assert_eq!(app.ui().core().viewport_insets(scroller), Some(Insets::new(0.0, 15.0, 0.0, 0.0)));
    assert_eq!(app.get_by_test_id("scroller").frame().width(), 115.0);
    assert_eq!(app.get_by_test_id("row0").frame().width(), 100.0);

    // Off, they take none.
    app.headless().set_classic_scroll_bars(scroller, None);
    app.settle().await;
    assert_eq!(app.get_by_test_id("scroller").frame().width(), 100.0);
}

/// Logs whether the native scroll view shows a vertical scroll bar, each
/// time the tweak runs.
fn log_bars(log: Rc<RefCell<Vec<bool>>>) -> Tweak<ScrollView> {
    platform! {
        macos => mitsuami::appkit::tweak(move |s: &mitsuami::appkit::objc2_app_kit::NSScrollView| {
            log.borrow_mut().push(s.hasVerticalScroller())
        }),
        gtk => mitsuami::gtk::tweak(move |s: &mitsuami::gtk::gtk::ScrolledWindow| {
            log.borrow_mut().push(s.policy().1 == mitsuami::gtk::gtk::PolicyType::Automatic)
        }),
        kde => mitsuami::kirigami::tweak(move |s: &mitsuami::kirigami::QmlObject| {
            log.borrow_mut().push(s.bool("mitsuamiBars"))
        }),
        winui => mitsuami::winui::tweak(move |s: &mitsuami::winui::bindings::ScrollViewer| {
            use mitsuami::winui::bindings::{IScrollViewer, ScrollBarVisibility};
            use mitsuami::winui::windows_core::Interface;
            let visibility = s.cast::<IScrollViewer>()?.VerticalScrollBarVisibility()?;
            log.borrow_mut().push(visibility != ScrollBarVisibility::Hidden);
            Ok(())
        }),
        // Our host's own scroll bar: `WS_VSCROLL`.
        win32 => mitsuami::win32::tweak(move |s: &mitsuami::win32::Control| {
            log.borrow_mut().push(s.style() & 0x0020_0000 != 0)
        }),
    }
}

/// Given before the scroll bars, the tweak still runs after them, and again
/// when they change.
#[mitsuami_test::test(core)]
async fn a_tweak_runs_on_the_native_scroll_view_after_its_props(app: TestApp) {
    let log = Rc::new(RefCell::new(Vec::new()));
    let bars = signal(false);
    let tweak = log_bars(log.clone());
    app.mount(move || {
        ScrollView::new().native(tweak).scroll_bars(bars).height(100).test_id("scroller").children(rows(20))
    });

    assert!(app.get_by_test_id("scroller").native_state().props.iter().any(|p| matches!(p, Prop::Tweak(_))));
    if app.is_headless() {
        assert!(log.borrow().is_empty());
        return;
    }
    assert_eq!(log.borrow().last(), Some(&false));
    bars.set(true);
    app.settle().await;
    assert_eq!(log.borrow().last(), Some(&true));
}

/// Its content node replaced: the new one is in, the old one out, kept for
/// the caller as the core keeps what it takes out.
#[mitsuami_test::test(headless)]
async fn its_content_node_can_be_replaced(app: TestApp) {
    // The views' own Ui, which is the C calls' with `MITSUAMI_CALLS=1`.
    struct Grab(Rc<RefCell<Option<Ui>>>, ScrollView);
    impl View for Grab {
        fn build(self, ui: &Ui) -> NodeId {
            *self.0.borrow_mut() = Some(ui.clone());
            self.1.build(ui)
        }
    }
    let grabbed = Rc::new(RefCell::new(None));
    let g = grabbed.clone();
    app.mount(move || Grab(g.clone(), ScrollView::new().height(100).test_id("scroller").children(rows(20))));
    let ui = grabbed.borrow().clone().expect("built");
    let scroller = app.get_by_test_id("scroller").id();
    let old = ui.children(scroller);
    assert_eq!(old.len(), 1, "one content node");
    let new = ui.create(WidgetKind::Container, Vec::new());
    ui.set_children(scroller, vec![new]);
    app.settle().await;
    assert_eq!(ui.children(scroller), [new]);
    assert!(ui.exists(old[0]) && ui.parent(old[0]).is_none());
    ui.destroy(old[0]);
}

mitsuami_test::main!();
