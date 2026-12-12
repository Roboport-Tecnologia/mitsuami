//! The C API drives the same `Ui` the builder API does: nodes made through
//! it are laid out, found, clicked and typed into as any others, their
//! events come back to the instance's callback carrying the app's data,
//! and every argument it can't take is an error, never a crash.

use std::cell::RefCell;
use std::ffi::{CStr, CString, c_char, c_void};

use mitsuami::core::style::Style;
use mitsuami::core::{Color, NodeId, Prop, TextStyle, Ui, View};
use mitsuami_ffi::*;
use mitsuami_test::prelude::*;

thread_local! {
    static HEARD: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// The messenger's messages: it's called on whichever thread made the call.
static MESSAGES: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// A node's tag: the C string its `userData` points to.
unsafe fn tag(user: *mut c_void) -> String {
    if user.is_null() { "-".into() } else { unsafe { CStr::from_ptr(user as *const c_char) }.to_string_lossy().into() }
}

unsafe fn c_text(text: *const c_char) -> String {
    unsafe { CStr::from_ptr(text) }.to_string_lossy().into()
}

unsafe extern "C" fn on_event(event: *const MimiEventDataBaseHeader, _user: *mut c_void) {
    macro_rules! cast {
        ($ty:ty) => {
            &*(event as *const $ty)
        };
    }
    let heard = unsafe {
        match (*event).r#type {
            MIMI_TYPE_EVENT_DATA_INSTANCE_READY => "ready".to_string(),
            MIMI_TYPE_EVENT_DATA_NODE_DESTROYED => {
                format!("destroyed {}", tag(cast!(MimiEventDataNodeDestroyed).nodeUserData))
            }
            MIMI_TYPE_EVENT_DATA_CLICKED => format!("click {}", tag(cast!(MimiEventDataClicked).nodeUserData)),
            MIMI_TYPE_EVENT_DATA_TEXT_CHANGED => {
                let e = cast!(MimiEventDataTextChanged);
                format!("text {} {}", tag(e.nodeUserData), c_text(e.text))
            }
            MIMI_TYPE_EVENT_DATA_TOGGLED => {
                let e = cast!(MimiEventDataToggled);
                format!("toggled {} {}", tag(e.nodeUserData), e.checked)
            }
            MIMI_TYPE_EVENT_DATA_NUMBER_CHANGED => {
                let e = cast!(MimiEventDataNumberChanged);
                format!("number {} {}", tag(e.nodeUserData), e.value)
            }
            MIMI_TYPE_EVENT_DATA_SELECTION_CHANGED => {
                let e = cast!(MimiEventDataSelectionChanged);
                format!("chose {} {}", tag(e.nodeUserData), e.index)
            }
            MIMI_TYPE_EVENT_DATA_SEARCHED => {
                let e = cast!(MimiEventDataSearched);
                format!("search {} {}", tag(e.nodeUserData), c_text(e.text))
            }
            MIMI_TYPE_EVENT_DATA_KEY_PRESSED => {
                let e = cast!(MimiEventDataKeyPressed);
                format!("key {} {}", tag(e.nodeUserData), e.index)
            }
            MIMI_TYPE_EVENT_DATA_TAB_CLOSE_REQUESTED => {
                let e = cast!(MimiEventDataTabCloseRequested);
                format!("close tab {} {}", tag(e.nodeUserData), e.index)
            }
            MIMI_TYPE_EVENT_DATA_WINDOW_CLOSE_REQUESTED => {
                format!("close {}", tag(cast!(MimiEventDataWindowCloseRequested).nodeUserData))
            }
            // Where focus goes on a click, and the sizes, frames and activation
            // windows get, differ per platform.
            MIMI_TYPE_EVENT_DATA_FOCUS_CHANGED
            | MIMI_TYPE_EVENT_DATA_WINDOW_RESIZED
            | MIMI_TYPE_EVENT_DATA_WINDOW_ACTIVE_CHANGED
            | MIMI_TYPE_EVENT_DATA_WINDOW_FRAME_CHANGED
            | MIMI_TYPE_EVENT_DATA_SCROLLED => return,
            other => format!("event {other}"),
        }
    };
    HEARD.with(|h| h.borrow_mut().push(heard));
}

unsafe extern "C" fn on_message(
    _severity: MimiDebugMessageSeverityFlags,
    data: *const MimiDebugMessengerCallbackData,
    _user: *mut c_void,
) {
    let data = unsafe { &*data };
    let line = unsafe { format!("{}: {}", c_text(data.functionName), c_text(data.message)) };
    MESSAGES.lock().unwrap().push(line);
}

fn heard() -> Vec<String> {
    HEARD.with(|h| std::mem::take(&mut *h.borrow_mut()))
}

/// The messages since the last call, as "function: message".
fn messages() -> Vec<String> {
    std::mem::take(&mut *MESSAGES.lock().unwrap())
}

fn last_message() -> String {
    messages().pop().unwrap_or_default()
}

fn messenger() -> MimiDebugMessengerCreateInfo {
    MimiDebugMessengerCreateInfo {
        r#type: MIMI_TYPE_DEBUG_MESSENGER_CREATE_INFO,
        next: std::ptr::null(),
        messageSeverities: 0,
        pfnUserCallback: Some(on_message),
        userData: std::ptr::null_mut(),
    }
}

fn create_info(messenger: &MimiDebugMessengerCreateInfo) -> MimiInstanceCreateInfo {
    MimiInstanceCreateInfo {
        r#type: MIMI_TYPE_INSTANCE_CREATE_INFO,
        next: (messenger as *const MimiDebugMessengerCreateInfo).cast(),
        flags: 0,
        applicationInfo: MimiApplicationInfo {
            id: c"com.example.Test".as_ptr(),
            name: c"Test".as_ptr(),
            apiVersion: mimiGetApiVersion(),
        },
        iconName: std::ptr::null(),
        iconFile: std::ptr::null(),
        enabledExtensionCount: 0,
        enabledExtensionNames: std::ptr::null(),
        pfnEventCallback: Some(on_event),
        userData: std::ptr::null_mut(),
    }
}

/// The instance, attached to the test's `Ui`, destroyed with the test.
struct Instance(MimiInstance);

impl Instance {
    fn attach(ui: &Ui) -> Instance {
        let messenger = messenger();
        let info = create_info(&messenger);
        let mut instance = MimiInstance(0);
        assert_eq!(unsafe { mimiCreateInstance(&info, &mut instance) }, MIMI_SUCCESS, "{:?}", messages());
        assert_eq!(host::attach(instance, ui), MIMI_SUCCESS);
        heard();
        messages();
        Instance(instance)
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        assert_eq!(mimiDestroyInstance(self.0), MIMI_SUCCESS);
    }
}

