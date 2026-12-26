//! The platform's extensions: a node's native view tweaked after its
//! props, the app's own views hosted as nodes, and a GPU surface's native
//! handles; each there only once the instance enables it.

use std::cell::RefCell;
use std::ffi::{CStr, c_char, c_void};

use mitsuami::core::{NodeId, Ui, View};
use mitsuami_ffi::*;
use mitsuami_test::prelude::*;

// The test binary is a library of the core and this platform's extensions.
mitsuami_ffi::extensions![; mitsuami_ffi_platform::EXTENSIONS];

thread_local! {
    static HEARD: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

// Linux's and Windows' native views and tweaks are tested here.
/// A C string's text; empty for NULL.
unsafe fn c_text(text: *const c_char) -> String {
    if text.is_null() { String::new() } else { unsafe { CStr::from_ptr(text) }.to_string_lossy().into_owned() }
}

fn heard() -> Vec<String> {
    HEARD.with(|h| h.take())
}

/// Clicks and close requests are heard, for the testing extension's test.
unsafe extern "C" fn on_event(event: *const MimiEventDataBaseHeader, _user: *mut c_void) {
    let heard = match unsafe { (*event).r#type } {
        MIMI_TYPE_EVENT_DATA_CLICKED => "clicked",
        MIMI_TYPE_EVENT_DATA_WINDOW_CLOSE_REQUESTED => "close requested",
        MIMI_TYPE_EVENT_DATA_TOGGLED => "toggled",
        MIMI_TYPE_EVENT_DATA_TEXT_CHANGED => "text changed",
        MIMI_TYPE_EVENT_DATA_SUBMITTED => "submitted",
        MIMI_TYPE_EVENT_DATA_HOVER_CHANGED => "hover changed",
        MIMI_TYPE_EVENT_DATA_DOUBLE_CLICKED => "double-clicked",
        MIMI_TYPE_EVENT_DATA_FILE_DROP_HOVER_CHANGED => "files over",
        MIMI_TYPE_EVENT_DATA_FILES_DROPPED => "files dropped",
        MIMI_TYPE_EVENT_DATA_ROWS_MOVED => "rows moved",
        MIMI_TYPE_EVENT_DATA_SIDEBAR_ITEM_ACTIVATED => "sidebar item activated",
        MIMI_TYPE_EVENT_DATA_SELECTION_CHANGED => {
            let e = unsafe { &*(event as *const MimiEventDataSelectionChanged) };
            return HEARD.with(|h| h.borrow_mut().push(format!("chose {}", e.index)));
        }
        // A menu built as it opens: one item, "Built", id 1.
        MIMI_TYPE_EVENT_DATA_MENU_OPENING => {
            let e = unsafe { &*(event as *const MimiEventDataMenuOpening) };
            let built = [menu_item(1, c"Built")];
            assert_eq!(unsafe { mimiSetMenu(e.node, e.menu, 1, built.as_ptr()) }, MIMI_SUCCESS);
            return HEARD.with(|h| h.borrow_mut().push(format!("opening {}", e.menu)));
        }
        MIMI_TYPE_EVENT_DATA_MENU_ITEM_CHOSEN => {
            let e = unsafe { &*(event as *const MimiEventDataMenuItemChosen) };
            return HEARD.with(|h| h.borrow_mut().push(format!("menu {} item {}", e.menu, e.itemId)));
        }
        // The scripted services' answers, by the request's tag.
        MIMI_TYPE_EVENT_DATA_ALERT_ANSWERED => {
            let e = unsafe { &*(event as *const MimiEventDataAlertAnswered) };
            let tag = unsafe { c_text(e.userData as *const c_char) };
            return HEARD.with(|h| h.borrow_mut().push(format!("alert {tag} {} {}", e.outcome, e.buttonIndex)));
        }
        MIMI_TYPE_EVENT_DATA_FILE_DIALOG_ANSWERED => {
            let e = unsafe { &*(event as *const MimiEventDataFileDialogAnswered) };
            let tag = unsafe { c_text(e.userData as *const c_char) };
            let paths: Vec<String> = (0..e.pathCount as usize).map(|i| unsafe { c_text(*e.paths.add(i)) }).collect();
            return HEARD.with(|h| h.borrow_mut().push(format!("files {tag} {} {paths:?}", e.outcome)));
        }
        MIMI_TYPE_EVENT_DATA_REQUEST_FINISHED => {
            let e = unsafe { &*(event as *const MimiEventDataRequestFinished) };
            let (tag, why) = unsafe { (c_text(e.userData as *const c_char), c_text(e.message)) };
            return HEARD.with(|h| h.borrow_mut().push(format!("finished {tag} {} {why:?}", e.outcome)));
        }
        MIMI_TYPE_EVENT_DATA_NOTIFICATION_ACTIVATED => {
            let e = unsafe { &*(event as *const MimiEventDataNotificationActivated) };
            return HEARD.with(|h| h.borrow_mut().push(format!("notification {}", unsafe { c_text(e.id) })));
        }
        _ => return,
    };
    HEARD.with(|h| h.borrow_mut().push(heard.into()));
}

/// An instance driving the test's `Ui`, with every extension the library
/// has enabled, or none.
struct Instance(MimiInstance);

impl Instance {
    /// Made, then `before` runs on it, then it's attached.
    fn attach_after(ui: &Ui, enable: bool, before: impl FnOnce(MimiInstance)) -> Instance {
        let mut count = 0;
        assert_eq!(
            unsafe { mimiEnumerateInstanceExtensionProperties(0, &mut count, std::ptr::null_mut()) },
            MIMI_SUCCESS
        );
        let mut listed: Vec<MimiExtensionProperties> = (0..count)
            .map(|_| MimiExtensionProperties {
                r#type: MIMI_TYPE_EXTENSION_PROPERTIES,
                next: std::ptr::null_mut(),
                extensionName: [0; MIMI_MAX_EXTENSION_NAME_SIZE],
                extensionVersion: 0,
            })
            .collect();
        assert_eq!(
            unsafe { mimiEnumerateInstanceExtensionProperties(count, &mut count, listed.as_mut_ptr()) },
            MIMI_SUCCESS
        );
        let names: Vec<*const c_char> = listed.iter().map(|p| p.extensionName.as_ptr()).collect();
        let info = MimiInstanceCreateInfo {
            r#type: MIMI_TYPE_INSTANCE_CREATE_INFO,
            next: std::ptr::null(),
            flags: 0,
            applicationInfo: MimiApplicationInfo {
                id: c"com.example.Platform".as_ptr(),
                name: c"Platform".as_ptr(),
                apiVersion: mimiGetApiVersion(),
            },
            iconName: std::ptr::null(),
            iconFile: std::ptr::null(),
            enabledExtensionCount: if enable { count } else { 0 },
            enabledExtensionNames: names.as_ptr(),
            pfnEventCallback: Some(on_event),
            userData: std::ptr::null_mut(),
        };
        let mut instance = MimiInstance(0);
        assert_eq!(unsafe { mimiCreateInstance(&info, &mut instance) }, MIMI_SUCCESS);
        before(instance);
        assert_eq!(host::attach(instance, ui), MIMI_SUCCESS);
        Instance(instance)
    }

    fn attach(ui: &Ui, enable: bool) -> Instance {
        Instance::attach_after(ui, enable, |_| {})
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        assert_eq!(mimiDestroyInstance(self.0), MIMI_SUCCESS);
    }
}

struct Adopt(MimiNode);

impl View for Adopt {
    fn build(self, _: &Ui) -> NodeId {
        NodeId::from_raw(self.0.0)
    }
}

fn node(instance: &Instance, kind: MimiNodeKind, text: &CStr) -> MimiNode {
    let info = MimiNodeCreateInfo {
        r#type: MIMI_TYPE_NODE_CREATE_INFO,
        next: std::ptr::null(),
        flags: 0,
        kind,
        parent: MimiNode::NULL,
        userData: std::ptr::null_mut(),
        text: if text.is_empty() { std::ptr::null() } else { text.as_ptr() },
    };
    let mut made = MimiNode::NULL;
    assert_eq!(unsafe { mimiCreateNode(instance.0, &info, &mut made) }, MIMI_SUCCESS);
    made
}

/// The library's extensions are this platform's, and their functions are
/// an instance's only once it enables them.
#[mitsuami_test::test]
async fn the_platform_s_extensions_are_listed_and_enabled(app: TestApp) {
    let names: Vec<&str> = mitsuami_ffi_platform::EXTENSIONS.iter().map(|e| e.name).collect();
    assert!(names.iter().any(|n| n.ends_with("_native")), "{names:?}");
    let instance = Instance::attach(app.ui(), false);
    let text = node(&instance, MIMI_NODE_KIND_TEXT, c"x");
    #[cfg(all(target_os = "linux", not(feature = "kde")))]
    assert_eq!(
        mitsuami_ffi_platform::gtk_native::mimiSetGtkTweakROP(text, None, std::ptr::null_mut()),
        MIMI_ERROR_FUNCTION_UNSUPPORTED
    );
    #[cfg(all(windows, not(feature = "win32")))]
    assert_eq!(
        mitsuami_ffi_platform::winui_native::mimiSetWinUiTweakROP(text, None, std::ptr::null_mut()),
        MIMI_ERROR_FUNCTION_UNSUPPORTED
    );
    let _ = text;
}

#[cfg(all(target_os = "linux", not(feature = "kde")))]
mod gtk {
    use super::*;
    use mitsuami_ffi_platform::gtk_native::*;

    unsafe extern "C" fn tweaked(_node: MimiNode, widget: *mut c_void, _user: *mut c_void) {
        use mitsuami::gtk::gtk::{self, glib::translate::from_glib_none, prelude::*};
        assert!(!widget.is_null());
        let widget: gtk::Widget = unsafe { from_glib_none(widget.cast::<gtk::ffi::GtkWidget>()) };
        HEARD.with(|h| h.borrow_mut().push(format!("tweaked {}", widget.type_().name())));
    }

    /// A tweak gets the node's own widget, after its props and again when
    /// they change.
    #[mitsuami_test::test]
    async fn a_tweak_runs_on_the_node_s_widget_after_its_props(app: TestApp) {
        // Built with both toolkits, the app may run on the other.
        if mitsuami::toolkit() != mitsuami::Toolkit::Gtk {
            return;
        }
        let instance = Instance::attach(app.ui(), true);
        let button = node(&instance, MIMI_NODE_KIND_BUTTON, c"Share");
        app.mount(move || Adopt(button));
        assert_eq!(mimiSetGtkTweakROP(button, Some(tweaked), std::ptr::null_mut()), MIMI_SUCCESS);
        app.settle().await;
        if app.is_headless() {
            // Headless has no widgets to tweak.
            assert!(heard().is_empty());
            return;
        }
        assert_eq!(heard(), ["tweaked GtkButton"]);
        let label = c"Share again";
        assert_eq!(unsafe { mimiSetTextProperty(button, MIMI_TEXT_PROPERTY_LABEL, label.as_ptr()) }, MIMI_SUCCESS);
        app.settle().await;
        assert_eq!(heard(), ["tweaked GtkButton"]);
        // Taken away, it runs no more.
        assert_eq!(mimiSetGtkTweakROP(button, None, std::ptr::null_mut()), MIMI_SUCCESS);
        assert_eq!(unsafe { mimiSetTextProperty(button, MIMI_TEXT_PROPERTY_LABEL, c"Again".as_ptr()) }, MIMI_SUCCESS);
        app.settle().await;
        assert!(heard().is_empty());
    }

    thread_local! {
        static ENTRY: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    }

    unsafe extern "C" fn keep_entry(_node: MimiNode, widget: *mut c_void, _user: *mut c_void) {
        ENTRY.with(|e| e.set(widget as usize));
    }

    /// A search field's first suggestions show their list whenever they
    /// come: a C app sets them as the user types, after the field has
    /// focus. GTK's focus controller, made with the list, hadn't seen the
    /// focus come, and the list never showed (the C showcase, 2026-12-13).
    #[mitsuami_test::test]
    async fn suggestions_first_set_after_focus_show(app: TestApp) {
        // Built with both toolkits, the app may run on the other.
        if mitsuami::toolkit() != mitsuami::Toolkit::Gtk {
            return;
        }
        use mitsuami::gtk::gtk::{self, glib::translate::from_glib_none, prelude::*};
        let instance = Instance::attach(app.ui(), true);
        let field = node(&instance, MIMI_NODE_KIND_SEARCH_INPUT, c"");
        assert_eq!(mimiSetGtkTweakROP(field, Some(keep_entry), std::ptr::null_mut()), MIMI_SUCCESS);
        app.mount(move || Adopt(field));
        app.settle().await;
        if app.is_headless() {
            return;
        }
        assert_eq!(mimiFocusNode(field), MIMI_SUCCESS);
        app.settle().await;
        let titles = [c"apple".as_ptr(), c"apricot".as_ptr()];
        assert_eq!(unsafe { mimiSetSuggestions(field, 2, titles.as_ptr(), std::ptr::null()) }, MIMI_SUCCESS);
        app.settle().await;
        let entry: gtk::Widget = unsafe { from_glib_none(ENTRY.with(|e| e.get()) as *mut gtk::ffi::GtkWidget) };
        let mut child = entry.first_child();
        let mut shown = false;
        while let Some(c) = child {
            shown |= c.is::<gtk::Popover>() && c.is_visible();
            child = c.next_sibling();
        }
        assert!(shown, "the suggestions' list isn't shown");
    }

    thread_local! {
        static LABEL: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    }

    unsafe extern "C" fn make_label(_user: *mut c_void) -> *mut c_void {
        HEARD.with(|h| h.borrow_mut().push("created".into()));
        // As C makes it: a floating reference.
        let label = unsafe { mitsuami::gtk::gtk::ffi::gtk_label_new(c"native".as_ptr()) };
        LABEL.with(|l| l.set(label as usize));
        label.cast()
    }

    /// A view hosts the app's widget once the platform makes the node, and
    /// lets it go with the node.
    #[mitsuami_test::test]
    async fn a_view_hosts_the_app_s_widget_and_frees_it_with_the_node(app: TestApp) {
        // Built with both toolkits, the app may run on the other.
        if mitsuami::toolkit() != mitsuami::Toolkit::Gtk {
            return;
        }
        let instance = Instance::attach(app.ui(), true);
        let column = node(&instance, MIMI_NODE_KIND_CONTAINER, c"");
        let info = MimiGtkViewCreateInfoROP {
            r#type: MIMI_TYPE_GTK_VIEW_CREATE_INFO_ROP,
            next: std::ptr::null(),
            flags: 0,
            parent: column,
            userData: std::ptr::null_mut(),
            pfnCreate: Some(make_label),
        };
        let mut view = MimiNode::NULL;
        assert_eq!(unsafe { mimiCreateGtkViewROP(instance.0, &info, &mut view) }, MIMI_SUCCESS);
        let mut kind = 0;
        assert_eq!(unsafe { mimiGetNodeKind(view, &mut kind) }, MIMI_SUCCESS);
        assert_eq!(kind, MIMI_NODE_KIND_NATIVE_VIEW);
        app.mount(move || Adopt(column));
        app.settle().await;
        if app.is_headless() {
            assert!(heard().is_empty());
            return;
        }
        assert_eq!(heard(), ["created"]);
        // The node holds the only reference: destroying it frees the label.
        let label = {
            use mitsuami::gtk::gtk::{self, glib::translate::from_glib_none, prelude::*};
            let ptr = LABEL.with(|l| l.get()) as *mut gtk::ffi::GtkWidget;
            let label: gtk::Widget = unsafe { from_glib_none(ptr) };
            label.downgrade()
        };
        assert_eq!(mimiDestroyNode(view), MIMI_SUCCESS);
        app.settle().await;
        assert!(label.upgrade().is_none(), "the widget outlived its node");
        // Drawn widgets and views have no widget of mitsuami's to tweak.
        let other = {
            let mut other = MimiNode::NULL;
            assert_eq!(unsafe { mimiCreateGtkViewROP(instance.0, &info, &mut other) }, MIMI_SUCCESS);
            other
        };
        assert_eq!(mimiSetGtkTweakROP(other, None, std::ptr::null_mut()), MIMI_ERROR_VALIDATION_FAILURE);
    }
}

#[cfg(all(windows, not(feature = "win32")))]
mod winui {
    use super::*;
    use mitsuami::winui::bindings as w;
    use mitsuami::winui::windows_core::{IInspectable, Interface};
    use mitsuami_ffi_platform::winui_native::*;

    unsafe extern "C" fn tweaked(_node: MimiNode, element: *mut c_void, _user: *mut c_void) {
        let element = unsafe { IInspectable::from_raw_borrowed(&element) }.expect("the node's element");
        let class = element.GetRuntimeClassName().unwrap().to_string_lossy();
        // A tweak sets the element's properties by name: mid-turn, which
        // these may. Not its size, which is the core's layout.
        let set = unsafe { mimiSetWinUiPropertyROP(element.as_raw(), c"CornerRadius".as_ptr(), c"8".as_ptr()) };
        assert_eq!(set, MIMI_SUCCESS);
        HEARD.with(|h| h.borrow_mut().push(format!("tweaked {class}")));
    }

    /// A tweak gets the node's own element, after its props and again when
    /// they change, and sets what it sets by name.
    #[mitsuami_test::test]
    async fn a_tweak_runs_on_the_node_s_element_after_its_props(app: TestApp) {
        // Built with both toolkits, the app may run on the other.
        if mitsuami::toolkit() != mitsuami::Toolkit::WinUI {
            return;
        }
        let instance = Instance::attach(app.ui(), true);
        let button = node(&instance, MIMI_NODE_KIND_BUTTON, c"Share");
        app.mount(move || Adopt(button));
        assert_eq!(mimiSetWinUiTweakROP(button, Some(tweaked), std::ptr::null_mut()), MIMI_SUCCESS);
        app.settle().await;
        if app.is_headless() {
            // Headless has no elements to tweak.
            assert!(heard().is_empty());
            return;
        }
        let once = ["tweaked Microsoft.UI.Xaml.Controls.Button"];
        assert_eq!(heard(), once);
        let label = c"Share again";
        assert_eq!(unsafe { mimiSetTextProperty(button, MIMI_TEXT_PROPERTY_LABEL, label.as_ptr()) }, MIMI_SUCCESS);
        app.settle().await;
        assert_eq!(heard(), once);
        // Taken away, it runs no more.
        assert_eq!(mimiSetWinUiTweakROP(button, None, std::ptr::null_mut()), MIMI_SUCCESS);
        assert_eq!(unsafe { mimiSetTextProperty(button, MIMI_TEXT_PROPERTY_LABEL, c"Again".as_ptr()) }, MIMI_SUCCESS);
        app.settle().await;
        assert!(heard().is_empty());
    }

    thread_local! {
        static MADE: RefCell<Option<mitsuami::winui::windows_core::Weak<w::TextBlock>>> = const { RefCell::new(None) };
    }

    unsafe extern "C" fn make_text(_user: *mut c_void) -> *mut c_void {
        HEARD.with(|h| h.borrow_mut().push("created".into()));
        let text = w::TextBlock::new().unwrap();
        text.cast::<w::ITextBlock>().unwrap().SetText("native").unwrap();
        MADE.with(|m| *m.borrow_mut() = Some(text.downgrade().unwrap()));
        // As C makes it: a reference the node takes.
        text.cast::<IInspectable>().unwrap().into_raw()
    }

    /// A view hosts the app's element once the platform makes the node, and
    /// lets it go with the node.
    #[mitsuami_test::test]
    async fn a_view_hosts_the_app_s_element_and_frees_it_with_the_node(app: TestApp) {
        // Built with both toolkits, the app may run on the other.
        if mitsuami::toolkit() != mitsuami::Toolkit::WinUI {
            return;
        }
        let instance = Instance::attach(app.ui(), true);
        let column = node(&instance, MIMI_NODE_KIND_CONTAINER, c"");
        let info = MimiWinUiViewCreateInfoROP {
            r#type: MIMI_TYPE_WIN_UI_VIEW_CREATE_INFO_ROP,
            next: std::ptr::null(),
            flags: 0,
            parent: column,
            userData: std::ptr::null_mut(),
            pfnCreate: Some(make_text),
        };
        let mut view = MimiNode::NULL;
        assert_eq!(unsafe { mimiCreateWinUiViewROP(instance.0, &info, &mut view) }, MIMI_SUCCESS);
        let mut kind = 0;
        assert_eq!(unsafe { mimiGetNodeKind(view, &mut kind) }, MIMI_SUCCESS);
        assert_eq!(kind, MIMI_NODE_KIND_NATIVE_VIEW);
        app.mount(move || Adopt(column));
        app.settle().await;
        if app.is_headless() {
            assert!(heard().is_empty());
            return;
        }
        assert_eq!(heard(), ["created"]);
        let made = MADE.with(|m| m.borrow_mut().take()).expect("the view's element");
        let text = made.upgrade().expect("the element, while its node lives");
        assert_eq!(text.cast::<w::ITextBlock>().unwrap().Text().unwrap(), "native");
        drop(text);
        // The node holds the only reference: destroying it frees the element.
        assert_eq!(mimiDestroyNode(view), MIMI_SUCCESS);
        app.settle().await;
        assert!(made.upgrade().is_none(), "the element outlived its node");
        // Drawn widgets and views have no element of mitsuami's to tweak.
        let mut other = MimiNode::NULL;
        assert_eq!(unsafe { mimiCreateWinUiViewROP(instance.0, &info, &mut other) }, MIMI_SUCCESS);
        assert_eq!(mimiSetWinUiTweakROP(other, None, std::ptr::null_mut()), MIMI_ERROR_VALIDATION_FAILURE);
    }

    thread_local! {
        static THEMED: RefCell<Option<IInspectable>> = const { RefCell::new(None) };
    }

    unsafe extern "C" fn theme_foreground(_node: MimiNode, element: *mut c_void, _user: *mut c_void) {
        let foreground = c"{ThemeResource TextFillColorPrimaryBrush}";
        let set = unsafe { mimiSetWinUiPropertyROP(element, c"Foreground".as_ptr(), foreground.as_ptr()) };
        assert_eq!(set, MIMI_SUCCESS);
        let element = unsafe { IInspectable::from_raw_borrowed(&element) }.expect("the node's element");
        THEMED.with(|t| *t.borrow_mut() = Some(element.clone()));
    }

    /// A text's foreground in `theme`.
    fn foreground(text: &IInspectable, theme: w::ElementTheme) -> w::Color {
        let element = text.cast::<w::IFrameworkElement>().unwrap();
        element.SetRequestedTheme(theme).unwrap();
        let brush = text.cast::<w::DependencyObject>().unwrap().GetValue(&w::TextBlock::ForegroundProperty().unwrap());
        brush.unwrap().cast::<w::ISolidColorBrush>().unwrap().Color().unwrap()
    }

    /// A theme resource set by name follows the theme live, over the
    /// node's own look, as markup's does; a value of the element's own
    /// then takes its place.
    #[mitsuami_test::test]
    async fn a_theme_resource_follows_the_theme_over_the_node_s_look(app: TestApp) {
        // Built with both toolkits, the app may run on the other.
        if mitsuami::toolkit() != mitsuami::Toolkit::WinUI {
            return;
        }
        let instance = Instance::attach(app.ui(), true);
        let label = node(&instance, MIMI_NODE_KIND_TEXT, c"Themed");
        // mitsuami's look for a caption: a style of its own.
        assert_eq!(mimiSetEnumProperty(label, MIMI_ENUM_PROPERTY_TEXT_STYLE, MIMI_TEXT_STYLE_CAPTION), MIMI_SUCCESS);
        app.mount(move || Adopt(label));
        assert_eq!(mimiSetWinUiTweakROP(label, Some(theme_foreground), std::ptr::null_mut()), MIMI_SUCCESS);
        app.settle().await;
        if app.is_headless() {
            return;
        }
        let text = THEMED.with(|t| t.borrow_mut().take()).expect("the tweak ran");
        let light = foreground(&text, w::ElementTheme::Light);
        let dark = foreground(&text, w::ElementTheme::Dark);
        // Primary text is near black in light, white in dark.
        assert!(light.r < 0x40 && dark.r > 0xC0, "light {light:?}, dark {dark:?}");
        // The caption's look stays under it.
        assert_eq!(text.cast::<w::ITextBlock>().unwrap().FontSize().unwrap(), 12.0);

        // The tweak runs again as the label changes: still one theme style.
        assert_eq!(unsafe { mimiSetTextProperty(label, MIMI_TEXT_PROPERTY_TEXT, c"Again".as_ptr()) }, MIMI_SUCCESS);
        app.settle().await;
        let text = THEMED.with(|t| t.borrow_mut().take()).expect("the tweak ran again");
        assert!(foreground(&text, w::ElementTheme::Dark).r > 0xC0);
        assert_eq!(text.cast::<w::ITextBlock>().unwrap().FontSize().unwrap(), 12.0);

        // A value of its own takes the theme resource's place.
        assert_eq!(mimiSetWinUiTweakROP(label, None, std::ptr::null_mut()), MIMI_SUCCESS);
        let red = unsafe { mimiSetWinUiPropertyROP(text.as_raw(), c"Foreground".as_ptr(), c"#FFFF0000".as_ptr()) };
        assert_eq!(red, MIMI_SUCCESS);
        for theme in [w::ElementTheme::Light, w::ElementTheme::Dark] {
            let color = foreground(&text, theme);
            assert_eq!((color.r, color.g, color.b), (0xFF, 0, 0));
        }
        assert_eq!(text.cast::<w::ITextBlock>().unwrap().FontSize().unwrap(), 12.0);
        // An unknown resource, and one on what has no style, say why.
        let unknown = c"{ThemeResource NoSuchResourceBrush}";
        assert_eq!(
            unsafe { mimiSetWinUiPropertyROP(text.as_raw(), c"Foreground".as_ptr(), unknown.as_ptr()) },
            MIMI_ERROR_VALIDATION_FAILURE
        );
    }

    /// C sets XAML properties by name, in markup's syntax, and merges
    /// resources, and hears why what XAML refuses didn't take.
    #[mitsuami_test::test]
    async fn xaml_properties_and_resources_are_set_by_name(app: TestApp) {
        // Built with both toolkits, the app may run on the other.
        if mitsuami::toolkit() != mitsuami::Toolkit::WinUI {
            return;
        }
        let _instance = Instance::attach(app.ui(), true);
        if app.is_headless() {
            return;
        }
        let text = w::TextBlock::new().unwrap();
        let element = text.cast::<IInspectable>().unwrap();
        let set = |name: &CStr, value: &CStr| unsafe {
            mimiSetWinUiPropertyROP(element.as_raw(), name.as_ptr(), value.as_ptr())
        };
        assert_eq!(set(c"Text", c"Tab\there <&>"), MIMI_SUCCESS);
        assert_eq!(set(c"FontSize", c"20"), MIMI_SUCCESS);
        assert_eq!(set(c"MaxLines", c"2"), MIMI_SUCCESS);
        assert_eq!(set(c"Margin", c"4,0,4,0"), MIMI_SUCCESS);
        // An attached property, and a markup extension.
        assert_eq!(set(c"ToolTipService.ToolTip", c"A hint"), MIMI_SUCCESS);
        assert_eq!(set(c"Style", c"{StaticResource CaptionTextBlockStyle}"), MIMI_SUCCESS);
        assert_eq!(set(c"Tag", c"{x:Null}"), MIMI_SUCCESS);
        // A theme resource, on an element in no window yet.
        assert_eq!(set(c"Foreground", c"{ThemeResource TextFillColorSecondaryBrush}"), MIMI_SUCCESS);
        let read = text.cast::<w::ITextBlock>().unwrap();
        assert_eq!(read.Text().unwrap(), "Tab\there <&>");
        assert_eq!(read.FontSize().unwrap(), 20.0);
        assert_eq!(read.MaxLines().unwrap(), 2);
        // A choice that's a control's own, not XAML's.
        let number = w::NumberBox::new().unwrap().cast::<IInspectable>().unwrap();
        let choose = |value: &CStr| unsafe {
            mimiSetWinUiPropertyROP(number.as_raw(), c"SpinButtonPlacementMode".as_ptr(), value.as_ptr())
        };
        assert_eq!(choose(c"Compact"), MIMI_SUCCESS);
        let mode = || number.cast::<w::INumberBox>().unwrap().SpinButtonPlacementMode().unwrap();
        assert_eq!(mode(), w::NumberBoxSpinButtonPlacementMode::Compact);
        assert_eq!(choose(c"Sideways"), MIMI_ERROR_VALIDATION_FAILURE);
        assert_eq!(mode(), w::NumberBoxSpinButtonPlacementMode::Compact);
        // What XAML refuses.
        assert_eq!(set(c"NoSuchProperty", c"1"), MIMI_ERROR_VALIDATION_FAILURE);
        assert_eq!(set(c"FontSize", c"large"), MIMI_ERROR_VALIDATION_FAILURE);
        let null = unsafe { mimiSetWinUiPropertyROP(std::ptr::null_mut(), c"Text".as_ptr(), c"x".as_ptr()) };
        assert_eq!(null, MIMI_ERROR_VALIDATION_FAILURE);

        let merge = |xaml: &CStr| unsafe { mimiMergeWinUiResourcesROP(element.as_raw(), xaml.as_ptr()) };
        let dictionary = c"<ResourceDictionary xmlns=\"http://schemas.microsoft.com/winfx/2006/xaml/presentation\" xmlns:x=\"http://schemas.microsoft.com/winfx/2006/xaml\"><x:Double x:Key=\"Gap\">8</x:Double></ResourceDictionary>";
        assert_eq!(merge(dictionary), MIMI_SUCCESS);
        let merged = text.cast::<w::FrameworkElement>().unwrap().Resources().unwrap().MergedDictionaries().unwrap();
        assert_eq!(merged.Size().unwrap(), 1);
        assert_eq!(merge(c"<ResourceDictionary"), MIMI_ERROR_VALIDATION_FAILURE);
        assert_eq!(merged.Size().unwrap(), 1);
    }
}

#[cfg(all(windows, any(feature = "win32", feature = "win32-fallback")))]
mod win32 {
    use super::*;
    use mitsuami::win32::bindings as w;
    use mitsuami_ffi_platform::win32_native::*;

    unsafe extern "C" fn tweaked(_node: MimiNode, hwnd: *mut c_void, _user: *mut c_void) {
        // The node's own window: a button's caption is its window text.
        let hwnd = hwnd as w::HWND;
        let mut text = [0u16; 64];
        let len = unsafe {
            w::GetWindowTextW(hwnd, mitsuami::win32::windows_core::PWSTR(text.as_mut_ptr()), text.len() as i32)
        };
        let caption = String::from_utf16_lossy(&text[..len.max(0) as usize]);
        HEARD.with(|h| h.borrow_mut().push(format!("tweaked {caption}")));
    }

    /// A tweak gets the node's own window, after its props and again when
    /// they change.
    #[mitsuami_test::test]
    async fn a_tweak_runs_on_the_node_s_window_after_its_props(app: TestApp) {
        // Built with both toolkits, the app may run on the other.
        if mitsuami::toolkit() != mitsuami::Toolkit::Win32 {
            return;
        }
        let instance = Instance::attach(app.ui(), true);
        let button = node(&instance, MIMI_NODE_KIND_BUTTON, c"Share");
        app.mount(move || Adopt(button));
        assert_eq!(mimiSetWin32TweakROP(button, Some(tweaked), std::ptr::null_mut()), MIMI_SUCCESS);
        app.settle().await;
        if app.is_headless() {
            // Headless has no windows to tweak.
            assert!(heard().is_empty());
            return;
        }
        assert_eq!(heard(), ["tweaked Share"]);
        let label = c"Share again";
        assert_eq!(unsafe { mimiSetTextProperty(button, MIMI_TEXT_PROPERTY_LABEL, label.as_ptr()) }, MIMI_SUCCESS);
        app.settle().await;
        assert_eq!(heard(), ["tweaked Share again"]);
        // Taken away, it runs no more.
        assert_eq!(mimiSetWin32TweakROP(button, None, std::ptr::null_mut()), MIMI_SUCCESS);
        assert_eq!(unsafe { mimiSetTextProperty(button, MIMI_TEXT_PROPERTY_LABEL, c"Again".as_ptr()) }, MIMI_SUCCESS);
        app.settle().await;
        assert!(heard().is_empty());
    }

    /// Refused where the app runs on WinUI, in a build with both: WinUI's
    /// nodes have no window of their own.
    #[mitsuami_test::test]
    async fn a_tweak_is_refused_where_it_has_no_window_of_its_own(app: TestApp) {
        let instance = Instance::attach(app.ui(), true);
        let button = node(&instance, MIMI_NODE_KIND_BUTTON, c"Share");
        let result = mimiSetWin32TweakROP(button, Some(tweaked), std::ptr::null_mut());
        if mitsuami::toolkit() == mitsuami::Toolkit::Win32 {
            assert_eq!(result, MIMI_SUCCESS);
        } else {
            assert_eq!(result, MIMI_ERROR_FEATURE_UNSUPPORTED);
        }
    }
}

#[cfg(all(target_os = "linux", any(feature = "kde", feature = "gtk-kde")))]
mod qt {
    use super::*;
    use mitsuami_ffi_platform::qt_native::*;

    unsafe extern "C" fn tweaked(_node: MimiNode, item: *mut c_void, _user: *mut c_void) {
        assert!(!item.is_null());
        // A tweak sets the item's properties: mid-turn, which these may.
        assert_eq!(unsafe { mimiSetQtBoolPropertyROP(item, c"flat".as_ptr(), 1) }, MIMI_SUCCESS);
        HEARD.with(|h| h.borrow_mut().push("tweaked".into()));
    }

    /// A tweak gets the node's own item, after its props and again when
    /// they change.
    #[mitsuami_test::test]
    async fn a_tweak_runs_on_the_node_s_item_after_its_props(app: TestApp) {
        // Built with both toolkits, the app may run on the other.
        if mitsuami::toolkit() != mitsuami::Toolkit::Kirigami {
            return;
        }
        let instance = Instance::attach(app.ui(), true);
        let button = node(&instance, MIMI_NODE_KIND_BUTTON, c"Share");
        app.mount(move || Adopt(button));
        assert_eq!(mimiSetQtTweakROP(button, Some(tweaked), std::ptr::null_mut()), MIMI_SUCCESS);
        app.settle().await;
        if app.is_headless() {
            assert!(heard().is_empty());
            return;
        }
        assert_eq!(heard(), ["tweaked"]);
        let label = c"Share again";
        assert_eq!(unsafe { mimiSetTextProperty(button, MIMI_TEXT_PROPERTY_LABEL, label.as_ptr()) }, MIMI_SUCCESS);
        app.settle().await;
        assert_eq!(heard(), ["tweaked"]);
    }

    /// C sets QML objects' properties and finds the one with a property,
    /// as Rust's QmlObject does.
    #[mitsuami_test::test]
    async fn qml_objects_take_properties_and_are_found(app: TestApp) {
        // Built with both toolkits, the app may run on the other.
        if mitsuami::toolkit() != mitsuami::Toolkit::Kirigami {
            return;
        }
        let instance = Instance::attach(app.ui(), true);
        if app.is_headless() {
            return;
        }
        let qml = c"Item { Item { property bool marked: true; property real step: 0; property int mode: 0; property string label: \"\" } }";
        let mut outer = std::ptr::null_mut();
        assert_eq!(unsafe { mimiLoadQmlROP(instance.0, qml.as_ptr(), &mut outer) }, MIMI_SUCCESS);
        let mut inner = std::ptr::null_mut();
        assert_eq!(
            unsafe { mimiFindQtObjectROP(outer, c"marked".as_ptr(), c"true".as_ptr(), &mut inner) },
            MIMI_SUCCESS
        );
        assert!(!inner.is_null());
        let mut none = std::ptr::dangling_mut();
        assert_eq!(unsafe { mimiFindQtObjectROP(outer, c"marked".as_ptr(), c"no".as_ptr(), &mut none) }, MIMI_SUCCESS);
        assert!(none.is_null());
        unsafe {
            assert_eq!(mimiSetQtRealPropertyROP(inner, c"step".as_ptr(), 20.0), MIMI_SUCCESS);
            assert_eq!(mimiSetQtIntPropertyROP(inner, c"mode".as_ptr(), 3), MIMI_SUCCESS);
            assert_eq!(mimiSetQtStringPropertyROP(inner, c"label".as_ptr(), c"Mid".as_ptr()), MIMI_SUCCESS);
            assert_eq!(mimiSetQtBoolPropertyROP(inner, c"marked".as_ptr(), 0), MIMI_SUCCESS);
            assert_eq!(mimiSetQtRealPropertyROP(inner, c"step".as_ptr(), f64::NAN), MIMI_ERROR_VALIDATION_FAILURE);
            assert_eq!(
                mimiSetQtIntPropertyROP(std::ptr::null_mut(), c"mode".as_ptr(), 1),
                MIMI_ERROR_VALIDATION_FAILURE
            );
        }
        // An object a property holds, which no find reaches: a control's
        // palette, whose colours the setters then set.
        let mut button = std::ptr::null_mut();
        assert_eq!(unsafe { mimiLoadQmlROP(instance.0, c"QQC2.Button {}".as_ptr(), &mut button) }, MIMI_SUCCESS);
        let mut palette = std::ptr::null_mut();
        assert_eq!(unsafe { mimiGetQtObjectPropertyROP(button, c"palette".as_ptr(), &mut palette) }, MIMI_SUCCESS);
        assert!(!palette.is_null());
        assert_eq!(
            unsafe { mimiSetQtStringPropertyROP(palette, c"highlight".as_ptr(), c"#8e44ad".as_ptr()) },
            MIMI_SUCCESS
        );
        let shown = unsafe { mitsuami::kirigami::QmlObject::from_ptr(palette) }.expect("the palette");
        assert_eq!(shown.str("highlight").to_lowercase(), "#8e44ad");
        let mut none = std::ptr::dangling_mut();
        assert_eq!(unsafe { mimiGetQtObjectPropertyROP(inner, c"step".as_ptr(), &mut none) }, MIMI_SUCCESS);
        assert!(none.is_null());
        let read = unsafe { mitsuami::kirigami::QmlObject::from_ptr(inner) }.expect("the inner item");
        assert_eq!(
            (read.real("step"), read.int("mode"), read.str("label"), read.bool("marked")),
            (20.0, 3, "Mid".into(), false)
        );
    }

    thread_local! {
        static INSTANCE: std::cell::Cell<MimiInstance> = const { std::cell::Cell::new(MimiInstance(0)) };
        static ITEM: std::cell::Cell<Option<mitsuami::kirigami::QmlObject>> = const { std::cell::Cell::new(None) };
    }

    unsafe extern "C" fn make_item(_user: *mut c_void) -> *mut c_void {
        HEARD.with(|h| h.borrow_mut().push("created".into()));
        let mut item = std::ptr::null_mut();
        let qml = c"Text { text: \"native\" }";
        assert_eq!(unsafe { mimiLoadQmlROP(INSTANCE.get(), qml.as_ptr(), &mut item) }, MIMI_SUCCESS);
        ITEM.set(unsafe { mitsuami::kirigami::QmlObject::from_ptr(item) });
        item
    }

    /// A view hosts the app's QML item once the platform makes the node,
    /// and lets it go with the node; QML that doesn't load is an error.
    #[mitsuami_test::test]
    async fn a_view_hosts_the_app_s_item_and_frees_it_with_the_node(app: TestApp) {
        // Built with both toolkits, the app may run on the other.
        if mitsuami::toolkit() != mitsuami::Toolkit::Kirigami {
            return;
        }
        let instance = Instance::attach(app.ui(), true);
        INSTANCE.set(instance.0);
        let column = node(&instance, MIMI_NODE_KIND_CONTAINER, c"");
        let info = MimiQtViewCreateInfoROP {
            r#type: MIMI_TYPE_QT_VIEW_CREATE_INFO_ROP,
            next: std::ptr::null(),
            flags: 0,
            parent: column,
            userData: std::ptr::null_mut(),
            pfnCreate: Some(make_item),
        };
        let mut view = MimiNode::NULL;
        assert_eq!(unsafe { mimiCreateQtViewROP(instance.0, &info, &mut view) }, MIMI_SUCCESS);
        app.mount(move || Adopt(column));
        app.settle().await;
        if app.is_headless() {
            assert!(heard().is_empty());
            return;
        }
        assert_eq!(heard(), ["created"]);
        assert_eq!(mimiDestroyNode(view), MIMI_SUCCESS);
        app.settle().await;
        assert!(!ITEM.get().expect("the item").is_alive(), "the item outlived its node");
        let mut item = std::ptr::null_mut();
        assert_eq!(
            unsafe { mimiLoadQmlROP(instance.0, c"Not QML {".as_ptr(), &mut item) },
            MIMI_ERROR_VALIDATION_FAILURE
        );
    }
}

/// A surface's handles are its platform's: here, an acquired surface gives
/// them through one of this platform's extensions, or says it has none
/// (headless, which has no native surface).
#[mitsuami_test::test]
async fn a_surface_s_handles_come_from_its_platform_s_extension(app: TestApp) {
    let instance = Instance::attach(app.ui(), true);
    let surface = node(&instance, MIMI_NODE_KIND_GPU_SURFACE, c"");
    let mut sized = MimiLayoutInfo {
        r#type: MIMI_TYPE_LAYOUT_INFO,
        mask: MIMI_LAYOUT_WIDTH_BIT | MIMI_LAYOUT_HEIGHT_BIT,
        ..unsafe { std::mem::zeroed() }
    };
    sized.width = MimiLength { unit: MIMI_LENGTH_UNIT_POINTS, value: 100.0 };
    sized.height = MimiLength { unit: MIMI_LENGTH_UNIT_POINTS, value: 100.0 };
    assert_eq!(unsafe { mimiSetLayout(surface, &sized) }, MIMI_SUCCESS);
    let column = node(&instance, MIMI_NODE_KIND_CONTAINER, c"");
    let children = [surface];
    assert_eq!(unsafe { mimiAppendChildren(column, 1, children.as_ptr()) }, MIMI_SUCCESS);
    app.mount(move || Adopt(column));
    app.settle().await;
    let mut held = MimiSurface(0);
    assert_eq!(unsafe { mimiAcquireSurface(surface, &mut held) }, MIMI_SUCCESS);

    #[cfg(target_os = "linux")]
    {
        use mitsuami_ffi_platform::{wayland_surface::*, xcb_surface::*, xlib_surface::*};
        let mut wayland = MimiWaylandSurfaceROP {
            r#type: MIMI_TYPE_WAYLAND_SURFACE_ROP,
            next: std::ptr::null_mut(),
            display: std::ptr::null_mut(),
            surface: std::ptr::null_mut(),
        };
        let mut xlib = MimiXlibSurfaceROP {
            r#type: MIMI_TYPE_XLIB_SURFACE_ROP,
            next: std::ptr::null_mut(),
            display: std::ptr::null_mut(),
            window: 0,
        };
        let mut xcb = MimiXcbSurfaceROP {
            r#type: MIMI_TYPE_XCB_SURFACE_ROP,
            next: std::ptr::null_mut(),
            connection: std::ptr::null_mut(),
            window: 0,
        };
        let results = unsafe {
            [
                mimiGetWaylandSurfaceROP(held, &mut wayland),
                mimiGetXlibSurfaceROP(held, &mut xlib),
                mimiGetXcbSurfaceROP(held, &mut xcb),
            ]
        };
        // One platform's at most; on a test display (headless, Broadway),
        // none.
        assert!(results.iter().filter(|r| **r == MIMI_SUCCESS).count() <= 1, "{results:?}");
        // Which one, the surface says: no need to try each.
        let mut platform = -1;
        assert_eq!(unsafe { mimiGetSurfacePlatform(held, &mut platform) }, MIMI_SUCCESS);
        let expected = match results {
            [MIMI_SUCCESS, _, _] => MIMI_SURFACE_PLATFORM_WAYLAND,
            [_, MIMI_SUCCESS, _] => MIMI_SURFACE_PLATFORM_XLIB,
            [_, _, MIMI_SUCCESS] => MIMI_SURFACE_PLATFORM_XCB,
            _ => MIMI_SURFACE_PLATFORM_UNKNOWN,
        };
        assert_eq!(platform, expected);
        for r in results {
            assert!(r == MIMI_SUCCESS || r == MIMI_ERROR_FEATURE_UNSUPPORTED, "{r}");
        }
        if results[0] == MIMI_SUCCESS {
            assert!(!wayland.display.is_null() && !wayland.surface.is_null());
        }
        // The struct is typed, as every struct the app passes is.
        wayland.r#type = 0;
        assert_eq!(unsafe { mimiGetWaylandSurfaceROP(held, &mut wayland) }, MIMI_ERROR_VALIDATION_FAILURE);
        // A surface released has no handles.
        assert_eq!(mimiReleaseSurface(held), MIMI_SUCCESS);
        wayland.r#type = MIMI_TYPE_WAYLAND_SURFACE_ROP;
        assert_eq!(unsafe { mimiGetWaylandSurfaceROP(held, &mut wayland) }, MIMI_ERROR_HANDLE_INVALID);
    }
    #[cfg(not(target_os = "linux"))]
    assert_eq!(mimiReleaseSurface(held), MIMI_SUCCESS);
}

/// A test finds a node by what assistive technology reads, acts on it
/// through the platform's accessibility, and asks its window to close, as
/// its user would; the app hears each.
#[mitsuami_test::test]
async fn a_test_drives_the_app_as_its_user_would(app: TestApp) {
    use mitsuami_ffi_platform::testing::*;
    let instance = Instance::attach(app.ui(), true);
    let button = node(&instance, MIMI_NODE_KIND_BUTTON, c"Share");
    app.mount(move || Adopt(button));
    app.settle().await;
    heard();
    let window = MimiNode(app.window().raw());
    let mut found = MimiNode::NULL;
    assert_eq!(unsafe { mimiFindNodeByA11yLabelROP(window, c"Share".as_ptr(), &mut found) }, MIMI_SUCCESS);
    assert_eq!(found, button);
    let mut none = button;
    assert_eq!(unsafe { mimiFindNodeByA11yLabelROP(window, c"Nothing".as_ptr(), &mut none) }, MIMI_SUCCESS);
    assert_eq!(none, MimiNode::NULL);
    assert_eq!(
        unsafe { mimiPerformA11yActionROP(found, MIMI_A11Y_ACTION_ACTIVATE_ROP, 0, std::ptr::null()) },
        MIMI_SUCCESS
    );
    assert_eq!(heard(), ["clicked"]);
    // A window the app made hears its close requested.
    let info = MimiWindowCreateInfo {
        r#type: MIMI_TYPE_WINDOW_CREATE_INFO,
        next: std::ptr::null(),
        flags: 0,
        userData: std::ptr::null_mut(),
        title: c"Second".as_ptr(),
        size: MimiExtent2Df { width: 200.0, height: 100.0 },
        sizing: MIMI_WINDOW_SIZING_FIXED,
    };
    let mut second = MimiNode::NULL;
    assert_eq!(unsafe { mimiCreateWindow(instance.0, &info, &mut second) }, MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(mimiRequestWindowCloseROP(second), MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(heard(), ["close requested"]);
    assert_eq!(mimiDestroyNode(second), MIMI_SUCCESS);
    // A button isn't a window, and a text has no click.
    assert_eq!(mimiRequestWindowCloseROP(button), MIMI_ERROR_VALIDATION_FAILURE);
    let text = node(&instance, MIMI_NODE_KIND_TEXT, c"Words");
    app.mount(move || Adopt(text));
    app.settle().await;
    assert_eq!(
        unsafe { mimiPerformA11yActionROP(text, MIMI_A11Y_ACTION_ACTIVATE_ROP, 0, std::ptr::null()) },
        MIMI_ERROR_FEATURE_UNSUPPORTED
    );
}

fn menu_item(id: u32, title: &'static CStr) -> MimiMenuItem {
    MimiMenuItem {
        r#type: MIMI_TYPE_MENU_ITEM,
        next: std::ptr::null(),
        kind: MIMI_MENU_ITEM_KIND_ITEM,
        id,
        title: title.as_ptr(),
        check: 0,
        role: 0,
        shortcut: MimiShortcut::default(),
        disabled: MIMI_FALSE,
    }
}

/// A test chooses in every kind of menu, and picks what isn't a node of
/// its own (a radio group's option, a sidebar's item) on its group, as
/// the Rust test kit does.
#[mitsuami_test::test]
async fn a_test_chooses_in_menus_and_among_options(app: TestApp) {
    use mitsuami_ffi_platform::testing::*;
    let instance = Instance::attach(app.ui(), true);
    let info = MimiWindowCreateInfo {
        r#type: MIMI_TYPE_WINDOW_CREATE_INFO,
        next: std::ptr::null(),
        flags: 0,
        userData: std::ptr::null_mut(),
        title: c"Choices".as_ptr(),
        size: MimiExtent2Df { width: 900.0, height: 500.0 },
        sizing: MIMI_WINDOW_SIZING_FIXED,
    };
    let mut window = MimiNode::NULL;
    assert_eq!(unsafe { mimiCreateWindow(instance.0, &info, &mut window) }, MIMI_SUCCESS);
    let column = node(&instance, MIMI_NODE_KIND_CONTAINER, c"");
    let sidebar = node(&instance, MIMI_NODE_KIND_SIDEBAR, c"");
    let nodes = [column, sidebar];
    assert_eq!(unsafe { mimiAppendChildren(window, 2, nodes.as_ptr()) }, MIMI_SUCCESS);
    let more = node(&instance, MIMI_NODE_KIND_MENU_BUTTON, c"More");
    let radio = node(&instance, MIMI_NODE_KIND_RADIO_GROUP, c"");
    let children = [more, radio];
    assert_eq!(unsafe { mimiAppendChildren(column, 2, children.as_ptr()) }, MIMI_SUCCESS);
    let share = [menu_item(3, c"Share")];
    assert_eq!(unsafe { mimiSetMenu(more, MIMI_MENU_TARGET_BUTTON_MENU, 1, share.as_ptr()) }, MIMI_SUCCESS);
    let options = [c"Small".as_ptr(), c"Large".as_ptr()];
    assert_eq!(
        unsafe { mimiSetStringsProperty(radio, MIMI_STRINGS_PROPERTY_OPTIONS, 2, options.as_ptr()) },
        MIMI_SUCCESS
    );
    let forget = [menu_item(9, c"Forget")];
    let items = [MimiSidebarItem {
        r#type: MIMI_TYPE_SIDEBAR_ITEM,
        next: std::ptr::null(),
        title: c"Wi-Fi".as_ptr(),
        icon: std::ptr::null(),
        subtitle: std::ptr::null(),
        menuItemCount: 1,
        menuItems: forget.as_ptr(),
    }];
    let sections = [MimiSidebarSection {
        r#type: MIMI_TYPE_SIDEBAR_SECTION,
        next: std::ptr::null(),
        title: std::ptr::null(),
        itemCount: 1,
        items: items.as_ptr(),
    }];
    assert_eq!(unsafe { mimiSetSidebarSections(sidebar, 1, sections.as_ptr()) }, MIMI_SUCCESS);
    app.settle().await;
    heard();
    let perform = |node, action, index, value: Option<&CStr>| unsafe {
        mimiPerformA11yActionROP(node, action, index, value.map_or(std::ptr::null(), CStr::as_ptr))
    };

    // A menu button's item.
    assert_eq!(perform(more, MIMI_A11Y_ACTION_MENU_ITEM_ROP, 3, None), MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(heard(), [format!("menu {MIMI_MENU_TARGET_BUTTON_MENU} item 3")]);
    // Menus built as they open are built first, as the user's opening
    // builds them, then chosen in.
    let git_flow = node(&instance, MIMI_NODE_KIND_MENU_BUTTON, c"Git-Flow");
    let row = node(&instance, MIMI_NODE_KIND_TEXT, c"A row");
    let built = [git_flow, row];
    assert_eq!(unsafe { mimiAppendChildren(column, 2, built.as_ptr()) }, MIMI_SUCCESS);
    assert_eq!(mimiSetBoolProperty(git_flow, MIMI_BOOL_PROPERTY_BUILDS_BUTTON_MENU, MIMI_TRUE), MIMI_SUCCESS);
    assert_eq!(mimiSetBoolProperty(row, MIMI_BOOL_PROPERTY_BUILDS_CONTEXT_MENU, MIMI_TRUE), MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(perform(git_flow, MIMI_A11Y_ACTION_MENU_ITEM_ROP, 1, None), MIMI_SUCCESS);
    app.settle().await;
    let button = MIMI_MENU_TARGET_BUTTON_MENU;
    assert_eq!(heard(), [format!("opening {button}"), format!("menu {button} item 1")]);
    assert_eq!(perform(row, MIMI_A11Y_ACTION_CONTEXT_MENU_ITEM_ROP, 1, None), MIMI_SUCCESS);
    app.settle().await;
    let context = MIMI_MENU_TARGET_CONTEXT_MENU;
    assert_eq!(heard(), [format!("opening {context}"), format!("menu {context} item 1")]);
    // An id the built menu hasn't is refused.
    assert_eq!(perform(row, MIMI_A11Y_ACTION_CONTEXT_MENU_ITEM_ROP, 7, None), MIMI_ERROR_FEATURE_UNSUPPORTED);
    assert_eq!(heard(), [format!("opening {context}")]);
    // A radio option, found by its role and text, which finds its group,
    // chosen there by its text.
    let query = MimiNodeQueryROP {
        r#type: MIMI_TYPE_NODE_QUERY_ROP,
        next: std::ptr::null(),
        kind: MIMI_NODE_QUERY_KIND_ROLE_ROP,
        role: MIMI_A11Y_ROLE_RADIO_BUTTON,
        text: c"Large".as_ptr(),
    };
    let (mut count, mut found) = (1u32, [MimiNode::NULL]);
    assert_eq!(unsafe { mimiQueryNodesROP(window, &query, 1, &mut count, found.as_mut_ptr()) }, MIMI_SUCCESS);
    assert_eq!((count, found[0]), (1, radio));
    assert_eq!(perform(radio, MIMI_A11Y_ACTION_SET_VALUE_ROP, 0, Some(c"Large")), MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(heard(), ["chose 1"]);
    // A sidebar item's menu, on the sidebar.
    assert_eq!(perform(sidebar, MIMI_A11Y_ACTION_SIDEBAR_ITEM_MENU_ITEM_ROP, 9, None), MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(heard(), [format!("menu {MIMI_MENU_TARGET_SIDEBAR_ITEM} item 9")]);
    // Also with the sidebar folded away in a narrow window: Kirigami's
    // read as disabled.
    assert_eq!(mimiSetWindowSize(window, MimiExtent2Df { width: 300.0, height: 500.0 }), MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(perform(sidebar, MIMI_A11Y_ACTION_SIDEBAR_ITEM_MENU_ITEM_ROP, 9, None), MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(heard(), [format!("menu {MIMI_MENU_TARGET_SIDEBAR_ITEM} item 9")]);
}

/// A row: a text, "Item <key>".
unsafe extern "C" fn build_row(list: MimiNode, row: MimiNode, key: MimiRowKey, _user: *mut c_void) {
    let mut instance = MimiInstance(0);
    assert_eq!(unsafe { mimiGetNodeInstance(list, &mut instance) }, MIMI_SUCCESS);
    let text = std::ffi::CString::new(format!("Item {key}")).unwrap();
    let info = MimiNodeCreateInfo {
        r#type: MIMI_TYPE_NODE_CREATE_INFO,
        next: std::ptr::null(),
        flags: 0,
        kind: MIMI_NODE_KIND_TEXT,
        parent: row,
        userData: std::ptr::null_mut(),
        text: text.as_ptr(),
    };
    let mut made = MimiNode::NULL;
    assert_eq!(unsafe { mimiCreateNode(instance, &info, &mut made) }, MIMI_SUCCESS);
}

/// A test finds nodes as the Rust test kit does, reads what assistive
/// technology reads of them, and gives them input as the user does: keys,
/// typing, the pointer, files dragged in, rows dragged.
#[mitsuami_test::test]
async fn a_test_finds_reads_and_gives_input_as_the_user_would(app: TestApp) {
    use mitsuami_ffi_platform::testing::*;
    let instance = Instance::attach(app.ui(), true);
    let column = node(&instance, MIMI_NODE_KIND_CONTAINER, c"");
    let checkbox = node(&instance, MIMI_NODE_KIND_CHECKBOX, c"Notify");
    let field = node(&instance, MIMI_NODE_KIND_TEXT_INPUT, c"");
    let set_text = |n: MimiNode, p, t: &CStr| unsafe { mimiSetTextProperty(n, p, t.as_ptr()) };
    assert_eq!(set_text(field, MIMI_TEXT_PROPERTY_A11Y_LABEL, c"Name"), MIMI_SUCCESS);
    assert_eq!(set_text(field, MIMI_TEXT_PROPERTY_TEST_ID, c"name-field"), MIMI_SUCCESS);
    let hello = node(&instance, MIMI_NODE_KIND_TEXT, c"Hello");
    let area = node(&instance, MIMI_NODE_KIND_CONTAINER, c"");
    assert_eq!(mimiSetBoolProperty(area, MIMI_BOOL_PROPERTY_REPORTS_HOVER, MIMI_TRUE), MIMI_SUCCESS);
    assert_eq!(mimiSetBoolProperty(area, MIMI_BOOL_PROPERTY_DOUBLE_CLICKABLE, MIMI_TRUE), MIMI_SUCCESS);
    let drop = MimiFileDropInfo {
        r#type: MIMI_TYPE_FILE_DROP_INFO,
        next: std::ptr::null(),
        flags: MIMI_FILE_DROP_ANY_FILE_BIT,
        extensionCount: 0,
        extensions: std::ptr::null(),
    };
    assert_eq!(unsafe { mimiSetFileDrop(area, &drop) }, MIMI_SUCCESS);
    let info = MimiListCreateInfo {
        r#type: MIMI_TYPE_LIST_CREATE_INFO,
        next: std::ptr::null(),
        parent: MimiNode::NULL,
        userData: std::ptr::null_mut(),
        moveFlags: MIMI_ROW_MOVE_ONTO_ROWS_BIT | MIMI_ROW_MOVE_BETWEEN_ROWS_BIT,
        flags: 0,
        estimatedRowHeight: 0.0,
        pfnBuildRow: Some(build_row),
    };
    let mut list = MimiNode::NULL;
    assert_eq!(unsafe { mimiCreateList(instance.0, &info, &mut list) }, MIMI_SUCCESS);
    let keys = [1u64, 2, 3];
    assert_eq!(unsafe { mimiSetRows(list, 3, keys.as_ptr()) }, MIMI_SUCCESS);
    let children = [checkbox, field, hello, area, list];
    assert_eq!(unsafe { mimiAppendChildren(column, 5, children.as_ptr()) }, MIMI_SUCCESS);
    app.mount(move || Adopt(column));
    app.settle().await;
    heard();
    let window = MimiNode(app.window().raw());

    // Finding, by each kind of query, by the two-call idiom.
    let find = |kind, role, text: Option<&CStr>| {
        let query = MimiNodeQueryROP {
            r#type: MIMI_TYPE_NODE_QUERY_ROP,
            next: std::ptr::null(),
            kind,
            role,
            text: text.map_or(std::ptr::null(), CStr::as_ptr),
        };
        let mut count = 0;
        assert_eq!(unsafe { mimiQueryNodesROP(window, &query, 0, &mut count, std::ptr::null_mut()) }, MIMI_SUCCESS);
        let mut nodes = vec![MimiNode::NULL; count as usize];
        assert_eq!(unsafe { mimiQueryNodesROP(window, &query, count, &mut count, nodes.as_mut_ptr()) }, MIMI_SUCCESS);
        nodes
    };
    assert_eq!(find(MIMI_NODE_QUERY_KIND_ROLE_ROP, MIMI_A11Y_ROLE_CHECKBOX, Some(c"Notify")), [checkbox]);
    assert_eq!(find(MIMI_NODE_QUERY_KIND_ROLE_ROP, MIMI_A11Y_ROLE_LIST_ITEM, None).len(), 3);
    assert_eq!(find(MIMI_NODE_QUERY_KIND_TEXT_ROP, 0, Some(c"Hello")), [hello]);
    assert_eq!(find(MIMI_NODE_QUERY_KIND_LABEL_ROP, 0, Some(c"Name")), [field]);
    assert_eq!(find(MIMI_NODE_QUERY_KIND_TEST_ID_ROP, 0, Some(c"name-field")), [field]);
    assert!(find(MIMI_NODE_QUERY_KIND_TEXT_ROP, 0, Some(c"Goodbye")).is_empty());
    let nameless = MimiNodeQueryROP {
        r#type: MIMI_TYPE_NODE_QUERY_ROP,
        next: std::ptr::null(),
        kind: MIMI_NODE_QUERY_KIND_LABEL_ROP,
        role: 0,
        text: std::ptr::null(),
    };
    let mut count = 0;
    assert_eq!(
        unsafe { mimiQueryNodesROP(window, &nameless, 0, &mut count, std::ptr::null_mut()) },
        MIMI_ERROR_VALIDATION_FAILURE
    );

    // What assistive technology reads, before and after the user acts.
    let state = |n: MimiNode| {
        let mut state = MimiA11yStateROP {
            r#type: MIMI_TYPE_A11Y_STATE_ROP,
            next: std::ptr::null_mut(),
            flags: 0,
            role: 0,
            level: 0,
            frame: MimiRect2Df::default(),
        };
        assert_eq!(unsafe { mimiGetA11yStateROP(n, &mut state) }, MIMI_SUCCESS);
        state
    };
    let checked = MIMI_A11Y_STATE_CHECKABLE_BIT_ROP | MIMI_A11Y_STATE_CHECKED_BIT_ROP;
    let before = state(checkbox);
    assert_eq!(before.role, MIMI_A11Y_ROLE_CHECKBOX);
    assert_eq!(
        before.flags & (MIMI_A11Y_STATE_SHOWN_BIT_ROP | MIMI_A11Y_STATE_ENABLED_BIT_ROP | checked),
        MIMI_A11Y_STATE_SHOWN_BIT_ROP | MIMI_A11Y_STATE_ENABLED_BIT_ROP | MIMI_A11Y_STATE_CHECKABLE_BIT_ROP
    );
    assert!(before.frame.extent.width > 0.0);
    assert_eq!(
        unsafe { mimiPerformA11yActionROP(checkbox, MIMI_A11Y_ACTION_ACTIVATE_ROP, 0, std::ptr::null()) },
        MIMI_SUCCESS
    );
    app.settle().await;
    assert_eq!(state(checkbox).flags & checked, checked);
    assert_eq!(heard(), ["toggled"]);
    let text_of = |n: MimiNode, which| {
        let mut count = 0;
        assert_eq!(unsafe { mimiGetA11yTextROP(n, which, 0, &mut count, std::ptr::null_mut()) }, MIMI_SUCCESS);
        let mut buffer = vec![0 as c_char; count as usize];
        assert_eq!(unsafe { mimiGetA11yTextROP(n, which, count, &mut count, buffer.as_mut_ptr()) }, MIMI_SUCCESS);
        unsafe { CStr::from_ptr(buffer.as_ptr()) }.to_str().unwrap().to_owned()
    };
    assert_eq!(text_of(field, MIMI_A11Y_TEXT_NAME_ROP), "Name");

    // Keys and typing.
    assert_eq!(
        unsafe { mimiPerformA11yActionROP(field, MIMI_A11Y_ACTION_FOCUS_ROP, 0, std::ptr::null()) },
        MIMI_SUCCESS
    );
    app.settle().await;
    assert_ne!(state(field).flags & MIMI_A11Y_STATE_FOCUSED_BIT_ROP, 0);
    assert_eq!(unsafe { mimiTypeTextROP(field, c"Ada".as_ptr()) }, MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(text_of(field, MIMI_A11Y_TEXT_VALUE_ROP), "Ada");
    assert!(heard().iter().all(|e| e == "text changed"));
    let enter = MimiShortcut { key: MIMI_KEY_ENTER, character: 0, modifiers: 0 };
    assert_eq!(unsafe { mimiPressKeyROP(field, &enter) }, MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(heard(), ["submitted"]);

    // The pointer, and files dragged from the file manager.
    assert_eq!(mimiSetPointerOverROP(area, MIMI_TRUE), MIMI_SUCCESS);
    assert_eq!(mimiDoubleClickROP(area), MIMI_SUCCESS);
    assert_eq!(mimiSetPointerOverROP(area, MIMI_FALSE), MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(heard(), ["hover changed", "double-clicked", "hover changed"]);
    let paths = [c"/tmp/mimi-testing/a.txt".as_ptr()];
    assert_eq!(unsafe { mimiDragFilesROP(area, MIMI_FILE_DRAG_ENTER_ROP, 1, paths.as_ptr()) }, MIMI_SUCCESS);
    assert_eq!(unsafe { mimiDragFilesROP(area, MIMI_FILE_DRAG_DROP_ROP, 1, paths.as_ptr()) }, MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(heard(), ["files over", "files dropped", "files over"]);
    // A text takes no double click.
    assert_eq!(mimiDoubleClickROP(hello), MIMI_ERROR_FEATURE_UNSUPPORTED);
    // A box takes a click once it hears them; what's pressed never does.
    assert_eq!(mimiClickROP(area), MIMI_ERROR_FEATURE_UNSUPPORTED);
    assert_eq!(mimiSetBoolProperty(area, MIMI_BOOL_PROPERTY_CLICKABLE, MIMI_TRUE), MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(mimiClickROP(area), MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(heard(), ["clicked"]);
    assert_eq!(mimiClickROP(checkbox), MIMI_ERROR_FEATURE_UNSUPPORTED);
    assert_eq!(mimiClickROP(MimiNode::NULL), MIMI_ERROR_HANDLE_INVALID);

    // Rows dragged within their list, named by the app's keys.
    let dragged = [3u64];
    assert_eq!(unsafe { mimiMoveRowsROP(list, 1, dragged.as_ptr(), MIMI_ROW_DROP_ONTO_ROW, 2) }, MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(heard(), ["rows moved"]);
    let unknown = [77u64];
    assert_eq!(
        unsafe { mimiMoveRowsROP(list, 1, unknown.as_ptr(), MIMI_ROW_DROP_AT_END, 0) },
        MIMI_ERROR_VALIDATION_FAILURE
    );
}

/// A row added to a multiple-selection list's selection keeps the others,
/// as the Rust test kit's `add_to_selection` does; a list that selects one
/// row at a time refuses it.
#[mitsuami_test::test]
async fn a_test_adds_a_row_to_the_selection(app: TestApp) {
    use mitsuami_ffi_platform::testing::*;
    let instance = Instance::attach(app.ui(), true);
    let info = MimiListCreateInfo {
        r#type: MIMI_TYPE_LIST_CREATE_INFO,
        next: std::ptr::null(),
        parent: MimiNode::NULL,
        userData: std::ptr::null_mut(),
        moveFlags: 0,
        flags: 0,
        estimatedRowHeight: 0.0,
        pfnBuildRow: Some(build_row),
    };
    let mut list = MimiNode::NULL;
    assert_eq!(unsafe { mimiCreateList(instance.0, &info, &mut list) }, MIMI_SUCCESS);
    let keys = [1u64, 2, 3];
    assert_eq!(unsafe { mimiSetRows(list, 3, keys.as_ptr()) }, MIMI_SUCCESS);
    assert_eq!(
        mimiSetEnumProperty(list, MIMI_ENUM_PROPERTY_SELECTION_MODE, MIMI_SELECTION_MODE_MULTIPLE),
        MIMI_SUCCESS
    );
    app.mount(move || Adopt(list));
    app.settle().await;
    let window = MimiNode(app.window().raw());
    let row = |name: &CStr| {
        let mut found = MimiNode::NULL;
        // The list item, which its text names.
        assert_eq!(unsafe { mimiFindNodeByA11yLabelROP(window, name.as_ptr(), &mut found) }, MIMI_SUCCESS);
        found
    };
    let selected = |n: MimiNode| {
        let mut state = MimiA11yStateROP {
            r#type: MIMI_TYPE_A11Y_STATE_ROP,
            next: std::ptr::null_mut(),
            flags: 0,
            role: 0,
            level: 0,
            frame: MimiRect2Df::default(),
        };
        assert_eq!(unsafe { mimiGetA11yStateROP(n, &mut state) }, MIMI_SUCCESS);
        state.flags & MIMI_A11Y_STATE_SELECTED_BIT_ROP != 0
    };
    let perform = |n, action| unsafe { mimiPerformA11yActionROP(n, action, 0, std::ptr::null()) };
    let (one, two, three) = (row(c"Item 1"), row(c"Item 2"), row(c"Item 3"));
    assert_eq!(perform(one, MIMI_A11Y_ACTION_SELECT_ROP), MIMI_SUCCESS);
    assert_eq!(perform(three, MIMI_A11Y_ACTION_ADD_TO_SELECTION_ROP), MIMI_SUCCESS);
    app.settle().await;
    assert_eq!([selected(one), selected(two), selected(three)], [true, false, true]);

    assert_eq!(mimiSetEnumProperty(list, MIMI_ENUM_PROPERTY_SELECTION_MODE, MIMI_SELECTION_MODE_SINGLE), MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(perform(two, MIMI_A11Y_ACTION_ADD_TO_SELECTION_ROP), MIMI_ERROR_FEATURE_UNSUPPORTED);
}

/// A test's instance with the scripted services answers the app's dialogs,
/// trash and launches, holds its clipboard, notifications, menu bar and
/// tray, as the Rust test kit's do, and finds the windows it opened.
#[mitsuami_test::test]
async fn a_test_answers_what_the_app_asks_of_the_scripted_services(app: TestApp) {
    use mitsuami_ffi_platform::testing::*;
    let instance = Instance::attach_after(app.ui(), true, |instance| {
        assert_eq!(mimiUseScriptedServicesROP(instance), MIMI_SUCCESS);
    });
    // Read as it starts: once it's ready, too late.
    assert_eq!(mimiUseScriptedServicesROP(instance.0), MIMI_ERROR_CALL_ORDER_INVALID);
    app.settle().await;
    heard();
    let take = |kind| {
        let mut request = 0;
        assert_eq!(unsafe { mimiTakeScriptedRequestROP(instance.0, kind, &mut request) }, MIMI_SUCCESS);
        request
    };
    let info = |request| {
        let mut info: MimiScriptedRequestInfoROP = unsafe { std::mem::zeroed() };
        info.r#type = MIMI_TYPE_SCRIPTED_REQUEST_INFO_ROP;
        assert_eq!(unsafe { mimiGetScriptedRequestInfoROP(instance.0, request, &mut info) }, MIMI_SUCCESS);
        info
    };
    let strings = |count: u32, items: *const *const c_char| -> Vec<String> {
        (0..count as usize).map(|i| unsafe { c_text(*items.add(i)) }).collect()
    };

    // The windows: the test's, then one the app opened itself.
    let windows = || {
        let mut count = 0;
        assert_eq!(unsafe { mimiEnumerateWindowsROP(instance.0, 0, &mut count, std::ptr::null_mut()) }, MIMI_SUCCESS);
        let mut found = vec![MimiNode::NULL; count as usize];
        assert_eq!(unsafe { mimiEnumerateWindowsROP(instance.0, count, &mut count, found.as_mut_ptr()) }, MIMI_SUCCESS);
        found
    };
    let test_window = MimiNode(app.window().raw());
    app.settle().await;
    let before = windows();
    assert!(before.contains(&test_window), "{before:?}");
    let about = MimiWindowCreateInfo {
        r#type: MIMI_TYPE_WINDOW_CREATE_INFO,
        next: std::ptr::null(),
        flags: 0,
        userData: std::ptr::null_mut(),
        title: c"About".as_ptr(),
        size: MimiExtent2Df { width: 300.0, height: 200.0 },
        sizing: MIMI_WINDOW_SIZING_FIXED,
    };
    let mut window = MimiNode::NULL;
    assert_eq!(unsafe { mimiCreateWindow(instance.0, &about, &mut window) }, MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(windows(), [before, vec![window]].concat());

    // An alert, answered with its second button.
    let buttons = [
        MimiAlertButton {
            r#type: MIMI_TYPE_ALERT_BUTTON,
            next: std::ptr::null(),
            title: c"Delete".as_ptr(),
            destructive: MIMI_TRUE,
        },
        MimiAlertButton {
            r#type: MIMI_TYPE_ALERT_BUTTON,
            next: std::ptr::null(),
            title: c"Cancel".as_ptr(),
            destructive: MIMI_FALSE,
        },
    ];
    let alert = MimiAlertInfo {
        r#type: MIMI_TYPE_ALERT_INFO,
        next: std::ptr::null(),
        flags: 0,
        window,
        userData: c"delete".as_ptr() as *mut c_void,
        title: c"Delete it?".as_ptr(),
        message: c"It goes for good.".as_ptr(),
        style: MIMI_ALERT_STYLE_WARNING,
        buttonCount: 2,
        buttons: buttons.as_ptr(),
    };
    assert_eq!(unsafe { mimiShowAlert(instance.0, &alert, std::ptr::null_mut()) }, MIMI_SUCCESS);
    let mut count = 0;
    assert_eq!(unsafe { mimiGetScriptedRequestCountROP(instance.0, &mut count) }, MIMI_SUCCESS);
    assert_eq!(count, 1);
    assert_eq!(take(MIMI_SCRIPTED_REQUEST_KIND_OPEN_FILE_ROP), 0);
    let asked = take(MIMI_SCRIPTED_REQUEST_KIND_ALERT_ROP);
    assert_ne!(asked, 0);
    let shown = info(asked);
    assert_eq!(shown.kind, MIMI_SCRIPTED_REQUEST_KIND_ALERT_ROP);
    assert_eq!(shown.window, window);
    assert_eq!(
        unsafe { (c_text(shown.title), c_text(shown.message)) },
        ("Delete it?".into(), "It goes for good.".into())
    );
    assert_eq!(strings(shown.buttonCount, shown.buttons), ["Delete", "Cancel"]);
    assert_eq!((shown.style, shown.destructiveButton), (MIMI_ALERT_STYLE_WARNING, 0));
    assert_eq!(unsafe { mimiAnswerSaveFileROP(instance.0, asked, std::ptr::null()) }, MIMI_ERROR_VALIDATION_FAILURE);
    assert_eq!(mimiAnswerAlertROP(instance.0, asked, 2), MIMI_ERROR_VALIDATION_FAILURE);
    assert_eq!(mimiAnswerAlertROP(instance.0, asked, 1), MIMI_SUCCESS);
    assert_eq!(mimiAnswerAlertROP(instance.0, asked, 1), MIMI_ERROR_HANDLE_INVALID);
    app.settle().await;
    assert_eq!(heard(), ["alert delete 0 1"]);

    // Open and save dialogs: two files chosen, then cancelled.
    let extensions = [c"iso".as_ptr()];
    let filters = [MimiFileFilter {
        r#type: MIMI_TYPE_FILE_FILTER,
        next: std::ptr::null(),
        name: c"Discs".as_ptr(),
        extensionCount: 1,
        extensions: extensions.as_ptr(),
    }];
    let open = MimiOpenFileDialogInfo {
        r#type: MIMI_TYPE_OPEN_FILE_DIALOG_INFO,
        next: std::ptr::null(),
        flags: MIMI_OPEN_FILE_DIALOG_MULTIPLE_BIT,
        window: MimiNode::NULL,
        userData: c"open".as_ptr() as *mut c_void,
        title: c"Open".as_ptr(),
        startFolder: c"/tmp".as_ptr(),
        filterCount: 1,
        filters: filters.as_ptr(),
    };
    assert_eq!(unsafe { mimiShowOpenFileDialog(instance.0, &open, std::ptr::null_mut()) }, MIMI_SUCCESS);
    let asked = take(MIMI_SCRIPTED_REQUEST_KIND_OPEN_FILE_ROP);
    let shown = info(asked);
    assert_eq!(shown.flags, MIMI_SCRIPTED_REQUEST_MULTIPLE_BIT_ROP);
    assert_eq!(unsafe { c_text(shown.startFolder) }, "/tmp");
    assert_eq!(shown.filterCount, 1);
    let filter = unsafe { &*shown.filters };
    assert_eq!(unsafe { c_text(filter.name) }, "Discs");
    assert_eq!(strings(filter.extensionCount, filter.extensions), ["iso"]);
    let chosen = [c"/tmp/a.iso".as_ptr(), c"/tmp/b.iso".as_ptr()];
    assert_eq!(unsafe { mimiAnswerOpenFileROP(instance.0, asked, 2, chosen.as_ptr()) }, MIMI_SUCCESS);
    let save = MimiSaveFileDialogInfo {
        r#type: MIMI_TYPE_SAVE_FILE_DIALOG_INFO,
        next: std::ptr::null(),
        flags: 0,
        window: MimiNode::NULL,
        userData: c"save".as_ptr() as *mut c_void,
        title: std::ptr::null(),
        name: c"Draft.md".as_ptr(),
        startFolder: std::ptr::null(),
        filterCount: 0,
        filters: std::ptr::null(),
    };
    assert_eq!(unsafe { mimiShowSaveFileDialog(instance.0, &save, std::ptr::null_mut()) }, MIMI_SUCCESS);
    let asked = take(MIMI_SCRIPTED_REQUEST_KIND_SAVE_FILE_ROP);
    let shown = info(asked);
    assert_eq!(unsafe { c_text(shown.defaultName) }, "Draft.md");
    assert!(shown.title.is_null() && shown.startFolder.is_null() && shown.filterCount == 0);
    assert_eq!(unsafe { mimiAnswerSaveFileROP(instance.0, asked, std::ptr::null()) }, MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(heard(), ["files open 0 [\"/tmp/a.iso\", \"/tmp/b.iso\"]", "files save 1 []"]);

    // A trash that failed, and a link that opened.
    let paths = [c"/tmp/Draft.md".as_ptr()];
    let trash = MimiTrashInfo {
        r#type: MIMI_TYPE_TRASH_INFO,
        next: std::ptr::null(),
        flags: 0,
        window: MimiNode::NULL,
        userData: c"trash".as_ptr() as *mut c_void,
        pathCount: 1,
        paths: paths.as_ptr(),
    };
    assert_eq!(unsafe { mimiMoveToTrash(instance.0, &trash, std::ptr::null_mut()) }, MIMI_SUCCESS);
    let asked = take(MIMI_SCRIPTED_REQUEST_KIND_TRASH_ROP);
    let shown = info(asked);
    assert_eq!(strings(shown.pathCount, shown.paths), ["/tmp/Draft.md"]);
    let failed =
        unsafe { mimiAnswerScriptedRequestROP(instance.0, asked, MIMI_REQUEST_OUTCOME_FAILED, c"read-only".as_ptr()) };
    assert_eq!(failed, MIMI_SUCCESS);
    let link = MimiLaunchInfo {
        r#type: MIMI_TYPE_LAUNCH_INFO,
        next: std::ptr::null(),
        flags: 0,
        window: MimiNode::NULL,
        userData: c"link".as_ptr() as *mut c_void,
        targetType: MIMI_LAUNCH_TARGET_URL,
        target: c"https://example.com".as_ptr(),
    };
    assert_eq!(unsafe { mimiLaunch(instance.0, &link, std::ptr::null_mut()) }, MIMI_SUCCESS);
    let asked = take(MIMI_SCRIPTED_REQUEST_KIND_LAUNCH_ROP);
    let shown = info(asked);
    assert_eq!((unsafe { c_text(shown.url) }, shown.pathCount), ("https://example.com".into(), 0));
    let done =
        unsafe { mimiAnswerScriptedRequestROP(instance.0, asked, MIMI_REQUEST_OUTCOME_COMPLETED, std::ptr::null()) };
    assert_eq!(done, MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(heard(), ["finished trash 3 \"read-only\"", "finished link 0 \"\""]);

    // The clipboard: what another app copied, then what the app copies.
    let clipboard = || {
        let (mut has, mut count) = (MIMI_FALSE, 0);
        let get = |has: &mut MimiBool32, capacity, count: &mut u32, text: *mut c_char| unsafe {
            mimiGetScriptedClipboardTextROP(instance.0, has, capacity, count, text)
        };
        assert_eq!(get(&mut has, 0, &mut count, std::ptr::null_mut()), MIMI_SUCCESS);
        let mut text = vec![0 as c_char; count as usize];
        assert_eq!(get(&mut has, count, &mut count, text.as_mut_ptr()), MIMI_SUCCESS);
        (has == MIMI_TRUE).then(|| unsafe { c_text(text.as_ptr()) })
    };
    assert_eq!(clipboard(), None);
    assert_eq!(unsafe { mimiSetScriptedClipboardTextROP(instance.0, c"from elsewhere".as_ptr()) }, MIMI_SUCCESS);
    assert_eq!(clipboard().as_deref(), Some("from elsewhere"));
    assert_eq!(
        unsafe { mimiSetClipboardText(instance.0, c"copied".as_ptr(), std::ptr::null_mut(), std::ptr::null_mut()) },
        MIMI_SUCCESS
    );
    app.settle().await;
    assert_eq!(clipboard().as_deref(), Some("copied"));
    heard();

    // Notifications: shown, clicked, then turned off.
    let notify = |id: &CStr| MimiNotificationInfo {
        r#type: MIMI_TYPE_NOTIFICATION_INFO,
        next: std::ptr::null(),
        flags: 0,
        userData: c"notify".as_ptr() as *mut c_void,
        id: id.as_ptr(),
        title: c"Build finished".as_ptr(),
        body: c"All green.".as_ptr(),
    };
    assert_eq!(unsafe { mimiShowNotification(instance.0, &notify(c"build-1"), std::ptr::null_mut()) }, MIMI_SUCCESS);
    app.settle().await;
    let mut count = 0;
    assert_eq!(
        unsafe { mimiEnumerateScriptedNotificationsROP(instance.0, 0, &mut count, std::ptr::null_mut()) },
        MIMI_SUCCESS
    );
    assert_eq!(count, 1);
    let mut showing: Vec<MimiScriptedNotificationROP> = (0..count)
        .map(|_| MimiScriptedNotificationROP {
            r#type: MIMI_TYPE_SCRIPTED_NOTIFICATION_ROP,
            next: std::ptr::null_mut(),
            id: std::ptr::null(),
            title: std::ptr::null(),
            body: std::ptr::null(),
        })
        .collect();
    assert_eq!(
        unsafe { mimiEnumerateScriptedNotificationsROP(instance.0, count, &mut count, showing.as_mut_ptr()) },
        MIMI_SUCCESS
    );
    let n = &showing[0];
    assert_eq!(
        unsafe { (c_text(n.id), c_text(n.title), c_text(n.body)) },
        ("build-1".into(), "Build finished".into(), "All green.".into())
    );
    assert_eq!(unsafe { mimiClickScriptedNotificationROP(instance.0, c"build-1".as_ptr()) }, MIMI_SUCCESS);
    assert_eq!(
        unsafe { mimiClickScriptedNotificationROP(instance.0, c"build-1".as_ptr()) },
        MIMI_ERROR_FEATURE_UNSUPPORTED
    );
    app.settle().await;
    assert_eq!(mimiSetScriptedNotificationOutcomeROP(instance.0, MIMI_REQUEST_OUTCOME_CANCELLED), MIMI_SUCCESS);
    assert_eq!(unsafe { mimiShowNotification(instance.0, &notify(c"build-2"), std::ptr::null_mut()) }, MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(heard(), ["finished notify 0 \"\"", "notification build-1", "finished notify 1 \"\""]);

    // The menu bar: an item chosen, a disabled one refused, one not there.
    let bar = [
        MimiMenuItem { kind: MIMI_MENU_ITEM_KIND_SUBMENU_BEGIN, ..menu_item(0, c"File") },
        menu_item(5, c"Save"),
        MimiMenuItem { disabled: MIMI_TRUE, ..menu_item(6, c"Close") },
        MimiMenuItem { kind: MIMI_MENU_ITEM_KIND_SUBMENU_END, ..menu_item(0, c"") },
    ];
    assert_eq!(unsafe { mimiSetMenuBar(instance.0, MimiNode::NULL, 4, bar.as_ptr()) }, MIMI_SUCCESS);
    app.settle().await;
    let mut item = MimiScriptedMenuItemROP {
        r#type: MIMI_TYPE_SCRIPTED_MENU_ITEM_ROP,
        next: std::ptr::null_mut(),
        flags: 0,
        title: std::ptr::null(),
    };
    assert_eq!(
        unsafe { mimiGetScriptedMenuItemROP(instance.0, MIMI_MENU_TARGET_MENU_BAR, 5, &mut item) },
        MIMI_SUCCESS
    );
    assert_eq!((unsafe { c_text(item.title) }, item.flags), ("Save".into(), MIMI_SCRIPTED_MENU_ITEM_ENABLED_BIT_ROP));
    assert_eq!(
        unsafe { mimiGetScriptedMenuItemROP(instance.0, MIMI_MENU_TARGET_MENU_BAR, 6, &mut item) },
        MIMI_SUCCESS
    );
    assert_eq!(item.flags, 0);
    assert_eq!(mimiChooseMenuItemROP(instance.0, MIMI_MENU_TARGET_MENU_BAR, 5), MIMI_SUCCESS);
    assert_eq!(mimiChooseMenuItemROP(instance.0, MIMI_MENU_TARGET_MENU_BAR, 6), MIMI_ERROR_CALL_ORDER_INVALID);
    assert_eq!(mimiChooseMenuItemROP(instance.0, MIMI_MENU_TARGET_MENU_BAR, 9), MIMI_ERROR_FEATURE_UNSUPPORTED);
    assert_eq!(mimiChooseMenuItemROP(instance.0, MIMI_MENU_TARGET_CONTEXT_MENU, 5), MIMI_ERROR_VALIDATION_FAILURE);
    app.settle().await;
    assert_eq!(heard(), [format!("menu {MIMI_MENU_TARGET_MENU_BAR} item 5")]);

    // The tray: shown, an item chosen, its host gone.
    let mut tray = MimiScriptedTrayROP {
        r#type: MIMI_TYPE_SCRIPTED_TRAY_ROP,
        next: std::ptr::null_mut(),
        flags: 0,
        title: std::ptr::null(),
        tooltip: std::ptr::null(),
    };
    assert_eq!(unsafe { mimiGetScriptedTrayROP(instance.0, &mut tray) }, MIMI_SUCCESS);
    assert_eq!(tray.flags, 0);
    let items = [menu_item(7, c"Show")];
    let info = MimiTrayInfo {
        r#type: MIMI_TYPE_TRAY_INFO,
        next: std::ptr::null(),
        flags: 0,
        title: c"Builds".as_ptr(),
        iconName: c"folder".as_ptr(),
        iconFile: std::ptr::null(),
        tooltip: c"Your builds".as_ptr(),
        itemCount: 1,
        items: items.as_ptr(),
        iconDataSize: 0,
        iconData: std::ptr::null(),
        darkIconFile: std::ptr::null(),
        darkIconDataSize: 0,
        darkIconData: std::ptr::null(),
    };
    assert_eq!(unsafe { mimiSetTray(instance.0, &info) }, MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(unsafe { mimiGetScriptedTrayROP(instance.0, &mut tray) }, MIMI_SUCCESS);
    assert_eq!(tray.flags, MIMI_SCRIPTED_TRAY_SHOWN_BIT_ROP);
    assert_eq!(unsafe { (c_text(tray.title), c_text(tray.tooltip)) }, ("Builds".into(), "Your builds".into()));
    assert_eq!(mimiChooseMenuItemROP(instance.0, MIMI_MENU_TARGET_TRAY, 7), MIMI_SUCCESS);
    assert_eq!(mimiSetScriptedTrayHostROP(instance.0, MIMI_FALSE), MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(heard(), [format!("menu {MIMI_MENU_TARGET_TRAY} item 7")]);
    let mut shown = MIMI_TRUE;
    assert_eq!(unsafe { mimiGetTrayShown(instance.0, &mut shown) }, MIMI_SUCCESS);
    assert_eq!(shown, MIMI_FALSE);
}

/// Without the scripted services, their calls are refused: the platform's
/// answer for itself.
#[mitsuami_test::test]
async fn the_scripted_services_are_asked_for(app: TestApp) {
    use mitsuami_ffi_platform::testing::*;
    let instance = Instance::attach(app.ui(), true);
    let mut request = 0;
    let refused = unsafe { mimiTakeScriptedRequestROP(instance.0, MIMI_SCRIPTED_REQUEST_KIND_ALERT_ROP, &mut request) };
    assert_eq!(refused, MIMI_ERROR_CALL_ORDER_INVALID);
    assert_eq!(mimiChooseMenuItemROP(instance.0, MIMI_MENU_TARGET_MENU_BAR, 1), MIMI_ERROR_CALL_ORDER_INVALID);
    // The windows don't need them.
    app.window();
    app.settle().await;
    let mut count = 0;
    assert_eq!(unsafe { mimiEnumerateWindowsROP(instance.0, 0, &mut count, std::ptr::null_mut()) }, MIMI_SUCCESS);
    assert!(count >= 1);
}

/// A key the platform refuses at a node it doesn't show is
/// `CALL_ORDER_INVALID`, as for a disabled node, not a feature missing:
/// Kirigami folds the sidebar away in a window too narrow for it beside
/// the content (pymitsuami's, at 300 points). GTK's collapsed split view
/// shows the sidebar's page, which takes Return; AppKit's and WinUI's
/// sidebars don't take it (the sidebar suite).
#[mitsuami_test::test]
async fn a_key_at_a_node_not_shown_is_refused_for_that(app: TestApp) {
    use mitsuami_ffi_platform::testing::*;
    if matches!(app.backend_name(), "appkit" | "winui" | "win32") {
        return;
    }
    let instance = Instance::attach(app.ui(), true);
    let info = MimiWindowCreateInfo {
        r#type: MIMI_TYPE_WINDOW_CREATE_INFO,
        next: std::ptr::null(),
        flags: 0,
        userData: std::ptr::null_mut(),
        title: c"Narrow".as_ptr(),
        size: MimiExtent2Df { width: 300.0, height: 400.0 },
        sizing: MIMI_WINDOW_SIZING_FIXED,
    };
    let mut window = MimiNode::NULL;
    assert_eq!(unsafe { mimiCreateWindow(instance.0, &info, &mut window) }, MIMI_SUCCESS);
    let content = node(&instance, MIMI_NODE_KIND_CONTAINER, c"");
    let sidebar = node(&instance, MIMI_NODE_KIND_SIDEBAR, c"");
    let nodes = [content, sidebar];
    assert_eq!(unsafe { mimiAppendChildren(window, 2, nodes.as_ptr()) }, MIMI_SUCCESS);
    let item = |title: &'static CStr| MimiSidebarItem {
        r#type: MIMI_TYPE_SIDEBAR_ITEM,
        next: std::ptr::null(),
        title: title.as_ptr(),
        icon: std::ptr::null(),
        subtitle: std::ptr::null(),
        menuItemCount: 0,
        menuItems: std::ptr::null(),
    };
    let items = [item(c"Home"), item(c"Trash")];
    let sections = [MimiSidebarSection {
        r#type: MIMI_TYPE_SIDEBAR_SECTION,
        next: std::ptr::null(),
        title: std::ptr::null(),
        itemCount: 2,
        items: items.as_ptr(),
    }];
    assert_eq!(unsafe { mimiSetSidebarSections(sidebar, 1, sections.as_ptr()) }, MIMI_SUCCESS);
    assert_eq!(mimiSetIndexProperty(sidebar, MIMI_INDEX_PROPERTY_SELECTED, 1), MIMI_SUCCESS);
    app.settle().await;
    heard();

    let enter = MimiShortcut { key: MIMI_KEY_ENTER, character: 0, modifiers: 0 };
    let pressed = unsafe { mimiPressKeyROP(sidebar, &enter) };
    app.settle().await;
    if app.backend_name() == "kirigami" {
        assert_eq!(pressed, MIMI_ERROR_CALL_ORDER_INVALID);
        assert!(heard().is_empty());
    } else {
        assert_eq!(pressed, MIMI_SUCCESS);
        assert_eq!(heard(), ["sidebar item activated"]);
    }
}

/// A button on a tab view's page not chosen isn't shown: activating it,
/// focusing it and pressing Enter at it are `CALL_ORDER_INVALID`, and
/// the app hears nothing (mitsuamia's).
#[mitsuami_test::test]
async fn a_node_on_a_page_not_chosen_isn_t_reached(app: TestApp) {
    use mitsuami::prelude::{Button, Column, Signal, Tab, Tabs, Text, signal};
    use mitsuami_ffi_platform::testing::*;
    let instance = Instance::attach(app.ui(), true);
    let page: Signal<u32> = signal(0);
    app.mount(move || {
        Tabs::new(page).children((
            Tab::new("First", 0).child(Column::new().child(Text::new("First page"))),
            Tab::new("Second", 1).child(Column::new().child(Button::new("Hidden"))),
        ))
    });
    app.settle().await;
    // The button, found down the core's tree: it's in no accessibility tree.
    let mut stack = vec![app.window()];
    let mut found = None;
    while let Some(at) = stack.pop() {
        if app.ui().kind(at) == Some(mitsuami::core::WidgetKind::Button) {
            found = Some(at);
        }
        stack.extend(app.ui().children(at));
    }
    let button = MimiNode::from(found.expect("the button"));
    let perform = |action| unsafe { mimiPerformA11yActionROP(button, action, 0, std::ptr::null()) };
    assert_eq!(perform(MIMI_A11Y_ACTION_ACTIVATE_ROP), MIMI_ERROR_CALL_ORDER_INVALID);
    assert_eq!(perform(MIMI_A11Y_ACTION_FOCUS_ROP), MIMI_ERROR_CALL_ORDER_INVALID);
    let enter = MimiShortcut { key: MIMI_KEY_ENTER, character: 0, modifiers: 0 };
    assert_eq!(unsafe { mimiPressKeyROP(button, &enter) }, MIMI_ERROR_CALL_ORDER_INVALID);
    app.settle().await;
    let _ = instance;
}

mitsuami_test::main!();
