//! The C API drives the same `Ui` the builder API does: nodes made through
//! it are laid out, found, clicked and typed into as any others, their
//! events come back to the instance's callback carrying the app's data,
//! and every argument it can't take is an error, never a crash.

use mitsuami::core::UiCore;
use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char, c_void};

use mitsuami::core::style::Style;
use mitsuami::core::{Color, NodeId, Prop, TextStyle, Ui, View};
use mitsuami_ffi::*;
use mitsuami_test::prelude::*;

/// An extension, as a crate of controls would be: a function that echoes
/// a value about a node, and one that echoes it later, as a request.
#[allow(non_snake_case)]
mod echo {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::ffi::c_void;
    use std::task::{Poll, Waker};

    use mitsuami_ffi::extend::{Extension, emit, extension_api, instance_ui, node, out_ref, request};
    use mitsuami_ffi::{
        MIMI_REQUEST_OUTCOME_FAILED, MimiInstance, MimiNode, MimiRequest, MimiRequestOutcome, MimiResult,
        MimiStructureType,
    };

    pub static EXTENSION: Extension = Extension {
        name: "MIMI_TEST_echo",
        version: 3,
        number: 900,
        requires: &[],
        functions: &[mitsuami_ffi::function!(mimiEchoTEST), mitsuami_ffi::function!(mimiEchoLaterTEST)],
        kinds: &[],
    };

    /// `mimiEchoLaterTEST`'s answer: its number is 200 in the extension's
    /// thousand, as answers are.
    pub const MIMI_TYPE_EVENT_DATA_ECHOED_TEST: MimiStructureType = EXTENSION.base() + 200;

    #[repr(C)]
    pub struct MimiEventDataEchoedTEST {
        pub r#type: MimiStructureType,
        pub next: *const c_void,
        pub request: MimiRequest,
        pub userData: *mut c_void,
        pub outcome: MimiRequestOutcome,
        pub value: u32,
    }

    thread_local! {
        /// Which values may be echoed now, and who waits for one.
        static GATES: RefCell<HashMap<u32, (bool, Option<Waker>)>> = RefCell::new(HashMap::new());
        /// The values whose wait was dropped before it was done.
        pub static DROPPED: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
    }

    /// Lets `mimiEchoLaterTEST(…, value, …)` answer.
    pub fn release(value: u32) {
        let waker = GATES.with(|g| {
            let mut g = g.borrow_mut();
            let gate = g.entry(value).or_default();
            gate.0 = true;
            gate.1.take()
        });
        if let Some(waker) = waker {
            waker.wake();
        }
    }

    /// Notes that the wait for `0` was dropped unanswered.
    struct Waiting(u32, bool);

    impl Drop for Waiting {
        fn drop(&mut self) {
            if !self.1 {
                DROPPED.with(|d| d.borrow_mut().push(self.0));
            }
        }
    }

    /// Echoes `value` once `release(value)` lets it, as a request, about
    /// `of` (whose end cancels it) if it's a node; 0 fails.
    ///
    /// # Safety
    /// `request` is null or valid for a write.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn mimiEchoLaterTEST(
        instance: MimiInstance,
        of: MimiNode,
        value: u32,
        userData: *mut c_void,
        request_out: *mut MimiRequest,
    ) -> MimiResult {
        extension_api(&EXTENSION, "mimiEchoLaterTEST", &[("instance", instance.0)], || {
            let ui = instance_ui(instance)?;
            let mut waiting = Waiting(value, false);
            let wait = std::future::poll_fn(move |cx| {
                // The guard itself, not a copy of its field.
                let waiting = &mut waiting;
                GATES.with(|g| {
                    let mut g = g.borrow_mut();
                    let gate = g.entry(value).or_default();
                    if gate.0 {
                        waiting.1 = true;
                        Poll::Ready(value)
                    } else {
                        gate.1 = Some(cx.waker().clone());
                        Poll::Pending
                    }
                })
            });
            let owner = (of.0 != 0).then_some(of);
            request(&ui, userData, unsafe { request_out.as_mut() }, owner, wait, |mut answered, value| {
                if value == Some(0) {
                    answered.outcome = MIMI_REQUEST_OUTCOME_FAILED;
                }
                emit(
                    &EXTENSION,
                    &MimiEventDataEchoedTEST {
                        r#type: MIMI_TYPE_EVENT_DATA_ECHOED_TEST,
                        next: std::ptr::null(),
                        request: answered.request,
                        userData: answered.user_data,
                        outcome: answered.outcome,
                        value: value.unwrap_or(u32::MAX),
                    },
                );
            })
        })
    }

    /// Gives `value` back, for a node that exists.
    ///
    /// # Safety
    /// `echoed` is valid for a write.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn mimiEchoTEST(of: MimiNode, value: u32, echoed: *mut u32) -> MimiResult {
        extension_api(&EXTENSION, "mimiEchoTEST", &[("node", of.0)], || {
            let out = unsafe { out_ref(echoed, "echoed")? };
            node(of)?;
            *out = value;
            Ok(())
        })
    }
}

/// An extension that needs `echo` enabled with it.
mod needs_echo {
    pub static EXTENSION: mitsuami_ffi::extend::Extension = mitsuami_ffi::extend::Extension {
        name: "MIMI_TEST_needs_echo",
        version: 1,
        number: 901,
        requires: &["MIMI_TEST_echo"],
        functions: &[],
        kinds: &[],
    };
}

/// What a test does inside an event, with the event's node.
type Hook = RefCell<Option<Box<dyn Fn(MimiNode)>>>;

// The test binary is a library of the core and these.
mitsuami_ffi::extensions![echo, needs_echo];

thread_local! {
    static HEARD: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    /// The handles requests' answers named, in order.
    static ANSWERED: RefCell<Vec<MimiRequest>> = const { RefCell::new(Vec::new()) };
    /// A node whose size coming destroys another: (it, the other).
    static DESTROY_ON_RESIZE: std::cell::Cell<Option<(MimiNode, MimiNode)>> = const { std::cell::Cell::new(None) };
    /// The instance the last NODE_DESTROYED named.
    static DESTROYED_IN: std::cell::Cell<MimiInstance> = const { std::cell::Cell::new(MimiInstance(0)) };
    /// The paths events gave, as their bytes: the platform's, not text.
    static PATH_BYTES: RefCell<Vec<Vec<u8>>> = const { RefCell::new(Vec::new()) };
    /// A relaunch's arguments as their bytes, not read as text.
    static ARG_BYTES: RefCell<Vec<Vec<u8>>> = const { RefCell::new(Vec::new()) };
    /// What a test does as a row is activated, inside the event.
    static ON_ACTIVATED: Hook = const { RefCell::new(None) };
    /// What a test does as the user changes the rows selected, inside the
    /// event.
    static ON_SELECTED: Hook = const { RefCell::new(None) };
    /// The instance each echo's answer starts another echo in, if any.
    static ECHO_AGAIN: std::cell::Cell<Option<MimiInstance>> = const { std::cell::Cell::new(None) };
    /// Whether a `mimiEchoLaterTEST` call is under way, and how many
    /// answers came inside one.
    static IN_ECHO: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static ECHOED_INSIDE: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Keeps the bytes of the `count` paths at `paths`.
unsafe fn keep_paths(count: u32, paths: *const *const c_char) {
    let bytes = (0..count as usize).map(|i| unsafe { CStr::from_ptr(*paths.add(i)) }.to_bytes().to_vec());
    PATH_BYTES.with(|p| p.borrow_mut().extend(bytes));
}

/// The messenger's messages, with their severities: it's called on
/// whichever thread made the call.
static MESSAGES: std::sync::Mutex<Vec<(MimiDebugMessageSeverityFlags, String)>> = std::sync::Mutex::new(Vec::new());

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
                let e = cast!(MimiEventDataNodeDestroyed);
                // The instance it was of, which a gone node can't be asked.
                let mut theirs = MimiInstance(0);
                assert_ne!(mimiGetNodeInstance(e.node, &mut theirs), MIMI_SUCCESS);
                DESTROYED_IN.with(|d| d.set(e.instance));
                // A test's instance destroyed as this node goes.
                if let Some((on, instance)) = DESTROY_INSTANCE_ON.get()
                    && on == e.node
                {
                    DESTROY_INSTANCE_ON.set(None);
                    assert_eq!(mimiDestroyInstance(instance), MIMI_SUCCESS);
                }
                format!("destroyed {}", tag(e.nodeUserData))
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
            MIMI_TYPE_EVENT_DATA_MENU_ITEM_CHOSEN => {
                let e = cast!(MimiEventDataMenuItemChosen);
                format!("menu {} {} item {}", tag(e.nodeUserData), e.menu, e.itemId)
            }
            MIMI_TYPE_EVENT_DATA_MENU_OPENING => {
                let e = cast!(MimiEventDataMenuOpening);
                // Built as it opens: the app sets it now.
                let items = [menu_item(MIMI_MENU_ITEM_KIND_ITEM, 7, c"Built just now")];
                assert_eq!(mimiSetMenu(e.node, e.menu, 1, items.as_ptr()), MIMI_SUCCESS);
                format!("opening {} {}", tag(e.nodeUserData), e.menu)
            }
            MIMI_TYPE_EVENT_DATA_FILES_DROPPED => {
                let e = cast!(MimiEventDataFilesDropped);
                keep_paths(e.pathCount, e.paths);
                let paths: Vec<String> = (0..e.pathCount as usize).map(|i| c_text(*e.paths.add(i))).collect();
                let names: Vec<&str> = paths.iter().map(|p| p.rsplit(['/', '\\']).next().unwrap()).collect();
                format!("dropped {} {}", tag(e.nodeUserData), names.join(","))
            }
            MIMI_TYPE_EVENT_DATA_FILE_DROP_HOVER_CHANGED => {
                let e = cast!(MimiEventDataFileDropHoverChanged);
                format!("drop hover {} {}", tag(e.nodeUserData), e.hovering)
            }
            MIMI_TYPE_EVENT_DATA_NODE_RESIZED => {
                let e = cast!(MimiEventDataNodeResized);
                // A test's node to destroy when this one's size comes.
                if let Some((on, then)) = DESTROY_ON_RESIZE.with(std::cell::Cell::get)
                    && on == e.node
                {
                    DESTROY_ON_RESIZE.with(|d| d.set(None));
                    assert_eq!(mimiDestroyNode(then), MIMI_SUCCESS);
                }
                format!("resized {} {}x{}", tag(e.nodeUserData), e.size.width, e.size.height)
            }
            MIMI_TYPE_EVENT_DATA_ALERT_ANSWERED => {
                let e = cast!(MimiEventDataAlertAnswered);
                ANSWERED.with(|a| a.borrow_mut().push(e.request));
                format!("alert {} outcome {} button {}", tag(e.userData), e.outcome, e.buttonIndex)
            }
            MIMI_TYPE_EVENT_DATA_FILE_DIALOG_ANSWERED => {
                let e = cast!(MimiEventDataFileDialogAnswered);
                keep_paths(e.pathCount, e.paths);
                let paths: Vec<String> = (0..e.pathCount as usize).map(|i| c_text(*e.paths.add(i))).collect();
                format!("files {} outcome {} {:?}", tag(e.userData), e.outcome, paths)
            }
            MIMI_TYPE_EVENT_DATA_CLIPBOARD_TEXT_RECEIVED => {
                let e = cast!(MimiEventDataClipboardTextReceived);
                ANSWERED.with(|a| a.borrow_mut().push(e.request));
                let text = if e.text.is_null() { "(none)".to_string() } else { c_text(e.text) };
                format!("clipboard {} outcome {} {text}", tag(e.userData), e.outcome)
            }
            MIMI_TYPE_EVENT_DATA_REQUEST_FINISHED => {
                let e = cast!(MimiEventDataRequestFinished);
                format!(
                    "finished {} request {} outcome {} {:?}",
                    tag(e.userData),
                    e.requestType,
                    e.outcome,
                    c_text(e.message)
                )
            }
            MIMI_TYPE_EVENT_DATA_TIMER_FIRED => format!("timer {}", tag(cast!(MimiEventDataTimerFired).userData)),
            MIMI_TYPE_EVENT_DATA_POSTED => format!("posted {}", tag(cast!(MimiEventDataPosted).userData)),
            MIMI_TYPE_EVENT_DATA_LANGUAGE_CHANGED => {
                format!("language {}", c_text(cast!(MimiEventDataLanguageChanged).language))
            }
            MIMI_TYPE_EVENT_DATA_NOTIFICATION_ACTIVATED => {
                format!("notification {}", c_text(cast!(MimiEventDataNotificationActivated).id))
            }
            MIMI_TYPE_EVENT_DATA_REOPENED => {
                let e = cast!(MimiEventDataReopened);
                let args: Vec<String> = (0..e.argumentCount as usize).map(|i| c_text(*e.arguments.add(i))).collect();
                let bytes =
                    (0..e.argumentCount as usize).map(|i| CStr::from_ptr(*e.arguments.add(i)).to_bytes().to_vec());
                ARG_BYTES.with(|a| *a.borrow_mut() = bytes.collect());
                let files: Vec<String> = (0..e.fileCount as usize).map(|i| c_text(*e.files.add(i))).collect();
                format!("reopened {args:?} {files:?}")
            }
            MIMI_TYPE_EVENT_DATA_SIDEBAR_ITEM_ACTIVATED => {
                let e = cast!(MimiEventDataSidebarItemActivated);
                format!("activated {} {}", tag(e.nodeUserData), e.index)
            }
            MIMI_TYPE_EVENT_DATA_SIDEBAR_SHOWN_CHANGED => {
                let e = cast!(MimiEventDataSidebarShownChanged);
                format!("sidebar shown {} {}", tag(e.nodeUserData), e.shown)
            }
            MIMI_TYPE_EVENT_DATA_ROW_SELECTION_CHANGED => {
                let e = cast!(MimiEventDataRowSelectionChanged);
                ON_SELECTED.with(|a| {
                    if let Some(act) = &*a.borrow() {
                        act(e.node)
                    }
                });
                let rows = std::slice::from_raw_parts(e.rows, e.rowCount as usize);
                format!("rows {} {rows:?}", tag(e.nodeUserData))
            }
            MIMI_TYPE_EVENT_DATA_ROW_ACTIVATED => {
                let e = cast!(MimiEventDataRowActivated);
                ON_ACTIVATED.with(|a| {
                    if let Some(act) = &*a.borrow() {
                        act(e.node)
                    }
                });
                format!("activated {} row {}", tag(e.nodeUserData), e.row)
            }
            MIMI_TYPE_EVENT_DATA_ROWS_MOVED => {
                let e = cast!(MimiEventDataRowsMoved);
                let rows = std::slice::from_raw_parts(e.rows, e.rowCount as usize);
                format!("moved {} {rows:?} drop {} {}", tag(e.nodeUserData), e.drop, e.targetRow)
            }
            MIMI_TYPE_EVENT_DATA_TABLE_SORT_CHANGED => {
                let e = cast!(MimiEventDataTableSortChanged);
                format!("sorted {} by {} order {}", tag(e.nodeUserData), e.column, e.order)
            }
            MIMI_TYPE_EVENT_DATA_TREE_ROW_EXPANDED_CHANGED => {
                let e = cast!(MimiEventDataTreeRowExpandedChanged);
                format!("expanded {} row {} {}", tag(e.nodeUserData), e.row, e.expanded)
            }
            MIMI_TYPE_EVENT_DATA_DRAWN_POINTER => {
                let e = cast!(MimiEventDataDrawnPointer);
                format!("pointer {} {} at {},{}", tag(e.nodeUserData), e.kind, e.position.x, e.position.y)
            }
            MIMI_TYPE_EVENT_DATA_DRAWN_ACTION => {
                let e = cast!(MimiEventDataDrawnAction);
                let value = if e.value.is_null() { "-".to_string() } else { c_text(e.value) };
                format!("action {} {} {value}", tag(e.nodeUserData), e.action)
            }
            MIMI_TYPE_EVENT_DATA_SURFACE_READY => {
                format!("surface ready {}", tag(cast!(MimiEventDataSurfaceReady).nodeUserData))
            }
            MIMI_TYPE_EVENT_DATA_SURFACE_KEY => {
                let e = cast!(MimiEventDataSurfaceKey);
                let text = if e.text.is_null() { "-".to_string() } else { c_text(e.text) };
                format!("key {} code {} pressed {} text {text}", tag(e.nodeUserData), e.keyCode, e.pressed)
            }
            MIMI_TYPE_EVENT_DATA_SURFACE_BUTTON => {
                let e = cast!(MimiEventDataSurfaceButton);
                format!(
                    "button {} {} pressed {} at {},{}",
                    tag(e.nodeUserData),
                    e.button,
                    e.pressed,
                    e.position.x,
                    e.position.y
                )
            }
            MIMI_TYPE_EVENT_DATA_POINTER_LOCK_ENDED => {
                format!("lock ended {}", tag(cast!(MimiEventDataPointerLockEnded).nodeUserData))
            }
            // How a surface's size and the pointer's moves come differ per
            // platform.
            MIMI_TYPE_EVENT_DATA_SURFACE_RESIZED | MIMI_TYPE_EVENT_DATA_SURFACE_POINTER_MOVED => return,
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
            echo::MIMI_TYPE_EVENT_DATA_ECHOED_TEST => {
                let e = cast!(echo::MimiEventDataEchoedTEST);
                ANSWERED.with(|a| a.borrow_mut().push(e.request));
                if IN_ECHO.get() {
                    ECHOED_INSIDE.set(ECHOED_INSIDE.get() + 1);
                }
                if let Some(instance) = ECHO_AGAIN.get() {
                    IN_ECHO.set(true);
                    let mut request = MimiRequest(0);
                    let again = c"again".as_ptr() as *mut c_void;
                    let result = echo::mimiEchoLaterTEST(instance, MimiNode::NULL, 11, again, &mut request);
                    IN_ECHO.set(false);
                    assert_eq!(result, MIMI_SUCCESS);
                }
                format!("echoed {} outcome {} value {}", tag(e.userData), e.outcome, e.value as i32)
            }
            other => format!("event {other}"),
        }
    };
    HEARD.with(|h| h.borrow_mut().push(heard));
}

unsafe extern "C" fn on_message(
    severity: MimiDebugMessageSeverityFlags,
    data: *const MimiDebugMessengerCallbackData,
    _user: *mut c_void,
) {
    let data = unsafe { &*data };
    // "function: message [id] (node n "name")".
    let mut line =
        unsafe { format!("{}: {} [{}]", c_text(data.functionName), c_text(data.message), c_text(data.messageId)) };
    if data.node != MimiNode::NULL {
        let _ = std::fmt::Write::write_fmt(&mut line, format_args!(" (node {}", data.node.0));
        if !data.nodeName.is_null() {
            line += &format!(" {:?}", unsafe { c_text(data.nodeName) });
        }
        line.push(')');
    }
    MESSAGES.lock().unwrap().push((severity, line));
}

fn heard() -> Vec<String> {
    HEARD.with(|h| std::mem::take(&mut *h.borrow_mut()))
}

/// The messages since the last call, as "function: message [id]".
fn messages() -> Vec<String> {
    std::mem::take(&mut *MESSAGES.lock().unwrap()).into_iter().map(|(_, line)| line).collect()
}

/// The last error since the last call.
fn last_message() -> String {
    let all = std::mem::take(&mut *MESSAGES.lock().unwrap());
    all.into_iter().rev().find(|(s, _)| *s == MIMI_DEBUG_MESSAGE_SEVERITY_ERROR_BIT).map(|(_, l)| l).unwrap_or_default()
}

