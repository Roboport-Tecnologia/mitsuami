//! An extension that isn't in the library: a plug-in, written on `mimi*`
//! calls alone, registers itself as the process runs and is then listed,
//! enabled and found as the library's own are. It hears its nodes' events
//! before the app does, with data of its own, says what it has to say to
//! the debug messenger, sends its own events, and makes requests that
//! answer exactly once.

use std::cell::RefCell;
use std::ffi::{CStr, CString, c_char, c_void};

use mitsuami::core::{NodeId, Ui, View};
use mitsuami_ffi::*;
use mitsuami_test::prelude::*;

// The library's own list: none. What's here is registered as it runs.
mitsuami_ffi::extensions![];

/// The plug-in: a counted field (a text input in a column, with how many
/// characters it has under it), and a request that's answered later. It
/// makes no call but the C API's.
#[allow(non_snake_case)]
mod plugin {
    use super::*;

    pub const NAME: &CStr = c"MIMI_XTEST_counted";
    /// An extension the plug-in builds on, where the library has it.
    pub const HELPER: &CStr = c"MIMI_XTEST_helper";
    pub const NUMBER: u32 = 12345;
    pub const BASE: MimiStructureType = 1_000_000_000 + (NUMBER as i32 - 1) * 1000;
    /// The count changed: a node event.
    pub const MIMI_TYPE_EVENT_DATA_COUNTED_XTEST: MimiStructureType = BASE + 101;
    /// `mimiCountLaterXTEST`'s answer.
    pub const MIMI_TYPE_EVENT_DATA_COUNT_ANSWERED_XTEST: MimiStructureType = BASE + 200;

    #[repr(C)]
    pub struct MimiEventDataCountedXTEST {
        pub r#type: MimiStructureType,
        pub next: *const c_void,
        pub node: MimiNode,
        pub nodeUserData: *mut c_void,
        pub count: u32,
    }

    #[repr(C)]
    pub struct MimiEventDataCountAnsweredXTEST {
        pub r#type: MimiStructureType,
        pub next: *const c_void,
        pub request: MimiRequest,
        pub userData: *mut c_void,
        pub outcome: MimiRequestOutcome,
        pub count: u32,
    }

    /// What the plug-in keeps for a column: its listener's data.
    struct Counted {
        instance: MimiInstance,
        column: MimiNode,
        user: *mut c_void,
        label: MimiNode,
    }

    thread_local! {
        /// What the plug-in's callbacks were told, for the tests.
        pub static SEEN: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    fn enabled(instance: MimiInstance) -> bool {
        let mut on = MIMI_FALSE;
        unsafe { mimiIsExtensionEnabled(instance, NAME.as_ptr(), &mut on) == MIMI_SUCCESS && on == MIMI_TRUE }
    }

    fn node(instance: MimiInstance, kind: MimiNodeKind, parent: MimiNode, user: *mut c_void) -> MimiNode {
        let info = MimiNodeCreateInfo {
            r#type: MIMI_TYPE_NODE_CREATE_INFO,
            next: std::ptr::null(),
            flags: 0,
            kind,
            parent,
            userData: user,
            text: std::ptr::null(),
        };
        let mut node = MimiNode::NULL;
        assert_eq!(unsafe { mimiCreateNode(instance, &info, &mut node) }, MIMI_SUCCESS);
        node
    }

    /// Hears the field: the label follows what's typed, and the app is
    /// told the count, about the column.
    unsafe extern "C" fn on_field(event: *const MimiEventDataBaseHeader, user: *mut c_void) {
        let counted = unsafe { &*(user as *const Counted) };
        match unsafe { (*event).r#type } {
            MIMI_TYPE_EVENT_DATA_TEXT_CHANGED => {
                let text = unsafe { CStr::from_ptr((*(event as *const MimiEventDataTextChanged)).text) };
                let count = text.to_string_lossy().chars().count() as u32;
                let shown = CString::new(count.to_string()).unwrap();
                assert_eq!(
                    unsafe { mimiSetTextProperty(counted.label, MIMI_TEXT_PROPERTY_TEXT, shown.as_ptr()) },
                    MIMI_SUCCESS
                );
                SEEN.with(|s| s.borrow_mut().push(format!("field text {count}")));
                let told = MimiEventDataCountedXTEST {
                    r#type: MIMI_TYPE_EVENT_DATA_COUNTED_XTEST,
                    next: std::ptr::null(),
                    node: counted.column,
                    nodeUserData: counted.user,
                    count,
                };
                assert_eq!(unsafe { mimiEmitEvent(counted.instance, (&raw const told).cast()) }, MIMI_SUCCESS);
            }
            MIMI_TYPE_EVENT_DATA_NODE_DESTROYED => SEEN.with(|s| s.borrow_mut().push("field destroyed".into())),
            _ => {}
        }
    }

    /// Hears the column: its state goes with it.
    unsafe extern "C" fn on_column(event: *const MimiEventDataBaseHeader, user: *mut c_void) {
        if unsafe { (*event).r#type } == MIMI_TYPE_EVENT_DATA_NODE_DESTROYED {
            drop(unsafe { Box::from_raw(user as *mut Counted) });
            SEEN.with(|s| s.borrow_mut().push("column destroyed, state freed".into()));
        }
    }

    pub unsafe extern "C" fn mimiCreateCountedXTEST(
        instance: MimiInstance,
        userData: *mut c_void,
        fieldUserData: *mut c_void,
        column: *mut MimiNode,
        field: *mut MimiNode,
    ) -> MimiResult {
        if !enabled(instance) {
            return MIMI_ERROR_FUNCTION_UNSUPPORTED;
        }
        let made = node(instance, MIMI_NODE_KIND_CONTAINER, MimiNode::NULL, userData);
        let input = node(instance, MIMI_NODE_KIND_TEXT_INPUT, made, fieldUserData);
        let label = node(instance, MIMI_NODE_KIND_TEXT, made, std::ptr::null_mut());
        unsafe { mimiSetTextProperty(label, MIMI_TEXT_PROPERTY_TEXT, c"0".as_ptr()) };
        let state = Box::into_raw(Box::new(Counted { instance, column: made, user: userData, label }));
        assert_eq!(mimiAddNodeListener(input, Some(on_field), state.cast()), MIMI_SUCCESS);
        assert_eq!(mimiAddNodeListener(made, Some(on_column), state.cast()), MIMI_SUCCESS);
        unsafe {
            *column = made;
            *field = input;
        }
        MIMI_SUCCESS
    }

    unsafe extern "C" fn on_cancelled(request: MimiRequest, data: *mut c_void) {
        SEEN.with(|s| s.borrow_mut().push(format!("request {} cancelled, data {}", request.0, data as usize)));
    }

    /// A request about `of` (or none), answered when the test says.
    pub unsafe extern "C" fn mimiCountLaterXTEST(
        instance: MimiInstance,
        of: MimiNode,
        userData: *mut c_void,
        request: *mut MimiRequest,
    ) -> MimiResult {
        if !enabled(instance) {
            return MIMI_ERROR_FUNCTION_UNSUPPORTED;
        }
        let info = MimiRequestCreateInfo {
            r#type: MIMI_TYPE_REQUEST_CREATE_INFO,
            next: std::ptr::null(),
            flags: 0,
            node: of,
            userData,
            answerType: MIMI_TYPE_EVENT_DATA_COUNT_ANSWERED_XTEST,
            answerSize: std::mem::size_of::<MimiEventDataCountAnsweredXTEST>() as u32,
            pfnCancelled: Some(on_cancelled),
            extensionData: 7 as *mut c_void,
        };
        unsafe { mimiCreateRequest(instance, &info, request) }
    }

    /// The plug-in has its answer.
    pub fn answer(request: MimiRequest, user: *mut c_void, count: u32) -> MimiResult {
        let answer = MimiEventDataCountAnsweredXTEST {
            r#type: MIMI_TYPE_EVENT_DATA_COUNT_ANSWERED_XTEST,
            next: std::ptr::null(),
            request,
            userData: user,
            outcome: MIMI_REQUEST_OUTCOME_COMPLETED,
            count,
        };
        unsafe { mimiAnswerRequest(request, (&raw const answer).cast()) }
    }

    pub fn registration(
        name: &CStr,
        number: u32,
        functions: &[MimiExtensionFunction],
    ) -> MimiExtensionRegistrationInfo {
        MimiExtensionRegistrationInfo {
            r#type: MIMI_TYPE_EXTENSION_REGISTRATION_INFO,
            next: std::ptr::null(),
            flags: 0,
            apiVersion: mimiGetApiVersion(),
            extensionName: name.as_ptr(),
            extensionVersion: 2,
            extensionNumber: number,
            requiredExtensionCount: 0,
            requiredExtensionNames: std::ptr::null(),
            functionCount: functions.len() as u32,
            functions: functions.as_ptr(),
            usedExtensionCount: 0,
            usedExtensionNames: std::ptr::null(),
            pfnInstanceEnding: None,
        }
    }

    /// The instance is ending: the plug-in says so, and that its calls
    /// still work (its column is still valid).
    unsafe extern "C" fn on_ending(instance: MimiInstance) {
        let _ = instance;
        SEEN.with(|s| s.borrow_mut().push("instance ending".to_string()));
    }

    pub fn functions() -> [MimiExtensionFunction; 2] {
        let erase = |f: *const ()| unsafe { std::mem::transmute::<*const (), PFN_mimiVoidFunction>(f) };
        [
            MimiExtensionFunction {
                name: c"mimiCreateCountedXTEST".as_ptr(),
                pfnFunction: erase(mimiCreateCountedXTEST as *const ()),
            },
            MimiExtensionFunction {
                name: c"mimiCountLaterXTEST".as_ptr(),
                pfnFunction: erase(mimiCountLaterXTEST as *const ()),
            },
        ]
    }

    /// Registers it, the first time: it's the process's from then on.
    pub fn register() {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| {
            // What it builds on where the library has it: one that's
            // there (registered after it), one that isn't.
            let functions = functions();
            let uses = [HELPER.as_ptr(), c"MIMI_XTEST_absent".as_ptr()];
            let mut info = registration(NAME, NUMBER, &functions);
            (info.usedExtensionCount, info.usedExtensionNames) = (2, uses.as_ptr());
            info.pfnInstanceEnding = Some(on_ending);
            assert_eq!(unsafe { mimiRegisterExtension(&info) }, MIMI_SUCCESS);
            let helper = registration(HELPER, NUMBER + 2, &[]);
            assert_eq!(unsafe { mimiRegisterExtension(&helper) }, MIMI_SUCCESS);
        });
    }
}