/// A node the API made, mounted as a view.
struct Adopt(MimiNode);

impl View for Adopt {
    fn build(self, _: &Ui) -> NodeId {
        self.0.id()
    }
}

/// Makes a node of `kind`, its text `text`, tagged `tag` in its events.
fn make(instance: &Instance, kind: MimiNodeKind, text: &CStr, tag: &'static CStr) -> MimiNode {
    let info = MimiNodeCreateInfo {
        r#type: MIMI_TYPE_NODE_CREATE_INFO,
        next: std::ptr::null(),
        kind,
        userData: tag.as_ptr() as *mut c_void,
        text: if text.is_empty() { std::ptr::null() } else { text.as_ptr() },
    };
    let mut node = MimiNode::NULL;
    assert_eq!(unsafe { mimiCreateNode(instance.0, &info, &mut node) }, MIMI_SUCCESS, "{:?}", messages());
    node
}

fn layout(mask: MimiLayoutFlags) -> MimiLayoutInfo {
    MimiLayoutInfo {
        r#type: MIMI_TYPE_LAYOUT_INFO,
        next: std::ptr::null(),
        mask,
        direction: 0,
        wrap: 0,
        gap: MimiLength::default(),
        rowGap: MimiLength::default(),
        columnGap: MimiLength::default(),
        padding: MimiEdges::default(),
        margin: MimiEdges::default(),
        width: MimiLength::default(),
        height: MimiLength::default(),
        minWidth: MimiLength::default(),
        minHeight: MimiLength::default(),
        maxWidth: MimiLength::default(),
        maxHeight: MimiLength::default(),
        basis: MimiLength::default(),
        grow: 0.0,
        shrink: 0.0,
        alignItems: 0,
        alignSelf: 0,
        justifyContent: 0,
        position: 0,
        inset: MimiEdges::default(),
        gridRowCount: 0,
        gridRows: std::ptr::null(),
        gridColumnCount: 0,
        gridColumns: std::ptr::null(),
        hidden: 0,
    }
}

/// A node's style as the core has it.
fn style_of(ui: &Ui, node: MimiNode) -> Style {
    let mut style = None;
    ui.update_style(node.id(), |s| style = Some(s.clone()));
    style.expect("a node with a style")
}

fn points(value: f32) -> MimiLength {
    MimiLength { unit: MIMI_LENGTH_UNIT_POINTS, value }
}

fn all(length: MimiLength) -> MimiEdges {
    MimiEdges { top: length, end: length, bottom: length, start: length }
}

fn append(parent: MimiNode, children: &[MimiNode]) -> MimiResult {
    unsafe { mimiAppendChildren(parent, children.len() as u32, children.as_ptr()) }
}

fn set_text(node: MimiNode, property: MimiTextProperty, text: &CStr) -> MimiResult {
    unsafe { mimiSetTextProperty(node, property, text.as_ptr()) }
}

/// Clone's form, as a C app would build it.
fn clone_form(instance: &Instance) -> MimiNode {
    let column = make(instance, MIMI_NODE_KIND_CONTAINER, c"", c"form");
    let mut l = layout(MIMI_LAYOUT_PADDING_BIT | MIMI_LAYOUT_GAP_BIT | MIMI_LAYOUT_ALIGN_ITEMS_BIT);
    (l.padding, l.gap, l.alignItems) = (all(points(16.0)), points(8.0), MIMI_ALIGN_START);
    assert_eq!(unsafe { mimiSetLayout(column, &l) }, MIMI_SUCCESS);
    let title = make(instance, MIMI_NODE_KIND_TEXT, c"Clone a repository", c"title");
    assert_eq!(mimiSetEnumProperty(title, MIMI_ENUM_PROPERTY_TEXT_STYLE, MIMI_TEXT_STYLE_HEADLINE), MIMI_SUCCESS);
    assert_eq!(mimiSetEnumProperty(title, MIMI_ENUM_PROPERTY_FONT_WEIGHT, MIMI_FONT_WEIGHT_BOLD), MIMI_SUCCESS);
    let url = make(instance, MIMI_NODE_KIND_TEXT_INPUT, c"", c"url");
    assert_eq!(set_text(url, MIMI_TEXT_PROPERTY_PLACEHOLDER, c"https://"), MIMI_SUCCESS);
    assert_eq!(set_text(url, MIMI_TEXT_PROPERTY_A11Y_LABEL, c"Repository URL"), MIMI_SUCCESS);
    let bare = make(instance, MIMI_NODE_KIND_CHECKBOX, c"Bare", c"bare");
    let clone = make(instance, MIMI_NODE_KIND_BUTTON, c"Clone", c"clone");
    assert_eq!(mimiSetEnumProperty(clone, MIMI_ENUM_PROPERTY_BUTTON_ROLE, MIMI_BUTTON_ROLE_DEFAULT), MIMI_SUCCESS);
    assert_eq!(append(column, &[title, url, bare, clone]), MIMI_SUCCESS);
    column
}

#[mitsuami_test::test]
async fn nodes_it_makes_are_laid_out_and_found(app: TestApp) {
    let instance = Instance::attach(app.ui());
    let form = clone_form(&instance);
    app.mount(move || Adopt(form));

    let title = app.get_by_text("Clone a repository").frame();
    let url = app.get_by_role(Role::TextField, "Repository URL").frame();
    assert_eq!((title.origin.x, title.origin.y), (16.0, 16.0));
    assert_eq!(url.y(), title.max_y() + 8.0);
    let title_id = app.get_by_text("Clone a repository").id();
    assert!(app.ui().props(title_id).contains(&Prop::TextStyle(TextStyle::Headline)));
    let clone = app.get_by_role(Role::Button, "Clone").id();
    assert!(app.ui().props(clone).contains(&Prop::ButtonRole(mitsuami::core::ButtonRole::Default)));

    // The frame the layout gave, through the API.
    let mut frame = MimiRect2Df::default();
    assert_eq!(unsafe { mimiGetNodeFrame(MimiNode::from(title_id), &mut frame) }, MIMI_SUCCESS);
    assert_eq!((frame.offset.y, frame.extent.width), (title.origin.y, title.size.width));

    // Hidden, it takes no room, and comes back where it was.
    let url_node = MimiNode::from(app.get_by_role(Role::TextField, "Repository URL").id());
    let mut hide = layout(MIMI_LAYOUT_HIDDEN_BIT);
    hide.hidden = MIMI_TRUE;
    assert_eq!(unsafe { mimiSetLayout(url_node, &hide) }, MIMI_SUCCESS);
    app.expect(by_role(Role::TextField, "Repository URL")).to_be_hidden().await;
    hide.hidden = MIMI_FALSE;
    assert_eq!(unsafe { mimiSetLayout(url_node, &hide) }, MIMI_SUCCESS);
    app.expect(by_role(Role::TextField, "Repository URL")).to_have_frame(url).await;
}

