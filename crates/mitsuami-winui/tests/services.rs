//! The real WinUI services, end to end: clipboard (kept in memory), the
//! menu bar, alerts (`ContentDialog`), file pickers, withdrawing
//! notifications (none is shown) and the tray's menu. App tests use
//! scripted services instead, so this is where the native ones are checked.
//!
//! A plain `main` (harness = false): XAML runs on the thread that started it.

#[cfg(all(windows, target_env = "msvc", not(feature = "empty")))]
mod checks {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    use mitsuami_core::services::{Alert, Menu, MenuBar, MenuItem, OpenFile, Shortcut};
    use mitsuami_core::{Core, Modality, NodeId, Prop, Size, Ui, UiCore};
    use mitsuami_reactive::signal;
    use mitsuami_winui::bindings as w;
    use mitsuami_winui::{BackendOptions, WinUiBackend, WinUiHandle};
    use windows_core::Interface;

    pub struct Fixture {
        pub ui: Ui,
        pub handle: WinUiHandle,
    }

    pub fn fixture() -> Fixture {
        mitsuami_winui::init_for_tests();
        let options = BackendOptions { show_windows: false, private_clipboard: true, ..BackendOptions::default() };
        let backend = WinUiBackend::new(options);
        let handle = backend.handle();
        Fixture { ui: Core::start(backend), handle }
    }

