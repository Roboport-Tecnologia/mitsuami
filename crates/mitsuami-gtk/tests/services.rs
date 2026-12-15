//! The real GTK services, end to end: clipboard, the header bar menu, alert
//! dialogs, file dialogs, the trash and notifications. App tests use
//! scripted services instead, so this is where the native ones are checked.
//! Runs on the private test display, whose clipboard is its own.
//!
//! A plain `main` (harness = false): GTK has to run on the main thread.

#[cfg(target_os = "linux")]
mod checks {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    use gtk::glib;
    use gtk::prelude::*;
    use mitsuami_core::NodeId;
    use mitsuami_core::services::{
        Alert, FileFilter, Menu, MenuBar, MenuItem, MenuRole, Notification, OpenFile, ServiceError, Shortcut,
    };
    use mitsuami_core::{Core, Modality, Prop, Size, Ui, UiCore};
    use mitsuami_gtk::{BackendOptions, GtkBackend, GtkHandle};
    use mitsuami_reactive::signal;

    pub struct Fixture {
        pub ui: Ui,
        pub handle: GtkHandle,
    }

    pub fn fixture() -> Fixture {
        mitsuami_gtk::init_for_tests();
        let backend = GtkBackend::new(BackendOptions::default());
        let handle = backend.handle();
        Fixture { ui: Core::start(backend), handle }
    }

