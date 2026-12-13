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

// Only Linux's native views and tweaks are tested here.
fn heard() -> Vec<String> {
    HEARD.with(|h| h.take())
}

/// Clicks and close requests are heard, for the testing extension's test.
unsafe extern "C" fn on_event(event: *const MimiEventDataBaseHeader, _user: *mut c_void) {
    let heard = match unsafe { (*event).r#type } {
        MIMI_TYPE_EVENT_DATA_CLICKED => "clicked",
        MIMI_TYPE_EVENT_DATA_WINDOW_CLOSE_REQUESTED => "close requested",
        _ => return,
    };
    HEARD.with(|h| h.borrow_mut().push(heard.into()));
}

/// An instance driving the test's `Ui`, with every extension the library
/// has enabled, or none.
struct Instance(MimiInstance);

impl Instance {
    fn attach(ui: &Ui, enable: bool) -> Instance {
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
        assert_eq!(host::attach(instance, ui), MIMI_SUCCESS);
        Instance(instance)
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
        let instance = Instance::attach(app.ui(), true);
        let column = node(&instance, MIMI_NODE_KIND_CONTAINER, c"");
        let info = MimiGtkViewCreateInfoROP {
            r#type: MIMI_TYPE_GTK_VIEW_CREATE_INFO_ROP,
            next: std::ptr::null(),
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

#[cfg(all(target_os = "linux", feature = "kde"))]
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
        let instance = Instance::attach(app.ui(), true);
        INSTANCE.set(instance.0);
        let column = node(&instance, MIMI_NODE_KIND_CONTAINER, c"");
        let info = MimiQtViewCreateInfoROP {
            r#type: MIMI_TYPE_QT_VIEW_CREATE_INFO_ROP,
            next: std::ptr::null(),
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

mitsuami_test::main!();
