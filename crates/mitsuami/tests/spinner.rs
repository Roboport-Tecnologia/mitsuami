//! `Spinner`: the platform's spinner for work of unknown length. It spins
//! while running, shows nothing while stopped but keeps its place, reads as
//! a progress bar without a value named by its label, and takes no focus.

use std::cell::RefCell;
use std::rc::Rc;

use mitsuami::core::{Prop, WidgetKind};
use mitsuami::prelude::*;
use mitsuami_test::prelude::*;

fn props(app: &TestApp) -> Vec<Prop> {
    app.get_by_role(Role::ProgressBar, "Loading").native_state().props
}

#[mitsuami_test::test]
async fn spins_from_the_start(app: TestApp) {
    app.mount(|| Spinner::new("Loading"));

    let spinner = app.get_by_role(Role::ProgressBar, "Loading");
    assert_eq!(spinner.native_state().kind, WidgetKind::Spinner);
    assert!(props(&app).contains(&Prop::Running(true)));
    assert_eq!(spinner.node().value, None);
}

/// Stopped, it keeps its place, so nothing around it moves.
#[mitsuami_test::test]
async fn stops_and_starts_in_place(app: TestApp) {
    let loading = signal(true);
    app.mount(move || {
        Row::new().gap(8).align(Align::Center).children((Spinner::new("Loading").running(loading), Text::new("Photos")))
    });
    let spinner = app.get_by_role(Role::ProgressBar, "Loading").frame();
    let text = app.get_by_text("Photos").frame();
    assert!(!spinner.size.is_empty(), "{spinner}");

    loading.set(false);
    app.settle().await;
    assert!(props(&app).contains(&Prop::Running(false)));
    assert_eq!(app.get_by_role(Role::ProgressBar, "Loading").frame(), spinner);
    assert_eq!(app.get_by_text("Photos").frame(), text);

    loading.set(true);
    app.settle().await;
    assert!(props(&app).contains(&Prop::Running(true)));
}

/// Tab goes past it, as past the platform's own spinners.
#[mitsuami_test::test]
async fn takes_no_focus(app: TestApp) {
    app.mount(|| {
        Column::new().children((
            TextInput::new().a11y_label("First"),
            Spinner::new("Loading"),
            TextInput::new().a11y_label("Second"),
        ))
    });

    app.get_by_label("First").focus().await;
    app.get_by_label("First").press(Key::Tab).await;
    app.expect(by_label("Second")).to_be_focused().await;
}

#[mitsuami_test::test]
async fn works_in_view_macros(app: TestApp) {
    let loading = signal(false);
    app.mount(move || view! { <Spinner label="Loading" running=loading/> });

    assert!(props(&app).contains(&Prop::Running(false)));
}

/// Logs whether the native spinner spins, each time the tweak runs.
fn log_running(log: Rc<RefCell<Vec<bool>>>) -> Tweak<Spinner> {
    platform! {
        // AppKit can't say whether it's animating: log that it ran.
        macos => mitsuami::appkit::tweak(move |_: &mitsuami::appkit::objc2_app_kit::NSProgressIndicator| {
            log.borrow_mut().push(true)
        }),
        // libadwaita's spinner is clear stopped; GTK's says.
        gtk => mitsuami::gtk::tweak(move |s: &mitsuami::gtk::gtk::Widget| {
            use mitsuami::gtk::gtk::prelude::*;
            let spinning = match s.downcast_ref::<mitsuami::gtk::gtk::Spinner>() {
                Some(gtk) => gtk.is_spinning(),
                None => s.opacity() > 0.0,
            };
            log.borrow_mut().push(spinning)
        }),
        kde => mitsuami::kirigami::tweak(move |s: &mitsuami::kirigami::QmlObject| log.borrow_mut().push(s.bool("running"))),
        winui => mitsuami::winui::tweak(move |s: &mitsuami::winui::bindings::ProgressRing| {
            use mitsuami::winui::windows_core::Interface;
            log.borrow_mut().push(s.cast::<mitsuami::winui::bindings::IProgressRing>()?.IsActive()?);
            Ok(())
        }),
        // A marquee bar that shows (`WS_VISIBLE`) while it spins.
        win32 => mitsuami::win32::tweak(move |s: &mitsuami::win32::Control| {
            log.borrow_mut().push(s.style() & 0x1000_0000 != 0)
        }),
    }
}

#[mitsuami_test::test(core)]
async fn a_tweak_runs_on_the_native_spinner_after_its_props(app: TestApp) {
    let log = Rc::new(RefCell::new(Vec::new()));
    let loading = signal(true);
    let tweak = log_running(log.clone());
    app.mount(move || Spinner::new("Loading").native(tweak).running(loading));

    assert!(props(&app).iter().any(|p| matches!(p, Prop::Tweak(_))));
    if app.is_headless() {
        assert!(log.borrow().is_empty());
        return;
    }
    assert_eq!(log.borrow().last(), Some(&true));
    let runs = log.borrow().len();
    loading.set(false);
    app.settle().await;
    assert!(log.borrow().len() > runs);
}

/// A spinner put in a window already shown, as a page picked in a sidebar
/// is built, draws. GTK 4.24's own spinner often drew nothing there (the
/// showcase's spinner page, 2026-12-13), so GTK's backend shows
/// libadwaita's.
#[mitsuami_test::test(core)]
async fn draws_when_shown_in_a_window_already_up(app: TestApp) {
    let shown = signal(false);
    // GTK's spinner, as its tweak gets it; nothing elsewhere.
    #[cfg(all(target_os = "linux", not(feature = "kde")))]
    type Native = mitsuami::gtk::gtk::Widget;
    #[cfg(not(all(target_os = "linux", not(feature = "kde"))))]
    type Native = ();
    let native: Rc<RefCell<Option<Native>>> = Rc::new(RefCell::new(None));
    let keep = native.clone();
    let tweak = move || -> Tweak<Spinner> {
        let _keep = keep.clone();
        platform! {
            gtk => mitsuami::gtk::tweak(move |s: &mitsuami::gtk::gtk::Widget| *_keep.borrow_mut() = Some(s.clone())),
            _ => Tweak::none(),
        }
    };
    app.mount(move || {
        let tweak = tweak.clone();
        Show::new(move || shown.get(), move || Spinner::new("Loading").native(tweak()))
    });
    app.settle().await;
    shown.set(true);
    app.settle().await;
    app.expect(by_label("Loading")).to_be_visible().await;
    #[cfg(all(target_os = "linux", not(feature = "kde")))]
    if let Some(spinner) = native.borrow().as_ref() {
        use mitsuami::gtk::gtk::{self, prelude::*};
        // What it draws, as the window would, once a few frames have
        // passed (a spinner fading in draws nothing on its first).
        let draws = || {
            let paintable = gtk::WidgetPaintable::new(Some(spinner));
            let snapshot = gtk::Snapshot::new();
            paintable.snapshot(&snapshot, spinner.width().max(1) as f64, spinner.height().max(1) as f64);
            snapshot.to_node().is_some()
        };
        let start = std::time::Instant::now();
        while !draws() && start.elapsed() < std::time::Duration::from_secs(3) {
            std::thread::sleep(std::time::Duration::from_millis(20));
            while gtk::glib::MainContext::default().iteration(false) {}
        }
        assert!(draws(), "the spinner draws nothing");
    }
    let _ = &native;
}

mitsuami_test::main!();