    /// Lets GTK deliver what it queued and ticks the UI, until `done`.
    fn pump_until(f: &Fixture, what: &str, done: impl Fn() -> bool) {
        let started = Instant::now();
        while !done() {
            assert!(started.elapsed() < Duration::from_secs(5), "timed out waiting for {what}");
            while glib::MainContext::default().iteration(false) {}
            f.ui.core().tick();
            f.handle.show_pending_windows();
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn find<W: IsA<gtk::Widget>>(root: &gtk::Widget, matches: &dyn Fn(&W) -> bool) -> Option<W> {
        if let Some(w) = root.downcast_ref::<W>()
            && matches(w)
        {
            return Some(w.clone());
        }
        let mut child = root.first_child();
        while let Some(c) = child {
            if let Some(found) = find(&c, matches) {
                return Some(found);
            }
            child = c.next_sibling();
        }
        None
    }

    /// A toplevel that isn't one of ours: the dialog GTK opened.
    fn dialog_window(f: &Fixture) -> Option<gtk::Window> {
        let ours: Vec<gtk::Window> = f.handle_windows();
        gtk::Window::list_toplevels()
            .into_iter()
            .filter_map(|w| w.downcast::<gtk::Window>().ok())
            .find(|w| w.is_visible() && !ours.contains(w))
    }

    trait Windows {
        fn handle_windows(&self) -> Vec<gtk::Window>;
    }

    impl Windows for Fixture {
        fn handle_windows(&self) -> Vec<gtk::Window> {
            self.ui.core().windows().into_iter().filter_map(|id| self.handle.gtk_window(id)).collect()
        }
    }

    pub fn clipboard_round_trips(f: &Fixture) {
        let written = Rc::new(RefCell::new(None));
        let read = Rc::new(RefCell::new(None));
        let (w, r) = (written.clone(), read.clone());
        let write = f.ui.set_clipboard_text("mitsuami ✓");
        let ui = f.ui.clone();
        f.ui.spawn_local(async move {
            *w.borrow_mut() = Some(write.await);
            *r.borrow_mut() = ui.clipboard_text().await;
        });
        pump_until(f, "the clipboard", || read.borrow().is_some());
        assert_eq!(*written.borrow(), Some(Ok(())));
        assert_eq!(read.borrow().as_deref(), Some("mitsuami ✓"));
    }

    pub fn menus_are_installed_and_activate(f: &Fixture) {
        let window = f.ui.create_window("menu host", Size::new(400.0, 300.0));
        f.ui.core().tick();
        let chosen = Rc::new(Cell::new(0));
        let (c, unavailable) = (chosen.clone(), chosen.clone());
        f.ui.set_menu(
            MenuBar::new()
                .menu(
                    Menu::new("File")
                        .item(
                            MenuItem::new("New").on_select(move || c.set(c.get() + 1)).shortcut(Shortcut::primary('n')),
                        )
                        .item(MenuItem::new("Unavailable").on_select(move || unavailable.set(100)).enabled(false)),
                )
                .menu(Menu::new("View").item(MenuItem::new("Zoom"))),
        );
        f.ui.core().tick();
        let gtk_window = f.handle.gtk_window(window).unwrap();
        let header = gtk_window.titlebar().expect("a header bar");
        let button = find::<gtk::MenuButton>(&header, &|_| true).expect("the menu button");
        assert!(button.get_visible(), "the menu button shows");
        let model = button.menu_model().expect("a menu model");
        // One section per menu (labelled with its title), then Quit.
        let label = |i| model.item_attribute_value(i, "label", None).and_then(|v| v.get::<String>());
        assert_eq!(model.n_items(), 3);
        assert_eq!((label(0).as_deref(), label(1).as_deref(), label(2)), (Some("File"), Some("View"), None));
        let file = model.item_link(0, "section").expect("the File section");
        let attr = |i, name| file.item_attribute_value(i, name, None).and_then(|v| v.get::<String>());
        assert_eq!(attr(0, "label").as_deref(), Some("New"));
        assert_eq!(attr(0, "accel").as_deref(), Some("<Control>n"));
        let action = attr(0, "action").unwrap();
        let triggers = gtk_window
            .observe_controllers()
            .iter::<glib::Object>()
            .filter_map(|c| c.ok()?.downcast::<gtk::ShortcutController>().ok())
            .flat_map(|c| {
                c.iter::<glib::Object>().filter_map(|s| s.ok()?.downcast::<gtk::Shortcut>().ok()).collect::<Vec<_>>()
            })
            .filter_map(|s| s.trigger().map(|t| t.to_str().to_string()))
            .collect::<Vec<_>>();
        assert!(triggers.contains(&"<Control>n".to_string()), "the shortcut works in the window: {triggers:?}");

        // Disabled items don't run.
        let _ = gtk_window.activate_action(&attr(1, "action").unwrap(), None);
        gtk_window.activate_action(&action, None).expect("the action exists");
        f.ui.core().tick();
        assert_eq!(chosen.get(), 1, "the handler ran, and only the enabled one");
        f.ui.destroy(window);
        f.ui.core().tick();
    }

    /// The window's primary menu model.
    fn menu_model(f: &Fixture, window: NodeId) -> gtk::gio::MenuModel {
        let header = f.handle.gtk_window(window).unwrap().titlebar().expect("a header bar");
        let button = find::<gtk::MenuButton>(&header, &|_| true).expect("the menu button");
        button.menu_model().expect("a menu model")
    }

    fn string(model: &gtk::gio::MenuModel, i: i32, name: &str) -> Option<String> {
        model.item_attribute_value(i, name, None).and_then(|v| v.get::<String>())
    }

    fn labels(model: &gtk::gio::MenuModel) -> Vec<String> {
        (0..model.n_items()).map(|i| string(model, i, "label").unwrap_or_default()).collect()
    }

    /// `mitsuami.item-3` → `item-3`, as the window's action group names it.
    fn action(model: &gtk::gio::MenuModel, i: i32) -> String {
        string(model, i, "action").unwrap().trim_start_matches("mitsuami.").to_string()
    }

    pub fn items_check_nest_and_take_roles(f: &Fixture) {
        let window = f.ui.create_window("menu host", Size::new(400.0, 300.0));
        f.ui.core().tick();
        let (sidebar, zoom) = (signal(true), signal(1));
        f.ui.set_menu(
            MenuBar::new()
                .menu(
                    Menu::new("View")
                        .item(MenuItem::new("Sidebar").bind(sidebar))
                        .separator()
                        .item(MenuItem::new("Small").radio((zoom, 1)))
                        .item(MenuItem::new("Large").radio((zoom, 2)))
                        .submenu(Menu::new("Recent").item(MenuItem::new("a.txt"))),
                )
                .menu(Menu::new("Help").item(MenuItem::new("About Host").role(MenuRole::About)))
                .menu(Menu::new("Edit").item(MenuItem::new("Preferences").role(MenuRole::Settings))),
        );
        f.ui.core().tick();
        let model = menu_model(f, window);
        // View's two sections, then the last one: Help and Edit are left
        // empty by their roles' items, and go.
        assert_eq!(labels(&model), ["View", "", ""]);
        let last = model.item_link(2, "section").unwrap();
        assert_eq!(labels(&last), ["Preferences", "About Host", "Quit"], "GNOME's order");
        assert_eq!(string(&last, 0, "accel").as_deref(), Some("<Control>comma"));

        let actions = f.handle.menu_actions(window).expect("the window's menu actions");
        let first = model.item_link(0, "section").unwrap();
        let check = action(&first, 0);
        assert_eq!(actions.action_state(&check).and_then(|s| s.get::<bool>()), Some(true));
        actions.activate_action(&check, None);
        f.ui.core().tick();
        assert!(!sidebar.get_untracked(), "choosing toggles the signal");
        assert_eq!(actions.action_state(&check).and_then(|s| s.get::<bool>()), Some(false));
        assert_eq!(menu_model(f, window), model, "states change in place");

        // Radio items: each item's action holds its id while chosen, and
        // the item targets its id.
        let second = model.item_link(1, "section").unwrap();
        let (small, large) = (action(&second, 0), action(&second, 1));
        let state = |name: &str| actions.action_state(name).and_then(|s| s.get::<String>()).unwrap();
        let large_target = string(&second, 1, "target").expect("a radio target");
        assert_eq!(state(&small), string(&second, 0, "target").unwrap());
        assert_eq!(state(&large), "");
        actions.activate_action(&large, Some(&large_target.to_variant()));
        f.ui.core().tick();
        assert_eq!(zoom.get_untracked(), 2);
        assert_eq!((state(&small), state(&large)), (String::new(), large_target));

        let recent = second.item_link(2, "submenu").expect("the Recent submenu");
        assert_eq!(string(&second, 2, "label").as_deref(), Some("Recent"));
        assert_eq!(labels(&recent.item_link(0, "section").unwrap()), ["a.txt"]);
        f.ui.set_menu(MenuBar::new());
        f.ui.destroy(window);
        f.ui.core().tick();
    }

    pub fn windows_show_their_own_menus(f: &Fixture) {
        let (first, second) = (
            f.ui.create_window("first", Size::new(400.0, 300.0)),
            f.ui.create_window("second", Size::new(400.0, 300.0)),
        );
        f.ui.set_menu(MenuBar::new().menu(Menu::new("File").item(MenuItem::new("New"))));
        // Before the windows are created: the view builds its menus first.
        f.ui.set_window_menu(
            first,
            MenuBar::new()
                .menu(Menu::new("File").item(MenuItem::new("Run")))
                .menu(Menu::new("Machine").item(MenuItem::new("Start"))),
        );
        f.ui.core().tick();
        // The window's File joins the app's, after a separator: a section.
        assert_eq!(labels(&menu_model(f, first)), ["File", "", "Machine", ""]);
        assert_eq!(labels(&menu_model(f, second)), ["File", ""]);

        f.ui.set_window_menu(first, MenuBar::new());
        f.ui.core().tick();
        assert_eq!(labels(&menu_model(f, first)), ["File", ""]);
        f.ui.set_menu(MenuBar::new());
        f.ui.destroy(first);
        f.ui.destroy(second);
        f.ui.core().tick();
    }

    /// Dialogs have no app menus on GNOME, nor Quit: only their own.
    pub fn dialogs_show_only_their_own_menus(f: &Fixture) {
        let main = f.ui.create_window("main", Size::new(400.0, 300.0));
        let dialog = f.ui.create_window("dialog", Size::new(300.0, 200.0));
        // Set before its Create goes out, as a modal `Window` does.
        f.ui.set_prop(dialog, Prop::Modal { owner: Some(main), modality: Modality::Window });
        f.ui.set_menu(MenuBar::new().menu(Menu::new("File").item(MenuItem::new("New"))));
        f.ui.set_window_menu(dialog, MenuBar::new().menu(Menu::new("Format").item(MenuItem::new("Bold"))));
        f.ui.core().tick();
        assert_eq!(labels(&menu_model(f, main)), ["File", ""], "File, then Quit");
        assert_eq!(labels(&menu_model(f, dialog)), ["Format"]);
        f.ui.destroy(dialog);
        f.ui.destroy(main);
        f.ui.set_menu(MenuBar::new());
        f.ui.core().tick();
    }

    pub fn alerts_are_answered_through_their_buttons(f: &Fixture) {
        let window = f.ui.create_window("alert host", Size::new(400.0, 300.0));
        f.ui.core().tick();
        let answer = Rc::new(RefCell::new(None));
        let a = answer.clone();
        let reply = f.ui.alert(Some(window), Alert::new("Proceed?").button("Yes").button("No"));
        f.ui.spawn_local(async move { *a.borrow_mut() = Some(reply.await) });
        pump_until(f, "the alert", || dialog_window(f).is_some());

        let dialog = dialog_window(f).unwrap();
        assert_eq!(dialog.transient_for(), f.handle.gtk_window(window), "attached to its window");
        let no =
            find::<gtk::Button>(dialog.upcast_ref(), &|b| b.label().as_deref() == Some("No")).expect("the No button");
        no.emit_clicked();
        pump_until(f, "the answer", || answer.borrow().is_some());

        assert_eq!(*answer.borrow(), Some(1));
        f.ui.destroy(window);
        f.ui.core().tick();
    }

    /// A fatal error needs no window or running app: its dialog shows the
    /// title and message, and the call returns once OK dismisses it.
    pub fn fatal_errors_show_until_dismissed(f: &Fixture) {
        let shown = Rc::new(RefCell::new(None));
        let started = Instant::now();
        let watcher = {
            let shown = shown.clone();
            let ours: Vec<gtk::Window> = f.handle_windows();
            glib::timeout_add_local(Duration::from_millis(10), move || {
                let dialog = gtk::Window::list_toplevels()
                    .into_iter()
                    .filter_map(|w| w.downcast::<gtk::Window>().ok())
                    .find(|w| w.is_visible() && !ours.contains(w));
                if let Some(dialog) = dialog {
                    let mut labels = Vec::new();
                    collect_labels(dialog.upcast_ref(), &mut labels);
                    // GTK's own Close: mitsuami's strings aren't there without a `Ui`, and
                    // an id where a label should be gave the button away once.
                    let close = find::<gtk::Button>(dialog.upcast_ref(), &|b| {
                        b.label().is_some_and(|l| !l.is_empty() && !l.starts_with("mitsuami-"))
                    });
                    *shown.borrow_mut() = Some((labels, close.as_ref().and_then(|b| b.label()).map(String::from)));
                    match close {
                        Some(close) => close.emit_clicked(),
                        None => dialog.close(),
                    }
                    return glib::ControlFlow::Break;
                }
                if started.elapsed() > Duration::from_secs(5) {
                    return glib::ControlFlow::Break;
                }
                glib::ControlFlow::Continue
            })
        };
        mitsuami_gtk::fatal_error("Player can't start", "The disk image is gone.");
        let _ = watcher;

        let (labels, button) = shown.borrow_mut().take().expect("the fatal error's dialog");
        assert!(labels.iter().any(|l| l == "Player can't start"), "the title, in {labels:?}");
        assert!(labels.iter().any(|l| l == "The disk image is gone."), "the message, in {labels:?}");
        assert!(button.is_some(), "a button labelled by GTK, in {labels:?}");
        while glib::MainContext::default().iteration(false) {}
        assert!(
            gtk::Window::list_toplevels()
                .into_iter()
                .filter_map(|w| w.downcast::<gtk::Window>().ok())
                .all(|w| !w.is_visible() || f.handle_windows().contains(&w)),
            "the dialog is gone"
        );
    }

    fn collect_labels(widget: &gtk::Widget, into: &mut Vec<String>) {
        if let Some(label) = widget.downcast_ref::<gtk::Label>() {
            into.push(label.text().to_string());
        }
        let mut child = widget.first_child();
        while let Some(c) = child {
            collect_labels(&c, into);
            child = c.next_sibling();
        }
    }

    pub fn file_dialogs_report_cancellation(f: &Fixture) {
        let window = f.ui.create_window("dialog host", Size::new(600.0, 400.0));
        f.ui.core().tick();
        let answer = Rc::new(RefCell::new(Some(Some(vec![]))));
        let a = answer.clone();
        let reply = f.ui.open_file(Some(window), OpenFile::new().multiple());
        f.ui.spawn_local(async move { *a.borrow_mut() = Some(reply.await) });
        pump_until(f, "the file dialog", || dialog_window(f).is_some());

        dialog_window(f).unwrap().close();
        pump_until(f, "the answer", || *answer.borrow() == Some(None));
        f.ui.destroy(window);
        f.ui.core().tick();
    }

    /// Destroying their window cancels both: the alert answers its cancel
    /// button, the file dialog no paths, and both windows go.
    pub fn dialogs_close_with_their_window(f: &Fixture) {
        let window = f.ui.create_window("dialog host", Size::new(600.0, 400.0));
        f.ui.core().tick();
        let answers = Rc::new(RefCell::new((None, None)));
        let (a, b) = (answers.clone(), answers.clone());
        let alert = f.ui.alert(Some(window), Alert::new("Proceed?").button("Yes").button("No"));
        let open = f.ui.open_file(Some(window), OpenFile::new());
        f.ui.spawn_local(async move { a.borrow_mut().0 = Some(alert.await) });
        f.ui.spawn_local(async move { b.borrow_mut().1 = Some(open.await) });
        let dialogs = || {
            let ours = f.handle_windows();
            gtk::Window::list_toplevels()
                .into_iter()
                .filter_map(|w| w.downcast::<gtk::Window>().ok())
                .filter(|w| w.is_visible() && !ours.contains(w))
                .count()
        };
        pump_until(f, "both dialogs", || dialogs() == 2);

        f.ui.destroy(window);
        f.ui.core().tick();
        pump_until(f, "the answers", || *answers.borrow() == (Some(1), Some(None)));
        pump_until(f, "the dialogs to close", || dialogs() == 0);
    }

    /// Dropping what awaits a dialog takes it down, and only it.
    pub fn dialogs_no_one_awaits_close(f: &Fixture) {
        let window = f.ui.create_window("dialog host", Size::new(600.0, 400.0));
        f.ui.core().tick();
        let alert = f.ui.alert(Some(window), Alert::new("Proceed?").button("Yes").button("No"));
        let open = f.ui.open_file(Some(window), OpenFile::new());
        let dialogs = || {
            let ours = f.handle_windows();
            gtk::Window::list_toplevels()
                .into_iter()
                .filter_map(|w| w.downcast::<gtk::Window>().ok())
                .filter(|w| w.is_visible() && !ours.contains(w))
                .count()
        };
        pump_until(f, "both dialogs", || dialogs() == 2);

        drop(alert);
        pump_until(f, "the alert to close", || dialogs() == 1);
        drop(open);
        pump_until(f, "the file dialog to close", || dialogs() == 0);
        f.ui.destroy(window);
        f.ui.core().tick();
    }

    #[allow(deprecated)] // GtkFileChooser: what GtkFileDialog shows without a portal
    pub fn file_dialogs_start_in_their_folder_and_offer_every_file(f: &Fixture) {
        let window = f.ui.create_window("dialog host", Size::new(600.0, 400.0));
        f.ui.core().tick();
        let folder = std::env::temp_dir().canonicalize().unwrap();
        let request = OpenFile::new()
            .filter(FileFilter::new("Text", ["txt"]))
            .filter(FileFilter::all("All files"))
            .start_folder(&folder);
        let answer = Rc::new(RefCell::new(None));
        let a = answer.clone();
        let reply = f.ui.open_file(Some(window), request);
        f.ui.spawn_local(async move { *a.borrow_mut() = Some(reply.await) });
        pump_until(f, "the file dialog", || dialog_window(f).is_some());

        let dialog = dialog_window(f).unwrap();
        let chooser = dialog.dynamic_cast_ref::<gtk::FileChooser>().expect("a file chooser");
        pump_until(f, "the start folder", || chooser.current_folder().and_then(|d| d.path()).as_ref() == Some(&folder));
        let filters: Vec<gtk::FileFilter> =
            chooser.filters().iter::<gtk::FileFilter>().filter_map(Result::ok).collect();
        let names: Vec<_> = filters.iter().map(|f| f.name().unwrap_or_default().to_string()).collect();
        assert_eq!(names, ["Text", "All files"]);
        assert!(filters[1].to_gvariant().print(false).contains("'*'"), "every file: {}", filters[1].to_gvariant());

        dialog.close();
        pump_until(f, "the answer", || *answer.borrow() == Some(None));
        f.ui.destroy(window);
        f.ui.core().tick();
    }

    /// Trashes a file of its own into the home trash (the file is made in
    /// the data folder, on the trash's disk), checks the freedesktop.org
    /// trash has it with the `.trashinfo` Files restores from, and deletes both.
    pub fn trash_moves_files_to_the_home_trash(f: &Fixture) {
        let data = std::env::var_os("XDG_DATA_HOME")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::env::home_dir().unwrap().join(".local/share"));
        let name = format!("mitsuami-trash-check-{}.txt", std::process::id());
        let file = data.join(&name);
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(&file, b"trash me").unwrap();
        let answer = Rc::new(RefCell::new(None));
        let a = answer.clone();
        let reply = f.ui.trash(None, vec![file.clone()]);
        f.ui.spawn_local(async move { *a.borrow_mut() = Some(reply.await) });
        pump_until(f, "the trash", || answer.borrow().is_some());

        assert_eq!(*answer.borrow(), Some(Ok(())));
        assert!(!file.exists(), "the file left its folder");
        let (trashed, info) =
            (data.join("Trash/files").join(&name), data.join("Trash/info").join(format!("{name}.trashinfo")));
        assert!(trashed.exists() && info.exists(), "in the trash, with what restoring it needs");
        std::fs::remove_file(trashed).unwrap();
        std::fs::remove_file(info).unwrap();
    }

    /// Notifications go under the app's id, which the shell knows the app
    /// by: without one there's nothing to send them from. Nothing shows.
    pub fn notifications_need_an_app_id(f: &Fixture) {
        let answer = Rc::new(RefCell::new(None));
        let a = answer.clone();
        let reply = f.ui.notify(Notification::new("Done").body("Nothing to see"));
        f.ui.spawn_local(async move { *a.borrow_mut() = Some(reply.await) });
        pump_until(f, "the answer", || answer.borrow().is_some());
        assert_eq!(*answer.borrow(), Some(Err(ServiceError::Unavailable)));
        // Withdrawing one that was never sent does nothing.
        f.ui.withdraw_notification("missing");
    }

    /// An embedded app sends from the host's application, and registers
    /// none of its own: this process has none, so there's nothing to send
    /// from, and the app's id stays free on the bus.
    pub fn embedded_notifications_need_the_hosts_application(_: &Fixture) {
        const ID: &str = "br.com.roboport.mitsuami.EmbeddedNotifications";
        let embedded = mitsuami_gtk::start(mitsuami_core::AppInfo::new().id(ID), |_| {}, || {});
        let ui = embedded.ui().clone();
        let answer = Rc::new(RefCell::new(None));
        let a = answer.clone();
        let reply = ui.notify(Notification::new("Done").id("one"));
        ui.spawn_local(async move { *a.borrow_mut() = Some(reply.await) });
        let started = Instant::now();
        while answer.borrow().is_none() {
            assert!(started.elapsed() < Duration::from_secs(5), "timed out waiting for the answer");
            embedded.pump(Some(Duration::from_millis(10)));
        }
        assert_eq!(*answer.borrow(), Some(Err(ServiceError::Unavailable)));
        ui.withdraw_notification("one");
        if let Ok(bus) = gtk::gio::bus_get_sync(gtk::gio::BusType::Session, None::<&gtk::gio::Cancellable>) {
            let owned = bus
                .call_sync(
                    Some("org.freedesktop.DBus"),
                    "/org/freedesktop/DBus",
                    "org.freedesktop.DBus",
                    "NameHasOwner",
                    Some(&(ID,).to_variant()),
                    Some(glib::VariantTy::new("(b)").unwrap()),
                    gtk::gio::DBusCallFlags::NONE,
                    -1,
                    None::<&gtk::gio::Cancellable>,
                )
                .ok()
                .and_then(|reply| reply.get::<(bool,)>())
                .is_some_and(|(owned,)| owned);
            assert!(!owned, "the embedded app registered its id");
        }
    }

    /// A pump says whether it handled anything: not when its wait ran out,
    /// nor for a bare wakeup; yes for a source that was ready.
    pub fn pumps_report_what_they_handled(_: &Fixture) {
        let embedded = mitsuami_gtk::start(mitsuami_core::AppInfo::new(), |_| {}, || {});
        let quiet = || {
            for _ in 0..100 {
                if embedded.pump(Some(Duration::ZERO)) == Some(false) {
                    return;
                }
            }
            panic!("the loop never went quiet");
        };
        quiet();
        assert_eq!(embedded.pump(Some(Duration::from_millis(20))), Some(false), "the wait ran out");
        glib::MainContext::default().wakeup();
        assert_eq!(embedded.pump(Some(Duration::from_millis(20))), Some(false), "a bare wakeup");
        let ran = Rc::new(Cell::new(false));
        let r = ran.clone();
        glib::timeout_add_local_once(Duration::from_millis(5), move || r.set(true));
        assert_eq!(embedded.pump(Some(Duration::from_secs(1))), Some(true), "a source was ready");
        assert!(ran.get());
    }
}

#[cfg(target_os = "linux")]
fn main() {
    use std::panic::{AssertUnwindSafe, catch_unwind};

    type Check = (&'static str, fn(&checks::Fixture));
    let checks: [Check; 15] = [
        ("clipboard_round_trips", checks::clipboard_round_trips),
        ("menus_are_installed_and_activate", checks::menus_are_installed_and_activate),
        ("items_check_nest_and_take_roles", checks::items_check_nest_and_take_roles),
        ("windows_show_their_own_menus", checks::windows_show_their_own_menus),
        ("dialogs_show_only_their_own_menus", checks::dialogs_show_only_their_own_menus),
        ("alerts_are_answered_through_their_buttons", checks::alerts_are_answered_through_their_buttons),
        ("fatal_errors_show_until_dismissed", checks::fatal_errors_show_until_dismissed),
        ("file_dialogs_report_cancellation", checks::file_dialogs_report_cancellation),
        ("dialogs_close_with_their_window", checks::dialogs_close_with_their_window),
        ("dialogs_no_one_awaits_close", checks::dialogs_no_one_awaits_close),
        (
            "file_dialogs_start_in_their_folder_and_offer_every_file",
            checks::file_dialogs_start_in_their_folder_and_offer_every_file,
        ),
        ("trash_moves_files_to_the_home_trash", checks::trash_moves_files_to_the_home_trash),
        ("notifications_need_an_app_id", checks::notifications_need_an_app_id),
        (
            "embedded_notifications_need_the_hosts_application",
            checks::embedded_notifications_need_the_hosts_application,
        ),
        ("pumps_report_what_they_handled", checks::pumps_report_what_they_handled),
    ];
    let filter: Vec<String> = std::env::args().skip(1).filter(|a| !a.starts_with('-')).collect();
    let fixture = checks::fixture();
    let mut failed = 0;
    println!("\nrunning {} tests", checks.len());
    for (name, check) in checks {
        if !filter.is_empty() && !filter.iter().any(|f| name.contains(f.as_str())) {
            continue;
        }
        let ok = catch_unwind(AssertUnwindSafe(|| check(&fixture))).is_ok();
        println!("test {name} ... {}", if ok { "ok" } else { "FAILED" });
        failed += usize::from(!ok);
    }
    println!("\ntest result: {}. {failed} failed\n", if failed == 0 { "ok" } else { "FAILED" });
    std::process::exit(if failed == 0 { 0 } else { 101 });
}

#[cfg(not(target_os = "linux"))]
fn main() {}