thread_local! {
    static HEARD: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

static MESSAGES: std::sync::Mutex<Vec<(MimiDebugMessageSeverityFlags, String)>> = std::sync::Mutex::new(Vec::new());

unsafe fn tag(user: *mut c_void) -> String {
    if user.is_null() { "-".into() } else { unsafe { CStr::from_ptr(user as *const c_char) }.to_string_lossy().into() }
}

unsafe extern "C" fn on_event(event: *const MimiEventDataBaseHeader, _user: *mut c_void) {
    macro_rules! cast {
        ($ty:ty) => {
            &*(event as *const $ty)
        };
    }
    let heard = unsafe {
        match (*event).r#type {
            MIMI_TYPE_EVENT_DATA_NODE_DESTROYED => {
                format!("destroyed {}", tag(cast!(MimiEventDataNodeDestroyed).nodeUserData))
            }
            MIMI_TYPE_EVENT_DATA_TEXT_CHANGED => {
                let e = cast!(MimiEventDataTextChanged);
                format!("text {} {}", tag(e.nodeUserData), CStr::from_ptr(e.text).to_string_lossy())
            }
            MIMI_TYPE_EVENT_DATA_MENU_ITEM_CHOSEN => {
                let e = cast!(MimiEventDataMenuItemChosen);
                format!("app chose {} in menu {}", e.itemId, e.menu)
            }
            plugin::MIMI_TYPE_EVENT_DATA_COUNTED_XTEST => {
                let e = cast!(plugin::MimiEventDataCountedXTEST);
                format!("counted {} {}", tag(e.nodeUserData), e.count)
            }
            plugin::MIMI_TYPE_EVENT_DATA_COUNT_ANSWERED_XTEST => {
                let e = cast!(plugin::MimiEventDataCountAnsweredXTEST);
                // Found as any answer is, by its number.
                let mut header: MimiEventDataRequestHeader = std::mem::zeroed();
                assert_eq!(mimiGetEventRequest(event, &mut header), MIMI_SUCCESS);
                assert_eq!(header.request, e.request);
                format!("count answered {} outcome {} count {}", tag(e.userData), e.outcome, e.count)
            }
            _ => return,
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
    let text = |p: *const c_char| unsafe { CStr::from_ptr(p) }.to_string_lossy().to_string();
    let mut line = format!("{}: {} [{}]", text(data.functionName), text(data.message), text(data.messageId));
    if data.node != MimiNode::NULL {
        line += &format!(" (node {}", data.node.0);
        if !data.nodeName.is_null() {
            line += &format!(" {:?}", text(data.nodeName));
        }
        line.push(')');
    }
    MESSAGES.lock().unwrap().push((severity, line));
}

fn heard() -> Vec<String> {
    HEARD.with(|h| std::mem::take(&mut *h.borrow_mut()))
}

fn seen() -> Vec<String> {
    plugin::SEEN.with(|s| std::mem::take(&mut *s.borrow_mut()))
}

fn messages() -> Vec<String> {
    std::mem::take(&mut *MESSAGES.lock().unwrap()).into_iter().map(|(_, line)| line).collect()
}

fn last_message() -> String {
    messages().pop().unwrap_or_default()
}

/// The instance, attached to the test's `Ui`, destroyed with the test.
struct Instance(MimiInstance);

impl Instance {
    /// With the extensions named enabled, and a messenger that hears
    /// warnings and errors.
    fn attach(ui: &Ui, extensions: &[&CStr]) -> Instance {
        let messenger = MimiDebugMessengerCreateInfo {
            r#type: MIMI_TYPE_DEBUG_MESSENGER_CREATE_INFO,
            next: std::ptr::null(),
            messageSeverities: 0,
            pfnUserCallback: Some(on_message),
            userData: std::ptr::null_mut(),
        };
        let names: Vec<*const c_char> = extensions.iter().map(|n| n.as_ptr()).collect();
        let info = MimiInstanceCreateInfo {
            r#type: MIMI_TYPE_INSTANCE_CREATE_INFO,
            next: (&raw const messenger).cast(),
            flags: 0,
            applicationInfo: MimiApplicationInfo {
                id: c"com.example.Test".as_ptr(),
                name: c"Test".as_ptr(),
                apiVersion: mimiGetApiVersion(),
            },
            iconName: std::ptr::null(),
            iconFile: std::ptr::null(),
            enabledExtensionCount: names.len() as u32,
            enabledExtensionNames: names.as_ptr(),
            pfnEventCallback: Some(on_event),
            userData: std::ptr::null_mut(),
        };
        let mut instance = MimiInstance(0);
        assert_eq!(unsafe { mimiCreateInstance(&info, &mut instance) }, MIMI_SUCCESS, "{:?}", messages());
        assert_eq!(host::attach(instance, ui), MIMI_SUCCESS);
        heard();
        seen();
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

/// The plug-in's counted field, tagged in the app's events.
fn counted(instance: &Instance, column: &'static CStr, field: &'static CStr) -> (MimiNode, MimiNode) {
    let (mut made, mut input) = (MimiNode::NULL, MimiNode::NULL);
    let result = unsafe {
        plugin::mimiCreateCountedXTEST(
            instance.0,
            column.as_ptr() as *mut c_void,
            field.as_ptr() as *mut c_void,
            &mut made,
            &mut input,
        )
    };
    assert_eq!(result, MIMI_SUCCESS, "{:?}", messages());
    assert_eq!(unsafe { mimiSetTextProperty(input, MIMI_TEXT_PROPERTY_A11Y_LABEL, c"Name".as_ptr()) }, MIMI_SUCCESS);
    (made, input)
}

#[mitsuami_test::test]
async fn a_plug_in_registers_and_is_listed_enabled_and_found(app: TestApp) {
    let functions = plugin::functions();
    let register = |name: &CStr, number: u32| {
        let info = plugin::registration(name, number, &functions);
        unsafe { mimiRegisterExtension(&info) }
    };
    // A name is MIMI_<TAG>_<name>.
    assert_eq!(register(c"counted", 12000), MIMI_ERROR_VALIDATION_FAILURE);
    assert_eq!(register(c"MIMI_xtest_counted", 12000), MIMI_ERROR_VALIDATION_FAILURE);
    // An unreserved number goes with a tag that starts with X, and no
    // other does.
    assert_eq!(register(c"MIMI_TEST_counted", 12000), MIMI_ERROR_VALIDATION_FAILURE);
    assert_eq!(register(c"MIMI_XTEST_counted", 900), MIMI_ERROR_VALIDATION_FAILURE);
    assert_eq!(register(c"MIMI_XTEST_counted", 0), MIMI_ERROR_VALIDATION_FAILURE);
    // Its functions are its tag's.
    let stray = [MimiExtensionFunction { name: c"mimiCreateNode".as_ptr(), pfnFunction: functions[0].pfnFunction }];
    let info = plugin::registration(plugin::NAME, plugin::NUMBER, &stray);
    assert_eq!(unsafe { mimiRegisterExtension(&info) }, MIMI_ERROR_VALIDATION_FAILURE);
    // A plug-in is loaded by its file's whole path: a bare name would be
    // looked for wherever the system looks, and none is the program.
    assert_eq!(unsafe { mimiLoadExtensionLibrary(c"libmimi_nothing.so".as_ptr()) }, MIMI_ERROR_VALIDATION_FAILURE);
    assert_eq!(unsafe { mimiLoadExtensionLibrary(std::ptr::null()) }, MIMI_ERROR_VALIDATION_FAILURE);
    // What it requires is an extension's name.
    let bogus = [c"bogus".as_ptr()];
    let mut info = plugin::registration(plugin::NAME, plugin::NUMBER, &functions);
    info.requiredExtensionCount = 1;
    info.requiredExtensionNames = bogus.as_ptr();
    assert_eq!(unsafe { mimiRegisterExtension(&info) }, MIMI_ERROR_VALIDATION_FAILURE);
    // Written against a newer API than the library's, or another major.
    let mut newer = plugin::registration(plugin::NAME, plugin::NUMBER, &functions);
    newer.apiVersion = mimiGetApiVersion() + (1 << 32);
    assert_eq!(unsafe { mimiRegisterExtension(&newer) }, MIMI_ERROR_API_VERSION_UNSUPPORTED);
    newer.apiVersion = mimiGetApiVersion() + (1 << 48);
    assert_eq!(unsafe { mimiRegisterExtension(&newer) }, MIMI_ERROR_API_VERSION_UNSUPPORTED);

    plugin::register();
    // Once: its name is taken, and so is its number.
    assert_eq!(register(plugin::NAME, 12346), MIMI_ERROR_LIMIT_REACHED);
    assert_eq!(register(c"MIMI_XTEST_other", plugin::NUMBER), MIMI_ERROR_LIMIT_REACHED);
    // And so are its functions: mimiGetInstanceProcAddr gives one by name.
    assert_eq!(register(c"MIMI_XTEST_other", 12346), MIMI_ERROR_LIMIT_REACHED);

    // Listed with its version.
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
    assert_eq!(unsafe { mimiEnumerateInstanceExtensionProperties(2, &mut count, listed.as_mut_ptr()) }, MIMI_SUCCESS);
    assert_eq!(unsafe { CStr::from_ptr(listed[0].extensionName.as_ptr()) }, plugin::NAME);
    assert_eq!(listed[0].extensionVersion, 2);

    let lookup = |instance: MimiInstance| {
        let mut f: PFN_mimiVoidFunction = None;
        let result = unsafe { mimiGetInstanceProcAddr(instance, c"mimiCreateCountedXTEST".as_ptr(), &mut f) };
        (result, f.is_some())
    };
    let is_enabled = |instance: MimiInstance, name: &CStr| {
        let mut on = MIMI_TRUE;
        assert_eq!(unsafe { mimiIsExtensionEnabled(instance, name.as_ptr(), &mut on) }, MIMI_SUCCESS);
        on == MIMI_TRUE
    };
    {
        // An instance that didn't enable it: its functions aren't its.
        let instance = Instance::attach(app.ui(), &[]);
        assert_eq!(lookup(instance.0), (MIMI_ERROR_FUNCTION_UNSUPPORTED, false));
        assert!(!is_enabled(instance.0, plugin::NAME));
        let (mut column, mut field) = (MimiNode::NULL, MimiNode::NULL);
        let result = unsafe {
            plugin::mimiCreateCountedXTEST(
                instance.0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &mut column,
                &mut field,
            )
        };
        assert_eq!(result, MIMI_ERROR_FUNCTION_UNSUPPORTED);
    }
    let instance = Instance::attach(app.ui(), &[plugin::NAME]);
    assert_eq!(lookup(instance.0), (MIMI_SUCCESS, true));
    assert!(is_enabled(instance.0, plugin::NAME));
    // What it builds on is enabled with it, where the library has it:
    // the app named neither.
    assert!(is_enabled(instance.0, plugin::HELPER));
    assert!(!is_enabled(instance.0, c"MIMI_XTEST_absent"));
    let mut on = MIMI_FALSE;
    assert_eq!(
        unsafe { mimiIsExtensionEnabled(MimiInstance(0), plugin::NAME.as_ptr(), &mut on) },
        MIMI_ERROR_HANDLE_INVALID
    );

    // A function's name is its tag's and no longer tag's: XE's
    // mimiDrawXXE would read as XXE's, whichever registers first. An
    // acronym before the tag is the name's own.
    let named =
        |name: &'static CStr| [MimiExtensionFunction { name: name.as_ptr(), pfnFunction: functions[0].pfnFunction }];
    let longer = named(c"mimiCreateChartXXE");
    assert_eq!(
        unsafe { mimiRegisterExtension(&plugin::registration(c"MIMI_XXE_charts", 12002, &longer)) },
        MIMI_SUCCESS
    );
    let shorter = named(c"mimiDrawXXE");
    let info = plugin::registration(c"MIMI_XE_draws", 12003, &shorter);
    assert_eq!(unsafe { mimiRegisterExtension(&info) }, MIMI_ERROR_LIMIT_REACHED);
    let acronym = named(c"mimiGetURLXE");
    let info = plugin::registration(c"MIMI_XE_draws", 12003, &acronym);
    assert_eq!(unsafe { mimiRegisterExtension(&info) }, MIMI_SUCCESS);
}

#[mitsuami_test::test]
async fn a_plug_in_hears_its_nodes_before_the_app_and_sends_its_own_events(app: TestApp) {
    plugin::register();
    let instance = Instance::attach(app.ui(), &[plugin::NAME]);
    let (column, _) = counted(&instance, c"column", c"field");
    app.mount(move || Adopt(column));
    app.settle().await;

    app.get_by_role(Role::TextField, "Name").fill("Ana").await;
    // The plug-in heard the field first: its label already follows, and
    // its own event reached the app before the field's did.
    assert_eq!(seen(), ["field text 3"]);
    assert_eq!(heard(), ["counted column 3", "text field Ana"]);
    assert!(app.get_by_text("3").exists());

    // A listener hears a node's end last, and its state goes there; the
    // app's userData was its own all along.
    assert_eq!(mimiDestroyNode(column), MIMI_SUCCESS);
    app.settle().await;
    // Its instance's end is its own test's.
    let mut ended: Vec<String> = seen().into_iter().filter(|s| s != "instance ending").collect();
    ended.sort();
    assert_eq!(ended, ["column destroyed, state freed", "field destroyed"]);
    let mut destroyed = heard();
    destroyed.sort();
    assert_eq!(destroyed, ["destroyed -", "destroyed column", "destroyed field"]);

    // A listener is a function, on a node there is.
    // Its data is found again from the node, by the listener: each its
    // own, none on a node it wasn't added to, and none once the node is
    // gone, which is no error.
    let data_of = |node: MimiNode, listener: PFN_mimiNodeListener| {
        let (mut found, mut data) = (MIMI_TRUE, std::ptr::dangling_mut::<c_void>());
        let result = unsafe { mimiGetNodeListenerData(node, listener, &mut found, &mut data) };
        (result, found == MIMI_TRUE, data)
    };
    unsafe extern "C" fn another(_: *const MimiEventDataBaseHeader, _: *mut c_void) {}
    let (kept, field_of_kept) = counted(&instance, c"kept", c"kept field");
    let tagged = c"another's".as_ptr() as *mut c_void;
    assert_eq!(mimiAddNodeListener(kept, Some(another), tagged), MIMI_SUCCESS);
    messages();
    assert_eq!(data_of(kept, Some(another)), (MIMI_SUCCESS, true, tagged));
    assert_eq!(data_of(field_of_kept, Some(another)), (MIMI_SUCCESS, false, std::ptr::null_mut()));
    assert_eq!(data_of(column, Some(another)), (MIMI_SUCCESS, false, std::ptr::null_mut()));
    assert!(messages().is_empty(), "nothing is said about a node that's gone");
    assert_eq!(data_of(kept, None).0, MIMI_ERROR_VALIDATION_FAILURE);
    messages();

    let (other, _) = counted(&instance, c"other", c"other field");
    assert_eq!(mimiAddNodeListener(other, None, std::ptr::null_mut()), MIMI_ERROR_VALIDATION_FAILURE);
    assert!(last_message().contains("[MIMI-AddNodeListener-pfnListener-null]"));
    assert_eq!(mimiAddNodeListener(column, None, std::ptr::null_mut()), MIMI_ERROR_HANDLE_INVALID);

    // Its events are its range's, and answers aren't sent as events.
    let event = |ty: MimiStructureType, node: MimiNode| plugin::MimiEventDataCountedXTEST {
        r#type: ty,
        next: std::ptr::null(),
        node,
        nodeUserData: c"sent".as_ptr() as *mut c_void,
        count: 9,
    };
    let emit = |e: &plugin::MimiEventDataCountedXTEST| unsafe {
        mimiEmitEvent(instance.0, (e as *const plugin::MimiEventDataCountedXTEST).cast())
    };
    heard();
    assert_eq!(emit(&event(plugin::MIMI_TYPE_EVENT_DATA_COUNTED_XTEST, other)), MIMI_SUCCESS);
    assert_eq!(heard(), ["counted sent 9"]);
    assert_eq!(emit(&event(MIMI_TYPE_EVENT_DATA_CLICKED, other)), MIMI_ERROR_VALIDATION_FAILURE);
    assert!(last_message().contains("[MIMI-EmitEvent-event-type-range]"));
    assert_eq!(emit(&event(plugin::BASE + 1000 + 101, other)), MIMI_ERROR_VALIDATION_FAILURE);
    assert_eq!(emit(&event(plugin::MIMI_TYPE_EVENT_DATA_COUNT_ANSWERED_XTEST, other)), MIMI_ERROR_VALIDATION_FAILURE);
    assert!(last_message().contains("[MIMI-EmitEvent-event-type-answer]"));
    // Nothing follows a node's NODE_DESTROYED.
    assert_eq!(emit(&event(plugin::MIMI_TYPE_EVENT_DATA_COUNTED_XTEST, column)), MIMI_SUCCESS);
    assert!(heard().is_empty());
}

#[mitsuami_test::test]
async fn a_plug_in_tells_the_messenger_as_the_library_does(app: TestApp) {
    plugin::register();
    let instance = Instance::attach(app.ui(), &[plugin::NAME]);
    let (column, _) = counted(&instance, c"column", c"field");
    assert_eq!(unsafe { mimiSetNodeDebugName(column, c"name field".as_ptr()) }, MIMI_SUCCESS);
    let data = |node: MimiNode| MimiDebugMessengerCallbackData {
        r#type: MIMI_TYPE_DEBUG_MESSENGER_CALLBACK_DATA,
        next: std::ptr::null(),
        messageId: c"XTEST-CreateCounted-limit".as_ptr(),
        functionName: c"mimiCreateCountedXTEST".as_ptr(),
        message: c"the limit is 0: nothing can be typed".as_ptr(),
        result: MIMI_SUCCESS,
        node,
        nodeName: std::ptr::null(),
    };
    let submit =
        |severity, data: &MimiDebugMessengerCallbackData| unsafe { mimiSubmitDebugMessage(instance.0, severity, data) };
    assert_eq!(submit(MIMI_DEBUG_MESSAGE_SEVERITY_WARNING_BIT, &data(column)), MIMI_SUCCESS);
    // With the node's name, which the library has.
    assert_eq!(
        messages(),
        [format!(
            "mimiCreateCountedXTEST: the limit is 0: nothing can be typed [XTEST-CreateCounted-limit] (node {} \"name \
             field\")",
            column.0
        )]
    );
    // What the messenger doesn't hear isn't told.
    assert_eq!(submit(MIMI_DEBUG_MESSAGE_SEVERITY_INFO_BIT, &data(MimiNode::NULL)), MIMI_SUCCESS);
    assert!(messages().is_empty());
    // One severity, and a message.
    let both = MIMI_DEBUG_MESSAGE_SEVERITY_WARNING_BIT | MIMI_DEBUG_MESSAGE_SEVERITY_ERROR_BIT;
    assert_eq!(submit(both, &data(MimiNode::NULL)), MIMI_ERROR_VALIDATION_FAILURE);
    let mut wordless = data(MimiNode::NULL);
    wordless.message = std::ptr::null();
    assert_eq!(submit(MIMI_DEBUG_MESSAGE_SEVERITY_ERROR_BIT, &wordless), MIMI_ERROR_VALIDATION_FAILURE);
    assert_eq!(
        unsafe { mimiSubmitDebugMessage(MimiInstance(0), MIMI_DEBUG_MESSAGE_SEVERITY_ERROR_BIT, &data(column)) },
        MIMI_ERROR_HANDLE_INVALID
    );
}

#[mitsuami_test::test]
async fn a_plug_ins_request_answers_once_like_the_cores(app: TestApp) {
    plugin::register();
    let later = |instance: &Instance, of: MimiNode, tag: &'static CStr| {
        let mut request = MimiRequest(0);
        let result = unsafe { plugin::mimiCountLaterXTEST(instance.0, of, tag.as_ptr() as *mut c_void, &mut request) };
        assert_eq!(result, MIMI_SUCCESS, "{:?}", messages());
        assert_ne!(request, MimiRequest(0));
        request
    };
    {
        let instance = Instance::attach(app.ui(), &[plugin::NAME]);

        // Answered by the plug-in, with its own event; then it's gone.
        let done = later(&instance, MimiNode::NULL, c"one");
        app.settle().await;
        assert!(heard().is_empty(), "nothing until it's answered");
        assert_eq!(plugin::answer(done, c"one".as_ptr() as *mut c_void, 5), MIMI_SUCCESS);
        assert_eq!(heard(), ["count answered one outcome 0 count 5"]);
        assert_eq!(plugin::answer(done, c"one".as_ptr() as *mut c_void, 5), MIMI_ERROR_HANDLE_INVALID);
        assert_eq!(mimiCancelRequest(done), MIMI_ERROR_HANDLE_INVALID);
        assert!(seen().is_empty());

        // Cancelled by the app: the plug-in is told, then the library
        // answers for it, once; the plug-in's late answer goes nowhere.
        let cancelled = later(&instance, MimiNode::NULL, c"two");
        assert_eq!(mimiCancelRequest(cancelled), MIMI_SUCCESS);
        assert!(heard().is_empty(), "after the call");
        assert_eq!(plugin::answer(cancelled, c"two".as_ptr() as *mut c_void, 5), MIMI_SUCCESS);
        app.settle().await;
        assert_eq!(seen(), [format!("request {} cancelled, data 7", cancelled.0)]);
        assert_eq!(heard(), ["count answered two outcome 1 count 0"]);
        assert_eq!(plugin::answer(cancelled, c"two".as_ptr() as *mut c_void, 5), MIMI_ERROR_HANDLE_INVALID);

        // Its node going cancels it.
        let (column, _) = counted(&instance, c"column", c"field");
        let about = later(&instance, column, c"three");
        assert_eq!(mimiDestroyNode(column), MIMI_SUCCESS);
        app.settle().await;
        assert_eq!(seen().iter().filter(|s| s.starts_with("request")).count(), 1);
        assert!(heard().contains(&"count answered three outcome 1 count 0".to_string()));
        assert_eq!(mimiCancelRequest(about), MIMI_ERROR_HANDLE_INVALID);

        // An answer is the request's own: its type, its handle.
        let open = later(&instance, MimiNode::NULL, c"four");
        let other = later(&instance, MimiNode::NULL, c"five");
        let mut wrong = plugin::MimiEventDataCountAnsweredXTEST {
            r#type: plugin::MIMI_TYPE_EVENT_DATA_COUNT_ANSWERED_XTEST + 1,
            next: std::ptr::null(),
            request: open,
            userData: c"four".as_ptr() as *mut c_void,
            outcome: MIMI_REQUEST_OUTCOME_COMPLETED,
            count: 1,
        };
        assert_eq!(unsafe { mimiAnswerRequest(open, (&raw const wrong).cast()) }, MIMI_ERROR_VALIDATION_FAILURE);
        wrong.r#type = plugin::MIMI_TYPE_EVENT_DATA_COUNT_ANSWERED_XTEST;
        wrong.request = other;
        assert_eq!(unsafe { mimiAnswerRequest(open, (&raw const wrong).cast()) }, MIMI_ERROR_VALIDATION_FAILURE);
        assert!(heard().is_empty());

        // A request's answer is an answer of an enabled extension's.
        let mut request = MimiRequest(0);
        let mut info = MimiRequestCreateInfo {
            r#type: MIMI_TYPE_REQUEST_CREATE_INFO,
            next: std::ptr::null(),
            flags: 0,
            node: MimiNode::NULL,
            userData: std::ptr::null_mut(),
            answerType: plugin::MIMI_TYPE_EVENT_DATA_COUNTED_XTEST,
            answerSize: 64,
            pfnCancelled: None,
            extensionData: std::ptr::null_mut(),
        };
        assert_eq!(unsafe { mimiCreateRequest(instance.0, &info, &mut request) }, MIMI_ERROR_VALIDATION_FAILURE);
        info.answerType = MIMI_TYPE_EVENT_DATA_ALERT_ANSWERED;
        assert_eq!(unsafe { mimiCreateRequest(instance.0, &info, &mut request) }, MIMI_ERROR_VALIDATION_FAILURE);
        info.answerType = plugin::MIMI_TYPE_EVENT_DATA_COUNT_ANSWERED_XTEST;
        info.answerSize = 8;
        assert_eq!(unsafe { mimiCreateRequest(instance.0, &info, &mut request) }, MIMI_ERROR_VALIDATION_FAILURE);
        // Nor more than an answer could need: a cancelled one is allocated.
        info.answerSize = u32::MAX;
        assert_eq!(unsafe { mimiCreateRequest(instance.0, &info, &mut request) }, MIMI_ERROR_VALIDATION_FAILURE);
        info.answerSize = 64 * 1024 + 1;
        assert_eq!(unsafe { mimiCreateRequest(instance.0, &info, &mut request) }, MIMI_ERROR_VALIDATION_FAILURE);
        heard();
        seen();
        messages();
        // The run ending answers what still waits (four and five).
        assert_eq!(host::detach(instance.0), MIMI_SUCCESS);
    }
    let mut ended = heard();
    ended.retain(|h| h.starts_with("count answered"));
    assert_eq!(ended, ["count answered four outcome 1 count 0", "count answered five outcome 1 count 0"]);
    assert_eq!(seen().iter().filter(|s| s.starts_with("request")).count(), 2);
}

thread_local! {
    static CHOSEN: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

unsafe extern "C" fn on_menu(event: *const MimiEventDataBaseHeader, user: *mut c_void) {
    let e = unsafe { &*(event as *const MimiEventDataMenuItemChosen) };
    let tag = unsafe { tag(user) };
    CHOSEN.with(|c| c.borrow_mut().push(format!("{tag} chose {} in menu {}", e.itemId, e.menu)));
}

fn chosen() -> Vec<String> {
    CHOSEN.with(|c| std::mem::take(&mut *c.borrow_mut()))
}

/// The app's menu bar and the tray a plug-in sets send their choices to its
/// listener, not the app, whose callback wouldn't know their items; with
/// none set, or set back to NULL, they go to the app's callback.
#[mitsuami_test::test]
async fn a_plug_in_hears_the_app_menus_it_sets(app: TestApp) {
    let item = |kind, id, title: &'static CStr| MimiMenuItem {
        r#type: MIMI_TYPE_MENU_ITEM,
        next: std::ptr::null(),
        kind,
        id,
        title: title.as_ptr(),
        check: 0,
        role: 0,
        shortcut: MimiShortcut::default(),
        disabled: MIMI_FALSE,
    };
    let bar = [
        item(MIMI_MENU_ITEM_KIND_SUBMENU_BEGIN, 0, c"Tools"),
        item(MIMI_MENU_ITEM_KIND_ITEM, 7, c"Count"),
        item(MIMI_MENU_ITEM_KIND_SUBMENU_END, 0, c""),
    ];
    let tray_items = [item(MIMI_MENU_ITEM_KIND_ITEM, 9, c"Show")];
    let instance = Instance::attach(app.ui(), &[]);
    assert_eq!(unsafe { mimiSetMenuBar(instance.0, MimiNode::NULL, 3, bar.as_ptr()) }, MIMI_SUCCESS);
    let tray = MimiTrayInfo {
        r#type: MIMI_TYPE_TRAY_INFO,
        next: std::ptr::null(),
        flags: 0,
        title: c"Counter".as_ptr(),
        iconName: std::ptr::null(),
        iconFile: std::ptr::null(),
        tooltip: std::ptr::null(),
        itemCount: 1,
        items: tray_items.as_ptr(),
        iconDataSize: 0,
        iconData: std::ptr::null(),
        darkIconFile: std::ptr::null(),
        darkIconDataSize: 0,
        darkIconData: std::ptr::null(),
    };
    assert_eq!(unsafe { mimiSetTray(instance.0, &tray) }, MIMI_SUCCESS);
    let tag = c"plug-in".as_ptr() as *mut c_void;
    for menu in [MIMI_MENU_TARGET_MENU_BAR, MIMI_MENU_TARGET_TRAY] {
        assert_eq!(mimiSetMenuListener(instance.0, menu, Some(on_menu), tag), MIMI_SUCCESS);
    }
    app.settle().await;
    heard();

    assert!(app.services().choose_menu_item(&["Tools", "Count"]));
    assert!(app.services().choose_tray_item(&["Show"]));
    app.settle().await;
    assert_eq!(
        chosen(),
        [
            format!("plug-in chose 7 in menu {MIMI_MENU_TARGET_MENU_BAR}"),
            format!("plug-in chose 9 in menu {MIMI_MENU_TARGET_TRAY}")
        ]
    );
    assert!(heard().is_empty(), "not the app's");

    // NULL: the app's again.
    assert_eq!(mimiSetMenuListener(instance.0, MIMI_MENU_TARGET_MENU_BAR, None, std::ptr::null_mut()), MIMI_SUCCESS);
    assert!(app.services().choose_menu_item(&["Tools", "Count"]));
    app.settle().await;
    assert!(chosen().is_empty());
    assert_eq!(heard(), [format!("app chose 7 in menu {MIMI_MENU_TARGET_MENU_BAR}")]);

    // Only the app's menus: a node's are its listeners'.
    let context = MIMI_MENU_TARGET_CONTEXT_MENU;
    assert_eq!(mimiSetMenuListener(instance.0, context, Some(on_menu), tag), MIMI_ERROR_VALIDATION_FAILURE);
}

/// A plug-in hears each instance that enabled it end, once, first: before
/// its requests are answered and its listeners hear their nodes end,
/// whether the run ends or the instance is destroyed without one.
#[mitsuami_test::test]
async fn a_plug_in_hears_its_instance_end_first(app: TestApp) {
    plugin::register();
    // Destroyed without its run ending: told once, before the rest.
    {
        let instance = Instance::attach(app.ui(), &[plugin::NAME]);
        let _ = counted(&instance, c"left", c"left field");
        let mut request = MimiRequest(0);
        let tag = c"waiting".as_ptr() as *mut c_void;
        assert_eq!(unsafe { plugin::mimiCountLaterXTEST(instance.0, MimiNode::NULL, tag, &mut request) }, MIMI_SUCCESS);
        app.settle().await;
        seen();
    }
    let seen_then = seen();
    assert_eq!(seen_then.iter().filter(|s| *s == "instance ending").count(), 1, "{seen_then:?}");
    assert_eq!(seen_then.first().map(String::as_str), Some("instance ending"), "{seen_then:?}");
    // Its run ending, then destroyed: told once, at the run's end.
    {
        let instance = Instance::attach(app.ui(), &[plugin::NAME]);
        let _ = counted(&instance, c"left", c"left field");
        seen();
        assert_eq!(host::detach(instance.0), MIMI_SUCCESS);
        let at_end = seen();
        assert_eq!(at_end.first().map(String::as_str), Some("instance ending"), "{at_end:?}");
    }
    assert!(seen().iter().all(|s| s != "instance ending"), "told once");
    // The app asked to end with its windows open, as mimiRequestExit asks:
    // told as the run loop decides to end, before the platform takes the
    // windows down and the nodes' listeners hear them end.
    {
        let instance = Instance::attach(app.ui(), &[plugin::NAME]);
        let (column, _) = counted(&instance, c"shown", c"shown field");
        app.mount(move || Adopt(column));
        app.settle().await;
        seen();
        assert_eq!(mimiRequestExit(instance.0), MIMI_SUCCESS);
        assert!(mitsuami::core::UiCore::core(app.ui()).should_end(), "as the backend asks after its turn");
        assert_eq!(seen(), ["instance ending"], "before any node ends");
        assert_eq!(host::detach(instance.0), MIMI_SUCCESS);
        let at_end = seen();
        assert!(at_end.iter().all(|s| s != "instance ending"), "told once: {at_end:?}");
        assert!(at_end.iter().any(|s| s.starts_with("column destroyed")), "{at_end:?}");
    }
    // An instance that didn't enable it isn't its to hear.
    {
        let _instance = Instance::attach(app.ui(), &[]);
    }
    assert!(seen().iter().all(|s| s != "instance ending"));
}

thread_local! {
    static APP_HEARD: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

unsafe extern "C" fn on_app_event(event: *const MimiEventDataBaseHeader, _user: *mut c_void) {
    if unsafe { (*event).r#type } != MIMI_TYPE_EVENT_DATA_REOPENED {
        return;
    }
    let e = unsafe { &*(event as *const MimiEventDataReopened) };
    let cwd = unsafe { CStr::from_ptr(e.workingDirectory) }.to_string_lossy().into_owned();
    APP_HEARD.with(|h| h.borrow_mut().push(format!("reopened in {cwd} with {} files", e.fileCount)));
}

/// An instance listener hears the instance's events about no node with the
/// app (here the app launched again, with its working directory), until
/// it's taken away.
#[mitsuami_test::test]
async fn an_instance_listener_hears_the_apps_events(app: TestApp) {
    use mitsuami::core::services::Reopen;
    let instance = Instance::attach(app.ui(), &[]);
    assert_eq!(mimiAddInstanceListener(instance.0, Some(on_app_event), std::ptr::null_mut()), MIMI_SUCCESS);
    let reopen = || Reopen::new(Vec::new(), Some("/tmp".into()), vec!["/tmp/a.txt".into()]);
    mitsuami::core::UiCore::core(app.ui()).reopen(reopen());
    app.settle().await;
    assert_eq!(APP_HEARD.with(|h| std::mem::take(&mut *h.borrow_mut())), ["reopened in /tmp with 1 files"]);
    assert_eq!(mimiRemoveInstanceListener(instance.0, Some(on_app_event), std::ptr::null_mut()), MIMI_SUCCESS);
    mitsuami::core::UiCore::core(app.ui()).reopen(reopen());
    app.settle().await;
    assert!(APP_HEARD.with(|h| h.borrow().is_empty()), "taken away");
    assert_eq!(mimiAddInstanceListener(instance.0, None, std::ptr::null_mut()), MIMI_ERROR_VALIDATION_FAILURE);
}

/// Requests still waiting when the instance goes without its run ending
/// (a host that drives the `Ui` itself) are cancelled as the run's end
/// cancels them: the plug-in is told once, and its answer goes out
/// cancelled, before listeners hear their nodes end.
#[mitsuami_test::test]
async fn requests_waiting_are_cancelled_when_the_instance_goes(app: TestApp) {
    plugin::register();
    {
        let instance = Instance::attach(app.ui(), &[plugin::NAME]);
        let _ = counted(&instance, c"left", c"left field");
        let mut request = MimiRequest(0);
        let tag = c"waiting".as_ptr() as *mut c_void;
        assert_eq!(unsafe { plugin::mimiCountLaterXTEST(instance.0, MimiNode::NULL, tag, &mut request) }, MIMI_SUCCESS);
        app.settle().await;
        heard();
        seen();
    }
    let mut answered = heard();
    answered.retain(|h| h.starts_with("count answered"));
    assert_eq!(answered, ["count answered waiting outcome 1 count 0"]);
    let seen = seen();
    let cancelled = seen.iter().position(|s| s.starts_with("request")).expect("the plug-in told");
    assert_eq!(seen.iter().filter(|s| s.starts_with("request")).count(), 1, "{seen:?}");
    // Before the nodes' ends, while the plug-in's state is whole.
    assert!(seen.iter().skip(cancelled).any(|s| !s.starts_with("request")), "{seen:?}");
}

/// A listener hears its node's end even when the instance goes without
/// its run ending (a host that drives the `Ui` itself): its state is freed
/// there, and the app, whose nodes live on in the host, isn't told.
#[mitsuami_test::test]
async fn a_listener_hears_its_nodes_end_when_the_instance_goes(app: TestApp) {
    plugin::register();
    {
        let instance = Instance::attach(app.ui(), &[plugin::NAME]);
        let _ = counted(&instance, c"left", c"left field");
        heard();
    }
    // Its instance's end is its own test's.
    let mut ended: Vec<String> = seen().into_iter().filter(|s| s != "instance ending").collect();
    ended.sort();
    assert_eq!(ended, ["column destroyed, state freed", "field destroyed"]);
    assert!(heard().is_empty());
}

thread_local! {
    /// What a listener that hears in the app's place was told.
    static PRIVATE: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

unsafe extern "C" fn in_the_apps_place(event: *const MimiEventDataBaseHeader, user: *mut c_void) {
    let heard = unsafe {
        match (*event).r#type {
            MIMI_TYPE_EVENT_DATA_TIMER_FIRED => {
                let e = &*(event as *const MimiEventDataTimerFired);
                format!("{} hears timer {}", tag(user), tag(e.userData))
            }
            MIMI_TYPE_EVENT_DATA_CLIPBOARD_TEXT_RECEIVED => {
                let e = &*(event as *const MimiEventDataClipboardTextReceived);
                let text = if e.text.is_null() { "(none)".into() } else { CStr::from_ptr(e.text).to_string_lossy() };
                format!("{} hears clipboard {} outcome {} {text}", tag(user), tag(e.userData), e.outcome)
            }
            other => format!("{} hears event {other}", tag(user)),
        }
    };
    PRIVATE.with(|p| p.borrow_mut().push(heard));
}

unsafe extern "C" fn posted(user: *mut c_void) {
    PRIVATE.with(|p| p.borrow_mut().push(format!("called with {}", unsafe { tag(user) })));
}

fn private() -> Vec<String> {
    PRIVATE.with(|p| std::mem::take(&mut *p.borrow_mut()))
}

unsafe extern "C" fn on_any_event(event: *const MimiEventDataBaseHeader, _user: *mut c_void) {
    let ty = unsafe { (*event).r#type };
    if matches!(
        ty,
        MIMI_TYPE_EVENT_DATA_TIMER_FIRED
            | MIMI_TYPE_EVENT_DATA_CLIPBOARD_TEXT_RECEIVED
            | MIMI_TYPE_EVENT_DATA_REQUEST_FINISHED
            | MIMI_TYPE_EVENT_DATA_POSTED
    ) {
        HEARD.with(|h| h.borrow_mut().push(format!("event {ty}")));
    }
}

/// What a plug-in asks the core for on its own account (a timer, the
/// clipboard, the way back from its threads) is answered to it, and the
/// app's callback never sees an event whose `userData` isn't its own.
#[mitsuami_test::test]
async fn what_a_plug_in_asks_for_is_answered_to_it_not_the_app(app: TestApp) {
    let instance = {
        let info = MimiInstanceCreateInfo {
            r#type: MIMI_TYPE_INSTANCE_CREATE_INFO,
            next: std::ptr::null(),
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
            pfnEventCallback: Some(on_any_event),
            userData: std::ptr::null_mut(),
        };
        let mut instance = MimiInstance(0);
        assert_eq!(unsafe { mimiCreateInstance(&info, &mut instance) }, MIMI_SUCCESS);
        assert_eq!(host::attach(instance, app.ui()), MIMI_SUCCESS);
        Instance(instance)
    };
    heard();
    let listener = c"plug-in".as_ptr() as *mut c_void;

    // A timer: its listener hears it, with the timer's own data; another
    // timer is still the app's.
    let timer = |tag: &'static CStr| {
        let info = MimiTimerCreateInfo {
            r#type: MIMI_TYPE_TIMER_CREATE_INFO,
            next: std::ptr::null(),
            flags: MIMI_TIMER_CREATE_REPEAT_BIT,
            intervalMilliseconds: 40,
            userData: tag.as_ptr() as *mut c_void,
        };
        let mut timer = MimiTimer(0);
        assert_eq!(unsafe { mimiCreateTimer(instance.0, &info, &mut timer) }, MIMI_SUCCESS);
        timer
    };
    let theirs = timer(c"blink");
    let ours = timer(c"app");
    assert_eq!(mimiSetTimerListener(theirs, Some(in_the_apps_place), listener), MIMI_SUCCESS);
    app.advance(std::time::Duration::from_millis(40)).await;
    assert_eq!(private(), ["plug-in hears timer blink"]);
    assert_eq!(heard(), [format!("event {MIMI_TYPE_EVENT_DATA_TIMER_FIRED}")]);
    // It goes with the timer.
    assert_eq!(mimiDestroyTimer(theirs), MIMI_SUCCESS);
    assert_eq!(mimiSetTimerListener(theirs, Some(in_the_apps_place), listener), MIMI_ERROR_HANDLE_INVALID);
    assert_eq!(mimiSetTimerListener(ours, None, listener), MIMI_ERROR_VALIDATION_FAILURE);
    assert_eq!(mimiDestroyTimer(ours), MIMI_SUCCESS);
    app.advance(std::time::Duration::from_millis(40)).await;
    assert!(private().is_empty() && heard().is_empty());

    // A request: its listener hears the answer, once, in the app's place.
    let mut request = MimiRequest(0);
    let user = c"paste".as_ptr() as *mut c_void;
    assert_eq!(unsafe { mimiSetClipboardText(instance.0, c"copied".as_ptr(), user, &mut request) }, MIMI_SUCCESS);
    assert_eq!(mimiSetRequestListener(request, Some(in_the_apps_place), listener), MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(private(), [format!("plug-in hears event {MIMI_TYPE_EVENT_DATA_REQUEST_FINISHED}")]);
    assert!(heard().is_empty(), "the app wasn't told");
    assert_eq!(unsafe { mimiRequestClipboardText(instance.0, user, &mut request) }, MIMI_SUCCESS);
    assert_eq!(mimiSetRequestListener(request, Some(in_the_apps_place), listener), MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(private(), ["plug-in hears clipboard paste outcome 0 copied"]);
    assert!(heard().is_empty(), "the app wasn't told");
    assert_eq!(mimiSetRequestListener(request, Some(in_the_apps_place), listener), MIMI_ERROR_HANDLE_INVALID);
    // Cancelled, the answer is its listener's too.
    assert_eq!(unsafe { mimiRequestClipboardText(instance.0, user, &mut request) }, MIMI_SUCCESS);
    assert_eq!(mimiSetRequestListener(request, Some(in_the_apps_place), listener), MIMI_SUCCESS);
    assert_eq!(mimiCancelRequest(request), MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(private(), ["plug-in hears clipboard paste outcome 1 (none)"]);
    assert!(heard().is_empty());
    // And one without a listener is the app's, as ever.
    assert_eq!(unsafe { mimiRequestClipboardText(instance.0, user, &mut request) }, MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(heard(), [format!("event {MIMI_TYPE_EVENT_DATA_CLIPBOARD_TEXT_RECEIVED}")]);
    assert!(private().is_empty());

    // The way back from another thread: a call, not the app's event.
    let to = instance.0.0;
    let work = c"work".as_ptr() as usize;
    std::thread::spawn(move || {
        assert_eq!(mimiPostCallback(MimiInstance(to), Some(posted), work as *mut c_void), MIMI_SUCCESS);
        assert_eq!(mimiPostEvent(MimiInstance(to), work as *mut c_void), MIMI_SUCCESS);
    })
    .join()
    .unwrap();
    app.settle().await;
    assert_eq!(private(), ["called with work"]);
    assert_eq!(heard(), [format!("event {MIMI_TYPE_EVENT_DATA_POSTED}")]);
    assert_eq!(mimiPostCallback(instance.0, None, std::ptr::null_mut()), MIMI_ERROR_VALIDATION_FAILURE);
    assert_eq!(mimiPostCallback(MimiInstance(0), Some(posted), std::ptr::null_mut()), MIMI_ERROR_HANDLE_INVALID);
}

thread_local! {
    static LANGUAGES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// What an extension hears of the app's language, with
/// `mimiAddInstanceListener`.
unsafe extern "C" fn on_language(event: *const MimiEventDataBaseHeader, _user: *mut c_void) {
    if unsafe { (*event).r#type } != MIMI_TYPE_EVENT_DATA_LANGUAGE_CHANGED {
        return;
    }
    let e = unsafe { &*(event as *const MimiEventDataLanguageChanged) };
    let language = unsafe { CStr::from_ptr(e.language) }.to_string_lossy().into_owned();
    LANGUAGES.with(|l| l.borrow_mut().push(language));
}

fn languages_heard() -> Vec<String> {
    LANGUAGES.with(|l| std::mem::take(&mut *l.borrow_mut()))
}

fn locale(language: &'static CStr, source: &'static CStr) -> MimiLocale {
    MimiLocale { language: language.as_ptr(), source: source.as_ptr() }
}

fn string_arg(name: &'static CStr, value: &'static CStr) -> MimiTranslationArg {
    MimiTranslationArg {
        name: name.as_ptr(),
        argType: MIMI_TRANSLATION_ARG_TYPE_STRING,
        string: value.as_ptr(),
        number: 0.0,
    }
}

fn number_arg(name: &'static CStr, arg_type: MimiTranslationArgType, number: f64) -> MimiTranslationArg {
    MimiTranslationArg { name: name.as_ptr(), argType: arg_type, string: std::ptr::null(), number }
}

/// `id` of the extension `name`'s translations, by the two-call idiom.
fn translate(instance: &Instance, name: &CStr, id: &CStr, args: &[MimiTranslationArg]) -> String {
    let call = |capacity: u32, count: &mut u32, buffer: *mut c_char| unsafe {
        mimiTranslateExtension(
            instance.0,
            name.as_ptr(),
            id.as_ptr(),
            args.len() as u32,
            args.as_ptr(),
            capacity,
            count,
            buffer,
        )
    };
    let mut count = 0;
    assert_eq!(call(0, &mut count, std::ptr::null_mut()), MIMI_SUCCESS, "{:?}", messages());
    let mut buffer = vec![0 as c_char; count as usize];
    if count > 1 {
        assert_eq!(call(1, &mut count, buffer.as_mut_ptr()), MIMI_ERROR_SIZE_INSUFFICIENT);
    }
    assert_eq!(call(count, &mut count, buffer.as_mut_ptr()), MIMI_SUCCESS);
    // Fluent isolates placeables in Unicode marks.
    unsafe { CStr::from_ptr(buffer.as_ptr()) }.to_string_lossy().replace(['\u{2068}', '\u{2069}'], "")
}

/// An extension's own translations: loaded apart from the app's (the same
/// id is each one's), in the app's language as the app changes it (heard
/// as LANGUAGE_CHANGED), else in the extension's fallback; plural forms,
/// numbers and dates written as the app's are; checked as the app's are;
/// and only an enabled extension's.
#[mitsuami_test::test]
async fn an_extension_translates_with_its_own_catalogs(app: TestApp) {
    use mitsuami::core::l10n::{DateTimeFormat, DateTimeStyle, NumberFormat, format_date_time, format_number};
    plugin::register();
    let instance = Instance::attach(app.ui(), &[plugin::NAME]);
    assert_eq!(mimiAddInstanceListener(instance.0, Some(on_language), std::ptr::null_mut()), MIMI_SUCCESS);
    let theirs = [
        locale(c"en-US", c"save = Save\n"),
        locale(c"pt-BR", c"save = Salvar\n"),
        locale(c"ja", c"save = \xe4\xbf\x9d\xe5\xad\x98\n"),
    ];
    assert_eq!(unsafe { mimiSetLocales(instance.0, 3, theirs.as_ptr(), c"en-US".as_ptr()) }, MIMI_SUCCESS);
    let ours = [
        locale(
            c"en-US",
            c"save = Keep\nchars = { $count ->\n    [one] One character\n   *[other] { $count } characters\n}\n\
              size = { $bytes } bytes\nmodified = Modified { DATETIME($date, dateStyle: \"long\") }\n\
              who = { $name ->\n    [Ana] It is Ana\n   *[other] Nobody{ $name }\n}\n",
        ),
        locale(
            c"pt-BR",
            c"save = Guardar\nchars = { $count ->\n    [one] Um caractere\n   *[other] { $count } caracteres\n}\n",
        ),
    ];
    let name = plugin::NAME;
    assert_eq!(
        unsafe { mimiSetExtensionLocales(instance.0, name.as_ptr(), 2, ours.as_ptr(), c"pt-BR".as_ptr()) },
        MIMI_SUCCESS,
        "{:?}",
        messages()
    );
    app.settle().await;
    languages_heard();

    // Its own, not the app's.
    assert_eq!(translate(&instance, name, c"save", &[]), "Keep");
    let mut count = 0;
    let call = |id: &CStr, capacity: u32, count: &mut u32, text: *mut c_char| unsafe {
        mimiTranslate(instance.0, id.as_ptr(), 0, std::ptr::null(), capacity, count, text)
    };
    assert_eq!(call(c"save", 0, &mut count, std::ptr::null_mut()), MIMI_SUCCESS);
    let mut app_text = vec![0 as c_char; count as usize];
    assert_eq!(call(c"save", count, &mut count, app_text.as_mut_ptr()), MIMI_SUCCESS);
    assert_eq!(unsafe { CStr::from_ptr(app_text.as_ptr()) }.to_str().unwrap(), "Save");

    // Plurals, numbers and dates, written as the app's are.
    assert_eq!(
        translate(&instance, name, c"chars", &[number_arg(c"count", MIMI_TRANSLATION_ARG_TYPE_NUMBER, 1.0)]),
        "One character"
    );
    let bytes =
        translate(&instance, name, c"size", &[number_arg(c"bytes", MIMI_TRANSLATION_ARG_TYPE_NUMBER, 1_234_567.0)]);
    assert_eq!(bytes, format!("{} bytes", format_number(1_234_567.0, &NumberFormat::default())));
    let tuesday = 1_790_694_245.0;
    let modified =
        translate(&instance, name, c"modified", &[number_arg(c"date", MIMI_TRANSLATION_ARG_TYPE_DATE, tuesday)]);
    let long = DateTimeFormat { date: Some(DateTimeStyle::Long), time: None };
    let date = std::time::UNIX_EPOCH + std::time::Duration::from_secs(tuesday as u64);
    assert_eq!(modified, format!("Modified {}", format_date_time(date, &long)));
    // No value is a selector's default, and an empty placeable.
    assert_eq!(
        translate(&instance, name, c"who", &[number_arg(c"name", MIMI_TRANSLATION_ARG_TYPE_NONE, 0.0)]),
        "Nobody"
    );
    assert_eq!(translate(&instance, name, c"who", &[string_arg(c"name", c"Ana")]), "It is Ana");
    let said = messages();
    assert!(!said.iter().any(|m| m.contains("\"who\"")), "no value is no error: {said:?}");
    // One of mitsuami's own is the app's.
    assert_eq!(translate(&instance, name, c"mitsuami-alert-ok", &[]), "OK");

    // The app's language, which it has: heard, and followed.
    assert_eq!(unsafe { mimiSetLanguage(instance.0, c"pt-BR".as_ptr()) }, MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(languages_heard(), ["pt-BR"]);
    assert_eq!(translate(&instance, name, c"save", &[]), "Guardar");
    assert_eq!(
        translate(&instance, name, c"chars", &[number_arg(c"count", MIMI_TRANSLATION_ARG_TYPE_NUMBER, 4.0)]),
        "4 caracteres"
    );
    // Japanese, which the app has and it doesn't: its fallback, Portuguese,
    // over the English it also has.
    assert_eq!(unsafe { mimiSetLanguage(instance.0, c"ja".as_ptr()) }, MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(languages_heard(), ["ja"]);
    assert_eq!(translate(&instance, name, c"save", &[]), "Guardar");
    assert_eq!(unsafe { mimiSetLanguage(instance.0, std::ptr::null()) }, MIMI_SUCCESS);
    app.settle().await;
    languages_heard();

    // A message it lacks: its id, and a warning naming it, once.
    messages();
    assert_eq!(translate(&instance, name, c"nothing", &[]), "nothing");
    let warned = messages();
    assert_eq!(
        warned.iter().filter(|m| m.contains("MIMI_XTEST_counted: no message \"nothing\"")).count(),
        1,
        "{warned:?}"
    );
    // One that doesn't format, too.
    translate(&instance, name, c"chars", &[]);
    assert!(messages().iter().any(|m| m.contains("MIMI_XTEST_counted: message \"chars\"")));

    // Fluent that doesn't parse, nesting past any translation, a tag that
    // isn't one: refused, and what it had stays.
    let deep = CString::new(format!("deep = {}\n", "{".repeat(100_000))).unwrap();
    for (bad, check) in [
        (locale(c"fr", c"broken = { $x\n"), "[MIMI-SetExtensionLocales-locales-source-fluent]"),
        (
            MimiLocale { language: c"fr".as_ptr(), source: deep.as_ptr() },
            "[MIMI-SetExtensionLocales-locales-source-fluent]",
        ),
        (locale(c"not a tag!", c"save = Non\n"), "[MIMI-SetExtensionLocales-locales-language-tag]"),
    ] {
        let both = [ours[0], bad];
        assert_eq!(
            unsafe { mimiSetExtensionLocales(instance.0, name.as_ptr(), 2, both.as_ptr(), std::ptr::null()) },
            MIMI_ERROR_VALIDATION_FAILURE
        );
        assert!(last_message().contains(check), "{check}");
    }
    assert_eq!(
        unsafe { mimiSetExtensionLocales(instance.0, name.as_ptr(), 2, ours.as_ptr(), c"not a tag!".as_ptr()) },
        MIMI_ERROR_VALIDATION_FAILURE
    );
    assert!(last_message().contains("[MIMI-SetExtensionLocales-fallbackLanguage-tag]"));
    assert_eq!(translate(&instance, name, c"save", &[]), "Keep");

    // Only an extension the instance enabled: not one it didn't, nor one
    // the library hasn't.
    for other in [c"MIMI_XTEST_absent", c"MIMI_XTEST_other"] {
        assert_eq!(
            unsafe { mimiSetExtensionLocales(instance.0, other.as_ptr(), 2, ours.as_ptr(), std::ptr::null()) },
            MIMI_ERROR_EXTENSION_NOT_PRESENT
        );
        assert!(last_message().contains("[MIMI-SetExtensionLocales-extensionName-enabled]"));
        let mut count = 0;
        let result = unsafe {
            mimiTranslateExtension(
                instance.0,
                other.as_ptr(),
                c"save".as_ptr(),
                0,
                std::ptr::null(),
                0,
                &mut count,
                std::ptr::null_mut(),
            )
        };
        assert_eq!(result, MIMI_ERROR_EXTENSION_NOT_PRESENT);
    }
    // Given again, they replace the last, and the extension hears it.
    let again = [locale(c"en-US", c"save = Hold\n")];
    assert_eq!(
        unsafe { mimiSetExtensionLocales(instance.0, name.as_ptr(), 1, again.as_ptr(), std::ptr::null()) },
        MIMI_SUCCESS
    );
    app.settle().await;
    assert_eq!(languages_heard(), ["en-US"]);
    assert_eq!(translate(&instance, name, c"save", &[]), "Hold");
    messages();
}

/// The C API's functions, as a plug-in has them: from the lookup the
/// library hands it.
fn sys_api() -> &'static mitsuami_sys::Api {
    thread_local! {
        static API: &'static mitsuami_sys::Api = {
            type Lookup = unsafe extern "C" fn(MimiInstance, *const c_char, *mut PFN_mimiVoidFunction) -> MimiResult;
            type SysLookup = unsafe extern "C" fn(
                mitsuami_sys::MimiInstance,
                *const c_char,
                *mut mitsuami_sys::PFN_mimiVoidFunction,
            ) -> mitsuami_sys::MimiResult;
            // The same function: the two crates declare one ABI.
            let lookup = unsafe { std::mem::transmute::<Lookup, SysLookup>(host::proc_addr) };
            Box::leak(Box::new(unsafe { mitsuami_sys::Api::load(Some(lookup)) }.expect("every function")))
        };
    }
    API.with(|api| *api)
}

/// What a Rust plug-in's library translates with, its copy of the model
/// having no `Ui` of its own: its catalogs go to the host under its
/// extension's name, and its messages come back in the host app's
/// language, its arguments carried, as heard when it changes.
#[mitsuami_test::test]
async fn a_rust_plug_in_translates_through_its_host(app: TestApp) {
    use mitsuami::core::l10n::{HostTranslator, Locales, NumberFormat, ToArg, format_number};
    use mitsuami_calls::l10n::OverCalls;
    plugin::register();
    let instance = Instance::attach(app.ui(), &[plugin::NAME]);
    let theirs = [locale(c"en-US", c"save = Save\n"), locale(c"pt-BR", c"save = Salvar\n")];
    assert_eq!(unsafe { mimiSetLocales(instance.0, 2, theirs.as_ptr(), c"en-US".as_ptr()) }, MIMI_SUCCESS);
    let over = OverCalls::new(sys_api(), mitsuami_sys::MimiInstance(instance.0.0));
    assert_eq!(over.language().map(|l| l.to_string()).as_deref(), Some("en-US"));
    let domain = plugin::NAME.to_str().unwrap();
    let ours = Locales::new()
        .add("en-US", "save = Keep\nsize = { $bytes } bytes for { $who }\nwho = { $name ->\n  [Ana] It is Ana\n *[other] Nobody{ $name }\n}\n")
        .add("pt-BR", "save = Guardar\n");
    over.set_domain_locales(domain, &ours);
    assert!(messages().is_empty());
    assert_eq!(over.translate(Some(domain), "save", &[]), "Keep");
    assert_eq!(over.translate(None, "save", &[]), "Save");
    let args = [("bytes", 1_234_567.to_arg()), ("who", "Ana".to_arg())];
    let size = over.translate(Some(domain), "size", &args).replace(['\u{2068}', '\u{2069}'], "");
    assert_eq!(size, format!("{} bytes for Ana", format_number(1_234_567.0, &NumberFormat::default())));
    let nobody = over.translate(Some(domain), "who", &[("name", None::<String>.to_arg())]);
    assert_eq!(nobody.replace(['\u{2068}', '\u{2069}'], ""), "Nobody");

    assert_eq!(unsafe { mimiSetLanguage(instance.0, c"pt-BR".as_ptr()) }, MIMI_SUCCESS);
    app.settle().await;
    over.heard(None);
    assert_eq!(over.language().map(|l| l.to_string()).as_deref(), Some("pt-BR"));
    assert_eq!(over.translate(Some(domain), "save", &[]), "Guardar");
    assert_eq!(unsafe { mimiSetLanguage(instance.0, std::ptr::null()) }, MIMI_SUCCESS);

    // Numbers and dates outside messages: the host's platform writes them,
    // as it writes the app's, options and all.
    use mitsuami::core::l10n::{
        CurrencyDisplay, DateTimeFormat, DateTimeStyle, NumberStyle, PlatformLocale, format_date_time,
    };
    over.heard(None);
    assert_eq!(over.languages(), ["en-US"], "the host app's, back to its own");
    let formats = [
        NumberFormat::default(),
        NumberFormat { style: NumberStyle::Percent, ..Default::default() },
        NumberFormat {
            style: NumberStyle::Currency { code: "EUR".into(), display: CurrencyDisplay::Name },
            grouping: false,
            ..Default::default()
        },
        NumberFormat { minimum_integer_digits: Some(3), maximum_fraction_digits: Some(1), ..Default::default() },
        NumberFormat { minimum_significant_digits: Some(2), maximum_significant_digits: Some(4), ..Default::default() },
        // A minimum past its maximum, which Fluent lets through: the
        // maximum is raised, as the model raises it.
        NumberFormat { minimum_fraction_digits: Some(3), maximum_fraction_digits: Some(1), ..Default::default() },
    ];
    for format in &formats {
        assert_eq!(
            PlatformLocale::format_number(&over, 1234.5678, format).as_deref(),
            Some(format_number(1234.5678, format).as_str()),
            "{format:?}"
        );
    }
    let time = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_790_694_245);
    for format in [
        DateTimeFormat::default(),
        DateTimeFormat { date: Some(DateTimeStyle::Full), time: Some(DateTimeStyle::Medium) },
        DateTimeFormat { date: None, time: Some(DateTimeStyle::Short) },
    ] {
        assert_eq!(
            PlatformLocale::format_date_time(&over, time, &format).as_deref(),
            Some(format_date_time(time, &format).as_str())
        );
    }
    assert!(messages().iter().all(|m| !m.contains("Format")), "nothing refused");

    // A domain the instance didn't enable is refused by the library, and
    // its messages are their ids.
    over.set_domain_locales("MIMI_XTEST_absent", &ours);
    assert!(last_message().contains("[MIMI-SetExtensionLocales-extensionName-enabled]"));
    assert_eq!(over.translate(Some("MIMI_XTEST_absent"), "save", &[]), "save");
    messages();
}

/// A library older than mitsuami-sys's declarations, as a Rust plug-in
/// meets it: a lookup that says its API is `OLDER` and hasn't `HIDDEN`.
/// Every function is 1.0's until 1.0 is released, so the one it hides
/// stands for a later minor's.
mod older {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    pub const OLDER: mitsuami_sys::MimiVersion = mitsuami_sys::MIMI_API_VERSION_1_0 | 7;
    pub const NEWER: mitsuami_sys::MimiVersion = mitsuami_sys::MIMI_API_VERSION_1_0 + (1 << 32);
    pub const HIDDEN: &CStr = c"mimiSetLanguage";
    /// Whether it hides `HIDDEN`.
    pub static HIDES: AtomicBool = AtomicBool::new(true);

    unsafe extern "C" fn version() -> mitsuami_sys::MimiVersion {
        OLDER
    }

    pub unsafe extern "C" fn lookup(
        instance: mitsuami_sys::MimiInstance,
        name: *const c_char,
        function: *mut mitsuami_sys::PFN_mimiVoidFunction,
    ) -> mitsuami_sys::MimiResult {
        let asked = unsafe { CStr::from_ptr(name) };
        if asked == HIDDEN && HIDES.load(Ordering::Relaxed) {
            unsafe { *function = None };
            return mitsuami_sys::MIMI_ERROR_FUNCTION_UNSUPPORTED;
        }
        if asked == c"mimiGetApiVersion" {
            let version =
                unsafe { std::mem::transmute::<unsafe extern "C" fn() -> u64, unsafe extern "C" fn()>(version) };
            unsafe { *function = Some(version) };
            return mitsuami_sys::MIMI_SUCCESS;
        }
        // The same function: the two crates declare one ABI.
        let host = unsafe {
            std::mem::transmute::<
                unsafe extern "C" fn(MimiInstance, *const c_char, *mut PFN_mimiVoidFunction) -> MimiResult,
                unsafe extern "C" fn(
                    mitsuami_sys::MimiInstance,
                    *const c_char,
                    *mut mitsuami_sys::PFN_mimiVoidFunction,
                ) -> mitsuami_sys::MimiResult,
            >(host::proc_addr)
        };
        unsafe { host(instance, name, function) }
    }

    pub static PLAIN: mitsuami_sys::Extension = mitsuami_sys::Extension {
        name: c"MIMI_XOLDER_plain",
        version: 1,
        number: 12400,
        requires: &[],
        uses: &[],
        functions: &[],
        instance_ending: None,
    };

    pub static NEEDY: mitsuami_sys::Extension = mitsuami_sys::Extension {
        name: c"MIMI_XOLDER_needy",
        version: 1,
        number: 12401,
        requires: &[],
        uses: &[],
        functions: &[],
        instance_ending: None,
    };
}

/// A Rust plug-in built with newer declarations than its library's loads
/// there when it calls nothing the library lacks: a function of a later
/// minor than the library's is `None`, one of its own minor is required,
/// and the plug-in registers as needing the API's first version unless it
/// says it needs more.
#[mitsuami_test::test]
async fn a_rust_plug_in_loads_in_an_older_library(_app: TestApp) {
    use mitsuami_sys::plugin::Lookup;
    use older::*;
    use std::sync::atomic::Ordering;

    // The library's version, as its mimiGetApiVersion says it.
    let asked = unsafe { Lookup::asking(Some(older::lookup)) }.expect("a lookup");
    assert_eq!(asked.version(), OLDER);
    let lookup = unsafe { Lookup::new(Some(older::lookup), OLDER) }.expect("a lookup");
    // A later minor's function it hasn't is None; one it has is there.
    assert_eq!(lookup.optional(HIDDEN, NEWER), Ok(None));
    assert!(lookup.optional(c"mimiCreateNode", NEWER).is_ok_and(|f| f.is_some()));
    // One of its own minor is required: it's broken without it.
    assert_eq!(lookup.optional(HIDDEN, mitsuami_sys::MIMI_API_VERSION_1_0), Err(HIDDEN));
    assert_eq!(lookup.required(HIDDEN), Err(HIDDEN));
    // Every function is 1.0's, so a 1.0 library without one isn't loaded.
    assert_eq!(mitsuami_sys::Api::from_lookup(&lookup).err(), Some(HIDDEN));
    assert_eq!(unsafe { Lookup::new(None, OLDER) }.err(), Some(c"pfnGetProcAddr"));

    // With all of 1.0's, the plug-in loads, registering as needing 1.0.
    HIDES.store(false, Ordering::Relaxed);
    let api = mitsuami_sys::Api::from_lookup(&lookup).expect("all of 1.0's functions");
    let info = mitsuami_sys::MimiExtensionLoadInfo {
        apiVersion: OLDER,
        pfnGetProcAddr: Some(older::lookup),
        ..Default::default()
    };
    assert_eq!(unsafe { mitsuami_sys::load(&info, &[&PLAIN]) }, mitsuami_sys::MIMI_SUCCESS);
    // Registered: its name is taken.
    assert_eq!(PLAIN.register(&api), mitsuami_sys::MIMI_ERROR_LIMIT_REACHED);

    // One that says it needs a newer minor than the library's isn't loaded,
    // and the library refuses to register it.
    assert_eq!(
        unsafe { mitsuami_sys::load_requiring(&info, &[&NEEDY], NEWER) },
        mitsuami_sys::MIMI_ERROR_API_VERSION_UNSUPPORTED
    );
    assert_eq!(NEEDY.register_requiring(&api, NEWER), mitsuami_sys::MIMI_ERROR_API_VERSION_UNSUPPORTED);
    // The patch is no matter.
    let needs = mitsuami_sys::MIMI_API_VERSION_1_0 | 9;
    assert_eq!(unsafe { mitsuami_sys::load_requiring(&info, &[&NEEDY], needs) }, mitsuami_sys::MIMI_SUCCESS);
}

mitsuami_test::main!();