#[mitsuami_test::test]
async fn events_carry_the_nodes_user_data(app: TestApp) {
    let instance = Instance::attach(app.ui());
    let form = clone_form(&instance);
    app.mount(move || Adopt(form));

    app.get_by_role(Role::Button, "Clone").click().await;
    app.get_by_role(Role::TextField, "Repository URL").fill("https://example.com/a.git").await;
    app.get_by_role(Role::Checkbox, "Bare").click().await;

    assert_eq!(heard(), ["click clone", "text url https://example.com/a.git", "toggled bare 1"]);
}

#[mitsuami_test::test]
async fn the_first_event_is_ready_and_names_the_instance(app: TestApp) {
    let messenger = messenger();
    let info = create_info(&messenger);
    let mut instance = MimiInstance(0);
    assert_eq!(unsafe { mimiCreateInstance(&info, &mut instance) }, MIMI_SUCCESS);
    // Before it runs, nodes can't be made.
    let node_info = MimiNodeCreateInfo {
        r#type: MIMI_TYPE_NODE_CREATE_INFO,
        next: std::ptr::null(),
        kind: MIMI_NODE_KIND_TEXT,
        userData: std::ptr::null_mut(),
        text: std::ptr::null(),
    };
    let mut node = MimiNode::NULL;
    assert_eq!(unsafe { mimiCreateNode(instance, &node_info, &mut node) }, MIMI_ERROR_CALL_ORDER_INVALID);
    assert!(last_message().contains("INSTANCE_READY"));
    heard();
    assert_eq!(host::attach(instance, app.ui()), MIMI_SUCCESS);
    assert_eq!(heard(), ["ready"]);
    assert_eq!(unsafe { mimiCreateNode(instance, &node_info, &mut node) }, MIMI_SUCCESS);
    assert_ne!(node, MimiNode::NULL);
    assert_eq!(mimiDestroyInstance(instance), MIMI_SUCCESS);
}

#[mitsuami_test::test]
async fn making_an_instance_checks_what_it_is_given(app: TestApp) {
    let _ = &app;
    let messenger = messenger();
    let mut instance = MimiInstance(0);

    // Nothing, or something else.
    assert_eq!(unsafe { mimiCreateInstance(std::ptr::null(), &mut instance) }, MIMI_ERROR_VALIDATION_FAILURE);
    let mut info = create_info(&messenger);
    info.r#type = MIMI_TYPE_NODE_CREATE_INFO;
    // Its messenger can't be trusted either: this goes to stderr.
    assert_eq!(unsafe { mimiCreateInstance(&info, &mut instance) }, MIMI_ERROR_VALIDATION_FAILURE);
    assert!(messages().is_empty());
    let mut info = create_info(&messenger);
    info.applicationInfo.name = c"\xff".as_ptr();
    assert_eq!(unsafe { mimiCreateInstance(&info, &mut instance) }, MIMI_ERROR_VALIDATION_FAILURE);
    assert_eq!(last_message(), "mimiCreateInstance: applicationInfo.name isn't UTF-8");

    // An app for another API.
    let mut info = create_info(&messenger);
    info.applicationInfo.apiVersion = 2 << 48;
    assert_eq!(unsafe { mimiCreateInstance(&info, &mut instance) }, MIMI_ERROR_API_VERSION_UNSUPPORTED);
    info.applicationInfo.apiVersion = (1 << 48) | (1 << 32);
    assert_eq!(unsafe { mimiCreateInstance(&info, &mut instance) }, MIMI_ERROR_API_VERSION_UNSUPPORTED);
    info.applicationInfo.apiVersion = 0;
    assert_eq!(unsafe { mimiCreateInstance(&info, &mut instance) }, MIMI_ERROR_VALIDATION_FAILURE);

    // Extensions it doesn't have, unknown flags, no callback.
    let mut info = create_info(&messenger);
    let names = [c"MIMI_EXT_nothing".as_ptr()];
    (info.enabledExtensionCount, info.enabledExtensionNames) = (1, names.as_ptr());
    assert_eq!(unsafe { mimiCreateInstance(&info, &mut instance) }, MIMI_ERROR_EXTENSION_NOT_PRESENT);
    let mut info = create_info(&messenger);
    info.flags = 0x100;
    assert_eq!(unsafe { mimiCreateInstance(&info, &mut instance) }, MIMI_ERROR_VALIDATION_FAILURE);
    let mut info = create_info(&messenger);
    info.pfnEventCallback = None;
    assert_eq!(unsafe { mimiCreateInstance(&info, &mut instance) }, MIMI_ERROR_FEATURE_UNSUPPORTED);
    // A messenger with nothing to call.
    let mut silent = crate::messenger();
    silent.pfnUserCallback = None;
    let info = create_info(&silent);
    assert_eq!(unsafe { mimiCreateInstance(&info, &mut instance) }, MIMI_ERROR_VALIDATION_FAILURE);
    // A struct chained that it doesn't take.
    let mut info = create_info(&messenger);
    let stray = layout(0);
    info.next = (&stray as *const MimiLayoutInfo).cast();
    assert_eq!(unsafe { mimiCreateInstance(&info, &mut instance) }, MIMI_ERROR_VALIDATION_FAILURE);
    assert_eq!(instance, MimiInstance(0), "nothing was made");

    // One at a time.
    let info = create_info(&messenger);
    assert_eq!(unsafe { mimiCreateInstance(&info, &mut instance) }, MIMI_SUCCESS);
    let mut second = MimiInstance(0);
    assert_eq!(unsafe { mimiCreateInstance(&info, &mut second) }, MIMI_ERROR_LIMIT_REACHED);
    assert_eq!(mimiDestroyInstance(instance), MIMI_SUCCESS);
    assert_eq!(mimiDestroyInstance(instance), MIMI_ERROR_HANDLE_INVALID);
    assert_eq!(mimiDestroyInstance(MimiInstance(0)), MIMI_SUCCESS);
    let mut count = 7;
    assert_eq!(unsafe { mimiEnumerateInstanceExtensionProperties(0, &mut count, std::ptr::null_mut()) }, MIMI_SUCCESS);
    assert_eq!(count, 0);
}

#[mitsuami_test::test]
async fn results_have_names(app: TestApp) {
    let _ = &app;
    let mut buffer = [0 as c_char; MIMI_MAX_RESULT_STRING_SIZE];
    let name = |value: MimiResult, buffer: &mut [c_char; MIMI_MAX_RESULT_STRING_SIZE]| {
        assert_eq!(unsafe { mimiResultToString(value, buffer.as_mut_ptr()) }, MIMI_SUCCESS);
        unsafe { c_text(buffer.as_ptr()) }
    };
    assert_eq!(name(MIMI_SUCCESS, &mut buffer), "MIMI_SUCCESS");
    assert_eq!(name(MIMI_ERROR_HANDLE_INVALID, &mut buffer), "MIMI_ERROR_HANDLE_INVALID");
    assert_eq!(name(-99, &mut buffer), "MIMI_UNKNOWN_FAILURE_99");
    assert_eq!(name(42, &mut buffer), "MIMI_UNKNOWN_SUCCESS_42");
}