/// The warnings since the last call (and nothing else is kept).
fn warnings() -> Vec<String> {
    let all = std::mem::take(&mut *MESSAGES.lock().unwrap());
    all.into_iter().filter(|(s, _)| *s == MIMI_DEBUG_MESSAGE_SEVERITY_WARNING_BIT).map(|(_, l)| l).collect()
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
        Instance::attach_hearing(ui, 0)
    }

    /// With the `echo` extension enabled.
    fn attach_with_echo(ui: &Ui) -> Instance {
        let messenger = messenger();
        let mut info = create_info(&messenger);
        let names = [c"MIMI_TEST_echo".as_ptr()];
        (info.enabledExtensionCount, info.enabledExtensionNames) = (1, names.as_ptr());
        let mut instance = MimiInstance(0);
        assert_eq!(unsafe { mimiCreateInstance(&info, &mut instance) }, MIMI_SUCCESS, "{:?}", messages());
        assert_eq!(host::attach(instance, ui), MIMI_SUCCESS);
        heard();
        messages();
        Instance(instance)
    }

    /// With a messenger that hears `severities` (0: warnings and errors).
    fn attach_hearing(ui: &Ui, severities: MimiDebugMessageSeverityFlags) -> Instance {
        let mut messenger = messenger();
        messenger.messageSeverities = severities;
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
        flags: 0,
        kind,
        parent: MimiNode::NULL,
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
        gridRow: MimiGridPlacement::default(),
        gridColumn: MimiGridPlacement::default(),
        aspectRatio: 0.0,
        justifySelf: MIMI_ALIGN_AUTO,
        display: MIMI_DISPLAY_FLEX,
        alignContent: MIMI_JUSTIFY_AUTO,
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

/// `mimiSetMenu` sets each menu target on the kinds the registry's
/// `kinds=` on that target names, and refuses it on every other.
#[mitsuami_test::test]
async fn menu_targets_go_on_the_kinds_the_registry_names(app: TestApp) {
    let registry = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/registry/mimi.xml")).unwrap();
    let attr = |line: &str, name: &str| {
        let start = line.find(&format!(" {name}=\""))? + name.len() + 3;
        Some(line[start..start + line[start..].find('"')?].to_string())
    };
    let enums = || registry.lines().filter(|l| l.trim_start().starts_with("<enum value="));
    let kinds: Vec<(String, MimiNodeKind)> = enums()
        .filter(|l| attr(l, "create").as_deref() == Some("mimiCreateNode"))
        .filter_map(|l| Some((attr(l, "name")?, attr(l, "value")?.parse().ok()?)))
        .collect();
    let targets: Vec<(MimiMenuTarget, String)> = enums()
        .filter(|l| attr(l, "name").is_some_and(|n| n.starts_with("MIMI_MENU_TARGET_")))
        .filter_map(|l| Some((attr(l, "value")?.parse().ok()?, attr(l, "kinds")?)))
        .collect();
    assert_eq!(targets.len(), 5);
    // The properties that have a menu built as it opens say which.
    let built: Vec<_> = enums()
        .filter_map(|l| Some((attr(l, "name")?, attr(l, "target")?)))
        .filter(|(name, _)| name.starts_with("MIMI_BOOL_PROPERTY_"))
        .collect();
    let pair = |property: &str, target: &str| (property.to_string(), target.to_string());
    assert_eq!(
        built,
        [
            pair("MIMI_BOOL_PROPERTY_BUILDS_CONTEXT_MENU", "MIMI_MENU_TARGET_CONTEXT_MENU"),
            pair("MIMI_BOOL_PROPERTY_BUILDS_BUTTON_MENU", "MIMI_MENU_TARGET_BUTTON_MENU"),
        ]
    );
    let instance = Instance::attach(app.ui());
    let item = [menu_item(MIMI_MENU_ITEM_KIND_ITEM, 1, c"One")];
    let mut wrong = Vec::new();
    for (name, kind) in &kinds {
        let node = make(&instance, *kind, c"", c"node");
        for (target, takes) in &targets {
            let listed = takes == "all" || takes.split(',').any(|k| k == name);
            let set = unsafe { mimiSetMenu(node, *target, 1, item.as_ptr()) } == MIMI_SUCCESS;
            if set != listed {
                wrong.push(format!("{name}, target {target}: set {set}, listed {listed}"));
            }
        }
        assert_eq!(mimiDestroyNode(node), MIMI_SUCCESS);
    }
    messages();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A node shows the registry's default for each bool property it takes,
/// where the platform reads one back: a binding skips a set equal to the
/// default, so a platform that starts otherwise needs `platform` there.
/// AppKit's stepper wraps unless told, and `WRAP_AROUND` said `MIMI_FALSE`
/// (mitsuamia, 2026-12-13).
#[mitsuami_test::test]
async fn new_nodes_show_the_registrys_bool_defaults(app: TestApp) {
    let registry = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/registry/mimi.xml")).unwrap();
    let attr = |line: &str, name: &str| {
        let start = line.find(&format!(" {name}=\""))? + name.len() + 3;
        Some(line[start..start + line[start..].find('"')?].to_string())
    };
    let enums = || registry.lines().filter(|l| l.trim_start().starts_with("<enum value="));
    // Kinds `mimiCreateNode` makes alone, by name.
    let kinds: HashMap<String, MimiNodeKind> = enums()
        .filter(|l| attr(l, "create").as_deref() == Some("mimiCreateNode"))
        .filter_map(|l| Some((attr(l, "name")?, attr(l, "value")?.parse().ok()?)))
        .collect();
    // Each bool property's default for each kind that takes it.
    let mut expected: Vec<(String, String, bool)> = Vec::new();
    for line in enums().filter(|l| attr(l, "name").is_some_and(|n| n.starts_with("MIMI_BOOL_PROPERTY_"))) {
        let (name, default) = (attr(line, "name").unwrap(), attr(line, "default").unwrap_or_default());
        let per_kind = attr(line, "defaults").unwrap_or_default();
        for kind in attr(line, "kinds").unwrap_or_default().split(',').filter(|k| kinds.contains_key(*k)) {
            let own = per_kind.split(' ').find_map(|d| d.strip_prefix(kind)?.strip_prefix('='));
            match own.unwrap_or(&default) {
                "MIMI_TRUE" => expected.push((name.clone(), kind.to_string(), true)),
                "MIMI_FALSE" => expected.push((name.clone(), kind.to_string(), false)),
                _ => {}
            }
        }
    }
    let values: HashMap<String, i64> =
        enums().filter_map(|l| Some((attr(l, "name")?, attr(l, "value")?.parse().ok()?))).collect();

    let instance = Instance::attach(app.ui());
    let column = make(&instance, MIMI_NODE_KIND_CONTAINER, c"", c"column");
    let mut made: HashMap<String, MimiNode> = HashMap::new();
    for kind in expected.iter().map(|(_, k, _)| k) {
        if made.contains_key(kind) {
            continue;
        }
        let node = make(&instance, kinds[kind], c"", c"node");
        // Kinds that go elsewhere (a sidebar in a window) are left out.
        if append(column, &[node]) != MIMI_SUCCESS {
            assert_eq!(mimiDestroyNode(node), MIMI_SUCCESS);
            continue;
        }
        made.insert(kind.clone(), node);
    }
    app.mount(move || Adopt(column));
    app.settle().await;
    let mut wrong = Vec::new();
    for (property, kind, on) in &expected {
        // Some turn on what isn't a prop (a menu built as it opens).
        let Some(want) = mitsuami_ffi::facts::bool_property(values[property], *on) else { continue };
        let Some(node) = made.get(kind) else { continue };
        let Some(state) = app.ui().core().native_state(node.id()) else { continue };
        let shown = state.props.iter().find(|p| std::mem::discriminant(*p) == std::mem::discriminant(&want));
        if let Some(shown) = shown
            && *shown != want
        {
            wrong.push(format!("{kind} shows {shown:?}, but {property} says {on}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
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
        flags: 0,
        kind: MIMI_NODE_KIND_TEXT,
        parent: MimiNode::NULL,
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
    // The id names what was found, and stays when the words change.
    assert_eq!(
        last_message(),
        "mimiCreateInstance: applicationInfo.name isn't UTF-8 [MIMI-CreateInstance-applicationInfo-name-utf8]"
    );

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
    let names = [c"MIMI_ROP_nothing".as_ptr()];
    (info.enabledExtensionCount, info.enabledExtensionNames) = (1, names.as_ptr());
    assert_eq!(unsafe { mimiCreateInstance(&info, &mut instance) }, MIMI_ERROR_EXTENSION_NOT_PRESENT);
    let mut info = create_info(&messenger);
    info.flags = 0x100;
    assert_eq!(unsafe { mimiCreateInstance(&info, &mut instance) }, MIMI_ERROR_VALIDATION_FAILURE);
    let mut info = create_info(&messenger);
    info.pfnEventCallback = None;
    assert_eq!(unsafe { mimiCreateInstance(&info, &mut instance) }, MIMI_ERROR_VALIDATION_FAILURE);
    assert!(last_message().contains("pfnEventCallback is NULL"));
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

    // Whether a node is still there is asked quietly: no message either
    // way, NULL and other threads answering no.
    messages();
    assert_eq!(mimiIsNodeValid(form), MIMI_TRUE);
    assert_eq!(mimiIsNodeValid(MimiNode::NULL), MIMI_FALSE);
    assert_eq!(mimiIsNodeValid(MimiNode(u64::MAX)), MIMI_FALSE);
    let handle = form.0;
    assert_eq!(std::thread::spawn(move || mimiIsNodeValid(MimiNode(handle))).join().unwrap(), MIMI_FALSE);
    let said = messages();
    assert!(said.is_empty(), "{said:?}");

    // Destroying the form destroys what's in it: each says so after the
    // call, carrying its data and its instance, and is never named again.
    // It's gone at once, before its NODE_DESTROYED.
    assert_eq!(mimiDestroyNode(form), MIMI_SUCCESS);
    messages();
    assert_eq!(mimiIsNodeValid(form), MIMI_FALSE);
    let said = messages();
    assert!(said.is_empty(), "{said:?}");
    app.settle().await;
    let mut gone = heard();
    gone.sort();
    assert_eq!(gone, ["destroyed bare", "destroyed clone", "destroyed form", "destroyed title", "destroyed url"]);
    assert_eq!(DESTROYED_IN.with(std::cell::Cell::get), instance.0);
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
async fn a_node_destroyed_sends_nothing_but_its_node_destroyed(app: TestApp) {
    let instance = Instance::attach(app.ui());
    let column = make(&instance, MIMI_NODE_KIND_CONTAINER, c"", c"column");
    let first = make(&instance, MIMI_NODE_KIND_TEXT, c"First", c"first");
    let second = make(&instance, MIMI_NODE_KIND_TEXT, c"Second", c"second");
    let both = [first, second];
    assert_eq!(unsafe { mimiAppendChildren(column, 2, both.as_ptr()) }, MIMI_SUCCESS);
    app.mount(move || Adopt(column));
    app.settle().await;
    for node in both {
        assert_eq!(mimiSetBoolProperty(node, MIMI_BOOL_PROPERTY_REPORTS_SIZE, MIMI_TRUE), MIMI_SUCCESS);
    }
    heard();
    // Both get new sizes in one turn, and the first's report destroys the
    // second: its own size, queued that turn, isn't reported. Once
    // destroyed, its NODE_DESTROYED is all that names it.
    DESTROY_ON_RESIZE.with(|d| d.set(Some((first, second))));
    let mut wide = layout(MIMI_LAYOUT_WIDTH_BIT);
    wide.width = points(222.0);
    for node in both {
        assert_eq!(unsafe { mimiSetLayout(node, &wide) }, MIMI_SUCCESS);
    }
    app.settle().await;
    let events = heard();
    assert!(events.iter().any(|e| e.starts_with("resized first 222")), "{events:?}");
    assert!(events.contains(&"destroyed second".to_string()), "{events:?}");
    assert!(!events.iter().any(|e| e.starts_with("resized second")), "{events:?}");
}

#[mitsuami_test::test]
async fn graphemes_are_counted_for_c(_app: TestApp) {
    // An accent combined, a flag of two letters, a family of four joined:
    // one character each, as mimiSelectText counts them.
    let name = "cafe\u{301} \u{1F1E7}\u{1F1F7} \u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}.txt";
    let count = |bytes: usize| {
        let mut n = 0;
        let result = unsafe { mimiCountGraphemes(name.as_ptr().cast(), bytes as u32, &mut n) };
        (result, n)
    };
    let stem = name.rfind('.').unwrap();
    assert_eq!(count(stem), (MIMI_SUCCESS, 8));
    assert_eq!(count(name.len()), (MIMI_SUCCESS, 12));
    assert_eq!(count(0), (MIMI_SUCCESS, 0));
    // Not between characters: refused.
    assert_eq!(count(name.find('\u{1F1E7}').unwrap() + 1).0, MIMI_ERROR_VALIDATION_FAILURE);
    // Key codes are named as in Rust, the W3C's names.
    let mut name = [0 as c_char; MIMI_MAX_KEY_CODE_STRING_SIZE];
    assert_eq!(unsafe { mimiKeyCodeToString(MIMI_KEY_CODE_KEY_W, name.as_mut_ptr()) }, MIMI_SUCCESS);
    assert_eq!(unsafe { c_text(name.as_ptr()) }, "KeyW");
    assert_eq!(unsafe { mimiKeyCodeToString(MIMI_KEY_CODE_ARROW_LEFT, name.as_mut_ptr()) }, MIMI_SUCCESS);
    assert_eq!(unsafe { c_text(name.as_ptr()) }, "ArrowLeft");
    assert_eq!(unsafe { mimiKeyCodeToString(99_999, name.as_mut_ptr()) }, MIMI_SUCCESS);
    assert_eq!(unsafe { c_text(name.as_ptr()) }, "Unidentified");
    // Any thread, no instance needed.
    let elsewhere = std::thread::spawn(|| {
        let mut n = 0;
        unsafe { mimiCountGraphemes(c"abc".as_ptr(), 3, &mut n) };
        n
    });
    assert_eq!(elsewhere.join().unwrap(), 3);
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
    assert!(last_message().contains("mimiAppendChildren takes a Container"));

    // Made in place: last in its parent, as appended. Where it can't go,
    // nothing is made.
    let mut info = MimiNodeCreateInfo {
        r#type: MIMI_TYPE_NODE_CREATE_INFO,
        next: std::ptr::null(),
        flags: 0,
        kind: MIMI_NODE_KIND_TEXT,
        parent: column,
        userData: c"made in place".as_ptr() as *mut c_void,
        text: c"in place".as_ptr(),
    };
    let mut placed = MimiNode::NULL;
    assert_eq!(unsafe { mimiCreateNode(instance.0, &info, &mut placed) }, MIMI_SUCCESS);
    let mut parent = MimiNode::NULL;
    assert_eq!(unsafe { mimiGetParent(placed, &mut parent) }, MIMI_SUCCESS);
    assert_eq!(parent, column);
    app.settle().await;
    app.expect(by_text("in place")).to_be_visible().await;
    for (bad, why) in [(text, "holds no nodes"), (MimiNode(u64::MAX), "doesn't exist")] {
        info.parent = bad;
        let mut not_made = MimiNode::NULL;
        assert_eq!(unsafe { mimiCreateNode(instance.0, &info, &mut not_made) }, mimi_error_for(bad));
        assert!(last_message().contains(why), "{}", last_message());
        assert_eq!(not_made, MimiNode::NULL);
    }
    let scroll_info = MimiScrollViewCreateInfo {
        r#type: MIMI_TYPE_SCROLL_VIEW_CREATE_INFO,
        next: std::ptr::null(),
        flags: 0,
        axes: MIMI_SCROLL_AXES_VERTICAL,
        parent: column,
        userData: std::ptr::null_mut(),
        contentUserData: std::ptr::null_mut(),
    };
    let (mut scroll, mut content) = (MimiNode::NULL, MimiNode::NULL);
    assert_eq!(unsafe { mimiCreateScrollView(instance.0, &scroll_info, &mut scroll, &mut content) }, MIMI_SUCCESS);
    assert_eq!(unsafe { mimiGetParent(scroll, &mut parent) }, MIMI_SUCCESS);
    assert_eq!(parent, column);
    assert_eq!(mimiDestroyNode(scroll), MIMI_SUCCESS);
    assert_eq!(mimiDestroyNode(placed), MIMI_SUCCESS);
    app.settle().await;
    heard();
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
        flags: 0,
        axes: MIMI_SCROLL_AXES_VERTICAL,
        parent: MimiNode::NULL,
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
            flags: 0,
            kind,
            parent: MimiNode::NULL,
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
        flags: 0,
        kind: MIMI_NODE_KIND_SEPARATOR,
        parent: MimiNode::NULL,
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
        flags: 0,
        kind: MIMI_NODE_KIND_CONTAINER,
        parent: MimiNode::NULL,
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
    // A node starts as Rust's builder starts it, so every platform starts
    // it alike (the registry's defaults say the same).
    let starts = |kind, prop: Prop| {
        let node = make(&instance, kind, c"", c"starts");
        assert!(app.ui().props(node.id()).contains(&prop), "{kind}: {prop:?}");
        assert_eq!(mimiDestroyNode(node), MIMI_SUCCESS);
    };
    starts(MIMI_NODE_KIND_SPINNER, Prop::Running(true));
    starts(MIMI_NODE_KIND_TEXT_AREA, Prop::Lines(3));
    starts(MIMI_NODE_KIND_SLIDER, Prop::Range { min: 0.0, max: 100.0 });
    starts(MIMI_NODE_KIND_PROGRESS, Prop::Progress(None));
    // A reserved field takes 0: a later version's bits may mean what this
    // one can't do.
    let reserved = MimiNodeCreateInfo {
        r#type: MIMI_TYPE_NODE_CREATE_INFO,
        next: std::ptr::null(),
        flags: 1,
        kind: MIMI_NODE_KIND_TEXT,
        parent: MimiNode::NULL,
        userData: std::ptr::null_mut(),
        text: std::ptr::null(),
    };
    let mut none = MimiNode::NULL;
    assert_eq!(unsafe { mimiCreateNode(instance.0, &reserved, &mut none) }, MIMI_ERROR_VALIDATION_FAILURE);
    let message = last_message();
    assert!(message.contains("createInfo.flags is 0x1: it's reserved"), "{message}");
    let props = |node: MimiNode| app.ui().props(node.id());

    assert_eq!(mimiSetBoolProperty(text, MIMI_BOOL_PROPERTY_ITALIC, MIMI_TRUE), MIMI_SUCCESS);
    assert!(props(text).contains(&Prop::Italic(true)));
    // Any value but 0 is true, as in C's own tests: `flags & MASK` reads so.
    assert_eq!(mimiSetBoolProperty(text, MIMI_BOOL_PROPERTY_ITALIC, MIMI_FALSE), MIMI_SUCCESS);
    assert!(props(text).contains(&Prop::Italic(false)));
    assert_eq!(mimiSetBoolProperty(text, MIMI_BOOL_PROPERTY_ITALIC, 0x40), MIMI_SUCCESS);
    assert!(props(text).contains(&Prop::Italic(true)));
    assert_eq!(mimiSetBoolProperty(text, 0, MIMI_TRUE), MIMI_ERROR_VALIDATION_FAILURE);
    // A property goes only on the kinds the core says take it: a window's
    // state is a window's, and a text has nothing to check.
    assert_eq!(mimiSetBoolProperty(text, MIMI_BOOL_PROPERTY_FULL_SCREEN, MIMI_TRUE), MIMI_ERROR_VALIDATION_FAILURE);
    assert!(last_message().contains("is a Text, which doesn't take FullScreen [MIMI-SetBoolProperty-property-kind]"));
    assert_eq!(mimiSetBoolProperty(text, MIMI_BOOL_PROPERTY_CHECKED, MIMI_TRUE), MIMI_ERROR_VALIDATION_FAILURE);
    assert!(last_message().contains("doesn't take Checked"));
    // Tab titles too, which the library keeps for tab views.
    let titles = [c"One".as_ptr()];
    assert_eq!(
        unsafe { mimiSetStringsProperty(text, MIMI_STRINGS_PROPERTY_TAB_TITLES, 1, titles.as_ptr()) },
        MIMI_ERROR_VALIDATION_FAILURE
    );
    assert!(last_message().contains("doesn't take TabTitles"));
    assert!(!props(text).iter().any(|p| matches!(p, Prop::Checked(_))));
    let split = make(&instance, MIMI_NODE_KIND_SPLIT_BUTTON, c"Save", c"split");
    assert_eq!(
        mimiSetBoolProperty(split, MIMI_BOOL_PROPERTY_BUILDS_BUTTON_MENU, MIMI_TRUE),
        MIMI_ERROR_VALIDATION_FAILURE
    );
    assert!(last_message().contains("doesn't take MenuOnOpen"));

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
    // A grid's child goes where it says: from a line, across tracks.
    let cell = make(&instance, MIMI_NODE_KIND_TEXT, c"Cell", c"cell");
    let mut placed = layout(MIMI_LAYOUT_GRID_ROW_BIT | MIMI_LAYOUT_GRID_COLUMN_BIT);
    placed.gridRow = MimiGridPlacement { start: 2, span: 0 };
    placed.gridColumn = MimiGridPlacement { start: -1, span: 2 };
    assert_eq!(unsafe { mimiSetLayout(cell, &placed) }, MIMI_SUCCESS);
    let s = style(cell);
    assert_eq!((s.grid_row.start, s.grid_row.span), (Some(2), None));
    assert_eq!((s.grid_column.start, s.grid_column.span), (Some(-1), Some(2)));
    placed.gridRow.start = 70_000;
    assert_eq!(unsafe { mimiSetLayout(cell, &placed) }, MIMI_ERROR_VALIDATION_FAILURE);
    assert!(last_message().contains("layoutInfo.gridRow.start is 70000"));
    // Its aspect ratio, and where it sits across its cell.
    let mut shaped = layout(MIMI_LAYOUT_ASPECT_RATIO_BIT | MIMI_LAYOUT_JUSTIFY_SELF_BIT);
    (shaped.aspectRatio, shaped.justifySelf) = (1.5, MIMI_ALIGN_CENTER);
    assert_eq!(unsafe { mimiSetLayout(cell, &shaped) }, MIMI_SUCCESS);
    let s = style(cell);
    assert_eq!((s.aspect_ratio, s.justify_self), (Some(1.5), Some(mitsuami::core::Align::Center)));
    shaped.aspectRatio = -1.0;
    assert_eq!(unsafe { mimiSetLayout(cell, &shaped) }, MIMI_ERROR_VALIDATION_FAILURE);
}

/// A window's create info left zero but for its type is Rust's default
/// window: 480 wide and as tall as its content.
#[mitsuami_test::test]
async fn a_window_left_zero_is_rusts_default(app: TestApp) {
    let instance = Instance::attach(app.ui());
    let info = MimiWindowCreateInfo {
        r#type: MIMI_TYPE_WINDOW_CREATE_INFO,
        next: std::ptr::null(),
        flags: 0,
        userData: std::ptr::null_mut(),
        title: std::ptr::null(),
        size: MimiExtent2Df { width: 0.0, height: 0.0 },
        sizing: 0,
    };
    let mut window = MimiNode::NULL;
    assert_eq!(unsafe { mimiCreateWindow(instance.0, &info, &mut window) }, MIMI_SUCCESS, "{:?}", messages());
    let text = make(&instance, MIMI_NODE_KIND_TEXT, c"Hello", c"hello");
    assert_eq!(append(window, &[text]), MIMI_SUCCESS);
    app.settle().await;
    let size = app.ui().core().window_size(window.id()).expect("its size");
    assert_eq!(size.width, mitsuami::core::WindowSize::DEFAULT_WIDTH);
    // As tall as its one line of text, give or take the platform's padding.
    assert!(size.height > 0.0 && size.height < 200.0, "{size:?}");
    // A fixed window still needs its height.
    let fixed = MimiWindowCreateInfo { sizing: MIMI_WINDOW_SIZING_FIXED, ..info };
    assert_eq!(unsafe { mimiCreateWindow(instance.0, &fixed, &mut window) }, MIMI_ERROR_VALIDATION_FAILURE);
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
    assert!(last_message().contains("not a Window"));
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
    // Nor the toolkit, the one the app runs on: this build's, or of a
    // build with both, the one chosen as it starts, as `platform!` picks.
    let toolkit = std::thread::spawn(|| mimiGetToolkit()).join().unwrap();
    let built = mitsuami::platform! {
        macos => MIMI_TOOLKIT_APPKIT,
        winui => MIMI_TOOLKIT_WINUI,
        win32 => MIMI_TOOLKIT_WIN32,
        gtk => MIMI_TOOLKIT_GTK,
        kde => MIMI_TOOLKIT_QT,
    };
    assert_eq!(toolkit, built);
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
    let bad = [MimiShortcut { key: MIMI_KEY_UP, character: 0, modifiers: 0x80 }];
    assert_eq!(unsafe { mimiSetKeys(field, 1, bad.as_ptr()) }, MIMI_ERROR_VALIDATION_FAILURE);
    assert!(last_message().contains("keys[0].modifiers has unknown bits 0x80"));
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

/// Every event struct in `registry/mimi.xml`: its `type` value, and
/// whether its parent is `MimiEventDataNodeHeader`.
fn registry_events() -> Vec<(String, MimiStructureType, String)> {
    let xml = include_str!("../registry/mimi.xml");
    let value_of = |name: &str| -> MimiStructureType {
        let at = xml.find(&format!("name=\"{name}\" comment")).expect(name);
        let before = &xml[..at];
        let value = before.rsplit("value=\"").next().unwrap().split('"').next().unwrap();
        value.parse().expect("a number")
    };
    xml.split("<type category=\"struct\" name=\"")
        .skip(1)
        .filter_map(|s| {
            let head = s.split('>').next().unwrap();
            let parent = head.split("parentstruct=\"").nth(1)?.split('"').next().unwrap();
            let name = head.split('"').next().unwrap().to_string();
            let value = s.split("values=\"").nth(1)?.split('"').next().unwrap();
            Some((name, value_of(value), parent.to_string()))
        })
        .collect()
}

/// What a call with `node` as a parent fails with: a node that's gone is
/// an invalid handle, a live one that can't hold it a bad argument.
fn mimi_error_for(node: MimiNode) -> MimiResult {
    if node == MimiNode(u64::MAX) { MIMI_ERROR_HANDLE_INVALID } else { MIMI_ERROR_VALIDATION_FAILURE }
}

fn result_name(result: MimiResult) -> String {
    let mut buffer = [0 as c_char; MIMI_MAX_RESULT_STRING_SIZE];
    assert_eq!(unsafe { mimiResultToString(result, buffer.as_mut_ptr()) }, MIMI_SUCCESS);
    unsafe { c_text(buffer.as_ptr()) }
}

fn menu_item(kind: MimiMenuItemKind, id: u32, title: &'static CStr) -> MimiMenuItem {
    MimiMenuItem {
        r#type: MIMI_TYPE_MENU_ITEM,
        next: std::ptr::null(),
        kind,
        id,
        title: title.as_ptr(),
        check: 0,
        role: 0,
        shortcut: MimiShortcut::default(),
        disabled: MIMI_FALSE,
    }
}

fn window(instance: &Instance, title: &'static CStr) -> MimiNode {
    let info = MimiWindowCreateInfo {
        r#type: MIMI_TYPE_WINDOW_CREATE_INFO,
        next: std::ptr::null(),
        flags: 0,
        userData: title.as_ptr() as *mut c_void,
        title: title.as_ptr(),
        size: MimiExtent2Df { width: 320.0, height: 200.0 },
        sizing: MIMI_WINDOW_SIZING_FIXED,
    };
    let mut window = MimiNode::NULL;
    assert_eq!(unsafe { mimiCreateWindow(instance.0, &info, &mut window) }, MIMI_SUCCESS);
    window
}

fn alert_button(title: &'static CStr, destructive: MimiBool32) -> MimiAlertButton {
    MimiAlertButton { r#type: MIMI_TYPE_ALERT_BUTTON, next: std::ptr::null(), title: title.as_ptr(), destructive }
}

#[mitsuami_test::test]
async fn every_node_event_gives_its_node(_app: TestApp) {
    let events = registry_events();
    assert!(events.iter().filter(|e| e.2 == "MimiEventDataNodeHeader").count() >= 30, "{events:?}");
    let user = c"mine".as_ptr() as *mut c_void;
    for (name, ty, parent) in events {
        let about_a_node = parent == "MimiEventDataNodeHeader";
        // Each event starts as the header the registry gives it.
        let event =
            MimiEventDataNodeHeader { r#type: ty, next: std::ptr::null(), node: MimiNode(42), nodeUserData: user };
        let mut header = MimiEventDataNodeHeader {
            r#type: 0,
            next: std::ptr::null(),
            node: MimiNode(7),
            nodeUserData: std::ptr::null_mut(),
        };
        let base = &event as *const MimiEventDataNodeHeader as *const MimiEventDataBaseHeader;
        assert_eq!(unsafe { mimiGetEventNode(base, &mut header) }, MIMI_SUCCESS, "{name}");
        assert_eq!(header.r#type, ty, "{name}");
        if about_a_node {
            assert_eq!((header.node, header.nodeUserData), (MimiNode(42), user), "{name}");
        } else {
            assert_eq!((header.node, header.nodeUserData), (MimiNode::NULL, std::ptr::null_mut()), "{name}");
        }
    }
    // An extension's node events are 101 to 199 in its thousand, as the
    // core's are in its range: extension 3's, and the events around them.
    let extension = 1_000_000_000 + 2 * 1000;
    for (offset, about_a_node) in [(100, false), (101, true), (150, true), (199, true), (200, false), (1, false)] {
        let ty = extension + offset;
        let event =
            MimiEventDataNodeHeader { r#type: ty, next: std::ptr::null(), node: MimiNode(42), nodeUserData: user };
        let mut header = MimiEventDataNodeHeader {
            r#type: 0,
            next: std::ptr::null(),
            node: MimiNode(7),
            nodeUserData: std::ptr::null_mut(),
        };
        let base = &event as *const MimiEventDataNodeHeader as *const MimiEventDataBaseHeader;
        assert_eq!(unsafe { mimiGetEventNode(base, &mut header) }, MIMI_SUCCESS, "{ty}");
        let expected = if about_a_node { (MimiNode(42), user) } else { (MimiNode::NULL, std::ptr::null_mut()) };
        assert_eq!((header.r#type, header.node, header.nodeUserData), (ty, expected.0, expected.1), "{ty}");
    }
    let mut header = std::mem::MaybeUninit::<MimiEventDataNodeHeader>::uninit();
    assert_eq!(unsafe { mimiGetEventNode(std::ptr::null(), header.as_mut_ptr()) }, MIMI_ERROR_VALIDATION_FAILURE);
}

#[mitsuami_test::test]
async fn every_answer_gives_its_request(_app: TestApp) {
    let events = registry_events();
    assert!(events.iter().filter(|e| e.2 == "MimiEventDataRequestHeader").count() >= 4, "{events:?}");
    let user = c"mine".as_ptr() as *mut c_void;
    let check = |name: &str, ty: MimiStructureType, answers: bool| {
        let event = MimiEventDataRequestHeader {
            r#type: ty,
            next: std::ptr::null(),
            request: MimiRequest(42),
            userData: user,
            outcome: MIMI_REQUEST_OUTCOME_FAILED,
        };
        let mut header = MimiEventDataRequestHeader {
            r#type: 0,
            next: std::ptr::null(),
            request: MimiRequest(7),
            userData: std::ptr::null_mut(),
            outcome: 9,
        };
        let base = &event as *const MimiEventDataRequestHeader as *const MimiEventDataBaseHeader;
        assert_eq!(unsafe { mimiGetEventRequest(base, &mut header) }, MIMI_SUCCESS, "{name}");
        assert_eq!(header.r#type, ty, "{name}");
        if answers {
            assert_eq!((header.request, header.userData, header.outcome), (MimiRequest(42), user, 3), "{name}");
        } else {
            assert_eq!((header.request, header.userData), (MimiRequest(0), std::ptr::null_mut()), "{name}");
        }
    };
    for (name, ty, parent) in events {
        check(&name, ty, parent == "MimiEventDataRequestHeader");
    }
    // An extension's answers are 200 to 299 in its thousand, as the core's.
    let extension = 1_000_000_000 + 2 * 1000;
    for (offset, answers) in [(199, false), (200, true), (250, true), (299, true), (300, false)] {
        check("extension", extension + offset, answers);
    }
    let mut header = std::mem::MaybeUninit::<MimiEventDataRequestHeader>::uninit();
    assert_eq!(unsafe { mimiGetEventRequest(std::ptr::null(), header.as_mut_ptr()) }, MIMI_ERROR_VALIDATION_FAILURE);
}

#[mitsuami_test::test]
async fn a_node_taken_out_of_its_parent_lives_on(app: TestApp) {
    let instance = Instance::attach(app.ui());
    let column = make(&instance, MIMI_NODE_KIND_CONTAINER, c"", c"column");
    let other = make(&instance, MIMI_NODE_KIND_CONTAINER, c"", c"other");
    let text = make(&instance, MIMI_NODE_KIND_TEXT, c"Moved", c"text");
    assert_eq!(append(column, &[text, other]), MIMI_SUCCESS);
    app.mount(move || Adopt(column));
    app.settle().await;
    assert!(app.get_by_text("Moved").exists());

    // Out of the tree, and alive: put back somewhere else.
    assert_eq!(mimiDetachNode(text), MIMI_SUCCESS);
    app.settle().await;
    assert!(!app.get_by_text("Moved").exists());
    let mut parent = MimiNode(1);
    assert_eq!(unsafe { mimiGetParent(text, &mut parent) }, MIMI_SUCCESS);
    assert_eq!(parent, MimiNode::NULL);
    assert_eq!(mimiIsNodeValid(text), MIMI_TRUE);
    // Taking out a node in no tree does nothing.
    assert_eq!(mimiDetachNode(text), MIMI_SUCCESS);
    assert_eq!(append(other, &[text]), MIMI_SUCCESS);
    app.settle().await;
    assert!(app.get_by_text("Moved").exists());

    // A window isn't in a parent to leave.
    let window = window(&instance, c"Detached");
    assert_eq!(mimiDetachNode(window), MIMI_ERROR_VALIDATION_FAILURE);
    assert_eq!(mimiDetachNode(MimiNode(u64::MAX)), MIMI_ERROR_HANDLE_INVALID);
}

/// The toolkits an app allows: the one it runs on among them, settled as
/// the instance is made. Another OS's toolkit alone can run nowhere here.
#[mitsuami_test::test]
async fn an_app_runs_only_on_a_toolkit_it_allows(app: TestApp) {
    let _ = &app;
    let running = mitsuami::platform! {
        macos => MIMI_TOOLKIT_APPKIT_BIT,
        winui => MIMI_TOOLKIT_WINUI_BIT,
        win32 => MIMI_TOOLKIT_WIN32_BIT,
        gtk => MIMI_TOOLKIT_GTK_BIT,
        kde => MIMI_TOOLKIT_QT_BIT,
    };
    let elsewhere = mitsuami::platform! { macos => MIMI_TOOLKIT_GTK_BIT, _ => MIMI_TOOLKIT_APPKIT_BIT };
    let make = |allowed: MimiToolkitFlags| {
        let selection = MimiToolkitSelectionInfo {
            r#type: MIMI_TYPE_TOOLKIT_SELECTION_INFO,
            next: std::ptr::null(),
            allowedToolkits: allowed,
        };
        let mut messenger = messenger();
        messenger.next = (&selection as *const MimiToolkitSelectionInfo).cast();
        let info = create_info(&messenger);
        let mut instance = MimiInstance(0);
        let result = unsafe { mimiCreateInstance(&info, &mut instance) };
        if result == MIMI_SUCCESS {
            assert_eq!(mimiDestroyInstance(instance), MIMI_SUCCESS);
        }
        result
    };
    // None set is any; the one it runs on, alone or with others, is fine.
    assert_eq!(make(0), MIMI_SUCCESS);
    assert_eq!(make(running), MIMI_SUCCESS);
    assert_eq!(make(running | elsewhere), MIMI_SUCCESS);
    // Only another OS's: none of them can run.
    assert_eq!(make(elsewhere), MIMI_ERROR_FEATURE_UNSUPPORTED);
    let said = last_message();
    assert!(said.contains("[MIMI-CreateInstance-toolkit]"), "{said}");
    // A bit no toolkit has.
    assert_eq!(make(1 << 40), MIMI_ERROR_VALIDATION_FAILURE);
    let said = last_message();
    assert!(said.contains("[MIMI-CreateInstance-MimiToolkitSelectionInfo-allowedToolkits-bits]"), "{said}");
    // mimiGetToolkit still says the one it runs on.
    let toolkit = mimiGetToolkit();
    assert_ne!(toolkit, 0);
    messages();
}

/// A node's children, as the library has them.
fn children_of(node: MimiNode) -> Vec<MimiNode> {
    let mut count = 0;
    assert_eq!(unsafe { mimiEnumerateChildren(node, 0, &mut count, std::ptr::null_mut()) }, MIMI_SUCCESS);
    let mut children = vec![MimiNode::NULL; count as usize];
    assert_eq!(unsafe { mimiEnumerateChildren(node, count, &mut count, children.as_mut_ptr()) }, MIMI_SUCCESS);
    children
}

fn set_children(parent: MimiNode, children: &[MimiNode]) -> MimiResult {
    unsafe { mimiSetChildren(parent, children.len() as u32, children.as_ptr()) }
}

/// A parent's children given in one call, as Rust's `Ui::set_children`:
/// reordered, moved from elsewhere, and those left out kept in no tree.
#[mitsuami_test::test]
async fn a_parents_children_are_set_in_one_call(app: TestApp) {
    let instance = Instance::attach(app.ui());
    let column = make(&instance, MIMI_NODE_KIND_CONTAINER, c"", c"column");
    let other = make(&instance, MIMI_NODE_KIND_CONTAINER, c"", c"other");
    let [a, b, c] = [c"A", c"B", c"C"].map(|t| make(&instance, MIMI_NODE_KIND_TEXT, t, c"text"));
    let moved = make(&instance, MIMI_NODE_KIND_TEXT, c"Moved", c"moved");
    assert_eq!(append(column, &[a, b, c]), MIMI_SUCCESS);
    assert_eq!(append(other, &[moved]), MIMI_SUCCESS);
    app.mount(move || Adopt(column));
    app.settle().await;

    // Reordered, one moved in from elsewhere, one left out.
    assert_eq!(set_children(column, &[c, moved, a]), MIMI_SUCCESS);
    assert_eq!(children_of(column), [c, moved, a]);
    assert_eq!(children_of(other), []);
    let mut parent = MimiNode(1);
    assert_eq!(unsafe { mimiGetParent(b, &mut parent) }, MIMI_SUCCESS);
    assert_eq!(parent, MimiNode::NULL);
    assert_eq!(mimiIsNodeValid(b), MIMI_TRUE, "left out, not destroyed");
    app.settle().await;
    assert!(app.get_by_text("Moved").exists());
    assert!(!app.get_by_text("B").exists());

    // Refused, and nothing changes: one twice, a window, a node inside
    // itself, a node gone.
    let window = window(&instance, c"Set");
    for (children, id) in [
        (vec![a, a], "MIMI-SetChildren-children-twice"),
        (vec![a, window], "MIMI-SetChildren-window"),
        (vec![a, column], "MIMI-SetChildren-inside-itself"),
    ] {
        assert_eq!(set_children(column, &children), MIMI_ERROR_VALIDATION_FAILURE, "{id}");
        let said = last_message();
        assert!(said.contains(id), "{id}: {said}");
        assert_eq!(children_of(column), [c, moved, a], "{id}");
    }
    assert_eq!(set_children(column, &[a, MimiNode(u64::MAX)]), MIMI_ERROR_HANDLE_INVALID);
    assert_eq!(children_of(column), [c, moved, a]);

    // Each among the nodes of its sort: a window's toolbar items after its
    // content, whatever order they're given in.
    let item = make(&instance, MIMI_NODE_KIND_TOOLBAR_ITEM, c"", c"item");
    let content = make(&instance, MIMI_NODE_KIND_CONTAINER, c"", c"content");
    assert_eq!(set_children(window, &[item, content]), MIMI_SUCCESS);
    assert_eq!(children_of(window), [content, item]);

    // Emptied with none, which a NULL array may say.
    assert_eq!(unsafe { mimiSetChildren(column, 0, std::ptr::null()) }, MIMI_SUCCESS);
    assert_eq!(children_of(column), []);
    app.settle().await;
    assert!(!app.get_by_text("A").exists());
    for node in [a, b, c, moved] {
        assert_eq!(mimiIsNodeValid(node), MIMI_TRUE);
    }
    // Only a parent that holds nodes.
    assert_eq!(set_children(a, &[b]), MIMI_ERROR_VALIDATION_FAILURE);
    messages();
}

#[mitsuami_test::test]
async fn a_nodes_user_data_can_be_given_after_it_is_made(app: TestApp) {
    let instance = Instance::attach(app.ui());
    let column = make(&instance, MIMI_NODE_KIND_CONTAINER, c"", c"column");
    let button = make(&instance, MIMI_NODE_KIND_BUTTON, c"Go", c"made");
    assert_eq!(append(column, &[button]), MIMI_SUCCESS);
    app.mount(move || Adopt(column));
    // What its events carry from then on.
    assert_eq!(mimiSetNodeUserData(button, c"given".as_ptr() as *mut c_void), MIMI_SUCCESS);
    heard();
    app.get_by_role(Role::Button, "Go").click().await;
    assert_eq!(heard(), ["click given"]);
    // NULL takes it away.
    assert_eq!(mimiSetNodeUserData(button, std::ptr::null_mut()), MIMI_SUCCESS);
    app.get_by_role(Role::Button, "Go").click().await;
    assert_eq!(heard(), ["click -"]);
    // Still watched: its end is heard, once.
    assert_eq!(mimiDestroyNode(button), MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(heard().iter().filter(|e| e.starts_with("destroyed")).count(), 1);
    assert_eq!(mimiSetNodeUserData(MimiNode(u64::MAX), std::ptr::null_mut()), MIMI_ERROR_HANDLE_INVALID);
}

#[mitsuami_test::test]
async fn messages_name_what_was_found_and_which_node(app: TestApp) {
    let instance = Instance::attach(app.ui());
    let column = make(&instance, MIMI_NODE_KIND_CONTAINER, c"", c"column");
    let save = make(&instance, MIMI_NODE_KIND_TEXT, c"Save", c"save");
    assert_eq!(unsafe { mimiSetNodeDebugName(save, c"save label".as_ptr()) }, MIMI_SUCCESS);
    // A message about a node says which, by its name.
    assert_eq!(append(save, &[column]), MIMI_ERROR_VALIDATION_FAILURE);
    assert_eq!(
        last_message(),
        format!(
            "mimiAppendChildren: parent is a Text: mimiAppendChildren takes a Container, Group, Split, Tabs, Popover, \
             ToolbarItem, Window, ScrollView or Fragment [MIMI-AppendChildren-parent-kind] (node {} \"save label\")",
            save.0
        )
    );
    // A node knows its instance.
    let mut owner = MimiInstance(0);
    assert_eq!(unsafe { mimiGetNodeInstance(save, &mut owner) }, MIMI_SUCCESS);
    assert_eq!(owner, instance.0);
    assert_eq!(unsafe { mimiGetNodeInstance(MimiNode(u64::MAX), &mut owner) }, MIMI_ERROR_HANDLE_INVALID);
    messages();
    // Without a name, only the handle; NULL takes the name away.
    assert_eq!(unsafe { mimiSetNodeDebugName(save, std::ptr::null()) }, MIMI_SUCCESS);
    assert_eq!(mimiSetNumberProperty(save, MIMI_NUMBER_PROPERTY_VALUE, f64::NAN), MIMI_ERROR_VALIDATION_FAILURE);
    assert!(last_message().ends_with(&format!("[MIMI-SetNumberProperty-value-finite] (node {})", save.0)));
    assert_eq!(unsafe { mimiSetNodeDebugName(MimiNode(u64::MAX), c"x".as_ptr()) }, MIMI_ERROR_HANDLE_INVALID);
    assert!(last_message().contains("[MIMI-SetNodeDebugName-node-destroyed]"));

    // Warnings, for what's allowed and probably a mistake: a node
    // destroyed without ever being in a window,
    assert_eq!(mimiDestroyNode(save), MIMI_SUCCESS);
    assert_eq!(
        warnings(),
        [format!(
            "mimiDestroyNode: the node is destroyed without ever having been in a window: was it meant to be shown? \
             [MIMI-DestroyNode-never-in-window] (node {})",
            save.0
        )]
    );
    // a button no assistive technology can name, once the turn is over,
    let window = window(&instance, c"Main");
    let mut info = MimiNodeCreateInfo {
        r#type: MIMI_TYPE_NODE_CREATE_INFO,
        next: std::ptr::null(),
        flags: 0,
        kind: MIMI_NODE_KIND_BUTTON,
        parent: column,
        userData: std::ptr::null_mut(),
        text: std::ptr::null(),
    };
    let mut nameless = MimiNode::NULL;
    assert_eq!(unsafe { mimiCreateNode(instance.0, &info, &mut nameless) }, MIMI_SUCCESS);
    info.text = c"Named".as_ptr();
    let mut named = MimiNode::NULL;
    assert_eq!(unsafe { mimiCreateNode(instance.0, &info, &mut named) }, MIMI_SUCCESS);
    // (an icon without one is decorative, as Rust's is),
    let icon_info = MimiNodeCreateInfo { kind: MIMI_NODE_KIND_ICON, text: std::ptr::null(), ..info };
    let mut decorative = MimiNode::NULL;
    assert_eq!(unsafe { mimiCreateNode(instance.0, &icon_info, &mut decorative) }, MIMI_SUCCESS);
    assert_eq!(append(window, &[column]), MIMI_SUCCESS);
    assert!(warnings().is_empty());
    app.settle().await;
    let found = warnings();
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].ends_with(&format!("[MIMI-accessibility-unnamed] (node {})", nameless.0)), "{found:?}");
    // and a node left out of every window when the run ends. Destroyed
    // after being shown, a node says nothing.
    assert_eq!(mimiDestroyNode(named), MIMI_SUCCESS);
    let forgotten = make(&instance, MIMI_NODE_KIND_TEXT, c"x", c"forgotten");
    assert!(warnings().is_empty());
    assert_eq!(host::detach(instance.0), MIMI_SUCCESS);
    let found = warnings();
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains(&format!("[MIMI-RunInstance-nodes-left-out] (node {})", forgotten.0)), "{found:?}");
    heard();
}

#[mitsuami_test::test]
async fn verbose_traces_every_call_and_event(app: TestApp) {
    let instance = Instance::attach_hearing(
        app.ui(),
        MIMI_DEBUG_MESSAGE_SEVERITY_VERBOSE_BIT | MIMI_DEBUG_MESSAGE_SEVERITY_ERROR_BIT,
    );
    let text = make(&instance, MIMI_NODE_KIND_TEXT, c"Hi", c"text");
    messages();
    assert_eq!(set_text(text, MIMI_TEXT_PROPERTY_TEXT, c"Hello"), MIMI_SUCCESS);
    assert_eq!(set_text(MimiNode(u64::MAX), MIMI_TEXT_PROPERTY_TEXT, c"x"), MIMI_ERROR_HANDLE_INVALID);
    let all = messages();
    assert_eq!(all.len(), 3, "{all:?}");
    assert_eq!(
        all[0],
        format!(
            "mimiSetTextProperty: mimiSetTextProperty(node {0}) -> MIMI_SUCCESS [MIMI-SetTextProperty-call] (node {0})",
            text.0
        )
    );
    // A call that fails is traced, and its error said.
    assert!(all[1].contains("-> MIMI_ERROR_HANDLE_INVALID [MIMI-SetTextProperty-call]"), "{all:?}");
    assert!(all[2].contains("[MIMI-SetTextProperty-node-destroyed]"), "{all:?}");
    // Events, as they're delivered.
    let column = make(&instance, MIMI_NODE_KIND_CONTAINER, c"", c"column");
    let button = make(&instance, MIMI_NODE_KIND_BUTTON, c"Go", c"go");
    assert_eq!(append(column, &[button]), MIMI_SUCCESS);
    app.mount(move || Adopt(column));
    messages();
    app.get_by_role(Role::Button, "Go").click().await;
    let events: Vec<String> = messages().into_iter().filter(|m| m.contains("[MIMI-pfnEventCallback-event]")).collect();
    assert!(
        events.contains(&format!(
            "pfnEventCallback: MIMI_TYPE_EVENT_DATA_CLICKED for node {0} [MIMI-pfnEventCallback-event] (node {0})",
            button.0
        )),
        "{events:?}"
    );
    heard();
    // Every structure type has a name.
    for (name, ty, _) in registry_events() {
        assert_eq!(structure_type_name(ty), Some(name_to_type(&name).as_str()), "{name}");
    }
}

/// `MimiEventDataClicked` as its type's name: `MIMI_TYPE_EVENT_DATA_CLICKED`.
fn name_to_type(name: &str) -> String {
    let mut out = String::from("MIMI_TYPE");
    let rest = name.strip_prefix("Mimi").unwrap();
    let mut prev_lower = false;
    for (i, c) in rest.char_indices() {
        let next_lower = rest[i + c.len_utf8()..].chars().next().is_some_and(|n| n.is_lowercase());
        if c.is_uppercase() && (i == 0 || prev_lower || next_lower) {
            out.push('_');
        }
        out.push(c.to_ascii_uppercase());
        prev_lower = c.is_lowercase() || c.is_ascii_digit();
    }
    out
}

fn sidebar_item(title: &'static CStr, menu: &[MimiMenuItem]) -> MimiSidebarItem {
    MimiSidebarItem {
        r#type: MIMI_TYPE_SIDEBAR_ITEM,
        next: std::ptr::null(),
        title: title.as_ptr(),
        icon: std::ptr::null(),
        subtitle: std::ptr::null(),
        menuItemCount: menu.len() as u32,
        menuItems: menu.as_ptr(),
    }
}

fn sidebar_section(title: Option<&'static CStr>, items: &[MimiSidebarItem]) -> MimiSidebarSection {
    MimiSidebarSection {
        r#type: MIMI_TYPE_SIDEBAR_SECTION,
        next: std::ptr::null(),
        title: title.map_or(std::ptr::null(), CStr::as_ptr),
        itemCount: items.len() as u32,
        items: items.as_ptr(),
    }
}

#[mitsuami_test::test]
async fn a_sidebar_shows_its_sections_and_reports_choices(app: TestApp) {
    let instance = Instance::attach(app.ui());
    // Wide enough that no platform folds the sidebar away (Kirigami does
    // in narrow windows).
    let info = MimiWindowCreateInfo {
        r#type: MIMI_TYPE_WINDOW_CREATE_INFO,
        next: std::ptr::null(),
        flags: 0,
        userData: c"Settings".as_ptr() as *mut c_void,
        title: c"Settings".as_ptr(),
        size: MimiExtent2Df { width: 900.0, height: 500.0 },
        sizing: MIMI_WINDOW_SIZING_FIXED,
    };
    let mut window = MimiNode::NULL;
    assert_eq!(unsafe { mimiCreateWindow(instance.0, &info, &mut window) }, MIMI_SUCCESS);
    let content = make(&instance, MIMI_NODE_KIND_CONTAINER, c"", c"content");
    let sidebar = make(&instance, MIMI_NODE_KIND_SIDEBAR, c"", c"sidebar");
    assert_eq!(append(window, &[content, sidebar]), MIMI_SUCCESS);
    let forget = [menu_item(MIMI_MENU_ITEM_KIND_ITEM, 9, c"Forget")];
    let devices = [sidebar_item(c"Wi-Fi", &forget), sidebar_item(c"Bluetooth", &[])];
    let general = [MimiSidebarItem { subtitle: c"Everything else".as_ptr(), ..sidebar_item(c"General", &[]) }];
    let sections = [sidebar_section(Some(c"Devices"), &devices), sidebar_section(None, &general)];
    assert_eq!(unsafe { mimiSetSidebarSections(sidebar, 2, sections.as_ptr()) }, MIMI_SUCCESS);
    app.settle().await;
    heard();

    // The sidebar's own context menu, its ids apart from its items'.
    let own = [menu_item(MIMI_MENU_ITEM_KIND_ITEM, 9, c"Add Device…")];
    assert_eq!(unsafe { mimiSetMenu(sidebar, MIMI_MENU_TARGET_CONTEXT_MENU, 1, own.as_ptr()) }, MIMI_SUCCESS);
    app.settle().await;
    heard();

    // Choices count items across sections; an item's menu says it's an
    // item's.
    app.get_by_role(Role::ListItem, "General").select().await;
    app.get_by_role(Role::ListItem, "Bluetooth").double_click().await;
    app.get_by_role(Role::ListItem, "Wi-Fi").choose_menu_item(&["Forget"]).await;
    let heard_now = heard();
    assert!(heard_now.contains(&"chose sidebar 2".to_string()), "{heard_now:?}");
    assert!(heard_now.contains(&"activated sidebar 1".to_string()), "{heard_now:?}");
    let item = format!("menu sidebar {MIMI_MENU_TARGET_SIDEBAR_ITEM} item 9");
    let own_menu = format!("menu sidebar {MIMI_MENU_TARGET_CONTEXT_MENU} item 9");
    assert!(heard_now.contains(&item), "{heard_now:?}");
    assert!(!heard_now.contains(&own_menu), "{heard_now:?}");
    // Kirigami's sidebar, a page, shows no context menu of its own; the
    // others' come as the sidebar's context menu.
    match app.ui().core().perform(sidebar.id(), &mitsuami::core::A11yAction::ContextMenuItem(9)) {
        Err(mitsuami::core::ActionError::Unsupported) if app.backend_name() == "kirigami" => {}
        result => {
            assert_eq!(result, Ok(()));
            app.settle().await;
            assert_eq!(heard(), [own_menu]);
        }
    }
    // Items' menus come with the sections.
    let refused = unsafe { mimiSetMenu(sidebar, MIMI_MENU_TARGET_SIDEBAR_ITEM, 1, own.as_ptr()) };
    assert_eq!(refused, MIMI_ERROR_VALIDATION_FAILURE);
    assert!(last_message().contains("[MIMI-SetMenu-menu-own-call]"), "{}", last_message());

    // Fewer items than the one chosen: none is chosen.
    assert_eq!(mimiSetIndexProperty(sidebar, MIMI_INDEX_PROPERTY_SELECTED, 2), MIMI_SUCCESS);
    assert_eq!(unsafe { mimiSetSidebarSections(sidebar, 1, sections.as_ptr()) }, MIMI_SUCCESS);
    assert!(app.ui().props(sidebar.id()).contains(&Prop::SelectedIndex(None)));
    // Only sidebars have sections, and every item is typed.
    assert_eq!(unsafe { mimiSetSidebarSections(content, 1, sections.as_ptr()) }, MIMI_ERROR_VALIDATION_FAILURE);
    assert!(last_message().contains("[MIMI-SetSidebarSections-sidebar-kind]"));
    let untyped = [MimiSidebarItem { r#type: 0, ..devices[1] }];
    let bad = [sidebar_section(None, &untyped)];
    assert_eq!(unsafe { mimiSetSidebarSections(sidebar, 1, bad.as_ptr()) }, MIMI_ERROR_VALIDATION_FAILURE);
    assert!(last_message().contains("[MIMI-SetSidebarSections-sections-items-type]"));
}

#[mitsuami_test::test]
async fn images_take_pixels_files_and_vector_icons(app: TestApp) {
    use mitsuami::core::ImageSource;
    let instance = Instance::attach(app.ui());
    let image = make(&instance, MIMI_NODE_KIND_IMAGE, c"", c"image");
    let image_of = |node: MimiNode| {
        app.ui().props(node.id()).into_iter().find_map(|p| match p {
            Prop::Image(source) => Some(source),
            _ => None,
        })
    };

    // A 2×2 corner of a 3-pixel-wide image: rows 12 bytes apart.
    let mut data = Vec::new();
    for y in 0..2u8 {
        for x in 0..3u8 {
            data.extend_from_slice(&[x, y, 7, 255]);
        }
    }
    let mut pixels = MimiImagePixels {
        r#type: MIMI_TYPE_IMAGE_PIXELS,
        next: std::ptr::null(),
        width: 2,
        height: 2,
        rowPitch: 12,
        scale: 2.0,
        data: data.as_ptr(),
    };
    assert_eq!(unsafe { mimiSetImagePixels(image, &pixels) }, MIMI_SUCCESS);
    let Some(ImageSource::Pixels(shown)) = image_of(image) else { panic!("pixels") };
    assert_eq!((shown.width(), shown.height(), shown.scale_factor()), (2, 2, 2.0));
    assert_eq!(shown.rgba(), [0, 0, 7, 255, 1, 0, 7, 255, 0, 1, 7, 255, 1, 1, 7, 255]);
    // Copied: the app's buffer can go.
    drop(data);

    // Rows shorter than a row, no pixels, a bad scale, no data: refused.
    let keep = [0u8; 16];
    pixels.data = keep.as_ptr();
    for (change, id) in [
        ((2, 2, 4, 1.0), "MIMI-SetImagePixels-pixels-rowPitch-range"),
        ((0, 2, 0, 1.0), "MIMI-SetImagePixels-pixels-empty"),
        ((2, 2, 0, -1.0), "MIMI-SetImagePixels-pixels-scale-range"),
        // So small its size in points is past any layout.
        ((2, 2, 0, 1e-38), "MIMI-SetImagePixels-pixels-scale-range"),
    ] {
        (pixels.width, pixels.height, pixels.rowPitch, pixels.scale) = change;
        assert_eq!(unsafe { mimiSetImagePixels(image, &pixels) }, MIMI_ERROR_VALIDATION_FAILURE);
        assert!(last_message().contains(id), "{id}");
    }

    // A file, read by the platform.
    assert_eq!(set_text(image, MIMI_TEXT_PROPERTY_IMAGE_FILE, c"/tmp/photo.png"), MIMI_SUCCESS);
    assert_eq!(image_of(image), Some(ImageSource::File("/tmp/photo.png".into())));
    assert_eq!(set_text(image, MIMI_TEXT_PROPERTY_IMAGE_FILE, c""), MIMI_ERROR_VALIDATION_FAILURE);
    // A file icon's file is a path too: none is refused.
    let file_icon = make(&instance, MIMI_NODE_KIND_FILE_ICON, c"", c"file icon");
    assert_eq!(set_text(file_icon, MIMI_TEXT_PROPERTY_FILE, c"/tmp"), MIMI_SUCCESS);
    assert_eq!(set_text(file_icon, MIMI_TEXT_PROPERTY_FILE, c""), MIMI_ERROR_VALIDATION_FAILURE);
    assert!(last_message().contains("[MIMI-SetTextProperty-value-empty]"));
    // Only an image shows one.
    let icon = make(&instance, MIMI_NODE_KIND_ICON, c"", c"icon");
    assert_eq!(set_text(icon, MIMI_TEXT_PROPERTY_IMAGE_FILE, c"/tmp/photo.png"), MIMI_ERROR_VALIDATION_FAILURE);

    // Vector icons: on a grid, fitted, or gone.
    let grid =
        MimiRect2Df { offset: MimiOffset2Df { x: 0.0, y: 0.0 }, extent: MimiExtent2Df { width: 24.0, height: 24.0 } };
    assert_eq!(unsafe { mimiSetVectorIcon(icon, c"M4 4h16v16H4z".as_ptr(), &grid) }, MIMI_SUCCESS);
    let set = app.ui().props(icon.id()).into_iter().find_map(|p| match p {
        Prop::VectorIcon(icon) => icon,
        _ => None,
    });
    assert_eq!(set.map(|i| i.view_box().size.width), Some(24.0));
    assert_eq!(unsafe { mimiSetVectorIcon(icon, std::ptr::null(), std::ptr::null()) }, MIMI_SUCCESS);
    assert!(app.ui().props(icon.id()).contains(&Prop::VectorIcon(None)));
    assert_eq!(
        unsafe { mimiSetVectorIcon(icon, c"M4 4 nonsense".as_ptr(), std::ptr::null()) },
        MIMI_ERROR_VALIDATION_FAILURE
    );
    assert!(last_message().contains("[MIMI-SetVectorIcon-pathData-syntax]"));
    // A number too large for any platform parses, as infinity: refused.
    assert_eq!(
        unsafe { mimiSetVectorIcon(icon, c"M0 0L1e999 0Z".as_ptr(), std::ptr::null()) },
        MIMI_ERROR_VALIDATION_FAILURE
    );
    // And an arc so large it would become hundreds of millions of curves,
    // or a number past an f32.
    for data in [c"M0 0 A1e50 1e50 0 1 0 1 0", c"M0 0L1e39 0Z", c"M0 0h-2000000", c"M0 0a5 5 0 112000000 5"] {
        assert_eq!(unsafe { mimiSetVectorIcon(icon, data.as_ptr(), std::ptr::null()) }, MIMI_ERROR_VALIDATION_FAILURE);
        assert!(last_message().contains("[MIMI-SetVectorIcon-pathData-syntax]"));
    }
    assert_eq!(
        unsafe { mimiSetVectorIcon(icon, c"M0 0A1e6 1e6 0 0 1 .5.5z".as_ptr(), std::ptr::null()) },
        MIMI_SUCCESS
    );
    // An arc's flags are a digit each, glued to what follows or not.
    for data in [c"M0 0a5 5 0 1110000 5z", c"M0 0a5 5 0 1 1 5 5 5 5 0 0110 0z"] {
        assert_eq!(unsafe { mimiSetVectorIcon(icon, data.as_ptr(), std::ptr::null()) }, MIMI_SUCCESS, "{data:?}");
    }
    // So is a size that's infinite as the f32 it becomes.
    assert_eq!(mimiSetNumberProperty(icon, MIMI_NUMBER_PROPERTY_ICON_SIZE, 1e39), MIMI_ERROR_VALIDATION_FAILURE);
    assert_eq!(mimiSetNumberProperty(icon, MIMI_NUMBER_PROPERTY_ICON_SIZE, 32.0), MIMI_SUCCESS);
    // A button takes one; a text doesn't.
    let button = make(&instance, MIMI_NODE_KIND_BUTTON, c"Add", c"add");
    assert_eq!(unsafe { mimiSetVectorIcon(button, c"M4 4h16v16H4z".as_ptr(), std::ptr::null()) }, MIMI_SUCCESS);
    let text = make(&instance, MIMI_NODE_KIND_TEXT, c"x", c"x");
    assert_eq!(
        unsafe { mimiSetVectorIcon(text, c"M4 4h16v16H4z".as_ptr(), std::ptr::null()) },
        MIMI_ERROR_VALIDATION_FAILURE
    );
}

thread_local! {
    /// The rows a list's build callback built, and what a call it made
    /// that it may not returned.
    static BUILT: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
    static REFUSED: std::cell::Cell<MimiResult> = const { std::cell::Cell::new(MIMI_SUCCESS) };
    /// What putting the list in its own row returned, and the last row.
    static CYCLE: std::cell::Cell<MimiResult> = const { std::cell::Cell::new(MIMI_SUCCESS) };
    static ROW: std::cell::Cell<MimiNode> = const { std::cell::Cell::new(MimiNode::NULL) };
}

/// Builds a row: a text, "Item <key>", in it.
unsafe extern "C" fn build_row(list: MimiNode, row: MimiNode, key: MimiRowKey, _user: *mut c_void) {
    BUILT.with(|b| b.borrow_mut().push(key));
    let mut instance = MimiInstance(0);
    assert_eq!(unsafe { mimiGetNodeInstance(list, &mut instance) }, MIMI_SUCCESS);
    let text = CString::new(format!("Item {key}")).unwrap();
    let info = MimiNodeCreateInfo {
        r#type: MIMI_TYPE_NODE_CREATE_INFO,
        next: std::ptr::null(),
        flags: 0,
        kind: MIMI_NODE_KIND_TEXT,
        parent: row,
        userData: c"cell".as_ptr() as *mut c_void,
        text: text.as_ptr(),
    };
    let mut made = MimiNode::NULL;
    assert_eq!(unsafe { mimiCreateNode(instance, &info, &mut made) }, MIMI_SUCCESS);
    // Changing rows from here would pull this one away: refused.
    REFUSED.set(mimiDestroyNode(made));
    // The row isn't in the list yet: the list in it would be inside itself
    // once it is.
    CYCLE.set(unsafe { mimiAppendChildren(row, 1, &list) });
    ROW.set(row);
}

fn list_info(moves: MimiRowMoveFlags) -> MimiListCreateInfo {
    MimiListCreateInfo {
        r#type: MIMI_TYPE_LIST_CREATE_INFO,
        next: std::ptr::null(),
        parent: MimiNode::NULL,
        userData: c"list".as_ptr() as *mut c_void,
        moveFlags: moves,
        flags: 0,
        estimatedRowHeight: 0.0,
        pfnBuildRow: Some(build_row),
    }
}

/// The app's own change of rows takes selected ones out without telling it
/// the user did, and a removal of several runs takes each from its place.
#[mitsuami_test::test]
async fn rows_the_app_removes_leave_the_selection_unreported(app: TestApp) {
    let instance = Instance::attach(app.ui());
    let mut sized = layout(MIMI_LAYOUT_HEIGHT_BIT);
    sized.height = points(300.0);
    let mut info = list_info(0);
    info.next = (&sized as *const MimiLayoutInfo).cast();
    let mut list = MimiNode::NULL;
    assert_eq!(unsafe { mimiCreateList(instance.0, &info, &mut list) }, MIMI_SUCCESS);
    app.mount(move || Adopt(list));
    let keys = [1u64, 2, 3, 4, 5];
    assert_eq!(unsafe { mimiSetRows(list, 5, keys.as_ptr()) }, MIMI_SUCCESS);
    // A list selects one row (GTK's shows only one): the first removed.
    let picked = [2u64];
    assert_eq!(unsafe { mimiSetRowSelection(list, 1, picked.as_ptr()) }, MIMI_SUCCESS);
    app.settle().await;
    heard();
    let gone = [2u64, 4];
    assert_eq!(unsafe { mimiRemoveRows(list, 2, gone.as_ptr()) }, MIMI_SUCCESS);
    app.settle().await;
    assert!(!heard().iter().any(|e| e.starts_with("rows")));
    let shown = |n: u64| app.get_by_role(Role::ListItem, format!("Item {n}")).exists();
    assert!(shown(1) && shown(3) && shown(5));
    assert!(!shown(2) && !shown(4));
    let mut count = 0;
    assert_eq!(unsafe { mimiGetRowSelection(list, 0, &mut count, std::ptr::null_mut()) }, MIMI_SUCCESS);
    assert_eq!(count, 0);

    // Scattered through many rows, they go at once, the rest kept.
    let many: Vec<u64> = (10..40).collect();
    assert_eq!(unsafe { mimiSetRows(list, many.len() as u32, many.as_ptr()) }, MIMI_SUCCESS);
    let odd: Vec<u64> = (10..40).filter(|k| k % 2 == 1).collect();
    assert_eq!(unsafe { mimiRemoveRows(list, odd.len() as u32, odd.as_ptr()) }, MIMI_SUCCESS);
    app.settle().await;
    assert!(shown(10) && shown(12) && !shown(11) && !shown(13));
    assert_eq!(unsafe { mimiRemoveRows(list, 1, odd.as_ptr()) }, MIMI_ERROR_VALIDATION_FAILURE);
    let even: Vec<u64> = (10..40).filter(|k| k % 2 == 0).collect();
    assert_eq!(unsafe { mimiInsertRows(list, 15, 1, odd.as_ptr()) }, MIMI_SUCCESS);
    let mut all = even.clone();
    all.push(odd[0]);
    assert_eq!(unsafe { mimiSetRows(list, all.len() as u32, all.as_ptr()) }, MIMI_SUCCESS);
}

/// A window's menu bar replaced while a row is activated stays. The bar
/// set as the user selected the row was set in the scope of the watch
/// that reports selections; replacing the rows changed the selection, the
/// watch ran again, and its last run's scope, ending, took the window's
/// bar away: the new one, and GTK's menu button with it (the C showcase's
/// Shortcuts page, 2026-12-13).
#[mitsuami_test::test]
async fn a_menu_bar_set_as_a_row_is_activated_stays(app: TestApp) {
    let instance = Instance::attach(app.ui());
    let mut sized = layout(MIMI_LAYOUT_HEIGHT_BIT);
    sized.height = points(200.0);
    let mut info = list_info(0);
    info.next = (&sized as *const MimiLayoutInfo).cast();
    let mut list = MimiNode::NULL;
    assert_eq!(unsafe { mimiCreateList(instance.0, &info, &mut list) }, MIMI_SUCCESS);
    assert_eq!(set_text(list, MIMI_TEXT_PROPERTY_A11Y_LABEL, c"Places"), MIMI_SUCCESS);
    app.mount(move || Adopt(list));
    let keys = [1u64, 2, 3];
    assert_eq!(unsafe { mimiSetRows(list, 3, keys.as_ptr()) }, MIMI_SUCCESS);
    let window = MimiNode(app.window().raw());
    let bar = |disabled: MimiBool32| {
        [
            menu_item(MIMI_MENU_ITEM_KIND_SUBMENU_BEGIN, 0, c"Go"),
            MimiMenuItem { disabled, ..menu_item(MIMI_MENU_ITEM_KIND_ITEM, 10, c"Up") },
            menu_item(MIMI_MENU_ITEM_KIND_SUBMENU_END, 0, c""),
        ]
    };
    let first = bar(MIMI_TRUE);
    assert_eq!(unsafe { mimiSetMenuBar(instance.0, window, 3, first.as_ptr()) }, MIMI_SUCCESS);
    app.settle().await;
    // As the showcase does: the bar set again as the user selects a row,
    // then into the row, the rows replaced, and Up enabled now that
    // there's somewhere to go up to.
    let inst = instance.0;
    ON_SELECTED.with(|a| {
        *a.borrow_mut() = Some(Box::new(move |_| {
            let same = bar(MIMI_TRUE);
            assert_eq!(unsafe { mimiSetMenuBar(inst, window, 3, same.as_ptr()) }, MIMI_SUCCESS);
        }))
    });
    ON_ACTIVATED.with(|a| {
        *a.borrow_mut() = Some(Box::new(move |list| {
            let deeper = [4u64, 5];
            assert_eq!(unsafe { mimiSetRows(list, 2, deeper.as_ptr()) }, MIMI_SUCCESS);
            let enabled = bar(MIMI_FALSE);
            assert_eq!(unsafe { mimiSetMenuBar(inst, window, 3, enabled.as_ptr()) }, MIMI_SUCCESS);
        }))
    });
    app.get_by_role(Role::ListItem, "Item 2").select().await;
    app.get_by_role(Role::List, "Places").press(Key::Enter).await;
    app.settle().await;
    ON_ACTIVATED.with(|a| *a.borrow_mut() = None);
    ON_SELECTED.with(|a| *a.borrow_mut() = None);
    let order = heard();
    assert!(order.iter().any(|e| e.starts_with("activated")));
    // The selection the new rows took out is the app's doing, even from
    // inside an event, where the list takes the rows after the call.
    assert!(!order.contains(&"rows list []".to_string()), "{order:?}");
    let shown = app.services().window_menu(window.id()).expect("the window keeps its menu bar");
    assert!(shown.items().iter().all(|item| item.enabled), "and it's the new one");
}

#[mitsuami_test::test]
async fn a_list_builds_the_rows_it_shows_and_reports_what_the_user_does(app: TestApp) {
    let instance = Instance::attach(app.ui());
    let mut sized = layout(MIMI_LAYOUT_HEIGHT_BIT);
    sized.height = points(200.0);
    let mut info = list_info(MIMI_ROW_MOVE_ONTO_ROWS_BIT | MIMI_ROW_MOVE_BETWEEN_ROWS_BIT);
    info.next = (&sized as *const MimiLayoutInfo).cast();
    let mut list = MimiNode::NULL;
    assert_eq!(unsafe { mimiCreateList(instance.0, &info, &mut list) }, MIMI_SUCCESS);
    assert_eq!(set_text(list, MIMI_TEXT_PROPERTY_A11Y_LABEL, c"Files"), MIMI_SUCCESS);
    app.mount(move || Adopt(list));
    let item = |n: u64| app.get_by_role(Role::ListItem, format!("Item {n}"));

    BUILT.with(|b| b.borrow_mut().clear());
    let keys = [1u64, 2, 3];
    assert_eq!(unsafe { mimiSetRows(list, 3, keys.as_ptr()) }, MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(BUILT.with(|b| b.take()), [1, 2, 3]);
    assert_eq!(REFUSED.get(), MIMI_ERROR_CALL_ORDER_INVALID);
    assert_eq!(CYCLE.get(), MIMI_ERROR_VALIDATION_FAILURE);
    // A row's container stays the list's: it goes with its row.
    let row = ROW.get();
    assert_eq!(mimiDestroyNode(row), MIMI_ERROR_CALL_ORDER_INVALID);
    let elsewhere = make(&instance, MIMI_NODE_KIND_CONTAINER, c"", c"elsewhere");
    assert_eq!(unsafe { mimiAppendChildren(elsewhere, 1, &row) }, MIMI_ERROR_VALIDATION_FAILURE);
    assert!(last_message().contains("[MIMI-AppendChildren-child-row-container]"), "{}", last_message());
    // Nor is it detached, which would leave it the app's, which can't
    // destroy it; nor is the container the list holds it in moved,
    // detached or destroyed.
    assert_eq!(mimiDetachNode(row), MIMI_ERROR_VALIDATION_FAILURE);
    let mut host = MimiNode::NULL;
    assert_eq!(unsafe { mimiGetParent(row, &mut host) }, MIMI_SUCCESS);
    assert_ne!(host, MimiNode::NULL);
    assert_eq!(mimiDetachNode(host), MIMI_ERROR_VALIDATION_FAILURE);
    // Nor is the row left out of its holder's children.
    assert_eq!(unsafe { mimiSetChildren(host, 0, std::ptr::null()) }, MIMI_ERROR_VALIDATION_FAILURE);
    assert!(last_message().contains("[MIMI-SetChildren-children-row]"), "{}", last_message());
    assert_eq!(mimiDestroyNode(host), MIMI_ERROR_CALL_ORDER_INVALID);
    assert_eq!(unsafe { mimiAppendChildren(elsewhere, 1, &host) }, MIMI_ERROR_VALIDATION_FAILURE);
    assert_eq!(mimiDestroyNode(elsewhere), MIMI_SUCCESS);
    messages();
    heard();

    // What the user does comes as events, with the rows' keys.
    item(2).select().await;
    app.get_by_role(Role::List, "Files").press(Key::Enter).await;
    let mut events = heard();
    events.dedup();
    assert!(events.contains(&"rows list [2]".to_string()), "{events:?}");
    assert!(events.contains(&"activated list row 2".to_string()), "{events:?}");
    item(3).drag_onto(&item(2)).await;
    assert!(heard().contains(&"moved list [3] drop 0 2".to_string()));
    // What the app selects isn't reported back.
    // The selection reads back: the user's, then the app's, which isn't
    // reported back; a key without its row yet isn't selected.
    let selection = |list: MimiNode| {
        let mut count = 0;
        assert_eq!(unsafe { mimiGetRowSelection(list, 0, &mut count, std::ptr::null_mut()) }, MIMI_SUCCESS);
        let mut rows = vec![0u64; count as usize];
        assert_eq!(unsafe { mimiGetRowSelection(list, count, &mut count, rows.as_mut_ptr()) }, MIMI_SUCCESS);
        rows
    };
    assert_eq!(selection(list), [2]);
    let picked = [3u64, 77];
    assert_eq!(unsafe { mimiSetRowSelection(list, 2, picked.as_ptr()) }, MIMI_SUCCESS);
    app.settle().await;
    assert!(!heard().iter().any(|e| e.starts_with("rows")));
    assert_eq!(selection(list), [3]);
    assert!(app.ui().props(list.id()).iter().any(|p| matches!(p, Prop::Selected(_))));

    // Rows carry their files when dragged out.
    let path = c"/tmp/mimi-list/1.txt";
    let paths = [path.as_ptr()];
    assert_eq!(unsafe { mimiSetRowFiles(list, 1, keys.as_ptr(), paths.as_ptr()) }, MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(item(1).dragged_files(), [std::path::PathBuf::from("/tmp/mimi-list/1.txt")]);
    // In the platform's bytes: a Unix name that isn't UTF-8 drags out as it is.
    // Not on macOS, whose file systems keep names in UTF-8, so there's no such
    // file, and AppKit's pasteboard holds a path as an NSURL made from a string.
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        use std::os::unix::ffi::OsStrExt;
        let name = CString::new(b"/tmp/mimi-list/caf\xe9.txt".to_vec()).unwrap();
        let paths = [name.as_ptr()];
        assert_eq!(unsafe { mimiSetRowFiles(list, 1, keys.as_ptr(), paths.as_ptr()) }, MIMI_SUCCESS);
        app.settle().await;
        assert_eq!(item(1).dragged_files(), [std::path::PathBuf::from(std::ffi::OsStr::from_bytes(name.to_bytes()))]);
    }

    // A row gone takes its nodes, each saying so.
    let fewer = [1u64, 3];
    assert_eq!(unsafe { mimiSetRows(list, 2, fewer.as_ptr()) }, MIMI_SUCCESS);
    app.settle().await;
    let gone = heard();
    assert!(gone.contains(&"destroyed cell".to_string()), "{gone:?}");

    // A few rows go in or out without the others crossing again: those
    // that stay keep their nodes.
    BUILT.with(|b| b.borrow_mut().clear());
    app.take_command_log();
    let added = [7u64, 8];
    assert_eq!(unsafe { mimiInsertRows(list, 1, 2, added.as_ptr()) }, MIMI_SUCCESS);
    app.settle().await;
    // Only the two rows reach the platform's list: one splice.
    let rows_sent: Vec<mitsuami::core::Command> = app
        .take_command_log()
        .into_iter()
        .filter(|c| {
            matches!(c, mitsuami::core::Command::SpliceRows { .. })
                || matches!(c, mitsuami::core::Command::SetProp { prop: Prop::Rows(_), .. })
        })
        .collect();
    assert!(
        matches!(rows_sent.as_slice(), [mitsuami::core::Command::SpliceRows { at: 1, remove: 0, insert, .. }] if insert.len() == 2),
        "{rows_sent:?}"
    );
    assert_eq!(BUILT.with(|b| b.take()), [7, 8]);
    // The rows shown, top to bottom.
    let shown_in_order = |keys: &[u64]| {
        let tops: Vec<f32> = keys.iter().map(|k| item(*k).frame().y()).collect();
        assert!(tops.windows(2).all(|w| w[0] < w[1]), "{keys:?} at {tops:?}");
    };
    shown_in_order(&[1, 7, 8, 3]);
    let one = [7u64];
    assert_eq!(unsafe { mimiRemoveRows(list, 1, one.as_ptr()) }, MIMI_SUCCESS);
    app.settle().await;
    shown_in_order(&[1, 8, 3]);
    assert!(!item(7).exists());
    assert!(BUILT.with(|b| b.borrow().is_empty()));
    heard();
    // A key it has goes in once, one it hasn't can't go out, and an index
    // past the last row is refused: nothing changes.
    let again = [3u64];
    assert_eq!(unsafe { mimiInsertRows(list, 0, 1, again.as_ptr()) }, MIMI_ERROR_VALIDATION_FAILURE);
    assert!(last_message().contains("[MIMI-InsertRows-rows-unique]"));
    assert_eq!(unsafe { mimiRemoveRows(list, 1, one.as_ptr()) }, MIMI_ERROR_VALIDATION_FAILURE);
    assert!(last_message().contains("[MIMI-RemoveRows-rows-absent]"));
    let new = [9u64];
    assert_eq!(unsafe { mimiInsertRows(list, 4, 1, new.as_ptr()) }, MIMI_ERROR_VALIDATION_FAILURE);
    assert!(last_message().contains("[MIMI-InsertRows-index-range]"));
    app.settle().await;
    shown_in_order(&[1, 8, 3]);
    assert!(!item(9).exists());
    // mimiSetRows replaces them all, and the keys known with them.
    let reset = [1u64, 3];
    assert_eq!(unsafe { mimiSetRows(list, 2, reset.as_ptr()) }, MIMI_SUCCESS);
    assert_eq!(unsafe { mimiInsertRows(list, 2, 1, added.as_ptr()) }, MIMI_SUCCESS);
    assert_eq!(unsafe { mimiRemoveRows(list, 1, added.as_ptr()) }, MIMI_SUCCESS);
    app.settle().await;
    shown_in_order(&[1, 3]);
    assert!(!item(7).exists() && !item(8).exists());
    heard();

    // Many rows: only those shown are built, and a row is scrolled to.
    let many: Vec<u64> = (0..1000).collect();
    BUILT.with(|b| b.borrow_mut().clear());
    assert_eq!(unsafe { mimiSetRows(list, 1000, many.as_ptr()) }, MIMI_SUCCESS);
    app.settle().await;
    // Platforms realise rows past the viewport (GTK some hundred); not all.
    assert!(BUILT.with(|b| b.borrow().len()) < 250);
    assert_eq!(mimiScrollToRow(list, 500), MIMI_SUCCESS);
    app.settle().await;
    assert!(item(500).is_visible());
    heard();

    // Keys are unique, a list builds its rows, and only lists have rows.
    let twice = [1u64, 1];
    assert_eq!(unsafe { mimiSetRows(list, 2, twice.as_ptr()) }, MIMI_ERROR_VALIDATION_FAILURE);
    assert!(last_message().contains("[MIMI-SetRows-rows-unique]"));
    // Unknown flags and an estimate below 0 are refused.
    let mut none = MimiNode::NULL;
    let mut bad = list_info(0);
    bad.flags = 0x80;
    assert_eq!(unsafe { mimiCreateList(instance.0, &bad, &mut none) }, MIMI_ERROR_VALIDATION_FAILURE);
    let mut bad = list_info(0);
    bad.estimatedRowHeight = -1.0;
    assert_eq!(unsafe { mimiCreateList(instance.0, &bad, &mut none) }, MIMI_ERROR_VALIDATION_FAILURE);
    let mut info = list_info(0);
    info.pfnBuildRow = None;
    assert_eq!(unsafe { mimiCreateList(instance.0, &info, &mut none) }, MIMI_ERROR_VALIDATION_FAILURE);
    let text = make(&instance, MIMI_NODE_KIND_TEXT, c"x", c"x");
    assert_eq!(unsafe { mimiSetRows(text, 2, fewer.as_ptr()) }, MIMI_ERROR_VALIDATION_FAILURE);
    assert!(last_message().contains("[MIMI-SetRows-node-kind]"));
    // A list's nodes go with it.
    assert_eq!(mimiDestroyNode(list), MIMI_SUCCESS);
    app.settle().await;
    assert!(heard().contains(&"destroyed list".to_string()));
}

/// Builds a cell: a text, "<key>:<column>", in it.
unsafe extern "C" fn build_cell(table: MimiNode, cell: MimiNode, key: MimiRowKey, column: u32, _user: *mut c_void) {
    let mut instance = MimiInstance(0);
    assert_eq!(unsafe { mimiGetNodeInstance(table, &mut instance) }, MIMI_SUCCESS);
    let text = CString::new(format!("{key}:{column}")).unwrap();
    let info = MimiNodeCreateInfo {
        r#type: MIMI_TYPE_NODE_CREATE_INFO,
        next: std::ptr::null(),
        flags: 0,
        kind: MIMI_NODE_KIND_TEXT,
        parent: cell,
        userData: std::ptr::null_mut(),
        text: text.as_ptr(),
    };
    let mut made = MimiNode::NULL;
    assert_eq!(unsafe { mimiCreateNode(instance, &info, &mut made) }, MIMI_SUCCESS);
}

fn table_column(title: &'static CStr, width: f32, flags: MimiTableColumnFlags) -> MimiTableColumn {
    MimiTableColumn { r#type: MIMI_TYPE_TABLE_COLUMN, next: std::ptr::null(), title: title.as_ptr(), width, flags }
}

#[mitsuami_test::test]
async fn a_table_builds_cells_under_its_columns_and_reports_sorts(app: TestApp) {
    let instance = Instance::attach(app.ui());
    let columns = [
        table_column(c"Name", 0.0, MIMI_TABLE_COLUMN_EXPAND_BIT | MIMI_TABLE_COLUMN_SORTABLE_BIT),
        table_column(c"Size", 80.0, MIMI_TABLE_COLUMN_SORTABLE_BIT),
        table_column(c"Kind", 0.0, 0),
    ];
    let mut sized = layout(MIMI_LAYOUT_HEIGHT_BIT);
    sized.height = points(200.0);
    let mut info = MimiTableCreateInfo {
        r#type: MIMI_TYPE_TABLE_CREATE_INFO,
        next: (&sized as *const MimiLayoutInfo).cast(),
        parent: MimiNode::NULL,
        userData: c"table".as_ptr() as *mut c_void,
        flags: MIMI_ROWS_CREATE_NO_ROW_ANIMATIONS_BIT,
        estimatedRowHeight: 24.0,
        columnCount: 3,
        columns: columns.as_ptr(),
        pfnBuildCell: Some(build_cell),
    };
    let mut table = MimiNode::NULL;
    assert_eq!(unsafe { mimiCreateTable(instance.0, &info, &mut table) }, MIMI_SUCCESS);
    // Its rows' estimated height reaches the platform, to size its scroll bar.
    assert!(app.ui().props(table.id()).contains(&Prop::EstimatedRowHeight(24.0)));
    app.mount(move || Adopt(table));
    let keys = [7u64, 8];
    assert_eq!(unsafe { mimiSetRows(table, 2, keys.as_ptr()) }, MIMI_SUCCESS);
    app.settle().await;

    let tree = app.a11y_tree();
    let shown = tree.walk().into_iter().find(|n| n.role == Role::Table).expect("a table").clone();
    let headers: Vec<_> =
        shown.children.iter().filter(|n| n.role == Role::ColumnHeader).filter_map(|n| n.name.clone()).collect();
    assert_eq!(headers, ["Name", "Size", "Kind"]);
    for cell in ["7:0", "7:1", "7:2", "8:0", "8:2"] {
        app.expect(by_text(cell)).to_exist().await;
    }
    heard();

    // Pressing a sortable header sorts; the app's own sort isn't reported.
    app.get_by_role(Role::ColumnHeader, "Size").click().await;
    assert_eq!(heard(), ["sorted table by 1 order 0"]);
    app.get_by_role(Role::ColumnHeader, "Size").click().await;
    assert_eq!(heard(), ["sorted table by 1 order 1"]);
    // The sort reads back, as the user chose it, then as the app set it.
    let sort_of = || {
        let (mut sorted, mut column, mut order) = (MIMI_FALSE, 9, 9);
        assert_eq!(unsafe { mimiGetTableSort(table, &mut sorted, &mut column, &mut order) }, MIMI_SUCCESS);
        (sorted, column, order)
    };
    assert_eq!(sort_of(), (MIMI_TRUE, 1, MIMI_SORT_ORDER_DESCENDING));
    assert_eq!(mimiSetTableSort(table, 0, MIMI_SORT_ORDER_ASCENDING), MIMI_SUCCESS);
    app.settle().await;
    assert!(heard().is_empty());
    assert_eq!(sort_of(), (MIMI_TRUE, 0, MIMI_SORT_ORDER_ASCENDING));
    // Only a sortable column sorts.
    assert_eq!(mimiSetTableSort(table, 2, MIMI_SORT_ORDER_ASCENDING), MIMI_ERROR_VALIDATION_FAILURE);
    assert!(last_message().contains("[MIMI-SetTableSort-column-sortable]"));

    // Titles change in place.
    assert_eq!(unsafe { mimiSetTableColumnTitle(table, 2, c"Type".as_ptr()) }, MIMI_SUCCESS);
    app.settle().await;
    app.expect(by_role(Role::ColumnHeader, "Type")).to_exist().await;
    assert_eq!(unsafe { mimiSetTableColumnTitle(table, 3, c"x".as_ptr()) }, MIMI_ERROR_VALIDATION_FAILURE);

    // A table has columns, each typed; a list isn't a table.
    info.columnCount = 0;
    let mut none = MimiNode::NULL;
    assert_eq!(unsafe { mimiCreateTable(instance.0, &info, &mut none) }, MIMI_ERROR_VALIDATION_FAILURE);
    let untyped = [MimiTableColumn { r#type: 0, ..columns[0] }];
    (info.columnCount, info.columns) = (1, untyped.as_ptr());
    assert_eq!(unsafe { mimiCreateTable(instance.0, &info, &mut none) }, MIMI_ERROR_VALIDATION_FAILURE);
    assert!(last_message().contains("[MIMI-CreateTable-createInfo-columns-type]"));
    let mut list = MimiNode::NULL;
    assert_eq!(unsafe { mimiCreateList(instance.0, &list_info(0), &mut list) }, MIMI_SUCCESS);
    assert_eq!(mimiSetTableSort(list, 0, MIMI_SORT_ORDER_ASCENDING), MIMI_ERROR_VALIDATION_FAILURE);
    assert!(last_message().contains("[MIMI-SetTableSort-table-kind]"));
}

fn tree_item(key: u64, opens: bool) -> MimiTreeItem {
    MimiTreeItem {
        r#type: MIMI_TYPE_TREE_ITEM,
        next: std::ptr::null(),
        key,
        flags: if opens { MIMI_TREE_ITEM_OPENS_BIT } else { 0 },
    }
}

#[mitsuami_test::test]
async fn a_tree_nests_rows_read_as_they_open(app: TestApp) {
    let instance = Instance::attach(app.ui());
    let mut sized = layout(MIMI_LAYOUT_HEIGHT_BIT);
    sized.height = points(300.0);
    let info = MimiTreeCreateInfo {
        r#type: MIMI_TYPE_TREE_CREATE_INFO,
        next: (&sized as *const MimiLayoutInfo).cast(),
        parent: MimiNode::NULL,
        userData: c"tree".as_ptr() as *mut c_void,
        moveFlags: 0,
        flags: 0,
        estimatedRowHeight: 0.0,
        pfnBuildRow: Some(build_row),
    };
    let mut tree = MimiNode::NULL;
    assert_eq!(unsafe { mimiCreateTree(instance.0, &info, &mut tree) }, MIMI_SUCCESS);
    app.mount(move || Adopt(tree));
    let names = || -> Vec<String> {
        app.a11y_tree().walk().into_iter().filter(|n| n.role == Role::TreeItem).filter_map(|n| n.name.clone()).collect()
    };

    // A folder and a file; the folder's children come later.
    let roots = [tree_item(1, true), tree_item(2, false)];
    assert_eq!(unsafe { mimiSetTreeRoots(tree, 2, roots.as_ptr()) }, MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(names(), ["Item 1", "Item 2"]);
    heard();

    // The user opens the folder: the app reads its children then.
    app.get_by_role(Role::TreeItem, "Item 1").expand().await;
    assert_eq!(heard(), ["expanded tree row 1 1"]);
    assert_eq!(mimiSetTreeRowLoading(tree, 1, MIMI_TRUE), MIMI_SUCCESS);
    let children = [tree_item(10, true), tree_item(11, false)];
    assert_eq!(unsafe { mimiSetTreeChildren(tree, 1, 2, children.as_ptr()) }, MIMI_SUCCESS);
    assert_eq!(mimiSetTreeRowLoading(tree, 1, MIMI_FALSE), MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(names(), ["Item 1", "Item 10", "Item 11", "Item 2"]);

    // The app opens and closes rows without hearing it back.
    let open = [10u64];
    assert_eq!(unsafe { mimiSetTreeExpanded(tree, 1, open.as_ptr()) }, MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(names(), ["Item 1", "Item 2"], "closing 1 hides 10, which stays open inside it");
    // What's open reads back, 10 too.
    let mut count = 0;
    assert_eq!(unsafe { mimiGetTreeExpanded(tree, 0, &mut count, std::ptr::null_mut()) }, MIMI_SUCCESS);
    let mut open_now = vec![0u64; count as usize];
    assert_eq!(unsafe { mimiGetTreeExpanded(tree, count, &mut count, open_now.as_mut_ptr()) }, MIMI_SUCCESS);
    assert_eq!(open_now, [10]);
    // (Its rows' nodes go, as rows the platform lets go do.)
    assert!(!heard().iter().any(|e| e.starts_with("expanded")));
    app.get_by_role(Role::TreeItem, "Item 1").expand().await;
    assert_eq!(heard(), ["expanded tree row 1 1"]);

    // A row moves when given to another parent; one can't go inside itself.
    let moved = [tree_item(11, false)];
    assert_eq!(unsafe { mimiSetTreeChildren(tree, 10, 1, moved.as_ptr()) }, MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(names(), ["Item 1", "Item 10", "Item 11", "Item 2"]);
    let itself = [tree_item(1, true)];
    assert_eq!(unsafe { mimiSetTreeChildren(tree, 10, 1, itself.as_ptr()) }, MIMI_ERROR_VALIDATION_FAILURE);
    assert!(last_message().contains("[MIMI-SetTreeChildren-items-cycle]"));
    // A file has no children, and a row the tree hasn't none either.
    assert_eq!(unsafe { mimiSetTreeChildren(tree, 2, 1, moved.as_ptr()) }, MIMI_ERROR_VALIDATION_FAILURE);
    assert!(last_message().contains("[MIMI-SetTreeChildren-parent-opens]"));
    assert_eq!(unsafe { mimiSetTreeChildren(tree, 99, 1, moved.as_ptr()) }, MIMI_ERROR_VALIDATION_FAILURE);
    assert!(last_message().contains("[MIMI-SetTreeChildren-parent-unknown]"));
    // Rows gone take what was under them.
    let only_file = [tree_item(2, false)];
    assert_eq!(unsafe { mimiSetTreeRoots(tree, 1, only_file.as_ptr()) }, MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(names(), ["Item 2"]);
    assert_eq!(unsafe { mimiSetTreeChildren(tree, 10, 1, moved.as_ptr()) }, MIMI_ERROR_VALIDATION_FAILURE);
    // Rows gone aren't open any more.
    let open_rows = || {
        let mut count = 0;
        assert_eq!(unsafe { mimiGetTreeExpanded(tree, 0, &mut count, std::ptr::null_mut()) }, MIMI_SUCCESS);
        let mut open = vec![0u64; count as usize];
        assert_eq!(unsafe { mimiGetTreeExpanded(tree, count, &mut count, open.as_mut_ptr()) }, MIMI_SUCCESS);
        open
    };
    assert_eq!(open_rows(), Vec::<u64>::new());
    // A row that no longer opens loses what was under it.
    let folder = [tree_item(1, true), tree_item(2, false)];
    assert_eq!(unsafe { mimiSetTreeRoots(tree, 2, folder.as_ptr()) }, MIMI_SUCCESS);
    let inside = [tree_item(10, true)];
    assert_eq!(unsafe { mimiSetTreeChildren(tree, 1, 1, inside.as_ptr()) }, MIMI_SUCCESS);
    let open = [1u64, 10];
    assert_eq!(unsafe { mimiSetTreeExpanded(tree, 2, open.as_ptr()) }, MIMI_SUCCESS);
    // The same rows again change nothing.
    assert_eq!(unsafe { mimiSetTreeChildren(tree, 1, 1, inside.as_ptr()) }, MIMI_SUCCESS);
    assert_eq!(open_rows(), [1, 10]);
    let file = [tree_item(1, false), tree_item(2, false)];
    assert_eq!(unsafe { mimiSetTreeRoots(tree, 2, file.as_ptr()) }, MIMI_SUCCESS);
    assert_eq!(unsafe { mimiSetTreeChildren(tree, 10, 1, moved.as_ptr()) }, MIMI_ERROR_VALIDATION_FAILURE);
    assert!(last_message().contains("[MIMI-SetTreeChildren-parent-unknown]"));
    assert_eq!(open_rows(), [1]);
    app.settle().await;
    assert!(!heard().iter().any(|e| e.starts_with("expanded")));
    // Trees take tree rows, not a list's.
    assert_eq!(unsafe { mimiSetRows(tree, 1, open.as_ptr()) }, MIMI_ERROR_VALIDATION_FAILURE);
    heard();
}

thread_local! {
    /// What a draw callback saw: its sizes, and what a call it may not
    /// make returned.
    static DRAWS: RefCell<Vec<(f32, f32)>> = const { RefCell::new(Vec::new()) };
    static KEPT_CANVAS: std::cell::Cell<MimiCanvas> = const { std::cell::Cell::new(MimiCanvas(0)) };
}

/// Draws a rounded box, a dot and a triangle, and tries a call it may not.
unsafe extern "C" fn draw(node: MimiNode, canvas: MimiCanvas, size: MimiExtent2Df, _user: *mut c_void) {
    DRAWS.with(|d| d.borrow_mut().push((size.width, size.height)));
    KEPT_CANVAS.set(canvas);
    let all = MimiRect2Df { offset: MimiOffset2Df::default(), extent: size };
    let accent = MimiColor { semantic: MIMI_SEMANTIC_COLOR_ACCENT, ..Default::default() };
    assert_eq!(unsafe { mimiCanvasDrawRect(canvas, &all, 4.0, accent, 1.0) }, MIMI_SUCCESS);
    let dot =
        MimiRect2Df { offset: MimiOffset2Df { x: 2.0, y: 2.0 }, extent: MimiExtent2Df { width: 4.0, height: 4.0 } };
    assert_eq!(unsafe { mimiCanvasDrawEllipse(canvas, &dot, accent, 0.0) }, MIMI_SUCCESS);
    let point = |x, y| [MimiOffset2Df { x, y }, MimiOffset2Df::default(), MimiOffset2Df::default()];
    let triangle = [
        MimiPathElement { verb: MIMI_PATH_VERB_MOVE_TO, points: point(0.0, 0.0) },
        MimiPathElement { verb: MIMI_PATH_VERB_LINE_TO, points: point(10.0, 0.0) },
        MimiPathElement { verb: MIMI_PATH_VERB_LINE_TO, points: point(5.0, 8.0) },
        MimiPathElement { verb: MIMI_PATH_VERB_CLOSE, points: point(0.0, 0.0) },
    ];
    assert_eq!(unsafe { mimiCanvasDrawPath(canvas, 4, triangle.as_ptr(), accent, 0.0) }, MIMI_SUCCESS);
    // A path starts somewhere; and only canvas calls are made while drawing.
    assert_eq!(
        unsafe { mimiCanvasDrawPath(canvas, 1, triangle[1..].as_ptr(), accent, 0.0) },
        MIMI_ERROR_VALIDATION_FAILURE
    );
    REFUSED.set(mimiRedraw(node));
}

#[mitsuami_test::test]
async fn a_drawn_widget_draws_and_hears_the_pointer_and_assistive_technology(app: TestApp) {
    use mitsuami::core::draw::DrawOp;
    let instance = Instance::attach(app.ui());
    let info = MimiDrawnCreateInfo {
        r#type: MIMI_TYPE_DRAWN_CREATE_INFO,
        next: std::ptr::null(),
        flags: 0,
        parent: MimiNode::NULL,
        userData: c"rating".as_ptr() as *mut c_void,
        size: MimiExtent2Df { width: 100.0, height: 20.0 },
        actionFlags: MIMI_DRAWN_ACTION_INCREMENT_BIT | MIMI_DRAWN_ACTION_DECREMENT_BIT,
        pfnDraw: Some(draw),
    };
    let mut drawn = MimiNode::NULL;
    assert_eq!(unsafe { mimiCreateDrawn(instance.0, &info, &mut drawn) }, MIMI_SUCCESS);
    assert_eq!(mimiSetA11yRole(drawn, MIMI_A11Y_ROLE_SLIDER), MIMI_SUCCESS);
    assert_eq!(set_text(drawn, MIMI_TEXT_PROPERTY_A11Y_LABEL, c"Rating"), MIMI_SUCCESS);
    // In a row, so it keeps its natural width.
    let column = make(&instance, MIMI_NODE_KIND_CONTAINER, c"", c"column");
    let mut row = layout(MIMI_LAYOUT_DIRECTION_BIT);
    row.direction = MIMI_LAYOUT_DIRECTION_ROW;
    assert_eq!(unsafe { mimiSetLayout(column, &row) }, MIMI_SUCCESS);
    assert_eq!(append(column, &[drawn]), MIMI_SUCCESS);
    DRAWS.with(|d| d.borrow_mut().clear());
    app.mount(move || Adopt(column));
    app.settle().await;
    messages();

    // Drawn at its size; the drawing is the platform's to show.
    assert_eq!(DRAWS.with(|d| d.borrow().last().copied()), Some((100.0, 20.0)));
    assert_eq!(REFUSED.get(), MIMI_ERROR_CALL_ORDER_INVALID);
    let drawing = app
        .ui()
        .props(drawn.id())
        .into_iter()
        .find_map(|p| match p {
            Prop::Drawing(d) => Some(d),
            _ => None,
        })
        .expect("a drawing");
    assert_eq!(drawing.ops().len(), 3);
    assert!(matches!(drawing.ops()[0], DrawOp::Stroke { width: 1.0, .. }));
    // The canvas went with the callback.
    let dot = MimiRect2Df::default();
    assert_eq!(
        unsafe { mimiCanvasDrawRect(KEPT_CANVAS.get(), &dot, 0.0, MimiColor::default(), 0.0) },
        MIMI_ERROR_HANDLE_INVALID
    );

    // The pointer, and the actions it takes.
    let slider = app.get_by_role(Role::Slider, "Rating");
    heard();
    slider.click_at(30.0, 10.0).await;
    assert_eq!(heard(), ["pointer rating 1 at 30,10", "pointer rating 2 at 30,10"]);
    slider.increment().await;
    assert_eq!(heard(), ["action rating 2 -"]);

    // Redrawn on request, and at a new size.
    DRAWS.with(|d| d.borrow_mut().clear());
    assert_eq!(mimiRedraw(drawn), MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(DRAWS.with(|d| d.borrow().len()), 1);
    assert_eq!(mimiSetDrawnSize(drawn, MimiExtent2Df { width: 60.0, height: 20.0 }), MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(DRAWS.with(|d| d.borrow().last().copied()), Some((60.0, 20.0)));
    assert_eq!(mimiSetDrawnSize(drawn, MimiExtent2Df { width: -1.0, height: 0.0 }), MIMI_ERROR_VALIDATION_FAILURE);
    assert_eq!(mimiRedraw(column), MIMI_ERROR_VALIDATION_FAILURE);
    assert!(last_message().contains("[MIMI-Redraw-node-kind]"));
}

#[mitsuami_test::test]
async fn a_gpu_surface_is_held_from_any_thread_and_takes_input(app: TestApp) {
    use mitsuami::core::{Cursor, SystemCursor};
    let instance = Instance::attach(app.ui());
    let surface = make(&instance, MIMI_NODE_KIND_GPU_SURFACE, c"", c"screen");
    assert_eq!(set_text(surface, MIMI_TEXT_PROPERTY_A11Y_LABEL, c"Screen"), MIMI_SUCCESS);
    let mut sized = layout(MIMI_LAYOUT_WIDTH_BIT | MIMI_LAYOUT_HEIGHT_BIT);
    (sized.width, sized.height) = (points(200.0), points(100.0));
    assert_eq!(unsafe { mimiSetLayout(surface, &sized) }, MIMI_SUCCESS);
    for property in [MIMI_BOOL_PROPERTY_TAKES_INPUT, MIMI_BOOL_PROPERTY_TEXT_INPUT] {
        assert_eq!(mimiSetBoolProperty(surface, property, MIMI_TRUE), MIMI_SUCCESS);
    }
    let column = make(&instance, MIMI_NODE_KIND_CONTAINER, c"", c"column");
    assert_eq!(append(column, &[surface]), MIMI_SUCCESS);
    let mut early = MimiSurface(0);
    assert_eq!(unsafe { mimiAcquireSurface(surface, &mut early) }, MIMI_ERROR_CALL_ORDER_INVALID);
    app.mount(move || Adopt(column));
    app.settle().await;
    assert!(heard().contains(&"surface ready screen".to_string()));

    // A render thread holds it and reads its size.
    let node = surface;
    let held = std::thread::spawn(move || {
        let mut held = MimiSurface(0);
        assert_eq!(unsafe { mimiAcquireSurface(node, &mut held) }, MIMI_SUCCESS);
        let mut size = MimiSurfaceSize::default();
        assert_eq!(unsafe { mimiGetSurfaceSize(held, &mut size) }, MIMI_SUCCESS);
        (held, size)
    })
    .join()
    .unwrap();
    let (held, size) = held;
    assert!(size.width > 0 && size.height > 0 && size.scale > 0.0, "{size:?}");

    // The pointer's buttons, and keys with what they type.
    let screen = app.get_by_role(Role::Image, "Screen");
    screen.click_at(10.0, 20.0).await;
    let clicks: Vec<String> = heard().into_iter().filter(|e| e.starts_with("button")).collect();
    assert_eq!(clicks, ["button screen 1 pressed 1 at 10,20", "button screen 1 pressed 0 at 10,20"]);
    screen.type_text("a").await;
    let keys: Vec<String> = heard().into_iter().filter(|e| e.starts_with("key")).collect();
    assert_eq!(keys[0], format!("key screen code {MIMI_KEY_CODE_KEY_A} pressed 1 text a"), "{keys:?}");

    // The platform's cursors and the app's own, and the caret.
    assert_eq!(mimiSetEnumProperty(surface, MIMI_ENUM_PROPERTY_CURSOR, MIMI_CURSOR_POINTER), MIMI_SUCCESS);
    assert!(app.ui().props(surface.id()).contains(&Prop::Cursor(Cursor::System(SystemCursor::Pointer))));
    let pixel = [255u8, 0, 0, 255];
    let image = MimiImagePixels {
        r#type: MIMI_TYPE_IMAGE_PIXELS,
        next: std::ptr::null(),
        width: 1,
        height: 1,
        rowPitch: 0,
        scale: 0.0,
        data: pixel.as_ptr(),
    };
    assert_eq!(unsafe { mimiSetCursorImage(surface, &image, MimiOffset2Df::default()) }, MIMI_SUCCESS);
    assert!(app.ui().props(surface.id()).iter().any(|p| matches!(p, Prop::Cursor(Cursor::Image { .. }))));
    let caret =
        MimiRect2Df { offset: MimiOffset2Df { x: 4.0, y: 4.0 }, extent: MimiExtent2Df { width: 1.0, height: 12.0 } };
    assert_eq!(unsafe { mimiSetTextCursor(surface, &caret) }, MIMI_SUCCESS);
    assert_eq!(unsafe { mimiSetTextCursor(surface, std::ptr::null()) }, MIMI_SUCCESS);
    let text = make(&instance, MIMI_NODE_KIND_TEXT, c"x", c"x");
    assert_eq!(
        mimiSetEnumProperty(text, MIMI_ENUM_PROPERTY_CURSOR, MIMI_CURSOR_POINTER),
        MIMI_ERROR_VALIDATION_FAILURE
    );

    // The platform ends a pointer lock when the window stops being active.
    if app.is_headless() {
        assert_eq!(mimiSetBoolProperty(surface, MIMI_BOOL_PROPERTY_POINTER_LOCK, MIMI_TRUE), MIMI_SUCCESS);
        app.settle().await;
        heard();
        app.headless().deactivate(app.window());
        app.settle().await;
        assert!(heard().contains(&"lock ended screen".to_string()));
    }

    // What's held outlives the node; a node gone has none to acquire.
    assert_eq!(mimiDestroyNode(column), MIMI_SUCCESS);
    app.settle().await;
    let mut size = MimiSurfaceSize::default();
    assert_eq!(unsafe { mimiGetSurfaceSize(held, &mut size) }, MIMI_SUCCESS);
    let mut again = MimiSurface(0);
    assert_eq!(unsafe { mimiAcquireSurface(surface, &mut again) }, MIMI_ERROR_CALL_ORDER_INVALID);
    assert_eq!(mimiReleaseSurface(held), MIMI_SUCCESS);
    assert_eq!(mimiReleaseSurface(held), MIMI_ERROR_HANDLE_INVALID);
    assert_eq!(unsafe { mimiGetSurfaceSize(held, &mut size) }, MIMI_ERROR_HANDLE_INVALID);
    heard();
}

#[mitsuami_test::test]
async fn extensions_are_listed_enabled_and_found_by_name(app: TestApp) {
    // Listed, with their versions, before any instance.
    let mut count = 0;
    assert_eq!(unsafe { mimiEnumerateInstanceExtensionProperties(0, &mut count, std::ptr::null_mut()) }, MIMI_SUCCESS);
    assert_eq!(count, 2);
    let blank = || MimiExtensionProperties {
        r#type: MIMI_TYPE_EXTENSION_PROPERTIES,
        next: std::ptr::null_mut(),
        extensionName: [0; MIMI_MAX_EXTENSION_NAME_SIZE],
        extensionVersion: 0,
    };
    let mut listed = [blank(), blank()];
    assert_eq!(
        unsafe { mimiEnumerateInstanceExtensionProperties(1, &mut count, listed.as_mut_ptr()) },
        MIMI_ERROR_SIZE_INSUFFICIENT
    );
    assert_eq!(unsafe { mimiEnumerateInstanceExtensionProperties(2, &mut count, listed.as_mut_ptr()) }, MIMI_SUCCESS);
    let names: Vec<(String, u32)> =
        listed.iter().map(|p| (unsafe { c_text(p.extensionName.as_ptr()) }, p.extensionVersion)).collect();
    assert_eq!(names, [("MIMI_TEST_echo".to_string(), 3), ("MIMI_TEST_needs_echo".to_string(), 1)]);

    // Without an instance, only what needs none.
    let lookup = |instance: MimiInstance, name: &CStr| {
        let mut f: PFN_mimiVoidFunction = None;
        let result = unsafe { mimiGetInstanceProcAddr(instance, name.as_ptr(), &mut f) };
        (result, f.is_some())
    };
    assert_eq!(lookup(MimiInstance(0), c"mimiCreateInstance"), (MIMI_SUCCESS, true));
    assert_eq!(lookup(MimiInstance(0), c"mimiCreateNode"), (MIMI_ERROR_FUNCTION_UNSUPPORTED, false));

    // An extension needs what it requires enabled with it.
    let messenger = messenger();
    let mut info = create_info(&messenger);
    let needs = [c"MIMI_TEST_needs_echo".as_ptr()];
    (info.enabledExtensionCount, info.enabledExtensionNames) = (1, needs.as_ptr());
    let mut instance = MimiInstance(0);
    assert_eq!(unsafe { mimiCreateInstance(&info, &mut instance) }, MIMI_ERROR_VALIDATION_FAILURE);
    assert!(last_message().contains("[MIMI-CreateInstance-enabledExtensionNames-requires]"));
    let twice = [c"MIMI_TEST_echo".as_ptr(), c"MIMI_TEST_echo".as_ptr()];
    (info.enabledExtensionCount, info.enabledExtensionNames) = (2, twice.as_ptr());
    assert_eq!(unsafe { mimiCreateInstance(&info, &mut instance) }, MIMI_ERROR_VALIDATION_FAILURE);

    // An instance without them: their functions aren't its.
    let instance = Instance::attach(app.ui());
    assert_eq!(lookup(instance.0, c"mimiCreateNode"), (MIMI_SUCCESS, true));
    assert_eq!(lookup(instance.0, c"mimiEchoTEST"), (MIMI_ERROR_FUNCTION_UNSUPPORTED, false));
    assert_eq!(lookup(instance.0, c"mimiNothing"), (MIMI_ERROR_FUNCTION_UNSUPPORTED, false));
    let text = make(&instance, MIMI_NODE_KIND_TEXT, c"x", c"x");
    let mut echoed = 0;
    assert_eq!(unsafe { echo::mimiEchoTEST(text, 7, &mut echoed) }, MIMI_ERROR_FUNCTION_UNSUPPORTED);
    assert!(last_message().contains("[MIMI-EchoTEST-not-enabled]"));
    drop(instance);

    // An instance that enables them: found by name, and called.
    let mut info = create_info(&messenger);
    let both = [c"MIMI_TEST_needs_echo".as_ptr(), c"MIMI_TEST_echo".as_ptr()];
    (info.enabledExtensionCount, info.enabledExtensionNames) = (2, both.as_ptr());
    let mut handle = MimiInstance(0);
    assert_eq!(unsafe { mimiCreateInstance(&info, &mut handle) }, MIMI_SUCCESS, "{:?}", messages());
    assert_eq!(host::attach(handle, app.ui()), MIMI_SUCCESS);
    let instance = Instance(handle);
    let mut found: PFN_mimiVoidFunction = None;
    assert_eq!(unsafe { mimiGetInstanceProcAddr(instance.0, c"mimiEchoTEST".as_ptr(), &mut found) }, MIMI_SUCCESS);
    let echo_fn: unsafe extern "C" fn(MimiNode, u32, *mut u32) -> MimiResult =
        unsafe { std::mem::transmute(found.expect("found")) };
    let text = make(&instance, MIMI_NODE_KIND_TEXT, c"x", c"x");
    assert_eq!(unsafe { echo_fn(text, 7, &mut echoed) }, MIMI_SUCCESS);
    assert_eq!(echoed, 7);
    assert_eq!(unsafe { echo_fn(MimiNode(u64::MAX), 7, &mut echoed) }, MIMI_ERROR_HANDLE_INVALID);
    heard();
}

#[mitsuami_test::test]
async fn an_alert_answers_once_with_the_button_chosen(app: TestApp) {
    let instance = Instance::attach(app.ui());
    let buttons = [alert_button(c"Delete", MIMI_TRUE), alert_button(c"Cancel", MIMI_FALSE)];
    let mut info = MimiAlertInfo {
        r#type: MIMI_TYPE_ALERT_INFO,
        next: std::ptr::null(),
        flags: 0,
        window: MimiNode::NULL,
        userData: c"delete group".as_ptr() as *mut c_void,
        title: c"Delete the group?".as_ptr(),
        message: c"Its repositories stay.".as_ptr(),
        style: MIMI_ALERT_STYLE_WARNING,
        buttonCount: 2,
        buttons: buttons.as_ptr(),
    };
    assert_eq!(unsafe { mimiShowAlert(instance.0, &info, std::ptr::null_mut()) }, MIMI_SUCCESS);
    let alert = app.services().take_alert().expect("an alert is showing");
    assert_eq!(alert.request.title, "Delete the group?");
    assert_eq!(alert.request.buttons, ["Delete", "Cancel"]);
    assert_eq!(alert.request.destructive, Some(0));
    alert.respond(1);
    app.settle().await;
    assert_eq!(heard(), ["alert delete group outcome 0 button 1"]);

    // Two destructive buttons, a button whose type isn't set (as a zeroed
    // one's), or an owner that isn't a window: refused.
    let both = [buttons[0], buttons[0]];
    info.buttons = both.as_ptr();
    assert_eq!(unsafe { mimiShowAlert(instance.0, &info, std::ptr::null_mut()) }, MIMI_ERROR_VALIDATION_FAILURE);
    let untyped = [MimiAlertButton { r#type: 0, ..buttons[1] }];
    (info.buttons, info.buttonCount) = (untyped.as_ptr(), 1);
    assert_eq!(unsafe { mimiShowAlert(instance.0, &info, std::ptr::null_mut()) }, MIMI_ERROR_VALIDATION_FAILURE);
    assert!(last_message().contains("alertInfo.buttons[0].type"));
    info.buttonCount = 2;
    info.buttons = buttons.as_ptr();
    info.window = make(&instance, MIMI_NODE_KIND_TEXT, c"x", c"x");
    assert_eq!(unsafe { mimiShowAlert(instance.0, &info, std::ptr::null_mut()) }, MIMI_ERROR_VALIDATION_FAILURE);
    assert!(app.services().take_alert().is_none());
}

#[mitsuami_test::test]
async fn file_dialogs_answer_with_paths_or_none(app: TestApp) {
    let instance = Instance::attach(app.ui());
    let extensions = [c"iso".as_ptr(), c"cue".as_ptr()];
    let filters = [
        MimiFileFilter {
            r#type: MIMI_TYPE_FILE_FILTER,
            next: std::ptr::null(),
            name: c"Disc images".as_ptr(),
            extensionCount: 2,
            extensions: extensions.as_ptr(),
        },
        MimiFileFilter {
            r#type: MIMI_TYPE_FILE_FILTER,
            next: std::ptr::null(),
            name: c"All files".as_ptr(),
            extensionCount: 0,
            extensions: std::ptr::null(),
        },
    ];
    let open = MimiOpenFileDialogInfo {
        r#type: MIMI_TYPE_OPEN_FILE_DIALOG_INFO,
        next: std::ptr::null(),
        window: MimiNode::NULL,
        userData: c"open".as_ptr() as *mut c_void,
        flags: MIMI_OPEN_FILE_DIALOG_MULTIPLE_BIT,
        title: c"Open images".as_ptr(),
        startFolder: c"/tmp".as_ptr(),
        filterCount: 2,
        filters: filters.as_ptr(),
    };
    assert_eq!(unsafe { mimiShowOpenFileDialog(instance.0, &open, std::ptr::null_mut()) }, MIMI_SUCCESS);
    let asked = app.services().take_open_file().expect("an open dialog");
    assert!(asked.request.multiple && !asked.request.directories);
    assert_eq!(asked.request.start_folder, Some("/tmp".into()));
    assert_eq!(asked.request.filters[0].extensions, ["iso", "cue"]);
    asked.respond(Some(vec!["/tmp/a.iso".into(), "/tmp/b.cue".into()]));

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
    let asked = app.services().take_save_file().expect("a save dialog");
    assert_eq!(asked.request.default_name.as_deref(), Some("Draft.md"));
    asked.respond(None);
    app.settle().await;
    assert_eq!(heard(), ["files open outcome 0 [\"/tmp/a.iso\", \"/tmp/b.cue\"]", "files save outcome 1 []"]);
    let mut bad = open;
    bad.flags = 0x40;
    assert_eq!(
        unsafe { mimiShowOpenFileDialog(instance.0, &bad, std::ptr::null_mut()) },
        MIMI_ERROR_VALIDATION_FAILURE
    );

    // Paths are the platform's bytes, not text: a Unix name that isn't
    // UTF-8 goes in and comes back as it is.
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        let name = b"/tmp/caf\xe9";
        let path = std::path::PathBuf::from(std::ffi::OsStr::from_bytes(name));
        let start = CString::new(name.to_vec()).unwrap();
        let latin1 = MimiOpenFileDialogInfo { startFolder: start.as_ptr(), flags: 0, ..bad };
        assert_eq!(unsafe { mimiShowOpenFileDialog(instance.0, &latin1, std::ptr::null_mut()) }, MIMI_SUCCESS);
        let asked = app.services().take_open_file().expect("an open dialog");
        assert_eq!(asked.request.start_folder.as_deref(), Some(path.as_path()));
        PATH_BYTES.with(|p| p.borrow_mut().clear());
        asked.respond(Some(vec![path.clone()]));
        app.settle().await;
        heard();
        assert_eq!(PATH_BYTES.with(|p| p.take()), [name.to_vec()]);
    }
}

#[mitsuami_test::test]
async fn services_report_how_they_went(app: TestApp) {
    let instance = Instance::attach(app.ui());
    // The platform's metrics, as the widgets read them.
    let mut metrics = MimiPlatformMetrics {
        r#type: MIMI_TYPE_PLATFORM_METRICS,
        next: std::ptr::null_mut(),
        ..unsafe { std::mem::zeroed() }
    };
    assert_eq!(unsafe { mimiGetPlatformMetrics(instance.0, &mut metrics) }, MIMI_SUCCESS);
    let theirs = app.ui().metrics();
    assert_eq!((metrics.bodySize, metrics.captionSize), (theirs.font_sizes.body, theirs.font_sizes.caption));
    assert!(metrics.bodySize > 0.0 && metrics.scaleFactor > 0.0);
    assert_eq!(metrics.darkMode, if theirs.dark_mode { MIMI_TRUE } else { MIMI_FALSE });
    // The spacing scale and containers' insets too, which a plug-in's
    // views lay out with.
    assert_eq!((metrics.spacingSm, metrics.spacingIndent), (theirs.spacing.sm, theirs.spacing.indent));
    let area = theirs.text_area_insets;
    assert_eq!(
        (metrics.textAreaInsets.top, metrics.textAreaInsets.start, metrics.textAreaInsets.end),
        (area.top, area.left, area.right)
    );
    assert_eq!(metrics.splitDivider, theirs.split_divider);
    // A fatal error on another thread than the instance's isn't shown
    // (AppKit can't there, and GTK would take the thread): it's refused,
    // and written to stderr.
    let elsewhere = std::thread::spawn(|| unsafe { mimiShowFatalError(c"Can't start".as_ptr(), c"No disk".as_ptr()) });
    assert_eq!(elsewhere.join().unwrap(), MIMI_ERROR_WRONG_THREAD);
    // The clipboard, both ways.
    // Putting text there is a request, which says whether it went.
    let mut copy = MimiRequest(0);
    let user = c"copy".as_ptr() as *mut c_void;
    assert_eq!(unsafe { mimiSetClipboardText(instance.0, c"1a2b3c".as_ptr(), user, &mut copy) }, MIMI_SUCCESS);
    assert_ne!(copy, MimiRequest(0));
    app.settle().await;
    assert_eq!(app.services().clipboard().as_deref(), Some("1a2b3c"));
    assert_eq!(heard(), [format!("finished copy request {MIMI_REQUEST_TYPE_CLIPBOARD} outcome 0 \"\"")]);
    assert_eq!(
        unsafe { mimiRequestClipboardText(instance.0, c"paste".as_ptr() as *mut c_void, std::ptr::null_mut()) },
        MIMI_SUCCESS
    );
    app.settle().await;
    assert_eq!(heard(), ["clipboard paste outcome 0 1a2b3c"]);

    // A link, and a file the platform can't open.
    let launch = |target: &'static CStr, target_type, tag: &'static CStr| MimiLaunchInfo {
        r#type: MIMI_TYPE_LAUNCH_INFO,
        next: std::ptr::null(),
        flags: 0,
        window: MimiNode::NULL,
        userData: tag.as_ptr() as *mut c_void,
        targetType: target_type,
        target: target.as_ptr(),
    };
    let link = launch(c"https://example.com", MIMI_LAUNCH_TARGET_URL, c"link");
    assert_eq!(unsafe { mimiLaunch(instance.0, &link, std::ptr::null_mut()) }, MIMI_SUCCESS);
    let file = launch(c"/tmp/x.iso", MIMI_LAUNCH_TARGET_PATH, c"file");
    assert_eq!(unsafe { mimiLaunch(instance.0, &file, std::ptr::null_mut()) }, MIMI_SUCCESS);
    let asked = app.services().take_launch().expect("the link");
    assert_eq!(asked.request, mitsuami::core::services::Launch::Url("https://example.com".into()));
    asked.respond(Ok(()));
    app.services().take_launch().expect("the file").respond(Err(mitsuami::core::services::ServiceError::Unavailable));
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
    app.services()
        .take_trash()
        .expect("a request to trash")
        .respond(Err(mitsuami::core::services::ServiceError::Failed("read-only".into())));
    app.settle().await;
    assert_eq!(
        heard(),
        [
            "finished link request 1 outcome 0 \"\"",
            "finished file request 1 outcome 2 \"\"",
            "finished trash request 2 outcome 3 \"read-only\""
        ]
    );

    // Notifications: shown, and clicked.
    let notification = MimiNotificationInfo {
        r#type: MIMI_TYPE_NOTIFICATION_INFO,
        next: std::ptr::null(),
        flags: 0,
        userData: c"notify".as_ptr() as *mut c_void,
        id: c"build-42".as_ptr(),
        title: c"Build finished".as_ptr(),
        body: std::ptr::null(),
    };
    assert_eq!(unsafe { mimiShowNotification(instance.0, &notification, std::ptr::null_mut()) }, MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(app.services().notifications().len(), 1);
    assert!(app.services().click_notification("build-42"));
    app.settle().await;
    assert_eq!(heard(), ["finished notify request 3 outcome 0 \"\"", "notification build-42"]);
}

#[mitsuami_test::test]
async fn requests_left_pending_are_cancelled_when_the_instance_ends(app: TestApp) {
    let instance = Instance::attach(app.ui());
    let info = MimiAlertInfo {
        r#type: MIMI_TYPE_ALERT_INFO,
        next: std::ptr::null(),
        flags: 0,
        window: MimiNode::NULL,
        userData: c"unanswered".as_ptr() as *mut c_void,
        title: c"Still there?".as_ptr(),
        message: std::ptr::null(),
        style: 0,
        buttonCount: 0,
        buttons: std::ptr::null(),
    };
    assert_eq!(unsafe { mimiShowAlert(instance.0, &info, std::ptr::null_mut()) }, MIMI_SUCCESS);
    assert_eq!(mimiPostEvent(instance.0, c"last post".as_ptr() as *mut c_void), MIMI_SUCCESS);
    let lone = make(&instance, MIMI_NODE_KIND_TEXT, c"x", c"lone");
    let _ = lone;
    assert_eq!(host::detach(instance.0), MIMI_SUCCESS);
    // Answered once, cancelled; then what was posted; the nodes last.
    assert_eq!(heard(), ["alert unanswered outcome 1 button 0", "posted last post", "destroyed lone"]);
    // The alert went with the instance.
    assert!(app.services().take_alert().is_none(), "taken down");
    app.settle().await;
    assert!(heard().is_empty());
    assert_eq!(mimiPostEvent(instance.0, std::ptr::null_mut()), MIMI_ERROR_CALL_ORDER_INVALID);
}

#[mitsuami_test::test]
async fn a_request_cancelled_answers_once_cancelled(app: TestApp) {
    let instance = Instance::attach(app.ui());
    ANSWERED.with(|a| a.borrow_mut().clear());
    let info = MimiAlertInfo {
        r#type: MIMI_TYPE_ALERT_INFO,
        next: std::ptr::null(),
        flags: 0,
        window: MimiNode::NULL,
        userData: c"called off".as_ptr() as *mut c_void,
        title: c"Wait for it?".as_ptr(),
        message: std::ptr::null(),
        style: 0,
        buttonCount: 0,
        buttons: std::ptr::null(),
    };
    let mut alert = MimiRequest(0);
    assert_eq!(unsafe { mimiShowAlert(instance.0, &info, &mut alert) }, MIMI_SUCCESS);
    assert_ne!(alert, MimiRequest(0));
    let mut paste = MimiRequest(0);
    let user = c"paste".as_ptr() as *mut c_void;
    assert_eq!(unsafe { mimiRequestClipboardText(instance.0, user, &mut paste) }, MIMI_SUCCESS);
    assert_ne!(paste, alert);

    // The answer comes after the call, not inside it; cancelling again
    // before it does nothing.
    assert_eq!(mimiCancelRequest(alert), MIMI_SUCCESS);
    assert!(heard().is_empty());
    assert_eq!(mimiCancelRequest(alert), MIMI_SUCCESS);
    app.settle().await;
    // The test kit's clipboard answers at once; the alert, cancelled, after.
    assert_eq!(heard(), ["clipboard paste outcome 0 (none)", "alert called off outcome 1 button 0"]);
    assert_eq!(ANSWERED.with(|a| a.take()), [paste, alert]);

    // Once answered, a request's handle is gone, as any handle that's gone.
    for gone in [alert, paste, MimiRequest(0), MimiRequest(u64::MAX)] {
        assert_eq!(mimiCancelRequest(gone), MIMI_ERROR_HANDLE_INVALID);
    }
    assert!(last_message().contains("doesn't exist"));
    // Cancelled, the alert was taken down.
    assert!(app.services().take_alert().is_none(), "taken down");
    app.settle().await;
    assert!(heard().is_empty());

    // Its window destroyed first, an alert answers cancelled, not with the
    // last button, which is what the platform answers for it.
    let owner = window(&instance, c"owner");
    let buttons = [alert_button(c"Delete", MIMI_FALSE), alert_button(c"Keep", MIMI_FALSE)];
    let on_window = MimiAlertInfo {
        window: owner,
        buttonCount: 2,
        buttons: buttons.as_ptr(),
        userData: c"orphaned".as_ptr() as *mut c_void,
        ..info
    };
    assert_eq!(unsafe { mimiShowAlert(instance.0, &on_window, std::ptr::null_mut()) }, MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(mimiDestroyNode(owner), MIMI_SUCCESS);
    app.settle().await;
    let answers: Vec<String> = heard().into_iter().filter(|e| e.starts_with("alert")).collect();
    assert_eq!(answers, ["alert orphaned outcome 1 button 0"]);

    // So is a file dialog, and one cancelled leaves the others up.
    let dialog = |tag: &'static CStr| MimiOpenFileDialogInfo {
        r#type: MIMI_TYPE_OPEN_FILE_DIALOG_INFO,
        next: std::ptr::null(),
        window: MimiNode::NULL,
        userData: tag.as_ptr() as *mut c_void,
        flags: 0,
        title: std::ptr::null(),
        startFolder: std::ptr::null(),
        filterCount: 0,
        filters: std::ptr::null(),
    };
    let (mut first, mut second) = (MimiRequest(0), MimiRequest(0));
    assert_eq!(unsafe { mimiShowOpenFileDialog(instance.0, &dialog(c"first"), &mut first) }, MIMI_SUCCESS);
    assert_eq!(unsafe { mimiShowOpenFileDialog(instance.0, &dialog(c"second"), &mut second) }, MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(app.services().pending_requests(), 2);
    assert_eq!(mimiCancelRequest(first), MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(app.services().pending_requests(), 1);
    assert_eq!(heard(), ["files first outcome 1 []"]);
    let open = app.services().take_open_file().expect("the second is up");
    open.respond(Some(vec!["/tmp/chosen".into()]));
    app.settle().await;
    assert_eq!(heard(), [r#"files second outcome 0 ["/tmp/chosen"]"#]);
}

/// An extension's request answers as the core's do: once, with its own
/// event, cancelled by the app, by its node's end or by the instance's,
/// and what it waited on dropped then.
#[mitsuami_test::test]
async fn an_extensions_request_answers_once_like_the_cores(app: TestApp) {
    let echo_later = |instance: &Instance, of: MimiNode, value: u32, tag: &'static CStr| {
        let mut request = MimiRequest(0);
        let result =
            unsafe { echo::mimiEchoLaterTEST(instance.0, of, value, tag.as_ptr() as *mut c_void, &mut request) };
        assert_eq!(result, MIMI_SUCCESS, "{:?}", messages());
        assert_ne!(request, MimiRequest(0));
        request
    };
    let dropped = || echo::DROPPED.with(|d| d.take());
    {
        let instance = Instance::attach_with_echo(app.ui());
        ANSWERED.with(|a| a.borrow_mut().clear());

        // Answered with its value, and FAILED as the extension says.
        let done = echo_later(&instance, MimiNode::NULL, 7, c"seven");
        let failed = echo_later(&instance, MimiNode::NULL, 0, c"zero");
        app.settle().await;
        assert!(heard().is_empty(), "nothing until it's done");
        echo::release(7);
        echo::release(0);
        app.settle().await;
        assert_eq!(heard(), ["echoed seven outcome 0 value 7", "echoed zero outcome 3 value 0"]);
        assert_eq!(ANSWERED.with(|a| a.take()), [done, failed]);
        // A finished one's handle is gone.
        assert_eq!(mimiCancelRequest(done), MIMI_ERROR_HANDLE_INVALID);

        // Cancelled by the app: answered after the call, once, and what it
        // waited on is dropped; a late release changes nothing.
        let cancelled = echo_later(&instance, MimiNode::NULL, 8, c"eight");
        app.settle().await;
        assert_eq!(mimiCancelRequest(cancelled), MIMI_SUCCESS);
        assert!(heard().is_empty());
        assert_eq!(mimiCancelRequest(cancelled), MIMI_SUCCESS);
        app.settle().await;
        assert_eq!(heard(), ["echoed eight outcome 1 value -1"]);
        assert_eq!(dropped(), [8]);
        echo::release(8);
        app.settle().await;
        assert!(heard().is_empty());
        assert_eq!(mimiCancelRequest(cancelled), MIMI_ERROR_HANDLE_INVALID);

        // Its node's end cancels it.
        let node = make(&instance, MIMI_NODE_KIND_TEXT, c"x", c"owner");
        echo_later(&instance, node, 9, c"nine");
        app.settle().await;
        assert_eq!(mimiDestroyNode(node), MIMI_SUCCESS);
        app.settle().await;
        let mut heard_now = heard();
        heard_now.sort();
        assert_eq!(heard_now, ["destroyed owner", "echoed nine outcome 1 value -1"]);
        assert_eq!(dropped(), [9]);
        // A node that's gone can't own one.
        let mut request = MimiRequest(0);
        let result = unsafe { echo::mimiEchoLaterTEST(instance.0, node, 1, std::ptr::null_mut(), &mut request) };
        assert_eq!(result, MIMI_ERROR_HANDLE_INVALID);
        // What it would have waited on is let go of with the call.
        assert_eq!(dropped(), [1]);

        // The instance's end answers what's left.
        echo_later(&instance, MimiNode::NULL, 10, c"ten");
        app.settle().await;
        assert_eq!(host::detach(instance.0), MIMI_SUCCESS);
        assert_eq!(heard(), ["echoed ten outcome 1 value -1"]);
        assert_eq!(dropped(), [10]);
    }
    // Not enabled, it isn't there.
    let instance = Instance::attach(app.ui());
    let mut request = MimiRequest(0);
    let result = unsafe { echo::mimiEchoLaterTEST(instance.0, MimiNode::NULL, 1, std::ptr::null_mut(), &mut request) };
    assert_eq!(result, MIMI_ERROR_FUNCTION_UNSUPPORTED);
}

/// An extension's request made by a cancelled answer as the instance ends
/// is answered too, never inside the call that makes it, and a chain that
/// never ends doesn't keep the instance from ending.
#[mitsuami_test::test(headless)]
async fn requests_made_as_the_instance_ends_answer_after_their_call(app: TestApp) {
    let instance = Instance::attach_with_echo(app.ui());
    let mut request = MimiRequest(0);
    let first = c"first".as_ptr() as *mut c_void;
    let result = unsafe { echo::mimiEchoLaterTEST(instance.0, MimiNode::NULL, 11, first, &mut request) };
    assert_eq!(result, MIMI_SUCCESS);
    app.settle().await;
    ECHO_AGAIN.set(Some(instance.0));
    ECHOED_INSIDE.set(0);
    assert_eq!(host::detach(instance.0), MIMI_SUCCESS);
    ECHO_AGAIN.set(None);
    let heard = heard();
    assert_eq!(heard.first().map(String::as_str), Some("echoed first outcome 1 value -1"));
    assert!(heard.len() > 16 && heard[1..].iter().all(|h| h == "echoed again outcome 1 value -1"), "{heard:?}");
    assert_eq!(ECHOED_INSIDE.get(), 0, "an answer came inside the call that made it");
}

#[mitsuami_test::test]
async fn timers_fire_until_destroyed_and_posts_come_back(app: TestApp) {
    let instance = Instance::attach(app.ui());
    let timer = |interval, flags, tag: &'static CStr| {
        let info = MimiTimerCreateInfo {
            r#type: MIMI_TYPE_TIMER_CREATE_INFO,
            next: std::ptr::null(),
            flags,
            intervalMilliseconds: interval,
            userData: tag.as_ptr() as *mut c_void,
        };
        let mut timer = MimiTimer(0);
        assert_eq!(unsafe { mimiCreateTimer(instance.0, &info, &mut timer) }, MIMI_SUCCESS);
        timer
    };
    let once = timer(100, 0, c"once");
    let every = timer(40, MIMI_TIMER_CREATE_REPEAT_BIT, c"every");
    for _ in 0..3 {
        app.advance(std::time::Duration::from_millis(40)).await;
    }
    let mut fired = heard();
    fired.sort();
    assert_eq!(fired, ["timer every", "timer every", "timer every", "timer once"]);
    // Its userData reads back from its handle, to free it there.
    let mut user = std::ptr::null_mut();
    assert_eq!(unsafe { mimiGetTimerUserData(every, &mut user) }, MIMI_SUCCESS);
    assert_eq!(user, c"every".as_ptr() as *mut c_void);
    // A one-shot timer stays the app's until destroyed.
    assert_eq!(mimiDestroyTimer(once), MIMI_SUCCESS);
    assert_eq!(unsafe { mimiGetTimerUserData(once, &mut user) }, MIMI_ERROR_HANDLE_INVALID);
    assert_eq!(mimiDestroyTimer(once), MIMI_ERROR_HANDLE_INVALID);
    assert_eq!(mimiDestroyTimer(every), MIMI_SUCCESS);
    // A repeating timer that would fire every turn is refused.
    let spinning = MimiTimerCreateInfo {
        r#type: MIMI_TYPE_TIMER_CREATE_INFO,
        next: std::ptr::null(),
        flags: MIMI_TIMER_CREATE_REPEAT_BIT,
        intervalMilliseconds: 0,
        userData: std::ptr::null_mut(),
    };
    let mut refused = MimiTimer(0);
    assert_eq!(unsafe { mimiCreateTimer(instance.0, &spinning, &mut refused) }, MIMI_ERROR_VALIDATION_FAILURE);
    app.advance(std::time::Duration::from_millis(200)).await;
    assert!(heard().is_empty());

    // A repeating timer keeps its rate when it's woken late: it fires 3
    // times in 120 ms of 40 ms intervals woken every 30, where intervals
    // timed from each late wake would fire twice. One that falls further
    // behind fires once, not for every interval missed.
    let every = timer(40, MIMI_TIMER_CREATE_REPEAT_BIT, c"every");
    for _ in 0..4 {
        app.advance(std::time::Duration::from_millis(30)).await;
    }
    assert_eq!(heard(), ["timer every"; 3]);
    app.advance(std::time::Duration::from_millis(400)).await;
    assert_eq!(heard(), ["timer every"]);
    assert_eq!(mimiDestroyTimer(every), MIMI_SUCCESS);

    // From another thread, back on the instance's.
    let handle = instance.0;
    let posted =
        std::thread::spawn(move || mimiPostEvent(handle, c"from a thread".as_ptr() as *mut c_void)).join().unwrap();
    assert_eq!(posted, MIMI_SUCCESS);
    assert_eq!(mimiPostEvent(MimiInstance(handle.0 + 1000), std::ptr::null_mut()), MIMI_ERROR_HANDLE_INVALID);
    app.settle().await;
    assert_eq!(heard(), ["posted from a thread"]);
}

#[mitsuami_test::test]
async fn translations_follow_the_language(app: TestApp) {
    let instance = Instance::attach(app.ui());
    let locales = [
        MimiLocale { language: c"en-US".as_ptr(), source: c"greeting = Hello, { $name }!\n".as_ptr() },
        MimiLocale { language: c"pt-BR".as_ptr(), source: c"greeting = Olá, { $name }!\n".as_ptr() },
    ];
    assert_eq!(unsafe { mimiSetLocales(instance.0, 2, locales.as_ptr(), c"en-US".as_ptr()) }, MIMI_SUCCESS);
    assert_eq!(unsafe { mimiSetLanguage(instance.0, c"pt-BR".as_ptr()) }, MIMI_SUCCESS);
    app.settle().await;
    assert!(heard().contains(&"language pt-BR".to_string()));

    let get = |id: &CStr, args: &[MimiTranslationArg]| {
        let mut count = 0;
        let call = |capacity: u32, count: &mut u32, buffer: *mut c_char| unsafe {
            mimiTranslate(instance.0, id.as_ptr(), args.len() as u32, args.as_ptr(), capacity, count, buffer)
        };
        assert_eq!(call(0, &mut count, std::ptr::null_mut()), MIMI_SUCCESS);
        let mut buffer = vec![0 as c_char; count as usize];
        assert_eq!(call(1, &mut count, buffer.as_mut_ptr()), MIMI_ERROR_SIZE_INSUFFICIENT);
        assert_eq!(call(count, &mut count, buffer.as_mut_ptr()), MIMI_SUCCESS);
        unsafe { c_text(buffer.as_ptr()) }
    };
    let name = [MimiTranslationArg {
        name: c"name".as_ptr(),
        argType: MIMI_TRANSLATION_ARG_TYPE_STRING,
        string: c"Ana".as_ptr(),
        number: 0.0,
    }];
    // Fluent isolates placeables in Unicode marks.
    assert_eq!(get(c"greeting", &name).replace(['\u{2068}', '\u{2069}'], ""), "Olá, Ana!");
    assert_eq!(get(c"missing", &[]), "missing");
    // The messenger hears of it, once.
    assert_eq!(warnings().iter().filter(|w| w.contains("no message \"missing\"")).count(), 1, "{:?}", warnings());
    get(c"missing", &[]);
    assert!(warnings().is_empty());
    // And of a message that doesn't format.
    get(c"greeting", &[]);
    assert!(warnings().iter().any(|w| w.contains("message \"greeting\"")));
    let mut count = 0;
    assert_eq!(unsafe { mimiGetLanguage(instance.0, 0, &mut count, std::ptr::null_mut()) }, MIMI_SUCCESS);
    let mut language = vec![0 as c_char; count as usize];
    assert_eq!(unsafe { mimiGetLanguage(instance.0, count, &mut count, language.as_mut_ptr()) }, MIMI_SUCCESS);
    assert_eq!(unsafe { c_text(language.as_ptr()) }, "pt-BR");
    assert_eq!(unsafe { mimiSetLanguage(instance.0, c"not a tag!".as_ptr()) }, MIMI_ERROR_VALIDATION_FAILURE);
    let bad = [MimiTranslationArg { argType: 9, ..name[0] }];
    let mut count = 0;
    assert_eq!(
        unsafe {
            mimiTranslate(instance.0, c"greeting".as_ptr(), 1, bad.as_ptr(), 0, &mut count, std::ptr::null_mut())
        },
        MIMI_ERROR_VALIDATION_FAILURE
    );
    // A date past what the platform's clock holds is refused, not a panic.
    for number in [-1.0, 1e300, f64::INFINITY, f64::NAN] {
        let far = [MimiTranslationArg { argType: MIMI_TRANSLATION_ARG_TYPE_DATE, number, ..name[0] }];
        let result = unsafe {
            mimiTranslate(instance.0, c"greeting".as_ptr(), 1, far.as_ptr(), 0, &mut count, std::ptr::null_mut())
        };
        assert_eq!(result, MIMI_ERROR_VALIDATION_FAILURE, "{number}");
    }
    assert_eq!(unsafe { mimiSetLanguage(instance.0, std::ptr::null()) }, MIMI_SUCCESS);

    // Text that isn't Fluent, nests past any translation (which would
    // overflow the parser's stack), or a fallback that isn't a tag: refused,
    // and what was set stays.
    let deep = CString::new(format!("deep = {}\n", "{".repeat(100_000))).unwrap();
    let calls = CString::new(format!("calls = {{ {}\n", "F(".repeat(100_000))).unwrap();
    // The parser gives up on `broken` and reads `next`'s quote as text.
    let after = CString::new(format!("broken = {{ $x\nnext = \"{}\"\n", "{".repeat(100_000))).unwrap();
    for (source, check) in [
        (c"broken = { $x\n".as_ptr(), "[MIMI-SetLocales-locales-source-fluent]"),
        (deep.as_ptr(), "[MIMI-SetLocales-locales-source-fluent]"),
        (calls.as_ptr(), "[MIMI-SetLocales-locales-source-fluent]"),
        (after.as_ptr(), "[MIMI-SetLocales-locales-source-fluent]"),
    ] {
        let bad = [locales[0], MimiLocale { language: c"fr".as_ptr(), source }];
        assert_eq!(
            unsafe { mimiSetLocales(instance.0, 2, bad.as_ptr(), std::ptr::null()) },
            MIMI_ERROR_VALIDATION_FAILURE
        );
        assert!(last_message().contains(check), "{check}");
    }
    assert_eq!(
        unsafe { mimiSetLocales(instance.0, 2, locales.as_ptr(), c"not a tag!".as_ptr()) },
        MIMI_ERROR_VALIDATION_FAILURE
    );
    assert!(last_message().contains("[MIMI-SetLocales-fallbackLanguage-tag]"));
    assert_eq!(get(c"greeting", &name).replace(['\u{2068}', '\u{2069}'], ""), "Hello, Ana!");
    // Braces as Fluent writes them in text, in comments and in one string
    // literal, aren't nesting.
    let literal = CString::new(format!(
        "# {}\nbraces = {}\nquoted = {{ \"{}\" }}\n",
        "{".repeat(100),
        "{\"{\"}".repeat(100),
        "{(".repeat(100)
    ))
    .unwrap();
    let braces = [MimiLocale { language: c"en-US".as_ptr(), source: literal.as_ptr() }];
    assert_eq!(unsafe { mimiSetLocales(instance.0, 1, braces.as_ptr(), std::ptr::null()) }, MIMI_SUCCESS);
    assert_eq!(get(c"braces", &[]), "{".repeat(100));
    assert_eq!(get(c"quoted", &[]), "{(".repeat(100));
    warnings();
}

/// Numbers and dates outside any message are written as the app's
/// messages write them: by the platform, with Fluent's options; a format
/// `Intl` would throw on is refused.
#[mitsuami_test::test]
async fn numbers_and_dates_are_written_as_messages_write_them(app: TestApp) {
    use mitsuami::core::l10n::{
        CurrencyDisplay, DateTimeFormat, DateTimeStyle, NumberFormat, NumberStyle, format_date_time, format_number,
    };
    let instance = Instance::attach(app.ui());
    let number = |value: f64, format: &MimiNumberFormat| {
        let call = |capacity: u32, count: &mut u32, text: *mut c_char| unsafe {
            mimiFormatNumber(instance.0, value, format, capacity, count, text)
        };
        let mut count = 0;
        assert_eq!(call(0, &mut count, std::ptr::null_mut()), MIMI_SUCCESS, "{}", last_message());
        let mut buffer = vec![0 as c_char; count as usize];
        assert_eq!(call(1, &mut count, buffer.as_mut_ptr()), MIMI_ERROR_SIZE_INSUFFICIENT);
        assert_eq!(call(count, &mut count, buffer.as_mut_ptr()), MIMI_SUCCESS);
        unsafe { c_text(buffer.as_ptr()) }
    };
    let plain = MimiNumberFormat {
        r#type: MIMI_TYPE_NUMBER_FORMAT,
        next: std::ptr::null(),
        mask: 0,
        style: 0,
        currency: std::ptr::null(),
        currencyDisplay: 0,
        useGrouping: MIMI_FALSE,
        minimumIntegerDigits: 0,
        minimumFractionDigits: 0,
        maximumFractionDigits: 0,
        minimumSignificantDigits: 0,
        maximumSignificantDigits: 0,
    };
    // A mask of 0 is the default: grouped, up to 3 decimals.
    assert_eq!(number(1_234_567.891, &plain), format_number(1_234_567.891, &NumberFormat::default()));
    let percent = MimiNumberFormat { mask: MIMI_NUMBER_FORMAT_STYLE_BIT, style: MIMI_NUMBER_STYLE_PERCENT, ..plain };
    assert_eq!(
        number(0.25, &percent),
        format_number(0.25, &NumberFormat { style: NumberStyle::Percent, ..Default::default() })
    );
    let euros = MimiNumberFormat {
        mask: MIMI_NUMBER_FORMAT_STYLE_BIT | MIMI_NUMBER_FORMAT_USE_GROUPING_BIT,
        style: MIMI_NUMBER_STYLE_CURRENCY,
        currency: c"eur".as_ptr(),
        currencyDisplay: MIMI_CURRENCY_DISPLAY_CODE,
        ..plain
    };
    let currency = NumberStyle::Currency { code: "EUR".into(), display: CurrencyDisplay::Code };
    assert_eq!(
        number(1234.5, &euros),
        format_number(1234.5, &NumberFormat { style: currency, grouping: false, ..Default::default() })
    );
    let digits = MimiNumberFormat {
        mask: MIMI_NUMBER_FORMAT_MINIMUM_INTEGER_DIGITS_BIT
            | MIMI_NUMBER_FORMAT_MINIMUM_FRACTION_DIGITS_BIT
            | MIMI_NUMBER_FORMAT_MAXIMUM_FRACTION_DIGITS_BIT,
        minimumIntegerDigits: 3,
        minimumFractionDigits: 0,
        maximumFractionDigits: 0,
        ..plain
    };
    let rounded = NumberFormat {
        minimum_integer_digits: Some(3),
        minimum_fraction_digits: Some(0),
        maximum_fraction_digits: Some(0),
        ..Default::default()
    };
    assert_eq!(number(7.6, &digits), format_number(7.6, &rounded));
    if app.is_headless() {
        assert_eq!(number(1_234_567.891, &plain), "1,234,567.891");
        assert_eq!(number(0.25, &percent), "25%");
        assert_eq!(number(7.6, &digits), "008");
    }

    // What Intl would throw on, refused.
    let refused = |value: f64, format: &MimiNumberFormat, check: &str| {
        let mut count = 0;
        let result = unsafe { mimiFormatNumber(instance.0, value, format, 0, &mut count, std::ptr::null_mut()) };
        assert_eq!(result, MIMI_ERROR_VALIDATION_FAILURE, "{check}");
        assert!(last_message().contains(check), "{check}");
    };
    refused(f64::NAN, &plain, "[MIMI-FormatNumber-value-finite]");
    refused(1.0, &MimiNumberFormat { r#type: MIMI_TYPE_DATE_TIME_FORMAT, ..plain }, "[MIMI-FormatNumber-format-type]");
    refused(1.0, &MimiNumberFormat { mask: 0x100, ..plain }, "[MIMI-FormatNumber-format-mask-bits]");
    refused(
        1.0,
        &MimiNumberFormat { mask: MIMI_NUMBER_FORMAT_STYLE_BIT, style: 9, ..plain },
        "[MIMI-FormatNumber-format-style-enum]",
    );
    refused(1.0, &MimiNumberFormat { currency: c"euro".as_ptr(), ..euros }, "[MIMI-FormatNumber-format-currency-code]");
    refused(1.0, &MimiNumberFormat { currencyDisplay: 7, ..euros }, "[MIMI-FormatNumber-format-currencyDisplay-enum]");
    refused(
        1.0,
        &MimiNumberFormat { minimumIntegerDigits: 0, ..digits },
        "[MIMI-FormatNumber-format-minimumIntegerDigits-range]",
    );
    refused(
        1.0,
        &MimiNumberFormat { minimumFractionDigits: 2, ..digits },
        "[MIMI-FormatNumber-format-minimumFractionDigits-order]",
    );
    let mut count = 0;
    assert_eq!(
        unsafe { mimiFormatNumber(instance.0, 1.0, std::ptr::null(), 0, &mut count, std::ptr::null_mut()) },
        MIMI_ERROR_VALIDATION_FAILURE
    );

    // Dates: seconds since 1970, in the styles asked for.
    let date = |seconds: f64, format: &MimiDateTimeFormat| {
        let call = |capacity: u32, count: &mut u32, text: *mut c_char| unsafe {
            mimiFormatDateTime(instance.0, seconds, format, capacity, count, text)
        };
        let mut count = 0;
        let result = call(0, &mut count, std::ptr::null_mut());
        if result != MIMI_SUCCESS {
            return Err(result);
        }
        let mut buffer = vec![0 as c_char; count as usize];
        assert_eq!(call(count, &mut count, buffer.as_mut_ptr()), MIMI_SUCCESS);
        Ok(unsafe { c_text(buffer.as_ptr()) })
    };
    let tuesday = 1_790_694_245.0;
    let time = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_790_694_245);
    let short = MimiDateTimeFormat {
        r#type: MIMI_TYPE_DATE_TIME_FORMAT,
        next: std::ptr::null(),
        flags: 0,
        dateStyle: MIMI_DATE_TIME_STYLE_NONE,
        timeStyle: MIMI_DATE_TIME_STYLE_NONE,
    };
    // Neither: the date, short.
    assert_eq!(date(tuesday, &short), Ok(format_date_time(time, &DateTimeFormat::default())));
    let both =
        MimiDateTimeFormat { dateStyle: MIMI_DATE_TIME_STYLE_LONG, timeStyle: MIMI_DATE_TIME_STYLE_SHORT, ..short };
    let expected = DateTimeFormat { date: Some(DateTimeStyle::Long), time: Some(DateTimeStyle::Short) };
    assert_eq!(date(tuesday, &both), Ok(format_date_time(time, &expected)));
    if app.is_headless() {
        let long = MimiDateTimeFormat { dateStyle: MIMI_DATE_TIME_STYLE_LONG, ..short };
        assert_eq!(date(tuesday, &long).as_deref(), Ok("September 29, 2026"));
    }
    for (seconds, format, check) in [
        (-1.0, short, "[MIMI-FormatDateTime-seconds-date]"),
        (f64::INFINITY, short, "[MIMI-FormatDateTime-seconds-date]"),
        (tuesday, MimiDateTimeFormat { flags: 1, ..short }, "[MIMI-FormatDateTime-format-flags"),
        (tuesday, MimiDateTimeFormat { timeStyle: 5, ..short }, "[MIMI-FormatDateTime-format-timeStyle-enum]"),
    ] {
        assert_eq!(date(seconds, &format), Err(MIMI_ERROR_VALIDATION_FAILURE), "{check}");
        assert!(last_message().contains(check), "{check}: {}", last_message());
    }
}

#[mitsuami_test::test]
async fn menus_report_the_item_chosen(app: TestApp) {
    let instance = Instance::attach(app.ui());
    let button = make(&instance, MIMI_NODE_KIND_MENU_BUTTON, c"Sort", c"sort");
    let area = make(&instance, MIMI_NODE_KIND_CONTAINER, c"", c"area");
    let label = make(&instance, MIMI_NODE_KIND_TEXT, c"Repositories", c"label");
    let built = make(&instance, MIMI_NODE_KIND_TEXT, c"Built", c"built");
    assert_eq!(append(area, &[label, built]), MIMI_SUCCESS);
    let column = make(&instance, MIMI_NODE_KIND_CONTAINER, c"", c"column");
    assert_eq!(append(column, &[button, area]), MIMI_SUCCESS);
    let sort = [
        menu_item(MIMI_MENU_ITEM_KIND_SUBMENU_BEGIN, 0, c"Sort By"),
        menu_item(MIMI_MENU_ITEM_KIND_ITEM, 1, c"Name"),
        menu_item(MIMI_MENU_ITEM_KIND_ITEM, 2, c"Date"),
        menu_item(MIMI_MENU_ITEM_KIND_SUBMENU_END, 0, c""),
    ];
    assert_eq!(unsafe { mimiSetMenu(button, MIMI_MENU_TARGET_BUTTON_MENU, 4, sort.as_ptr()) }, MIMI_SUCCESS);
    let context = [menu_item(MIMI_MENU_ITEM_KIND_ITEM, 5, c"Rename")];
    assert_eq!(unsafe { mimiSetMenu(label, MIMI_MENU_TARGET_CONTEXT_MENU, 1, context.as_ptr()) }, MIMI_SUCCESS);
    assert_eq!(mimiSetBoolProperty(built, MIMI_BOOL_PROPERTY_BUILDS_CONTEXT_MENU, MIMI_TRUE), MIMI_SUCCESS);
    app.mount(move || Adopt(column));

    app.get_by_role(Role::MenuButton, "Sort").choose_menu_item(&["Sort By", "Date"]).await;
    app.get_by_text("Repositories").choose_menu_item(&["Rename"]).await;
    app.get_by_text("Built").choose_menu_item(&["Built just now"]).await;
    assert_eq!(heard(), ["menu sort 2 item 2", "menu label 1 item 5", "opening built 1", "menu built 1 item 7"]);

    // A text has no button menu; submenus must end; a bar holds menus.
    assert_eq!(
        unsafe { mimiSetMenu(label, MIMI_MENU_TARGET_BUTTON_MENU, 1, context.as_ptr()) },
        MIMI_ERROR_VALIDATION_FAILURE
    );
    assert_eq!(
        unsafe { mimiSetMenu(label, MIMI_MENU_TARGET_CONTEXT_MENU, 2, sort.as_ptr()) },
        MIMI_ERROR_VALIDATION_FAILURE
    );
    assert!(last_message().contains("SUBMENU_BEGIN without its SUBMENU_END"));
    // An item is typed as any struct that describes something is.
    let zeroed = [MimiMenuItem { r#type: 0, ..context[0] }];
    assert_eq!(
        unsafe { mimiSetMenu(label, MIMI_MENU_TARGET_CONTEXT_MENU, 1, zeroed.as_ptr()) },
        MIMI_ERROR_VALIDATION_FAILURE
    );
    assert!(last_message().contains("items[0].type is 0"));
    assert_eq!(
        unsafe { mimiSetMenuBar(instance.0, MimiNode::NULL, 1, context.as_ptr()) },
        MIMI_ERROR_VALIDATION_FAILURE
    );

    // The app's menu bar, a window's, and the tray.
    let file = [
        menu_item(MIMI_MENU_ITEM_KIND_SUBMENU_BEGIN, 0, c"File"),
        MimiMenuItem {
            shortcut: MimiShortcut {
                key: MIMI_KEY_CHARACTER,
                character: 'o' as u32,
                modifiers: MIMI_SHORTCUT_MODIFIER_PRIMARY_BIT,
            },
            ..menu_item(MIMI_MENU_ITEM_KIND_ITEM, 10, c"Open")
        },
        menu_item(MIMI_MENU_ITEM_KIND_SUBMENU_END, 0, c""),
    ];
    assert_eq!(unsafe { mimiSetMenuBar(instance.0, MimiNode::NULL, 3, file.as_ptr()) }, MIMI_SUCCESS);
    let second = window(&instance, c"Second");
    assert_eq!(unsafe { mimiSetMenuBar(instance.0, second, 3, file.as_ptr()) }, MIMI_SUCCESS);
    let tray_items = [menu_item(MIMI_MENU_ITEM_KIND_ITEM, 20, c"Show")];
    let tray = MimiTrayInfo {
        r#type: MIMI_TYPE_TRAY_INFO,
        next: std::ptr::null(),
        flags: 0,
        title: c"Test".as_ptr(),
        iconName: c"folder".as_ptr(),
        iconFile: std::ptr::null(),
        tooltip: c"Tests".as_ptr(),
        itemCount: 1,
        items: tray_items.as_ptr(),
        iconDataSize: 0,
        iconData: std::ptr::null(),
        darkIconFile: std::ptr::null(),
        darkIconDataSize: 0,
        darkIconData: std::ptr::null(),
    };
    assert_eq!(unsafe { mimiSetTray(instance.0, &tray) }, MIMI_SUCCESS);
    app.settle().await;
    assert!(app.services().choose_menu_item(&["File", "Open"]));
    assert!(app.services().choose_tray_item(&["Show"]));
    app.settle().await;
    assert_eq!(heard(), ["menu - 3 item 10", "menu - 4 item 20"]);
    assert!(app.services().window_menu(second.id()).is_some());
    let mut shown = 7;
    assert_eq!(unsafe { mimiGetTrayShown(instance.0, &mut shown) }, MIMI_SUCCESS);
    assert!(shown == MIMI_TRUE || shown == MIMI_FALSE);
    assert_eq!(mimiRemoveTray(instance.0), MIMI_SUCCESS);
    app.settle().await;
    assert!(app.services().tray().is_none());
    assert_eq!(mimiDestroyNode(second), MIMI_SUCCESS);
}

#[mitsuami_test::test]
async fn nodes_take_files_and_report_their_size(app: TestApp) {
    let instance = Instance::attach(app.ui());
    let drop_area = make(&instance, MIMI_NODE_KIND_CONTAINER, c"", c"drop");
    let label = make(&instance, MIMI_NODE_KIND_TEXT, c"Drop images here", c"label");
    assert_eq!(append(drop_area, &[label]), MIMI_SUCCESS);
    let extensions = [c"png".as_ptr()];
    let info = MimiFileDropInfo {
        r#type: MIMI_TYPE_FILE_DROP_INFO,
        next: std::ptr::null(),
        flags: 0,
        extensionCount: 1,
        extensions: extensions.as_ptr(),
    };
    assert_eq!(unsafe { mimiSetFileDrop(drop_area, &info) }, MIMI_SUCCESS);
    let mut sized = layout(MIMI_LAYOUT_WIDTH_BIT | MIMI_LAYOUT_HEIGHT_BIT);
    (sized.width, sized.height) = (points(200.0), points(80.0));
    assert_eq!(unsafe { mimiSetLayout(drop_area, &sized) }, MIMI_SUCCESS);
    app.mount(move || Adopt(drop_area));
    heard();
    assert_eq!(mimiSetBoolProperty(drop_area, MIMI_BOOL_PROPERTY_REPORTS_SIZE, MIMI_TRUE), MIMI_SUCCESS);
    assert_eq!(heard(), ["resized drop 200x80"]);
    sized.width = points(240.0);
    assert_eq!(unsafe { mimiSetLayout(drop_area, &sized) }, MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(heard(), ["resized drop 240x80"]);
    assert_eq!(mimiSetBoolProperty(drop_area, MIMI_BOOL_PROPERTY_REPORTS_SIZE, MIMI_FALSE), MIMI_SUCCESS);

    assert_eq!(set_text(drop_area, MIMI_TEXT_PROPERTY_TEST_ID, c"drop-area"), MIMI_SUCCESS);
    app.get_by_test_id("drop-area").drop_files(&["/tmp/a.png"]).await;
    let heard = heard();
    assert!(heard.contains(&"dropped drop a.png".to_string()), "{heard:?}");
    // Dropped paths are the platform's bytes, a name that isn't UTF-8 too.
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        let name = b"/tmp/caf\xe9.png";
        PATH_BYTES.with(|p| p.borrow_mut().clear());
        app.get_by_test_id("drop-area").drop_files(&[std::ffi::OsStr::from_bytes(name)]).await;
        let _ = self::heard();
        assert_eq!(PATH_BYTES.with(|p| p.take()), [name.to_vec()]);
    }
    assert_eq!(unsafe { mimiSetFileDrop(drop_area, std::ptr::null()) }, MIMI_SUCCESS);
    assert!(app.ui().props(drop_area.id()).contains(&Prop::FileDrop(None)));

    // A relaunch, handed to the running app.
    let reopen = mitsuami::core::services::Reopen::new(vec!["--new".into()], None, vec!["/tmp/b.png".into()]);
    app.reopen(reopen).await;
    assert!(self::heard().contains(&"reopened [\"--new\"] [\"/tmp/b.png\"]".to_string()));
    // An argument that isn't UTF-8, as a file's name in one needn't be,
    // reaches the app as it is: on Unix its bytes.
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt;
        let name = b"caf\xe9.txt".to_vec();
        let reopen =
            mitsuami::core::services::Reopen::new(vec![std::ffi::OsString::from_vec(name.clone())], None, Vec::new());
        app.reopen(reopen).await;
        let _ = self::heard();
        assert_eq!(ARG_BYTES.with(|a| a.take()), [name]);
    }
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
    let mut lists: Vec<MimiNode> = Vec::new();
    let mut succeeded = 0;
    for step in 0..steps {
        // Mostly live nodes, sometimes the odd handles.
        let node = if rng.below(8) == 0 { rng.pick(&nodes[..4]) } else { rng.pick(&nodes) };
        let (command, result) = match rng.below(16) {
            0 | 1 => {
                let info = MimiNodeCreateInfo {
                    r#type: if rng.below(10) == 0 { rng.pick(&[0, 99]) } else { MIMI_TYPE_NODE_CREATE_INFO },
                    next: std::ptr::null(),
                    flags: 0,
                    kind: if rng.below(10) == 0 { rng.pick(&[-1, 0, 32, 37, 39]) } else { 1 + rng.below(31) as i32 },
                    // Sometimes made in place, wherever it may or may not go.
                    parent: if rng.below(4) == 0 { node } else { MimiNode::NULL },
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
            5 => ("mimiSetBoolProperty", mimiSetBoolProperty(node, rng.below(35) as i32 - 1, rng.below(3))),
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
            12 => {
                let kinds = [0, 0, 0, 1, 2, 3, 7];
                let items: Vec<MimiMenuItem> = (0..rng.below(5))
                    .map(|i| MimiMenuItem {
                        r#type: if rng.below(20) == 0 { 0 } else { MIMI_TYPE_MENU_ITEM },
                        check: rng.below(6) as i32,
                        role: rng.below(5) as i32,
                        disabled: rng.below(3),
                        ..menu_item(rng.pick(&kinds), i, c"item")
                    })
                    .collect();
                let target = rng.below(6) as i32;
                if rng.below(4) == 0 {
                    let window = if rng.below(2) == 0 { MimiNode::NULL } else { node };
                    ("mimiSetMenuBar", unsafe {
                        mimiSetMenuBar(instance.0, window, items.len() as u32, items.as_ptr())
                    })
                } else {
                    ("mimiSetMenu", unsafe { mimiSetMenu(node, target, items.len() as u32, items.as_ptr()) })
                }
            }
            13 => {
                let extensions = [c"png".as_ptr(), c"".as_ptr()];
                let info = MimiFileDropInfo {
                    r#type: rng.pick(&[MIMI_TYPE_FILE_DROP_INFO, MIMI_TYPE_FILE_DROP_INFO, 0]),
                    next: std::ptr::null(),
                    flags: u64::from(rng.below(5)),
                    extensionCount: rng.below(3),
                    extensions: extensions.as_ptr(),
                };
                let info = if rng.below(4) == 0 { std::ptr::null() } else { &info as *const MimiFileDropInfo };
                ("mimiSetFileDrop", unsafe { mimiSetFileDrop(node, info) })
            }
            14 => {
                let info = MimiTimerCreateInfo {
                    r#type: MIMI_TYPE_TIMER_CREATE_INFO,
                    next: std::ptr::null(),
                    flags: u64::from(rng.below(3)),
                    intervalMilliseconds: rng.below(50),
                    userData: std::ptr::null_mut(),
                };
                let mut timer = MimiTimer(0);
                let made = unsafe { mimiCreateTimer(instance.0, &info, &mut timer) };
                if made == MIMI_SUCCESS && rng.below(2) == 0 {
                    ("mimiDestroyTimer", mimiDestroyTimer(timer))
                } else {
                    ("mimiCreateTimer", made)
                }
            }
            15 => {
                let args = [MimiTranslationArg {
                    name: c"n".as_ptr(),
                    argType: rng.below(4) as i32,
                    string: c"x".as_ptr(),
                    number: odd_number(&mut rng),
                }];
                let mut count = 0;
                let mut buffer = [0 as c_char; 4];
                let id = rng.pick(&[c"greeting", c""]);
                let result = unsafe {
                    mimiTranslate(
                        instance.0,
                        id.as_ptr(),
                        rng.below(2),
                        args.as_ptr(),
                        rng.below(5),
                        &mut count,
                        buffer.as_mut_ptr(),
                    )
                };
                ("mimiTranslate", result)
            }
            // Lists: made, given rows, selected and scrolled, odd keys and
            // all (rows build as they show, during the settles).
            11 if rng.below(3) == 0 => {
                let keys: Vec<u64> = (0..rng.below(6)).map(|_| u64::from(rng.below(8))).collect();
                // Half the time a list, if there is one.
                let node = if !lists.is_empty() && rng.below(2) == 0 { rng.pick(&lists) } else { node };
                match rng.below(4) {
                    0 => {
                        let mut info = list_info(u64::from(rng.below(5)));
                        info.parent = if rng.below(2) == 0 { node } else { MimiNode::NULL };
                        let mut made = MimiNode::NULL;
                        let result = unsafe { mimiCreateList(instance.0, &info, &mut made) };
                        if made != MimiNode::NULL {
                            nodes.push(made);
                            lists.push(made);
                        }
                        ("mimiCreateList", result)
                    }
                    1 => ("mimiSetRows", unsafe { mimiSetRows(node, keys.len() as u32, keys.as_ptr()) }),
                    2 => {
                        ("mimiSetRowSelection", unsafe { mimiSetRowSelection(node, keys.len() as u32, keys.as_ptr()) })
                    }
                    _ => ("mimiScrollToRow", mimiScrollToRow(node, u64::from(rng.below(8)))),
                }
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
    // Translating messages no locale has is one of the odd calls.
    app.take_l10n_errors();
    // Odd enough to fail often, and right often enough to build a tree.
    // (Most random properties go on kinds that don't take them, and most
    // row calls on nodes that aren't lists.)
    assert!(succeeded > steps / 8 && succeeded < steps * 9 / 10, "{succeeded} of {steps} succeeded");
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

/// A tab view's page detached takes its title with it, as one destroyed
/// does; document tabs keep the order the user moved them to when the app
/// chooses one after, and a choice past their tabs waits for them.
#[mitsuami_test::test]
async fn tab_titles_follow_pages_detached_and_tabs_moved(app: TestApp) {
    let instance = Instance::attach(app.ui());
    let tabs = make(&instance, MIMI_NODE_KIND_TABS, c"", c"tabs");
    let one = make(&instance, MIMI_NODE_KIND_CONTAINER, c"", c"one");
    let two = make(&instance, MIMI_NODE_KIND_CONTAINER, c"", c"two");
    let titles = [c"One".as_ptr(), c"Two".as_ptr()];
    assert_eq!(
        unsafe { mimiSetStringsProperty(tabs, MIMI_STRINGS_PROPERTY_TAB_TITLES, 2, titles.as_ptr()) },
        MIMI_SUCCESS
    );
    assert_eq!(append(tabs, &[one, two]), MIMI_SUCCESS);
    assert_eq!(mimiSetIndexProperty(tabs, MIMI_INDEX_PROPERTY_SELECTED, 1), MIMI_SUCCESS);
    let docs = make(&instance, MIMI_NODE_KIND_DOCUMENT_TABS, c"", c"docs");
    let names = [c"A".as_ptr(), c"B".as_ptr(), c"C".as_ptr()];
    assert_eq!(
        unsafe { mimiSetStringsProperty(docs, MIMI_STRINGS_PROPERTY_TAB_TITLES, 3, names.as_ptr()) },
        MIMI_SUCCESS
    );
    assert_eq!(mimiSetBoolProperty(docs, MIMI_BOOL_PROPERTY_TABS_REORDERABLE, MIMI_TRUE), MIMI_SUCCESS);
    let column = make(&instance, MIMI_NODE_KIND_CONTAINER, c"", c"column");
    assert_eq!(append(column, &[tabs, docs]), MIMI_SUCCESS);
    app.mount(move || Adopt(column));
    app.settle().await;

    assert_eq!(mimiDetachNode(two), MIMI_SUCCESS);
    let props = app.ui().props(tabs.id());
    assert!(props.contains(&Prop::TabTitles(vec!["One".into()])), "{props:?}");
    assert!(props.contains(&Prop::SelectedIndex(Some(0))), "{props:?}");
    app.settle().await;
    assert_eq!(mimiDestroyNode(two), MIMI_SUCCESS);

    app.get_by_role(Role::Tab, "A").move_to(2).await;
    let moved: Vec<String> = vec!["B".into(), "C".into(), "A".into()];
    assert!(app.ui().props(docs.id()).contains(&Prop::TabTitles(moved.clone())));
    assert_eq!(mimiSetIndexProperty(docs, MIMI_INDEX_PROPERTY_SELECTED, 0), MIMI_SUCCESS);
    assert!(app.ui().props(docs.id()).contains(&Prop::TabTitles(moved)));
    let first = |node: MimiNode| {
        let (mut count, mut written) = (0, 0);
        let mut buffer = [0 as c_char; 8];
        assert_eq!(
            unsafe {
                mimiGetStringsProperty(
                    node,
                    MIMI_STRINGS_PROPERTY_TAB_TITLES,
                    0,
                    &mut count,
                    8,
                    &mut written,
                    buffer.as_mut_ptr(),
                )
            },
            MIMI_SUCCESS
        );
        (count, unsafe { c_text(buffer.as_ptr()) })
    };
    assert_eq!(first(docs), (3, "B".to_string()));

    // The backend is only ever asked for a tab there is; the app reads
    // back what it chose, as a tab view's.
    assert_eq!(mimiSetIndexProperty(docs, MIMI_INDEX_PROPERTY_SELECTED, 5), MIMI_SUCCESS);
    assert!(app.ui().props(docs.id()).iter().any(|p| matches!(p, Prop::SelectedIndex(Some(i)) if *i < 3)));
    let (mut set, mut index) = (MIMI_FALSE, -1);
    assert_eq!(unsafe { mimiGetIndexProperty(docs, MIMI_INDEX_PROPERTY_SELECTED, &mut set, &mut index) }, MIMI_SUCCESS);
    assert_eq!((set, index), (MIMI_TRUE, 5));
    app.settle().await;
    let six = [c"1".as_ptr(), c"2".as_ptr(), c"3".as_ptr(), c"4".as_ptr(), c"5".as_ptr(), c"6".as_ptr()];
    assert_eq!(
        unsafe { mimiSetStringsProperty(docs, MIMI_STRINGS_PROPERTY_TAB_TITLES, 6, six.as_ptr()) },
        MIMI_SUCCESS
    );
    assert!(app.ui().props(docs.id()).contains(&Prop::SelectedIndex(Some(5))));
    app.settle().await;
}

thread_local! {
    /// The `userData` each row built was given.
    static BUILT_WITH: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

unsafe extern "C" fn build_noting_user(_list: MimiNode, _row: MimiNode, _key: MimiRowKey, user: *mut c_void) {
    BUILT_WITH.with(|b| b.borrow_mut().push(unsafe { tag(user) }));
}

/// A row is built with its list's `userData` as it is then: what
/// `mimiSetNodeUserData` set replaces what it was made with, which the
/// app may have freed.
#[mitsuami_test::test]
async fn rows_are_built_with_the_lists_user_data_as_it_is_now(app: TestApp) {
    let instance = Instance::attach(app.ui());
    let mut sized = layout(MIMI_LAYOUT_HEIGHT_BIT);
    sized.height = points(200.0);
    let mut info = list_info(0);
    info.next = (&sized as *const MimiLayoutInfo).cast();
    info.pfnBuildRow = Some(build_noting_user);
    let mut list = MimiNode::NULL;
    assert_eq!(unsafe { mimiCreateList(instance.0, &info, &mut list) }, MIMI_SUCCESS);
    assert_eq!(mimiSetNodeUserData(list, c"renamed".as_ptr() as *mut c_void), MIMI_SUCCESS);
    app.mount(move || Adopt(list));
    let keys = [1u64, 2];
    assert_eq!(unsafe { mimiSetRows(list, 2, keys.as_ptr()) }, MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(BUILT_WITH.with(|b| b.take()), ["renamed", "renamed"]);
}

thread_local! {
    /// The instance a posted callback makes a timer in, and what that
    /// returned.
    static POSTED_TO: std::cell::Cell<MimiInstance> = const { std::cell::Cell::new(MimiInstance(0)) };
    static TIMER_MADE: std::cell::Cell<Option<MimiResult>> = const { std::cell::Cell::new(None) };
}

unsafe extern "C" fn make_a_timer(_user: *mut c_void) {
    let info = MimiTimerCreateInfo {
        r#type: MIMI_TYPE_TIMER_CREATE_INFO,
        next: std::ptr::null(),
        flags: 0,
        intervalMilliseconds: 10,
        userData: std::ptr::null_mut(),
    };
    let mut timer = MimiTimer(0);
    TIMER_MADE.set(Some(unsafe { mimiCreateTimer(POSTED_TO.get(), &info, &mut timer) }));
}

/// What was posted is delivered as the instance ends, whether its run
/// ended or it was destroyed without; what it starts then would get its
/// answer after the instance's last event, or never: refused.
#[mitsuami_test::test]
async fn posts_are_delivered_as_the_instance_ends_and_start_nothing(app: TestApp) {
    let instance = Instance::attach(app.ui());
    POSTED_TO.set(instance.0);
    TIMER_MADE.set(None);
    assert_eq!(mimiPostCallback(instance.0, Some(make_a_timer), std::ptr::null_mut()), MIMI_SUCCESS);
    assert_eq!(host::detach(instance.0), MIMI_SUCCESS);
    assert_eq!(TIMER_MADE.get(), Some(MIMI_ERROR_CALL_ORDER_INVALID));
    drop(instance);
    messages();

    // Destroyed with its run going on, as a host that runs the Ui itself
    // and doesn't detach.
    let instance = Instance::attach(app.ui());
    POSTED_TO.set(instance.0);
    TIMER_MADE.set(None);
    assert_eq!(mimiPostCallback(instance.0, Some(make_a_timer), std::ptr::null_mut()), MIMI_SUCCESS);
    drop(instance);
    assert_eq!(TIMER_MADE.get(), Some(MIMI_ERROR_CALL_ORDER_INVALID));
    messages();
}

/// An instance attached to a `Ui` another was destroyed on gets its own
/// posts: the one before's task doesn't take them.
#[mitsuami_test::test]
async fn an_instance_after_another_on_its_ui_hears_its_own_posts(app: TestApp) {
    let first = Instance::attach(app.ui());
    app.settle().await;
    drop(first);
    let instance = Instance::attach(app.ui());
    assert_eq!(mimiPostEvent(instance.0, c"second".as_ptr() as *mut c_void), MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(heard(), ["posted second"]);
    // Attached once: twice, it would hear each event twice.
    assert_eq!(host::attach(instance.0, app.ui()), MIMI_ERROR_CALL_ORDER_INVALID);
    assert!(last_message().contains("[MIMI-attach-attached]"));
    assert_eq!(mimiPostEvent(instance.0, c"once".as_ptr() as *mut c_void), MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(heard(), ["posted once"]);
}

thread_local! {
    /// The instance a drawing posts to, what posting returned, and how
    /// many drawings came.
    static DRAWN_IN: std::cell::Cell<MimiInstance> = const { std::cell::Cell::new(MimiInstance(0)) };
    static POSTED_FROM_DRAWING: std::cell::Cell<MimiResult> = const { std::cell::Cell::new(MIMI_SUCCESS) };
    static DRAWINGS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Draws nothing, and posts what it can't do while drawing.
unsafe extern "C" fn draw_and_post(_node: MimiNode, _canvas: MimiCanvas, _size: MimiExtent2Df, _user: *mut c_void) {
    DRAWINGS.set(DRAWINGS.get() + 1);
    POSTED_FROM_DRAWING.set(mimiPostEvent(DRAWN_IN.get(), c"from a drawing".as_ptr() as *mut c_void));
}

/// A draw callback may post, which only queues; and once its node is gone
/// to the app (the run ended), it isn't called, though the platform
/// still shows the node.
#[mitsuami_test::test]
async fn a_drawing_may_post_and_isnt_asked_for_once_its_node_is_gone(app: TestApp) {
    use mitsuami::core::Length;
    let instance = Instance::attach(app.ui());
    DRAWN_IN.set(instance.0);
    let info = MimiDrawnCreateInfo {
        r#type: MIMI_TYPE_DRAWN_CREATE_INFO,
        next: std::ptr::null(),
        flags: 0,
        parent: MimiNode::NULL,
        userData: c"drawn".as_ptr() as *mut c_void,
        size: MimiExtent2Df { width: 100.0, height: 20.0 },
        actionFlags: 0,
        pfnDraw: Some(draw_and_post),
    };
    let mut drawn = MimiNode::NULL;
    assert_eq!(unsafe { mimiCreateDrawn(instance.0, &info, &mut drawn) }, MIMI_SUCCESS);
    let column = make(&instance, MIMI_NODE_KIND_CONTAINER, c"", c"column");
    let mut row = layout(MIMI_LAYOUT_DIRECTION_BIT);
    row.direction = MIMI_LAYOUT_DIRECTION_ROW;
    assert_eq!(unsafe { mimiSetLayout(column, &row) }, MIMI_SUCCESS);
    assert_eq!(append(column, &[drawn]), MIMI_SUCCESS);
    DRAWINGS.set(0);
    POSTED_FROM_DRAWING.set(MIMI_ERROR_RUNTIME_FAILURE);
    app.mount(move || Adopt(column));
    app.settle().await;
    assert!(DRAWINGS.get() > 0);
    assert_eq!(POSTED_FROM_DRAWING.get(), MIMI_SUCCESS, "{:?}", messages());
    app.settle().await;
    assert!(heard().contains(&"posted from a drawing".to_string()));

    // A new size draws it again, while it's the app's.
    let drawings = DRAWINGS.get();
    app.ui().update_style(drawn.id(), |s| s.width = Length::Px(80.0));
    app.settle().await;
    assert!(DRAWINGS.get() > drawings);

    // Not once the run has ended and its NODE_DESTROYED came.
    assert_eq!(host::detach(instance.0), MIMI_SUCCESS);
    assert!(heard().contains(&"destroyed drawn".to_string()));
    let drawings = DRAWINGS.get();
    app.ui().update_style(drawn.id(), |s| s.width = Length::Px(60.0));
    app.settle().await;
    assert_eq!(DRAWINGS.get(), drawings);
    messages();
}

thread_local! {
    /// A node whose NODE_DESTROYED destroys the instance in the app's
    /// callback, and the nodes a listener heard NODE_DESTROYED for.
    static DESTROY_INSTANCE_ON: std::cell::Cell<Option<(MimiNode, MimiInstance)>> =
        const { std::cell::Cell::new(None) };
    static LISTENED_GONE: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
}

unsafe extern "C" fn note_gone(event: *const MimiEventDataBaseHeader, _user: *mut c_void) {
    if unsafe { (*event).r#type } == MIMI_TYPE_EVENT_DATA_NODE_DESTROYED {
        let node = unsafe { (*(event as *const MimiEventDataNodeDestroyed)).node };
        LISTENED_GONE.with(|l| l.borrow_mut().push(node.0));
    }
}

/// An attached instance destroyed from a node's NODE_DESTROYED: that
/// node's listener heard it once, and the others hear their nodes' end.
#[mitsuami_test::test]
async fn an_instance_destroyed_from_node_destroyed_tells_each_listener_once(app: TestApp) {
    let messenger = messenger();
    let info = create_info(&messenger);
    let mut handle = MimiInstance(0);
    assert_eq!(unsafe { mimiCreateInstance(&info, &mut handle) }, MIMI_SUCCESS);
    assert_eq!(host::attach(handle, app.ui()), MIMI_SUCCESS);
    // Destroyed by the test's callback, not by a drop.
    let instance = std::mem::ManuallyDrop::new(Instance(handle));
    let first = make(&instance, MIMI_NODE_KIND_TEXT, c"a", c"first");
    let second = make(&instance, MIMI_NODE_KIND_TEXT, c"b", c"second");
    for node in [first, second] {
        assert_eq!(mimiAddNodeListener(node, Some(note_gone), std::ptr::null_mut()), MIMI_SUCCESS);
    }
    LISTENED_GONE.with(|l| l.borrow_mut().clear());
    DESTROY_INSTANCE_ON.set(Some((first, handle)));
    assert_eq!(mimiDestroyNode(first), MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(DESTROY_INSTANCE_ON.get(), None);
    assert_eq!(LISTENED_GONE.with(|l| l.take()), [first.0, second.0]);
    heard();
    messages();
}

thread_local! {
    /// The node a run's end lets a NODE_DESTROYED handler set and read,
    /// the one it destroys, and what its calls returned.
    static AT_END: std::cell::Cell<(MimiNode, MimiNode)> = const { std::cell::Cell::new((MimiNode::NULL, MimiNode::NULL)) };
    static AT_END_RESULTS: RefCell<Vec<(&'static str, MimiResult)>> = const { RefCell::new(Vec::new()) };
}

/// What an app does as it hears its node end: it undoes what it set
/// elsewhere, as a Rust view's cleanup does.
unsafe extern "C" fn undo_at_end(event: *const MimiEventDataBaseHeader, _user: *mut c_void) {
    if unsafe { (*event).r#type } != MIMI_TYPE_EVENT_DATA_NODE_DESTROYED {
        return;
    }
    let instance = unsafe { (*(event as *const MimiEventDataNodeDestroyed)).instance };
    let (other, extra) = AT_END.get();
    let mut results = Vec::new();
    results.push(("set", unsafe { mimiSetTextProperty(other, MIMI_TEXT_PROPERTY_TEXT, c"undone".as_ptr()) }));
    let mut count = 0;
    let read = unsafe { mimiGetTextProperty(other, MIMI_TEXT_PROPERTY_TEXT, 0, &mut count, std::ptr::null_mut()) };
    results.push(("read", if count == 7 { read } else { MIMI_ERROR_RUNTIME_FAILURE }));
    results.push(("destroy", mimiDestroyNode(extra)));
    // What would outlive the run isn't made.
    let info = MimiNodeCreateInfo {
        r#type: MIMI_TYPE_NODE_CREATE_INFO,
        next: std::ptr::null(),
        flags: 0,
        kind: MIMI_NODE_KIND_TEXT,
        parent: MimiNode::NULL,
        userData: std::ptr::null_mut(),
        text: std::ptr::null(),
    };
    let mut node = MimiNode::NULL;
    results.push(("create", unsafe { mimiCreateNode(instance, &info, &mut node) }));
    AT_END_RESULTS.with(|r| r.borrow_mut().extend(results));
}

/// As a run ends, a node's NODE_DESTROYED handler still reaches the nodes
/// that haven't heard theirs, as a Rust app's cleanups reach the `Ui`: it
/// sets, reads and destroys them. It makes none, and after the last
/// NODE_DESTROYED nothing reaches them.
#[mitsuami_test::test]
async fn a_run_s_end_lets_node_destroyed_reach_the_nodes_left(app: TestApp) {
    let instance = Instance::attach(app.ui());
    // Newest first: the listening node hears its end before the others.
    let other = make(&instance, MIMI_NODE_KIND_TEXT, c"set", c"other");
    let extra = make(&instance, MIMI_NODE_KIND_TEXT, c"x", c"extra");
    let listening = make(&instance, MIMI_NODE_KIND_TEXT, c"l", c"listening");
    assert_eq!(mimiAddNodeListener(listening, Some(undo_at_end), std::ptr::null_mut()), MIMI_SUCCESS);
    AT_END.set((other, extra));
    AT_END_RESULTS.with(|r| r.borrow_mut().clear());
    app.settle().await;
    assert_eq!(host::detach(instance.0), MIMI_SUCCESS);
    assert_eq!(
        AT_END_RESULTS.with(|r| r.take()),
        [
            ("set", MIMI_SUCCESS),
            ("read", MIMI_SUCCESS),
            ("destroy", MIMI_SUCCESS),
            ("create", MIMI_ERROR_CALL_ORDER_INVALID)
        ]
    );
    assert!(messages().iter().any(|m| m.contains("[MIMI-CreateNode-ending]")), "the create was refused as ending");
    // Every node heard its end once, the one destroyed meanwhile too.
    let gone = heard();
    for tag in ["listening", "extra", "other"] {
        assert_eq!(gone.iter().filter(|h| **h == format!("destroyed {tag}")).count(), 1, "{tag}: {gone:?}");
    }
    let mut count = 0;
    assert_eq!(
        unsafe { mimiGetTextProperty(other, MIMI_TEXT_PROPERTY_TEXT, 0, &mut count, std::ptr::null_mut()) },
        MIMI_ERROR_CALL_ORDER_INVALID
    );
    messages();
}

/// A window's size is a size: a screen's fraction has both sides, and no
/// length is past what a layout holds.
#[mitsuami_test::test]
async fn window_and_drawn_sizes_are_sizes(app: TestApp) {
    let instance = Instance::attach(app.ui());
    let mut info = MimiWindowCreateInfo {
        r#type: MIMI_TYPE_WINDOW_CREATE_INFO,
        next: std::ptr::null(),
        flags: 0,
        userData: std::ptr::null_mut(),
        title: c"Sized".as_ptr(),
        size: MimiExtent2Df { width: 0.5, height: 0.0 },
        sizing: MIMI_WINDOW_SIZING_SCREEN_FRACTION,
    };
    let mut window = MimiNode::NULL;
    assert_eq!(unsafe { mimiCreateWindow(instance.0, &info, &mut window) }, MIMI_ERROR_VALIDATION_FAILURE);
    assert!(last_message().contains("[MIMI-CreateWindow-createInfo-size-empty]"));
    (info.size, info.sizing) = (MimiExtent2Df { width: 3e38, height: 200.0 }, MIMI_WINDOW_SIZING_FIXED);
    assert_eq!(unsafe { mimiCreateWindow(instance.0, &info, &mut window) }, MIMI_ERROR_VALIDATION_FAILURE);
    assert!(last_message().contains("[MIMI-CreateWindow-createInfo-size-range]"));
    info.size = MimiExtent2Df { width: 0.5, height: 0.5 };
    info.sizing = MIMI_WINDOW_SIZING_SCREEN_FRACTION;
    assert_eq!(unsafe { mimiCreateWindow(instance.0, &info, &mut window) }, MIMI_SUCCESS);
    let huge = MimiExtent2Df { width: 1e8, height: 100.0 };
    assert_eq!(mimiSetWindowSize(window, huge), MIMI_ERROR_VALIDATION_FAILURE);
    assert_eq!(mimiSetWindowMinSize(window, huge), MIMI_ERROR_VALIDATION_FAILURE);
    let drawn = MimiDrawnCreateInfo {
        r#type: MIMI_TYPE_DRAWN_CREATE_INFO,
        next: std::ptr::null(),
        flags: 0,
        parent: MimiNode::NULL,
        userData: std::ptr::null_mut(),
        size: huge,
        actionFlags: 0,
        pfnDraw: Some(draw_and_post),
    };
    let mut node = MimiNode::NULL;
    assert_eq!(unsafe { mimiCreateDrawn(instance.0, &drawn, &mut node) }, MIMI_ERROR_VALIDATION_FAILURE);
    assert!(last_message().contains("[MIMI-CreateDrawn-createInfo-size-range]"));
    heard();
}

mitsuami_test::main!();