    /// Lets XAML deliver completions, then ticks the UI, until `done`.
    fn pump_until(ui: &Ui, what: &str, done: impl Fn() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !done() {
            assert!(Instant::now() < deadline, "timed out waiting for {what}");
            mitsuami_winui::pump();
            ui.core().tick();
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn children(object: &w::DependencyObject) -> Vec<w::DependencyObject> {
        let count = w::VisualTreeHelper::GetChildrenCount(object).unwrap_or(0);
        (0..count).filter_map(|i| w::VisualTreeHelper::GetChild(object, i).ok()).collect()
    }

    /// A button in the visual tree under `object` whose content is `label`.
    fn find_button(object: &w::DependencyObject, label: &str) -> Option<w::Button> {
        if let Ok(button) = object.cast::<w::Button>() {
            let content = button.cast::<w::IContentControl>().ok()?.Content().ok();
            let text = content.and_then(|c| c.cast::<w::IPropertyValue>().ok()?.GetString().ok());
            if text.as_deref() == Some(label) {
                return Some(button);
            }
        }
        children(object).iter().find_map(|c| find_button(c, label))
    }

    fn invoke(element: &impl Interface) {
        let peer = w::FrameworkElementAutomationPeer::CreatePeerForElement(&element.cast::<w::UIElement>().unwrap())
            .expect("an automation peer");
        let invoke: w::IInvokeProvider =
            peer.GetPattern(w::PatternInterface::Invoke).and_then(|p| p.cast()).expect("the Invoke pattern");
        invoke.Invoke().unwrap();
    }

    fn window(f: &Fixture, title: &str) -> NodeId {
        let window = f.ui.create_window(title, Size::new(400.0, 300.0));
        f.ui.core().tick();
        window
    }

    fn hwnd(f: &Fixture, window: NodeId) -> w::HWND {
        let xaml = f.handle.xaml_window(window).expect("a XAML window");
        let id =
            xaml.cast::<w::IWindow2>().unwrap().AppWindow().unwrap().cast::<w::IAppWindow>().unwrap().Id().unwrap();
        id.value as usize as w::HWND
    }

    /// The window's root grid: the title bar, the menu bar and toolbar's
    /// row, then the content.
    fn root(f: &Fixture, window: NodeId) -> w::DependencyObject {
        let xaml = f.handle.xaml_window(window).expect("a XAML window");
        xaml.cast::<w::IWindow>().unwrap().Content().unwrap().cast().unwrap()
    }

    /// The window's menu bar, in the row it shares with the toolbar.
    fn find_menu_bar(f: &Fixture, window: NodeId) -> Option<w::MenuBar> {
        children(&root(f, window)).iter().flat_map(children).find_map(|c| c.cast().ok())
    }

    /// Windows destroys an owner's windows with it: a dialog still open as
    /// its window goes stays until the app destroys it, and XAML crashes
    /// closing a window that's gone.
    pub fn a_dialog_outlives_its_window(f: &Fixture) {
        for modality in [Modality::Window, Modality::Application] {
            let owner = window(f, "Owner");
            let dialog = f.ui.create_window("Dialog", Size::new(200.0, 100.0));
            f.ui.set_prop(dialog, Prop::Modal { owner: Some(owner), modality });
            f.ui.core().tick();
            // Owned, as it is once shown, which these windows never are.
            let shown = hwnd(f, dialog);
            unsafe { w::SetWindowLongPtrW(shown, w::GWLP_HWNDPARENT, hwnd(f, owner) as isize) };

            f.ui.destroy(owner);
            f.ui.core().tick();
            mitsuami_winui::pump();
            assert!(unsafe { w::IsWindowEnabled(shown) }.as_bool(), "{modality:?}: it went with its owner");
            f.ui.destroy(dialog);
            f.ui.core().tick();
            mitsuami_winui::pump();
            assert!(!unsafe { w::IsWindowEnabled(shown) }.as_bool(), "{modality:?}: it closes");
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
        f.ui.core().tick();
        assert_eq!(*written.borrow(), Some(Ok(())));
        assert_eq!(read.borrow().as_deref(), Some("mitsuami ✓"));
    }

    pub fn menus_are_installed_and_activate(f: &Fixture) {
        let window = window(f, "menu host");
        let chosen = Rc::new(Cell::new(0));
        let c = chosen.clone();
        f.ui.set_menu(
            MenuBar::new()
                .menu(
                    Menu::new("File")
                        .item(
                            MenuItem::new("New").on_select(move || c.set(c.get() + 1)).shortcut(Shortcut::primary('n')),
                        )
                        .item(MenuItem::new("Unavailable").enabled(false)),
                )
                .menu(Menu::new("View").item(MenuItem::new("Zoom"))),
        );
        f.ui.core().tick();

        let bar = find_menu_bar(f, window).expect("a MenuBar in the window");
        let menus = bar.cast::<w::IMenuBar>().unwrap().Items().unwrap();
        let titles: Vec<String> = (0..menus.Size().unwrap())
            .map(|i| menus.GetAt(i).unwrap().cast::<w::IMenuBarItem>().unwrap().Title().unwrap())
            .collect();
        assert_eq!(titles, ["File", "View"]);

        let file = menus.GetAt(0).unwrap().cast::<w::IMenuBarItem>().unwrap().Items().unwrap();
        let new = file.GetAt(0).unwrap();
        let accelerators = new.cast::<w::IUIElement>().unwrap().KeyboardAccelerators().unwrap();
        let accelerator = accelerators.GetAt(0).expect("a keyboard accelerator");
        let accelerator: w::IKeyboardAccelerator = accelerator.cast().unwrap();
        assert_eq!(accelerator.Key().unwrap(), w::VirtualKey(b'N' as i32));
        assert_eq!(accelerator.Modifiers().unwrap(), w::VirtualKeyModifiers::Control);
        assert!(new.cast::<w::IControl>().unwrap().IsEnabled().unwrap());
        assert!(!file.GetAt(1).unwrap().cast::<w::IControl>().unwrap().IsEnabled().unwrap());

        invoke(&new);
        f.ui.core().tick();
        assert_eq!(chosen.get(), 1, "the handler ran");
        f.ui.set_menu(MenuBar::new());
        f.ui.destroy(window);
        f.ui.core().tick();
    }

    fn menu_bar(f: &Fixture, window: NodeId) -> Option<windows_collections::IVector<w::MenuBarItem>> {
        let bar = find_menu_bar(f, window)?;
        bar.cast::<w::IMenuBar>().unwrap().Items().ok()
    }

    fn titles(menus: &windows_collections::IVector<w::MenuBarItem>) -> Vec<String> {
        (0..menus.Size().unwrap())
            .map(|i| menus.GetAt(i).unwrap().cast::<w::IMenuBarItem>().unwrap().Title().unwrap())
            .collect()
    }

    fn text(item: &w::MenuFlyoutItemBase) -> String {
        match item.cast::<w::IMenuFlyoutSubItem>() {
            Ok(sub) => sub.Text().unwrap(),
            Err(_) => item.cast::<w::IMenuFlyoutItem>().map(|i| i.Text().unwrap()).unwrap_or_default(),
        }
    }

    /// A window's own menus join the app's in its bar, and only its bar;
    /// check marks are toggle and radio items, updated in place.
    pub fn window_menus_nest_and_check(f: &Fixture) {
        let (host, other) = (window(f, "menu host"), window(f, "other window"));
        let sidebar = signal(true);
        let zoom = signal(1);
        f.ui.set_menu(MenuBar::new().menu(Menu::new("File").item(MenuItem::new("New"))));
        f.ui.set_window_menu(
            host,
            MenuBar::new().menu(Menu::new("File").item(MenuItem::new("Run"))).menu(
                Menu::new("View")
                    .item(MenuItem::new("Show Sidebar").bind(sidebar))
                    .separator()
                    .item(MenuItem::new("Small").radio((zoom, 1)))
                    .item(MenuItem::new("Large").radio((zoom, 2)))
                    .submenu(Menu::new("Tools").item(MenuItem::new("Options"))),
            ),
        );
        f.ui.core().tick();

        let menus = menu_bar(f, host).expect("a MenuBar in the window");
        assert_eq!(titles(&menus), ["File", "View"]);
        let file = menus.GetAt(0).unwrap().cast::<w::IMenuBarItem>().unwrap().Items().unwrap();
        let file: Vec<String> = (0..file.Size().unwrap()).map(|i| text(&file.GetAt(i).unwrap())).collect();
        assert_eq!(file, ["New", "", "Run"], "the window's File joins the app's, after a separator");
        assert_eq!(titles(&menu_bar(f, other).expect("the app's menus")), ["File"]);

        let view = menus.GetAt(1).unwrap().cast::<w::IMenuBarItem>().unwrap().Items().unwrap();
        let toggle = view.GetAt(0).unwrap();
        assert!(toggle.cast::<w::IToggleMenuFlyoutItem>().unwrap().IsChecked().unwrap());
        let radio = |i| view.GetAt(i).unwrap().cast::<w::IRadioMenuFlyoutItem>().unwrap();
        assert_eq!(radio(2).GroupName().unwrap(), radio(3).GroupName().unwrap(), "one group");
        assert!(radio(2).IsChecked().unwrap() && !radio(3).IsChecked().unwrap());
        let tools = view.GetAt(4).unwrap().cast::<w::IMenuFlyoutSubItem>().expect("a submenu");
        assert_eq!(tools.Text().unwrap(), "Tools");
        assert_eq!(text(&tools.Items().unwrap().GetAt(0).unwrap()), "Options");

        sidebar.set(false);
        zoom.set(2);
        f.ui.core().tick();
        assert!(!toggle.cast::<w::IToggleMenuFlyoutItem>().unwrap().IsChecked().unwrap(), "the same item, updated");
        assert!(!radio(2).IsChecked().unwrap() && radio(3).IsChecked().unwrap());

        f.ui.set_window_menu(host, MenuBar::new());
        f.ui.set_menu(MenuBar::new());
        f.ui.core().tick();
        assert!(menu_bar(f, host).is_none(), "no menus, no bar");
        f.ui.destroy(host);
        f.ui.destroy(other);
        f.ui.core().tick();
    }

    /// Windows dialogs have no menu bar of the app's: only their own.
    pub fn dialogs_show_only_their_own_menus(f: &Fixture) {
        let main = f.ui.create_window("main", Size::new(400.0, 300.0));
        let dialog = f.ui.create_window("dialog", Size::new(300.0, 200.0));
        // Set before its Create goes out, as a modal `Window` does.
        f.ui.set_prop(dialog, Prop::Modal { owner: Some(main), modality: Modality::Window });
        f.ui.set_menu(MenuBar::new().menu(Menu::new("File").item(MenuItem::new("New"))));
        f.ui.set_window_menu(dialog, MenuBar::new().menu(Menu::new("Format").item(MenuItem::new("Bold"))));
        f.ui.core().tick();
        let bar = find_menu_bar(f, dialog).expect("the dialog's own MenuBar");
        let menus = bar.cast::<w::IMenuBar>().unwrap().Items().unwrap();
        let titles: Vec<String> = (0..menus.Size().unwrap())
            .map(|i| menus.GetAt(i).unwrap().cast::<w::IMenuBarItem>().unwrap().Title().unwrap().to_string())
            .collect();
        assert_eq!(titles, ["Format"]);
        f.ui.destroy(dialog);
        f.ui.destroy(main);
        f.ui.set_menu(MenuBar::new());
        f.ui.core().tick();
    }

    pub fn alerts_are_answered_through_their_dialog(f: &Fixture) {
        let window = window(f, "alert host");
        let answer = Rc::new(RefCell::new(None));
        let a = answer.clone();
        let reply = f.ui.alert(Some(window), Alert::new("Proceed?").button("Yes").button("Maybe").button("No"));
        f.ui.spawn_local(async move { *a.borrow_mut() = Some(reply.await) });

        let xaml_root = root(f, window).cast::<w::IUIElement>().unwrap().XamlRoot().unwrap();
        let no = Rc::new(RefCell::new(None));
        pump_until(&f.ui, "the dialog's No button", || {
            let popups = w::VisualTreeHelper::GetOpenPopupsForXamlRoot(&xaml_root).unwrap();
            let found = (0..popups.Size().unwrap_or(0)).find_map(|i| {
                let child = popups.GetAt(i).ok()?.cast::<w::IPopup>().ok()?.Child().ok()?;
                find_button(&child.cast().ok()?, "No")
            });
            *no.borrow_mut() = found;
            no.borrow().is_some()
        });
        invoke(no.borrow().as_ref().unwrap());
        pump_until(&f.ui, "the answer", || answer.borrow().is_some());

        assert_eq!(*answer.borrow(), Some(2), "the last button is the dialog's close button");
        f.ui.destroy(window);
        f.ui.core().tick();
    }

    /// An alert that can't show (its window went before its turn) answers
    /// what Escape would, and the alerts after it still show: nothing else
    /// would show the next one.
    pub fn an_alert_that_cant_show_lets_the_next_one(f: &Fixture) {
        let gone = window(f, "gone");
        f.ui.destroy(gone);
        f.ui.core().tick();
        let host = window(f, "alert host");
        let answers = Rc::new(RefCell::new([None; 3]));
        let ask = |i: usize, window, title: &str| {
            let reply = f.ui.alert(Some(window), Alert::new(title).button("Yes").button("No"));
            let answers = answers.clone();
            f.ui.spawn_local(async move { answers.borrow_mut()[i] = Some(reply.await) });
        };
        // The first shows; the lost one and the last wait behind it.
        ask(0, host, "First?");
        ask(1, gone, "Lost?");
        ask(2, host, "Last?");

        let xaml_root = root(f, host).cast::<w::IUIElement>().unwrap().XamlRoot().unwrap();
        let no = |what: &str| {
            let found = Rc::new(RefCell::new(None));
            pump_until(&f.ui, what, || {
                let popups = w::VisualTreeHelper::GetOpenPopupsForXamlRoot(&xaml_root).unwrap();
                let button = (0..popups.Size().unwrap_or(0)).find_map(|i| {
                    let child = popups.GetAt(i).ok()?.cast::<w::IPopup>().ok()?.Child().ok()?;
                    find_button(&child.cast().ok()?, "No")
                });
                *found.borrow_mut() = button;
                found.borrow().is_some()
            });
            found.borrow_mut().take().unwrap()
        };
        invoke(&no("the first alert"));
        pump_until(&f.ui, "the first answer", || answers.borrow()[0].is_some());
        // Its turn came with the first's answer: the lost one can't show,
        // and the last still does.
        invoke(&no("the last alert"));
        pump_until(&f.ui, "the last answer", || answers.borrow()[2].is_some());
        assert_eq!(*answers.borrow(), [Some(1), Some(1), Some(1)], "the lost one answered as Escape would");
        f.ui.destroy(host);
        f.ui.core().tick();
    }

    /// XAML shows one `ContentDialog` at a time: over one of the app's own,
    /// `ShowAsync` fails at once, and the alert answers what Escape would.
    /// Its first button, which nobody chose, may be the one that deletes.
    pub fn an_alert_over_the_apps_own_dialog_isnt_answered_yes(f: &Fixture) {
        let host = window(f, "alert host");
        pump_until(&f.ui, "the window's XAML root", || {
            root(f, host).cast::<w::IUIElement>().unwrap().XamlRoot().is_ok()
        });
        let own = w::ContentDialog::new().unwrap();
        let xaml_root = root(f, host).cast::<w::IUIElement>().unwrap().XamlRoot().unwrap();
        own.cast::<w::IUIElement>().unwrap().SetXamlRoot(&xaml_root).unwrap();
        let shown = own.cast::<w::IContentDialog>().unwrap().ShowAsync().unwrap();

        let reply = f.ui.alert(Some(host), Alert::new("Delete it?").button("Delete").button("Cancel"));
        let answer = Rc::new(Cell::new(None));
        let a = answer.clone();
        f.ui.spawn_local(async move { a.set(Some(reply.await)) });
        pump_until(&f.ui, "the alert's answer", || answer.get().is_some());
        assert_eq!(answer.get(), Some(1), "Cancel, as Escape would");

        shown.Cancel().unwrap();
        f.ui.destroy(host);
        f.ui.core().tick();
        mitsuami_winui::pump();
    }

    /// A path with a NUL in it is refused: Windows would read it cut at the
    /// NUL, and recycle (or launch) the folder it names, not the file.
    pub fn a_path_with_a_nul_is_refused(f: &Fixture) {
        let folder = std::env::temp_dir().join(format!("mitsuami-nul-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("kept.txt"), "kept").unwrap();
        let mut cut = folder.clone().into_os_string();
        cut.push("\0junk.txt");
        let answers = Rc::new(RefCell::new((None, None)));
        let (a, b) = (answers.clone(), answers.clone());
        let trash = f.ui.trash(None, vec![cut.clone().into()]);
        let launch = f.ui.launch(None, mitsuami_core::services::Launch::Path(cut.into()));
        f.ui.spawn_local(async move { a.borrow_mut().0 = Some(trash.await) });
        f.ui.spawn_local(async move { b.borrow_mut().1 = Some(launch.await) });
        pump_until(&f.ui, "the answers", || {
            let answers = answers.borrow();
            answers.0.is_some() && answers.1.is_some()
        });
        let (trashed, launched) = answers.borrow().clone();
        assert!(matches!(trashed, Some(Err(_))), "{trashed:?}");
        assert!(matches!(launched, Some(Err(_))), "{launched:?}");
        assert!(folder.join("kept.txt").exists(), "the folder went");
        std::fs::remove_dir_all(&folder).unwrap();
    }

    /// The file dialog's top-level window, owned by our process.
    fn file_dialog() -> Option<w::HWND> {
        unsafe extern "system" fn visit(hwnd: w::HWND, found: w::LPARAM) -> windows_core::BOOL {
            let mut pid = 0;
            unsafe { w::GetWindowThreadProcessId(hwnd, &mut pid) };
            let mut class = [0u16; 64];
            let len = unsafe { w::GetClassNameW(hwnd, windows_core::PWSTR(class.as_mut_ptr()), 64) };
            let is_dialog = String::from_utf16_lossy(&class[..len.max(0) as usize]) == "#32770";
            if pid == unsafe { w::GetCurrentProcessId() } && is_dialog && unsafe { w::IsWindowVisible(hwnd) }.as_bool()
            {
                unsafe { *(found as *mut w::HWND) = hwnd };
                return false.into();
            }
            true.into()
        }
        let mut found: w::HWND = std::ptr::null_mut();
        unsafe { _ = w::EnumWindows(Some(visit), &mut found as *mut w::HWND as w::LPARAM) };
        (!found.is_null()).then_some(found)
    }

    pub fn open_pickers_report_cancellation(f: &Fixture) {
        let window = window(f, "picker host");
        let answer = Rc::new(RefCell::new(Some(Some(vec![]))));
        let a = answer.clone();
        let reply = f.ui.open_file(Some(window), OpenFile::new().multiple());
        f.ui.spawn_local(async move { *a.borrow_mut() = Some(reply.await) });

        let dialog = Rc::new(Cell::new(None));
        pump_until(&f.ui, "the file dialog", || {
            dialog.set(file_dialog());
            dialog.get().is_some()
        });
        unsafe { _ = w::PostMessageW(dialog.get().unwrap(), w::WM_CLOSE as u32, 0, 0) };
        pump_until(&f.ui, "the answer", || !matches!(*answer.borrow(), Some(Some(_))));

        assert_eq!(*answer.borrow(), Some(None), "cancelled");
        f.ui.destroy(window);
        f.ui.core().tick();
    }

    /// Destroying their window cancels both: the alert answers its close
    /// button, the picker no paths, and the picker's window goes.
    pub fn dialogs_close_with_their_window(f: &Fixture) {
        let window = window(f, "dialog host");
        let answers = Rc::new(RefCell::new((None, None)));
        let (a, b) = (answers.clone(), answers.clone());
        let alert = f.ui.alert(Some(window), Alert::new("Proceed?").button("Yes").button("No"));
        let open = f.ui.open_file(Some(window), OpenFile::new());
        f.ui.spawn_local(async move { a.borrow_mut().0 = Some(alert.await) });
        f.ui.spawn_local(async move { b.borrow_mut().1 = Some(open.await) });
        let xaml_root = root(f, window).cast::<w::IUIElement>().unwrap().XamlRoot().unwrap();
        pump_until(&f.ui, "the alert", || {
            w::VisualTreeHelper::GetOpenPopupsForXamlRoot(&xaml_root).is_ok_and(|p| p.Size().unwrap_or(0) > 0)
        });
        pump_until(&f.ui, "the file dialog", || file_dialog().is_some());

        f.ui.destroy(window);
        f.ui.core().tick();
        pump_until(&f.ui, "the answers", || *answers.borrow() == (Some(1), Some(None)));
        pump_until(&f.ui, "the file dialog to close", || file_dialog().is_none());
    }

    /// Dropping what awaits a dialog takes it down, and only it.
    pub fn dialogs_no_one_awaits_close(f: &Fixture) {
        let window = window(f, "dialog host");
        let alert = f.ui.alert(Some(window), Alert::new("Proceed?").button("Yes").button("No"));
        let open = f.ui.open_file(Some(window), OpenFile::new());
        let xaml_root = root(f, window).cast::<w::IUIElement>().unwrap().XamlRoot().unwrap();
        let alert_up =
            || w::VisualTreeHelper::GetOpenPopupsForXamlRoot(&xaml_root).is_ok_and(|p| p.Size().unwrap_or(0) > 0);
        pump_until(&f.ui, "the alert", alert_up);
        pump_until(&f.ui, "the file dialog", || file_dialog().is_some());

        drop(alert);
        pump_until(&f.ui, "the alert to close", || !alert_up());
        assert!(file_dialog().is_some(), "the file dialog stays");
        drop(open);
        pump_until(&f.ui, "the file dialog to close", || file_dialog().is_none());
        f.ui.destroy(window);
        f.ui.core().tick();
    }

    /// Withdrawing ids nothing has shows nothing and answers nothing; it
    /// registers the test with Windows (where the platform has app
    /// notifications) and asks to remove tags none has, one long enough
    /// to go as a hash.
    pub fn withdrawing_unknown_notifications_does_nothing(f: &Fixture) {
        f.ui.withdraw_notification("mitsuami-never-shown");
        f.ui.withdraw_notification(&"x".repeat(100));
        f.ui.core().tick();
        mitsuami_winui::pump();
    }

    windows_core::link!("user32.dll" "system" fn EnumThreadWindows(thread : u32, callback : Option<unsafe extern "system" fn(w::HWND, w::LPARAM) -> windows_core::BOOL>, lparam : w::LPARAM) -> windows_core::BOOL);
    windows_core::link!("user32.dll" "system" fn EndMenu() -> windows_core::BOOL);

    /// This thread's top-level window of a class.
    fn thread_window(class: &str) -> Option<w::HWND> {
        unsafe extern "system" fn visit(hwnd: w::HWND, found: w::LPARAM) -> windows_core::BOOL {
            let (class, found) = unsafe { &mut *(found as *mut (String, Option<w::HWND>)) };
            let mut name = [0u16; 64];
            let len = unsafe { w::GetClassNameW(hwnd, windows_core::PWSTR(name.as_mut_ptr()), 64) };
            if String::from_utf16_lossy(&name[..len.max(0) as usize]) == *class {
                *found = Some(hwnd);
                return false.into();
            }
            true.into()
        }
        let mut search = (class.to_owned(), None);
        unsafe { _ = EnumThreadWindows(w::GetCurrentThreadId(), Some(visit), &mut search as *mut _ as w::LPARAM) };
        search.1
    }

    thread_local! {
        /// The keys the menu gets, and how often the timer came.
        static KEYS: RefCell<(Vec<u16>, u32)> = const { RefCell::new((Vec::new(), 0)) };
    }

    /// While the tray's menu is open, its modal loop runs this thread's
    /// timers: this one presses the keys in it, as the user would, or
    /// closes it if it never shows.
    unsafe extern "system" fn press(_: w::HWND, _: u32, timer: usize, _: u32) {
        let done = KEYS.with(|k| {
            let mut k = k.borrow_mut();
            k.1 += 1;
            let Some(menu) = thread_window("#32768") else { return k.1 > 50 };
            for key in std::mem::take(&mut k.0) {
                unsafe { _ = w::PostMessageW(menu, w::WM_KEYDOWN as u32, key as usize, 0) };
            }
            true
        });
        if done {
            unsafe { _ = w::KillTimer(std::ptr::null_mut(), timer) };
            if KEYS.with(|k| k.borrow().1 > 50) {
                unsafe { _ = EndMenu() };
            }
        }
    }

    /// Every item of the tray's menu runs when chosen, the one the core
    /// numbered 0 too: `TrackPopupMenuEx` answers 0 for no choice. The
    /// icon is added to the notification area while it runs.
    pub fn tray_items_run_whatever_their_ids(_: &Fixture) {
        use mitsuami_core::backend::Backend;
        use mitsuami_core::services::{MenuCheck, MenuEntry, MenuItemData, MenuRole, TrayData};
        const DOWN: u16 = 0x28;
        const ENTER: u16 = 0x0D;
        let backend = WinUiBackend::new(BackendOptions { show_windows: false, ..BackendOptions::default() });
        let mut services = backend.services();
        let item = |id, title: &str| {
            MenuEntry::Item(MenuItemData {
                id,
                title: title.into(),
                shortcut: None,
                enabled: true,
                check: MenuCheck::None,
                role: MenuRole::None,
            })
        };
        let tray = TrayData {
            title: "mitsuami's tray check".into(),
            icon: None,
            tooltip: String::new(),
            menu: vec![item(0, "Zero"), item(7, "Seven")],
        };
        let chosen = Rc::new(Cell::new(None));
        let activate = {
            let chosen = chosen.clone();
            Rc::new(move |id| chosen.set(Some(id)))
        };
        services.set_tray(Some(&tray), activate, Rc::new(|_| {}));
        let window = thread_window("MitsuamiTray").expect("the tray's window");
        for (keys, wanted) in [(vec![DOWN, ENTER], Some(0)), (vec![DOWN, DOWN, ENTER], Some(7)), (vec![], None)] {
            chosen.set(None);
            let escape = keys.is_empty();
            KEYS.with(|k| *k.borrow_mut() = (if escape { vec![0x1B] } else { keys }, 0));
            unsafe {
                w::SetTimer(std::ptr::null_mut(), 0, 50, Some(press));
                // A right-click on the icon, as Explorer reports it
                // (`NOTIFYICON_VERSION_4`): the menu opens there.
                w::SendMessageW(window, w::WM_APP as u32 + 1, 0, w::WM_CONTEXTMENU as isize);
            }
            assert_eq!(chosen.get(), wanted, "keys {:?}", KEYS.with(|k| k.borrow().1));
        }
        services.set_tray(None, Rc::new(|_| {}), Rc::new(|_| {}));
    }
}

#[cfg(all(windows, target_env = "msvc", not(feature = "empty")))]
fn main() {
    use std::panic::{AssertUnwindSafe, catch_unwind};

    type Check = (&'static str, fn(&checks::Fixture));
    let checks: [Check; 14] = [
        ("clipboard_round_trips", checks::clipboard_round_trips),
        ("menus_are_installed_and_activate", checks::menus_are_installed_and_activate),
        ("window_menus_nest_and_check", checks::window_menus_nest_and_check),
        ("dialogs_show_only_their_own_menus", checks::dialogs_show_only_their_own_menus),
        ("alerts_are_answered_through_their_dialog", checks::alerts_are_answered_through_their_dialog),
        ("an_alert_that_cant_show_lets_the_next_one", checks::an_alert_that_cant_show_lets_the_next_one),
        (
            "an_alert_over_the_apps_own_dialog_isnt_answered_yes",
            checks::an_alert_over_the_apps_own_dialog_isnt_answered_yes,
        ),
        ("a_path_with_a_nul_is_refused", checks::a_path_with_a_nul_is_refused),
        ("open_pickers_report_cancellation", checks::open_pickers_report_cancellation),
        ("dialogs_close_with_their_window", checks::dialogs_close_with_their_window),
        ("dialogs_no_one_awaits_close", checks::dialogs_no_one_awaits_close),
        ("a_dialog_outlives_its_window", checks::a_dialog_outlives_its_window),
        ("withdrawing_unknown_notifications_does_nothing", checks::withdrawing_unknown_notifications_does_nothing),
        ("tray_items_run_whatever_their_ids", checks::tray_items_run_whatever_their_ids),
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

#[cfg(not(all(windows, target_env = "msvc", not(feature = "empty"))))]
fn main() {}
