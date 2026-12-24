//! The app's id, name and icon: each platform takes what it has a place
//! for, and a window shows it.

use mitsuami::core::UiCore;
use mitsuami::core::{NativeAppInfo, NativeIcon};
use mitsuami::prelude::*;
use mitsuami_test::prelude::*;

const ID: &str = "br.com.roboport.mitsuami.Tests";
const NAME: &str = "Mitsuami Tests";

fn icon_file() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/assets/blue-red-20x10.png")
}

/// What a window shows of an app with `ID`, `NAME` and the 20 × 10 icon.
fn expected(app: &TestApp) -> NativeAppInfo {
    let (id, name) = (Some(ID.to_owned()), Some(NAME.to_owned()));
    let image = Some(NativeIcon::Image { width: 20, height: 10 });
    match app.backend_name() {
        // The id is the bundle's, and tests run from none.
        "appkit" => NativeAppInfo { id: None, name, icon: image },
        // GTK 4 windows show the theme's icon named after the id.
        "gtk" => NativeAppInfo { id, name, icon: Some(NativeIcon::Named(ID.to_owned())) },
        // The name is the executable's.
        "winui" | "win32" => NativeAppInfo { id, name: None, icon: image },
        // Qt shows the image when the theme has no icon named after the
        // id, as it has none for the tests.
        _ => NativeAppInfo { id, name, icon: image },
    }
}

#[mitsuami_test::test]
async fn windows_show_the_apps_id_name_and_icon(app: TestApp) {
    app.ui().core().set_app_info(
        AppInfo::new().id(ID).name(NAME).icon(AppIcon::bytes(include_bytes!("assets/blue-red-20x10.png").as_slice())),
    );
    app.mount(|| Text::new("Hello"));
    assert_eq!(app.native_app_info(app.window()), expected(&app));
}

/// Set again with the window open, as an icon from a file.
#[mitsuami_test::test]
async fn open_windows_take_it_too(app: TestApp) {
    app.mount(|| Text::new("Hello"));
    app.ui().core().set_app_info(AppInfo::new().id(ID).name(NAME).icon(AppIcon::file(icon_file())));
    app.settle().await;
    assert_eq!(app.native_app_info(app.window()), expected(&app));
}

/// A new id replaces the one the app gave before: GTK's program name and
/// icon too, which only a host's stay.
#[mitsuami_test::test]
async fn a_new_id_replaces_the_old(app: TestApp) {
    const OTHER: &str = "br.com.roboport.mitsuami.OtherTests";
    app.ui().core().set_app_info(AppInfo::new().id(ID).name(NAME));
    app.mount(|| Text::new("Hello"));
    app.ui().core().set_app_info(AppInfo::new().id(OTHER).name(NAME));
    app.settle().await;
    let shown = app.native_app_info(app.window());
    // The id is the bundle's on macOS, and tests run from none.
    if app.backend_name() != "appkit" {
        assert_eq!(shown.id.as_deref(), Some(OTHER));
    }
    if app.backend_name() == "gtk" {
        assert_eq!(shown.icon, Some(NativeIcon::Named(OTHER.to_owned())));
    }
}

/// The toolkits an app allows (`App::toolkits`): the one it runs on is
/// among them, and another OS's alone can run nowhere here. Settled for
/// the process with the toolkit it runs on, as `App::run` would.
#[mitsuami_test::test(core)]
async fn an_app_runs_only_on_a_toolkit_it_allows(_app: TestApp) {
    use mitsuami::Toolkit;
    let running = mitsuami::toolkit();
    let elsewhere = mitsuami::platform! { macos => Toolkit::Gtk, _ => Toolkit::AppKit };
    // Before one is settled: refused as not allowed, not as unable to run.
    let why = mitsuami::settle_toolkit(&[elsewhere]).expect_err("another OS's toolkit alone");
    assert!(why.contains("allow") && !why.contains("can't"), "{why}");
    assert_eq!(mitsuami::settle_toolkit(&[]).map(|(t, _)| t), Ok(running));
    assert_eq!(mitsuami::settle_toolkit(&[running]).map(|(t, _)| t), Ok(running));
    assert_eq!(mitsuami::settle_toolkit(&[elsewhere, running]).map(|(t, _)| t), Ok(running));
    let why = mitsuami::settle_toolkit(&[elsewhere]).expect_err("another OS's toolkit alone");
    assert!(why.contains(&format!("{running:?}")), "{why}");
    // Settled, it stays.
    assert_eq!(mitsuami::toolkit(), running);
}

mitsuami_test::main!();