#[mitsuami_test::test]
async fn a_node_gone_is_an_error_and_says_so_once(app: TestApp) {
    let instance = Instance::attach(app.ui());
    let form = clone_form(&instance);
    let lone = make(&instance, MIMI_NODE_KIND_TEXT, c"Alone", c"lone");
    app.mount(move || Adopt(form));

    // Destroying the form destroys what's in it: each says so after the
    // call, carrying its data, and is never named again.
    assert_eq!(mimiDestroyNode(form), MIMI_SUCCESS);
    app.settle().await;
    let mut gone = heard();
    gone.sort();
    assert_eq!(gone, ["destroyed bare", "destroyed clone", "destroyed form", "destroyed title", "destroyed url"]);
    assert_eq!(set_text(form, MIMI_TEXT_PROPERTY_TEXT, c"x"), MIMI_ERROR_HANDLE_INVALID);
    assert!(last_message().contains("destroyed"));
    assert_eq!(mimiDestroyNode(form), MIMI_ERROR_HANDLE_INVALID);
    assert_eq!(set_text(MimiNode::NULL, MIMI_TEXT_PROPERTY_TEXT, c"x"), MIMI_ERROR_HANDLE_INVALID);
    assert_eq!(mimiDestroyNode(MimiNode::NULL), MIMI_SUCCESS);
    // A handle no node ever had.
    assert_eq!(set_text(MimiNode(u64::MAX), MIMI_TEXT_PROPERTY_TEXT, c"x"), MIMI_ERROR_HANDLE_INVALID);
    assert_eq!(set_text(lone, MIMI_TEXT_PROPERTY_TEXT, c"Still here"), MIMI_SUCCESS);
    assert!(heard().is_empty());
}

#[mitsuami_test::test]
async fn nodes_go_only_where_the_tree_holds_them(app: TestApp) {
    let instance = Instance::attach(app.ui());
    let column = make(&instance, MIMI_NODE_KIND_CONTAINER, c"", c"column");
    let text = make(&instance, MIMI_NODE_KIND_TEXT, c"a", c"a");
    let other = make(&instance, MIMI_NODE_KIND_TEXT, c"b", c"b");
    let button = make(&instance, MIMI_NODE_KIND_BUTTON, c"OK", c"ok");
    app.mount(move || Adopt(column));

    // Only containers hold nodes.
    assert_eq!(append(text, &[other]), MIMI_ERROR_VALIDATION_FAILURE);
    assert!(last_message().contains("holds no nodes"));
    // Nothing goes inside itself.
    assert_eq!(append(column, &[column]), MIMI_ERROR_VALIDATION_FAILURE);
    // All or nothing: one child the tree can't take leaves the rest out.
    let window_info = MimiWindowCreateInfo {
        r#type: MIMI_TYPE_WINDOW_CREATE_INFO,
        next: std::ptr::null(),
        flags: 0,
        userData: c"window".as_ptr() as *mut c_void,
        title: c"Second".as_ptr(),
        size: MimiExtent2Df { width: 300.0, height: 200.0 },
        sizing: MIMI_WINDOW_SIZING_FIXED,
    };
    let mut window = MimiNode::NULL;
    assert_eq!(unsafe { mimiCreateWindow(instance.0, &window_info, &mut window) }, MIMI_SUCCESS);
    assert_eq!(append(column, &[text, window]), MIMI_ERROR_VALIDATION_FAILURE);
    assert!(last_message().contains("a window goes in no node"));
    let mut parent = MimiNode(7);
    assert_eq!(unsafe { mimiGetParent(text, &mut parent) }, MIMI_SUCCESS);
    assert_eq!(parent, MimiNode::NULL);
    assert_eq!(append(column, &[text, text]), MIMI_ERROR_VALIDATION_FAILURE);

    // In order, and inserted where asked, clamped.
    assert_eq!(append(column, &[text, other]), MIMI_SUCCESS);
    assert_eq!(mimiInsertChild(column, button, 1), MIMI_SUCCESS);
    let children = |node: MimiNode| {
        let mut count = 0;
        assert_eq!(unsafe { mimiEnumerateChildren(node, 0, &mut count, std::ptr::null_mut()) }, MIMI_SUCCESS);
        let mut out = vec![MimiNode::NULL; count as usize];
        assert_eq!(unsafe { mimiEnumerateChildren(node, count, &mut count, out.as_mut_ptr()) }, MIMI_SUCCESS);
        out
    };
    assert_eq!(children(column), [text, button, other]);
    assert_eq!(mimiInsertChild(column, text, 99), MIMI_SUCCESS);
    assert_eq!(children(column), [button, other, text]);
    // Too small a buffer is an error, and says how big.
    let mut count = 0;
    let mut one = [MimiNode::NULL];
    assert_eq!(unsafe { mimiEnumerateChildren(column, 1, &mut count, one.as_mut_ptr()) }, MIMI_ERROR_SIZE_INSUFFICIENT);
    assert_eq!(count, 3);
    let mut parent = MimiNode::NULL;
    assert_eq!(unsafe { mimiGetParent(button, &mut parent) }, MIMI_SUCCESS);
    assert_eq!(parent, column);
    let mut kind = 0;
    assert_eq!(unsafe { mimiGetNodeKind(window, &mut kind) }, MIMI_SUCCESS);
    assert_eq!(kind, MIMI_NODE_KIND_WINDOW);

    // A scroll view holds its content and nothing else.
    let scroll_info = MimiScrollViewCreateInfo {
        r#type: MIMI_TYPE_SCROLL_VIEW_CREATE_INFO,
        next: std::ptr::null(),
        axes: MIMI_SCROLL_AXES_VERTICAL,
        userData: c"scroll".as_ptr() as *mut c_void,
        contentUserData: c"content".as_ptr() as *mut c_void,
    };
    let (mut scroll, mut content) = (MimiNode::NULL, MimiNode::NULL);
    assert_eq!(unsafe { mimiCreateScrollView(instance.0, &scroll_info, &mut scroll, &mut content) }, MIMI_SUCCESS);
    assert_eq!(append(scroll, &[button]), MIMI_ERROR_VALIDATION_FAILURE);
    assert_eq!(append(content, &[button]), MIMI_SUCCESS);
    assert_eq!(mimiDestroyNode(window), MIMI_SUCCESS);
    app.settle().await;
}

#[mitsuami_test::test]
async fn only_kinds_made_this_way_are_made_this_way(app: TestApp) {
    let instance = Instance::attach(app.ui());
    for kind in [0, MIMI_NODE_KIND_WINDOW, MIMI_NODE_KIND_SCROLL_VIEW, MIMI_NODE_KIND_LIST, MIMI_NODE_KIND_DRAWN, 999] {
        let info = MimiNodeCreateInfo {
            r#type: MIMI_TYPE_NODE_CREATE_INFO,
            next: std::ptr::null(),
            kind,
            userData: std::ptr::null_mut(),
            text: std::ptr::null(),
        };
        let mut node = MimiNode::NULL;
        assert_eq!(unsafe { mimiCreateNode(instance.0, &info, &mut node) }, MIMI_ERROR_VALIDATION_FAILURE, "{kind}");
        assert_eq!(node, MimiNode::NULL);
    }
    // A text for a kind without one is a mistake, not ignored.
    let info = MimiNodeCreateInfo {
        r#type: MIMI_TYPE_NODE_CREATE_INFO,
        next: std::ptr::null(),
        kind: MIMI_NODE_KIND_SEPARATOR,
        userData: std::ptr::null_mut(),
        text: c"a separator".as_ptr(),
    };
    let mut node = MimiNode::NULL;
    assert_eq!(unsafe { mimiCreateNode(instance.0, &info, &mut node) }, MIMI_ERROR_VALIDATION_FAILURE);
    // A layout chained on: laid out from the start.
    let mut grow = layout(MIMI_LAYOUT_GROW_BIT | MIMI_LAYOUT_WIDTH_BIT);
    (grow.grow, grow.width) = (2.0, points(40.0));
    let info = MimiNodeCreateInfo {
        r#type: MIMI_TYPE_NODE_CREATE_INFO,
        next: (&grow as *const MimiLayoutInfo).cast(),
        kind: MIMI_NODE_KIND_CONTAINER,
        userData: std::ptr::null_mut(),
        text: std::ptr::null(),
    };
    assert_eq!(unsafe { mimiCreateNode(instance.0, &info, &mut node) }, MIMI_SUCCESS);
    let style = style_of(app.ui(), node);
    assert_eq!((style.flex_grow, style.width), (2.0, mitsuami::core::Length::Px(40.0)));
}

#[mitsuami_test::test]
async fn properties_reach_the_node_and_bad_values_are_refused(app: TestApp) {
    let instance = Instance::attach(app.ui());
    let text = make(&instance, MIMI_NODE_KIND_TEXT, c"Hello", c"text");
    let props = |node: MimiNode| app.ui().props(node.id());

    assert_eq!(mimiSetBoolProperty(text, MIMI_BOOL_PROPERTY_ITALIC, MIMI_TRUE), MIMI_SUCCESS);
    assert!(props(text).contains(&Prop::Italic(true)));
    assert_eq!(mimiSetBoolProperty(text, MIMI_BOOL_PROPERTY_ITALIC, 2), MIMI_ERROR_VALIDATION_FAILURE);
    assert!(last_message().contains("MIMI_TRUE or MIMI_FALSE"));
    assert_eq!(mimiSetBoolProperty(text, 0, MIMI_TRUE), MIMI_ERROR_VALIDATION_FAILURE);
    // A window's state is a window's.
    assert_eq!(mimiSetBoolProperty(text, MIMI_BOOL_PROPERTY_FULL_SCREEN, MIMI_TRUE), MIMI_ERROR_VALIDATION_FAILURE);
    assert!(last_message().contains("only a window"));

    // Enums: zero is the default, and out of range is an error.
    assert_eq!(mimiSetEnumProperty(text, MIMI_ENUM_PROPERTY_TEXT_STYLE, MIMI_TEXT_STYLE_CAPTION), MIMI_SUCCESS);
    assert!(props(text).contains(&Prop::TextStyle(TextStyle::Caption)));
    assert_eq!(mimiSetEnumProperty(text, MIMI_ENUM_PROPERTY_TEXT_STYLE, 0), MIMI_SUCCESS);
    assert!(props(text).contains(&Prop::TextStyle(TextStyle::Body)));
    assert_eq!(mimiSetEnumProperty(text, MIMI_ENUM_PROPERTY_TEXT_STYLE, 7), MIMI_ERROR_VALIDATION_FAILURE);
    assert!(last_message().contains("isn't a MimiTextStyle"));
    assert_eq!(mimiSetEnumProperty(text, MIMI_ENUM_PROPERTY_TRUNCATION, 0), MIMI_SUCCESS);
    assert!(props(text).contains(&Prop::Truncation(mitsuami::core::Truncation::End)));

    // Colours: the platform's, or fixed.
    let semantic = MimiColor { semantic: MIMI_SEMANTIC_COLOR_SECONDARY_LABEL, ..Default::default() };
    assert_eq!(mimiSetColorProperty(text, MIMI_COLOR_PROPERTY_TEXT, semantic), MIMI_SUCCESS);
    assert!(props(text).contains(&Prop::TextColor(Color::SecondaryLabel)));
    let red = MimiColor { semantic: MIMI_SEMANTIC_COLOR_NONE, r: 255, g: 0, b: 0, a: 255 };
    assert_eq!(mimiSetColorProperty(text, MIMI_COLOR_PROPERTY_TEXT, red), MIMI_SUCCESS);
    assert!(props(text).contains(&Prop::TextColor(Color::rgb(255, 0, 0))));
    let bad = MimiColor { semantic: 99, ..Default::default() };
    assert_eq!(mimiSetColorProperty(text, MIMI_COLOR_PROPERTY_TEXT, bad), MIMI_ERROR_VALIDATION_FAILURE);

    // Numbers: finite, in range; a progress bar takes "not known".
    let progress = make(&instance, MIMI_NODE_KIND_PROGRESS, c"", c"progress");
    assert_eq!(mimiSetNumberProperty(progress, MIMI_NUMBER_PROPERTY_PROGRESS, 0.5), MIMI_SUCCESS);
    assert!(props(progress).contains(&Prop::Progress(Some(0.5))));
    assert_eq!(mimiSetNumberProperty(progress, MIMI_NUMBER_PROPERTY_PROGRESS, f64::NAN), MIMI_SUCCESS);
    assert!(props(progress).contains(&Prop::Progress(None)));
    let slider = make(&instance, MIMI_NODE_KIND_SLIDER, c"", c"slider");
    assert_eq!(mimiSetNumberRange(slider, 0.0, 10.0, 1.0), MIMI_SUCCESS);
    assert_eq!(mimiSetNumberProperty(slider, MIMI_NUMBER_PROPERTY_VALUE, 4.0), MIMI_SUCCESS);
    assert_eq!(mimiSetNumberProperty(slider, MIMI_NUMBER_PROPERTY_VALUE, f64::INFINITY), MIMI_ERROR_VALIDATION_FAILURE);
    assert_eq!(mimiSetNumberRange(slider, 5.0, 1.0, 0.0), MIMI_ERROR_VALIDATION_FAILURE);

    // Strings: a drop-down's options, and the one chosen.
    let select = make(&instance, MIMI_NODE_KIND_SELECT, c"", c"select");
    let options = [c"Red".as_ptr(), c"Green".as_ptr()];
    assert_eq!(
        unsafe { mimiSetStringsProperty(select, MIMI_STRINGS_PROPERTY_OPTIONS, 2, options.as_ptr()) },
        MIMI_SUCCESS
    );
    assert!(props(select).contains(&Prop::Options(vec!["Red".into(), "Green".into()])));
    assert_eq!(mimiSetIndexProperty(select, MIMI_INDEX_PROPERTY_SELECTED, 1), MIMI_SUCCESS);
    assert!(props(select).contains(&Prop::SelectedIndex(Some(1))));
    assert_eq!(mimiSetIndexProperty(select, MIMI_INDEX_PROPERTY_SELECTED, -2), MIMI_ERROR_VALIDATION_FAILURE);
    assert_eq!(
        unsafe { mimiSetStringsProperty(select, MIMI_STRINGS_PROPERTY_OPTIONS, 2, std::ptr::null()) },
        MIMI_ERROR_VALIDATION_FAILURE
    );

    // Text that isn't UTF-8.
    let latin1 = CString::new(vec![0xe9u8]).unwrap();
    assert_eq!(set_text(text, MIMI_TEXT_PROPERTY_TEXT, &latin1), MIMI_ERROR_VALIDATION_FAILURE);
    assert!(last_message().contains("UTF-8"));
    assert!(props(text).contains(&Prop::Text("Hello".into())));

    // Accessibility: a role, a name from another node, back to the widget's.
    let column = make(&instance, MIMI_NODE_KIND_CONTAINER, c"", c"column");
    assert_eq!(append(column, &[text, slider]), MIMI_SUCCESS);
    app.mount(move || Adopt(column));
    assert_eq!(mimiSetA11yRole(text, MIMI_A11Y_ROLE_HEADING), MIMI_SUCCESS);
    assert_eq!(mimiSetA11yLabelledBy(slider, text), MIMI_SUCCESS);
    app.settle().await;
    assert!(app.get_by_role(Role::Heading, "Hello").exists());
    assert!(app.get_by_role(Role::Slider, "Hello").exists());
    assert_eq!(mimiSetA11yRole(text, MIMI_A11Y_ROLE_DEFAULT), MIMI_SUCCESS);
    app.settle().await;
    assert!(!app.get_by_role(Role::Heading, "Hello").exists());
    assert_eq!(mimiSetA11yRole(text, 35), MIMI_ERROR_VALIDATION_FAILURE);
    assert_eq!(mimiSetA11yLabelledBy(slider, slider), MIMI_ERROR_VALIDATION_FAILURE);
}

#[mitsuami_test::test]
async fn a_layout_changes_only_what_its_mask_names(app: TestApp) {
    let instance = Instance::attach(app.ui());
    let column = make(&instance, MIMI_NODE_KIND_CONTAINER, c"", c"column");
    let style = |node: MimiNode| style_of(app.ui(), node);

    let mut l = layout(MIMI_LAYOUT_GAP_BIT | MIMI_LAYOUT_SHRINK_BIT);
    (l.gap, l.shrink) = (points(8.0), 0.0);
    // Fields the mask leaves out aren't read, however odd.
    l.width = MimiLength { unit: 99, value: f32::NAN };
    assert_eq!(unsafe { mimiSetLayout(column, &l) }, MIMI_SUCCESS);
    let s = style(column);
    assert_eq!((s.row_gap, s.flex_shrink), (mitsuami::core::Length::Px(8.0), 0.0));
    assert_eq!(s.width, mitsuami::core::Length::Auto);
    // A field it names is checked, and nothing changes when one is wrong.
    let mut bad = layout(MIMI_LAYOUT_GROW_BIT | MIMI_LAYOUT_WIDTH_BIT);
    (bad.grow, bad.width) = (1.0, MimiLength { unit: 99, value: 0.0 });
    assert_eq!(unsafe { mimiSetLayout(column, &bad) }, MIMI_ERROR_VALIDATION_FAILURE);
    assert!(last_message().contains("layoutInfo.width.unit is 99"));
    assert_eq!(style(column).flex_grow, 0.0);
    let mut spacing = layout(MIMI_LAYOUT_PADDING_BIT);
    spacing.padding = all(MimiLength { unit: MIMI_LENGTH_UNIT_SPACING, value: 9.0 });
    assert_eq!(unsafe { mimiSetLayout(column, &spacing) }, MIMI_ERROR_VALIDATION_FAILURE);
    assert_eq!(unsafe { mimiSetLayout(column, &layout(1 << 40)) }, MIMI_ERROR_VALIDATION_FAILURE);
    assert_eq!(unsafe { mimiSetLayout(column, std::ptr::null()) }, MIMI_ERROR_VALIDATION_FAILURE);
    // A grid's tracks, and too many claimed.
    let tracks = [MimiTrack { min: points(0.0), max: MimiLength { unit: MIMI_LENGTH_UNIT_FR, value: 1.0 } }];
    let mut grid = layout(MIMI_LAYOUT_GRID_COLUMNS_BIT);
    (grid.gridColumnCount, grid.gridColumns) = (1, tracks.as_ptr());
    assert_eq!(unsafe { mimiSetLayout(column, &grid) }, MIMI_SUCCESS);
    assert_eq!(style(column).grid_template_columns.len(), 1);
    grid.gridColumns = std::ptr::null();
    assert_eq!(unsafe { mimiSetLayout(column, &grid) }, MIMI_ERROR_VALIDATION_FAILURE);
}

#[mitsuami_test::test]
async fn a_window_stays_until_the_app_lets_it_go(app: TestApp) {
    let instance = Instance::attach(app.ui());
    let make_window = |flags: MimiWindowCreateFlags, tag: &'static CStr| {
        let info = MimiWindowCreateInfo {
            r#type: MIMI_TYPE_WINDOW_CREATE_INFO,
            next: std::ptr::null(),
            flags,
            userData: tag.as_ptr() as *mut c_void,
            title: tag.as_ptr(),
            size: MimiExtent2Df { width: 320.0, height: 200.0 },
            sizing: MIMI_WINDOW_SIZING_FIXED,
        };
        let mut window = MimiNode::NULL;
        assert_eq!(unsafe { mimiCreateWindow(instance.0, &info, &mut window) }, MIMI_SUCCESS);
        let label = make(&instance, MIMI_NODE_KIND_TEXT, tag, c"label");
        assert_eq!(append(window, &[label]), MIMI_SUCCESS);
        window
    };
    let kept = make_window(0, c"Kept");
    let let_go = make_window(MIMI_WINDOW_CREATE_DESTROY_ON_CLOSE_BIT, c"LetGo");
    app.settle().await;
    heard();

    let mut size = MimiExtent2Df::default();
    assert_eq!(unsafe { mimiGetWindowSize(kept, &mut size) }, MIMI_SUCCESS);
    assert!(size.width > 0.0);
    assert_eq!(mimiSetWindowSize(kept, MimiExtent2Df { width: 0.0, height: 10.0 }), MIMI_ERROR_VALIDATION_FAILURE);
    let text = make(&instance, MIMI_NODE_KIND_TEXT, c"x", c"x");
    assert_eq!(mimiPresentWindow(text), MIMI_ERROR_VALIDATION_FAILURE);
    assert!(last_message().contains("not a window"));
    assert_eq!(mimiSetWindowModal(kept, kept, MIMI_MODALITY_OWNER), MIMI_ERROR_VALIDATION_FAILURE);

    let _ = let_go;
    app.close_window(app.window_titled("Kept").expect("it opened")).await;
    app.close_window(app.window_titled("LetGo").expect("it opened")).await;
    app.settle().await;
    let mut events = heard();
    events.sort();
    assert_eq!(events, ["close Kept", "close LetGo", "destroyed LetGo", "destroyed label"]);
    assert!(app.window_titled("Kept").is_some(), "it only asked");
    assert!(app.window_titled("LetGo").is_none());
    assert_eq!(mimiDestroyNode(kept), MIMI_SUCCESS);
}

#[mitsuami_test::test]
async fn calls_from_other_threads_are_refused(app: TestApp) {
    let instance = Instance::attach(app.ui());
    let text = make(&instance, MIMI_NODE_KIND_TEXT, c"Here", c"text");
    let instance_handle = instance.0;
    let (from_thread, request_exit) = std::thread::spawn(move || {
        (
            unsafe { mimiSetTextProperty(text, MIMI_TEXT_PROPERTY_TEXT, c"There".as_ptr()) },
            mimiRequestExit(instance_handle),
        )
    })
    .join()
    .unwrap();
    assert_eq!((from_thread, request_exit), (MIMI_ERROR_WRONG_THREAD, MIMI_ERROR_WRONG_THREAD));
    assert!(messages().iter().any(|m| m.contains("another thread")));
    // The version and result names need no instance.
    let version = std::thread::spawn(|| mimiGetApiVersion()).join().unwrap();
    assert_eq!(version >> 48, 1);
    assert!(app.ui().props(text.id()).contains(&Prop::Text("Here".into())));
}

#[mitsuami_test::test]
async fn keys_and_tabs_report_what_the_app_gave(app: TestApp) {
    let instance = Instance::attach(app.ui());
    let tabs = make(&instance, MIMI_NODE_KIND_DOCUMENT_TABS, c"", c"tabs");
    let titles = [c"Welcome".as_ptr(), c"mitsuami".as_ptr()];
    assert_eq!(
        unsafe { mimiSetStringsProperty(tabs, MIMI_STRINGS_PROPERTY_TAB_TITLES, 2, titles.as_ptr()) },
        MIMI_SUCCESS
    );
    assert!(app.ui().props(tabs.id()).contains(&Prop::TabTitles(vec!["Welcome".into(), "mitsuami".into()])));
    assert!(app.ui().props(tabs.id()).contains(&Prop::SelectedIndex(Some(0))));

    let field = make(&instance, MIMI_NODE_KIND_TEXT_INPUT, c"", c"field");
    assert_eq!(set_text(field, MIMI_TEXT_PROPERTY_A11Y_LABEL, c"Field"), MIMI_SUCCESS);
    let keys = [
        MimiShortcut { key: MIMI_KEY_UP, ..Default::default() },
        MimiShortcut { key: MIMI_KEY_DOWN, ..Default::default() },
    ];
    assert_eq!(unsafe { mimiSetKeys(field, 2, keys.as_ptr()) }, MIMI_SUCCESS);
    let bad = [MimiShortcut { key: MIMI_KEY_FUNCTION, character: 99, ..Default::default() }];
    assert_eq!(unsafe { mimiSetKeys(field, 1, bad.as_ptr()) }, MIMI_ERROR_VALIDATION_FAILURE);
    assert!(last_message().contains("keys[0].character"));
    let column = make(&instance, MIMI_NODE_KIND_CONTAINER, c"", c"column");
    assert_eq!(append(column, &[tabs, field]), MIMI_SUCCESS);
    app.mount(move || Adopt(column));
    app.settle().await;
    heard();
    app.get_by_role(Role::TextField, "Field").press(Key::Down).await;
    assert_eq!(mimiSetBoolProperty(tabs, MIMI_BOOL_PROPERTY_TABS_CLOSABLE, MIMI_TRUE), MIMI_SUCCESS);
    app.get_by_role(Role::Tab, "mitsuami").close().await;
    assert_eq!(heard(), ["key field 1", "close tab tabs 1"]);
}

/// The result codes `registry/mimi.xml` says each command can return.
fn registry_codes() -> std::collections::HashMap<String, Vec<String>> {
    let xml = include_str!("../registry/mimi.xml");
    let mut codes = std::collections::HashMap::new();
    // Definitions only, not the feature's `<command name=…/>` list.
    for command in xml.split("<command ").skip(1).filter(|c| c.contains("<proto>")) {
        let attr = |name: &str| {
            command
                .split_once(&format!("{name}=\""))
                .map(|(_, rest)| rest.split('"').next().unwrap().split(',').map(str::to_string).collect::<Vec<_>>())
                .unwrap_or_default()
        };
        let name = command.split("<name>").nth(1).unwrap().split('<').next().unwrap().to_string();
        let mut all = attr("successcodes");
        all.extend(attr("errorcodes"));
        codes.insert(name, all);
    }
    codes
}

fn result_name(result: MimiResult) -> String {
    let mut buffer = [0 as c_char; MIMI_MAX_RESULT_STRING_SIZE];
    assert_eq!(unsafe { mimiResultToString(result, buffer.as_mut_ptr()) }, MIMI_SUCCESS);
    unsafe { c_text(buffer.as_ptr()) }
}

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
    fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.below(items.len() as u32) as usize]
    }
}

/// A number that's sometimes what's wanted and often not.
fn odd_number(rng: &mut Lcg) -> f64 {
    [0.0, 1.0, -1.0, 0.5, 300.0, f64::NAN, f64::INFINITY, -1e9, 1e12][rng.below(9) as usize]
}

async fn random_calls(app: &TestApp, instance: &Instance, seed: u64, steps: u32) {
    let mut rng = Lcg(seed);
    let codes = registry_codes();
    let root = make(instance, MIMI_NODE_KIND_CONTAINER, c"", c"root");
    app.mount(move || Adopt(root));
    // Live nodes, some destroyed ones, and handles nothing ever had.
    let mut nodes = vec![root, MimiNode::NULL, MimiNode(u64::MAX), MimiNode(3)];
    let mut succeeded = 0;
    for step in 0..steps {
        // Mostly live nodes, sometimes the odd handles.
        let node = if rng.below(8) == 0 { rng.pick(&nodes[..4]) } else { rng.pick(&nodes) };
        let (command, result) = match rng.below(12) {
            0 | 1 => {
                let info = MimiNodeCreateInfo {
                    r#type: if rng.below(10) == 0 { rng.pick(&[0, 99]) } else { MIMI_TYPE_NODE_CREATE_INFO },
                    next: std::ptr::null(),
                    kind: if rng.below(10) == 0 { rng.pick(&[-1, 0, 32, 37, 39]) } else { 1 + rng.below(31) as i32 },
                    userData: std::ptr::null_mut(),
                    text: if rng.below(4) == 0 { c"text".as_ptr() } else { std::ptr::null() },
                };
                let mut made = MimiNode::NULL;
                let result = unsafe { mimiCreateNode(instance.0, &info, &mut made) };
                if made != MimiNode::NULL {
                    nodes.push(made);
                }
                ("mimiCreateNode", result)
            }
            2 => {
                let children: Vec<MimiNode> = (0..rng.below(4)).map(|_| rng.pick(&nodes)).collect();
                ("mimiAppendChildren", append(node, &children))
            }
            3 if rng.below(6) == 0 => ("mimiDestroyNode", mimiDestroyNode(node)),
            3 => ("mimiInsertChild", mimiInsertChild(node, rng.pick(&nodes), rng.below(6))),
            4 => (
                "mimiSetTextProperty",
                set_text(node, rng.below(16) as i32 - 1, rng.pick(&[c"", c"x", c"a longer text"])),
            ),
            5 => ("mimiSetBoolProperty", mimiSetBoolProperty(node, rng.below(32) as i32 - 1, rng.below(3))),
            6 => ("mimiSetNumberProperty", mimiSetNumberProperty(node, rng.below(8) as i32 - 1, odd_number(&mut rng))),
            7 => ("mimiSetEnumProperty", mimiSetEnumProperty(node, rng.below(20) as i32 - 1, rng.below(16) as i32 - 2)),
            8 => {
                let mut l = layout(u64::from(rng.next()) & 0xff_ffff);
                let length = |rng: &mut Lcg| MimiLength { unit: rng.below(9) as i32, value: odd_number(rng) as f32 };
                (l.gap, l.width, l.maxHeight, l.basis) =
                    (length(&mut rng), length(&mut rng), length(&mut rng), length(&mut rng));
                l.padding = all(length(&mut rng));
                (l.grow, l.shrink) = (odd_number(&mut rng) as f32, odd_number(&mut rng) as f32);
                (l.direction, l.alignItems, l.justifyContent, l.position) =
                    (rng.below(3) as i32, rng.below(7) as i32, rng.below(9) as i32, rng.below(3) as i32);
                (l.wrap, l.hidden) = (rng.below(3), rng.below(3));
                let tracks = [MimiTrack { min: length(&mut rng), max: length(&mut rng) }];
                (l.gridRowCount, l.gridRows) = (rng.below(2), tracks.as_ptr());
                ("mimiSetLayout", unsafe { mimiSetLayout(node, &l) })
            }
            9 => {
                let options = [c"a".as_ptr(), c"b".as_ptr(), c"c".as_ptr()];
                let result =
                    unsafe { mimiSetStringsProperty(node, rng.below(5) as i32 - 1, rng.below(4), options.as_ptr()) };
                ("mimiSetStringsProperty", result)
            }
            10 => {
                ("mimiSetIndexProperty", mimiSetIndexProperty(node, rng.below(3) as i32 - 1, rng.below(5) as i32 - 2))
            }
            11 if rng.below(2) == 0 => {
                let mut count = 0;
                let mut buffer = [MimiNode::NULL; 2];
                ("mimiEnumerateChildren", unsafe {
                    mimiEnumerateChildren(node, rng.below(3), &mut count, buffer.as_mut_ptr())
                })
            }
            _ => {
                let mut frame = MimiRect2Df::default();
                ("mimiGetNodeFrame", unsafe { mimiGetNodeFrame(node, &mut frame) })
            }
        };
        // Whatever the arguments, an answer: never a panic inside.
        assert_ne!(result, MIMI_ERROR_RUNTIME_FAILURE, "step {step}: {:?}", messages());
        // Only codes the registry says the command can return.
        let name = result_name(result);
        assert!(codes[command].contains(&name), "step {step}: {command} returned {name}, which mimi.xml doesn't list");
        succeeded += u32::from(result == MIMI_SUCCESS);
        messages();
        if step % 50 == 49 {
            app.settle().await;
            heard();
        }
    }
    app.settle().await;
    heard();
    // Odd enough to fail often, and right often enough to build a tree.
    assert!(succeeded > steps / 4 && succeeded < steps * 9 / 10, "{succeeded} of {steps} succeeded");
    assert!(nodes.len() > steps as usize / 20, "{} nodes made", nodes.len());
    eprintln!("seed {seed}: {succeeded} of {steps} calls succeeded, {} nodes", nodes.len() - 4);
}

/// Thousands of random calls with odd arguments (nodes made, moved and
/// destroyed, every property set to values in range and out) each succeed
/// or fail cleanly, and leave a tree the backend holds. Headless, whose
/// backend checks its protocol; `FUZZ_SEED` and `FUZZ_STEPS` run one seed
/// longer, `FUZZ_NATIVE` natively too.
#[mitsuami_test::test]
async fn random_calls_fail_cleanly_and_keep_the_tree_whole(app: TestApp) {
    if !app.is_headless() && std::env::var_os("FUZZ_NATIVE").is_none() {
        return;
    }
    let instance = Instance::attach(app.ui());
    let one: Option<u64> = std::env::var("FUZZ_SEED").ok().and_then(|s| s.parse().ok());
    let steps: u32 = std::env::var("FUZZ_STEPS").ok().and_then(|s| s.parse().ok()).unwrap_or(1000);
    for seed in one.map_or(1..=20, |s| s..=s) {
        random_calls(&app, &instance, seed, steps).await;
    }
}

mitsuami_test::main!();
