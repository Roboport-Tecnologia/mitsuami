//! A [`Ui`] whose operations are the C API's calls: what a plug-in's views
//! are built on. It has no tree of its own: the host's core is the tree.
//!
//! What the calls can't carry yet is a gap: said through the debug
//! messenger, as a C app's mistakes are, kept for [`Calls::gaps`], and the
//! operation does nothing (DESIGN.md §14, "What differs on the calls").

use std::any::Any;
use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::{CString, c_void};
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::time::Duration;

use mitsuami_model::a11y::A11yProps;
use mitsuami_model::backend::{FontSizes, PlatformMetrics, Toolkit};
use mitsuami_model::command::{EventValue, UiEvent};
use mitsuami_model::draw::Color;
use mitsuami_model::geometry::{Insets, Point, Rect, Size, WindowSize};
use mitsuami_model::services::{
    Alert, Launch, MenuBar, Notification, OpenFile, Reopen, SaveFile, ServiceError, TrayIcon,
};
use mitsuami_model::style::Style;
use mitsuami_model::task::{Executor, Sleep, TaskHandle};
use mitsuami_model::ui::{Answer, Handler, LocalFuture, Operations, Ui};
use mitsuami_model::units::SpacingScale;
use mitsuami_model::widget::{NodeId, Prop, RowKey, WidgetKind};
use mitsuami_sys as sys;

use crate::table::{self, Carried};

/// The calls' side of the seam: a plug-in's `Ui`.
pub struct Calls {
    api: &'static sys::Api,
    instance: sys::MimiInstance,
    me: Weak<Calls>,
    executor: Executor,
    /// What this side set, which the C API reads back only in part: a
    /// style changed in place (`update_style`) starts from it.
    styles: RefCell<HashMap<NodeId, Style>>,
    a11y: RefCell<HashMap<NodeId, A11yProps>>,
    props: RefCell<HashMap<NodeId, Vec<Prop>>>,
    test_ids: RefCell<HashMap<NodeId, String>>,
    gaps: RefCell<Vec<String>>,
    /// Each node's handlers, for the events a composed widget sends its
    /// own (`emit`), which never cross the C API.
    handlers: RefCell<HashMap<NodeId, Vec<Handler>>>,
    emitted: RefCell<Vec<(NodeId, UiEvent)>>,
    /// Sizes watched (`use_size`, `use_viewport`), the nodes that report
    /// theirs, and the last each reported.
    observers: RefCell<HashMap<u64, Observer>>,
    next_observer: std::cell::Cell<u64>,
    reporting: RefCell<std::collections::HashSet<NodeId>>,
    sizes: RefCell<HashMap<NodeId, Size>>,
}

/// A size a view watches: the node its target gives now, and the signal.
struct Observer {
    target: Box<dyn Fn() -> Option<NodeId>>,
    size: mitsuami_reactive::Signal<Size>,
    node: Option<NodeId>,
}

/// A node's handler, as its listener holds it.
struct Listener {
    calls: Weak<Calls>,
    id: NodeId,
    handler: Handler,
}

impl Calls {
    /// A `Ui` over `api`'s calls into `instance`, whose run has started.
    pub fn start(api: &'static sys::Api, instance: sys::MimiInstance) -> Ui {
        let calls = Rc::new_cyclic(|me| Calls {
            api,
            instance,
            me: me.clone(),
            executor: Executor::default(),
            styles: RefCell::default(),
            a11y: RefCell::default(),
            props: RefCell::default(),
            test_ids: RefCell::default(),
            gaps: RefCell::default(),
            handlers: RefCell::default(),
            emitted: RefCell::default(),
            observers: RefCell::default(),
            next_observer: std::cell::Cell::new(1),
            reporting: RefCell::default(),
            sizes: RefCell::default(),
        });
        // A task woken (by another thread too) is polled from a posted
        // callback, on the instance's thread.
        let post = api.mimiPostCallback;
        let raw = Weak::into_raw(Rc::downgrade(&calls)) as usize;
        calls.executor.set_wake_ui(Arc::new(move || unsafe {
            post(instance, Some(poll), raw as *mut c_void);
        }));
        Ui::from_operations(calls)
    }

    /// Gives node `id` the `userData` its C events carry, as a C caller
    /// makes nodes with one: what a plug-in's C functions promise for the
    /// nodes its views make.
    // The pointer is handed back in events, never read here.
    #[allow(clippy::not_unsafe_ptr_arg_deref)]
    pub fn set_user_data(&self, id: NodeId, user_data: *mut c_void) {
        self.ok(unsafe { (self.api.mimiSetNodeUserData)(node(id), user_data) });
    }

    /// What the calls couldn't carry, in the order it came up.
    pub fn gaps(&self) -> Vec<String> {
        self.gaps.borrow().clone()
    }

    fn ui(&self) -> Ui {
        Ui::from_operations(self.me.upgrade().expect("mitsuami: the plug-in's Ui is gone"))
    }

    /// Says a gap once.
    fn gap(&self, what: impl Into<String>) {
        let what = what.into();
        if self.gaps.borrow().contains(&what) {
            return;
        }
        let message = c(&format!("not on the C API yet: {what}"));
        let data = sys::MimiDebugMessengerCallbackData {
            r#type: sys::MIMI_TYPE_DEBUG_MESSENGER_CALLBACK_DATA,
            messageId: c"MIMI-calls-gap".as_ptr(),
            functionName: c"mitsuami-calls".as_ptr(),
            message: message.as_ptr(),
            result: sys::MIMI_ERROR_FEATURE_UNSUPPORTED,
            ..Default::default()
        };
        unsafe {
            (self.api.mimiSubmitDebugMessage)(self.instance, sys::MIMI_DEBUG_MESSAGE_SEVERITY_WARNING_BIT, &data)
        };
        self.gaps.borrow_mut().push(what);
    }

    /// A call's result: a failure is the library's to say, to the debug
    /// messenger, as for a C app's call.
    fn ok(&self, _result: sys::MimiResult) {}

    fn run_tasks(&self) {
        let ui = self.ui();
        let emitted = std::mem::take(&mut *self.emitted.borrow_mut());
        for (id, event) in emitted {
            let handlers = self.handlers.borrow().get(&id).cloned().unwrap_or_default();
            mitsuami_model::task::with_current(&ui, || {
                mitsuami_reactive::batch(|| handlers.iter().for_each(|h| h(&event)));
            });
        }
        self.executor.run_ready(&ui, true);
        self.watch_sizes();
        self.arm_timer();
    }

    /// Asks the C API for posted work: tasks, emitted events.
    fn post(&self) {
        let raw = Weak::into_raw(self.me.clone()) as *mut c_void;
        unsafe { (self.api.mimiPostCallback)(self.instance, Some(poll_once), raw) };
    }

    /// Points each watched size at the node its target gives now, which
    /// reports its size from then on.
    fn watch_sizes(&self) {
        let mut moved = Vec::new();
        for (key, observer) in self.observers.borrow().iter() {
            let now = mitsuami_reactive::untrack(|| (observer.target)());
            if now != observer.node {
                moved.push((*key, now));
            }
        }
        for (key, node) in moved {
            if let Some(id) = node
                && self.reporting.borrow_mut().insert(id)
            {
                self.add_handler(id, Rc::new(|_: &UiEvent| {}));
                self.ok(unsafe {
                    (self.api.mimiSetBoolProperty)(self::node(id), sys::MIMI_BOOL_PROPERTY_REPORTS_SIZE, sys::MIMI_TRUE)
                });
            }
            let size = node.map(|id| self.measured_size(Some(id)));
            if let Some(observer) = self.observers.borrow_mut().get_mut(&key) {
                observer.node = node;
                if let Some(size) = size {
                    observer.size.set(size);
                }
            }
        }
    }

    /// A node that reports its size was laid out at `size`.
    fn resized(&self, id: NodeId, size: Size) {
        self.sizes.borrow_mut().insert(id, size);
        let signals: Vec<_> = self.observers.borrow().values().filter(|o| o.node == Some(id)).map(|o| o.size).collect();
        for signal in signals {
            if signal.get_untracked() != size {
                signal.set(size);
            }
        }
    }

    /// A node is gone: what's kept about it goes.
    fn forget(&self, id: NodeId) {
        self.handlers.borrow_mut().remove(&id);
        self.reporting.borrow_mut().remove(&id);
        self.sizes.borrow_mut().remove(&id);
    }

    /// A one-shot C timer for the next deadline, which polls the tasks.
    fn arm_timer(&self) {
        let Some(deadline) = self.executor.next_deadline() else { return };
        let wait = deadline.saturating_sub(self.executor.now());
        let info = sys::MimiTimerCreateInfo {
            r#type: sys::MIMI_TYPE_TIMER_CREATE_INFO,
            intervalMilliseconds: u32::try_from(wait.as_millis()).unwrap_or(u32::MAX).max(1),
            ..Default::default()
        };
        let mut timer = sys::MimiTimer::NULL;
        if unsafe { (self.api.mimiCreateTimer)(self.instance, &info, &mut timer) } != sys::MIMI_SUCCESS {
            return;
        }
        let me = Weak::into_raw(self.me.clone()) as *mut c_void;
        unsafe { (self.api.mimiSetTimerListener)(timer, Some(timer_fired), me) };
    }
}

fn c(text: &str) -> CString {
    CString::new(text.replace('\0', "")).unwrap_or_default()
}

fn node(id: NodeId) -> sys::MimiNode {
    sys::MimiNode(id.raw())
}

fn id(node: sys::MimiNode) -> NodeId {
    NodeId::from_raw(node.0)
}

fn flag(on: bool) -> sys::MimiBool32 {
    if on { sys::MIMI_TRUE } else { sys::MIMI_FALSE }
}

fn color_value(color: Color) -> sys::MimiColor {
    let semantic = |semantic| sys::MimiColor { semantic, r: 0, g: 0, b: 0, a: 0 };
    match color {
        Color::Rgba(r, g, b, a) => sys::MimiColor { semantic: sys::MIMI_SEMANTIC_COLOR_NONE, r, g, b, a },
        Color::Label => semantic(sys::MIMI_SEMANTIC_COLOR_LABEL),
        Color::SecondaryLabel => semantic(sys::MIMI_SEMANTIC_COLOR_SECONDARY_LABEL),
        Color::Placeholder => semantic(sys::MIMI_SEMANTIC_COLOR_PLACEHOLDER),
        Color::Accent => semantic(sys::MIMI_SEMANTIC_COLOR_ACCENT),
        Color::OnAccent => semantic(sys::MIMI_SEMANTIC_COLOR_ON_ACCENT),
        Color::Separator => semantic(sys::MIMI_SEMANTIC_COLOR_SEPARATOR),
        Color::ControlBackground => semantic(sys::MIMI_SEMANTIC_COLOR_CONTROL_BACKGROUND),
        Color::WindowBackground => semantic(sys::MIMI_SEMANTIC_COLOR_WINDOW_BACKGROUND),
        Color::Error => semantic(sys::MIMI_SEMANTIC_COLOR_ERROR),
        Color::Warning => semantic(sys::MIMI_SEMANTIC_COLOR_WARNING),
        Color::Success => semantic(sys::MIMI_SEMANTIC_COLOR_SUCCESS),
    }
}

/// Polls the tasks, for the wake every task shares: `user_data` is one
/// weak handle to the `Calls`, posted again for each wake, so it's kept.
unsafe extern "C" fn poll(user_data: *mut c_void) {
    let weak = unsafe { Weak::from_raw(user_data as *const Calls) };
    // The handle's count for the next post, which reuses the pointer.
    std::mem::forget(weak.clone());
    if let Some(calls) = weak.upgrade() {
        calls.run_tasks();
    }
}

/// Polls the tasks, for a post that handed over a weak handle of its own.
unsafe extern "C" fn poll_once(user_data: *mut c_void) {
    let weak = unsafe { Weak::from_raw(user_data as *const Calls) };
    if let Some(calls) = weak.upgrade() {
        calls.run_tasks();
    }
}

unsafe extern "C" fn timer_fired(event: *const sys::MimiEventDataBaseHeader, user_data: *mut c_void) {
    let Some(event) = (unsafe { event.as_ref() }) else { return };
    if event.r#type != sys::MIMI_TYPE_EVENT_DATA_TIMER_FIRED {
        return;
    }
    let fired = unsafe { &*(event as *const _ as *const sys::MimiEventDataTimerFired) };
    let weak = unsafe { Weak::from_raw(user_data as *const Calls) };
    if let Some(calls) = weak.upgrade() {
        unsafe { (calls.api.mimiDestroyTimer)(fired.timer) };
        calls.run_tasks();
    }
}

/// A node's event, decoded; `None` for what the calls' side doesn't hear
/// yet, and `Some(None)` for the node going.
unsafe fn decode(event: &sys::MimiEventDataBaseHeader) -> Option<Option<UiEvent>> {
    macro_rules! as_ {
        ($t:ty) => {
            unsafe { &*(event as *const _ as *const $t) }
        };
    }
    let text = |p: *const std::ffi::c_char| {
        if p.is_null() { String::new() } else { unsafe { std::ffi::CStr::from_ptr(p) }.to_string_lossy().into_owned() }
    };
    Some(Some(match event.r#type {
        sys::MIMI_TYPE_EVENT_DATA_NODE_DESTROYED => return Some(None),
        sys::MIMI_TYPE_EVENT_DATA_CLICKED => UiEvent::Click,
        sys::MIMI_TYPE_EVENT_DATA_DOUBLE_CLICKED => UiEvent::DoubleClick,
        sys::MIMI_TYPE_EVENT_DATA_TEXT_CHANGED => {
            UiEvent::Changed(EventValue::Text(text(as_!(sys::MimiEventDataTextChanged).text)))
        }
        sys::MIMI_TYPE_EVENT_DATA_TOGGLED => {
            UiEvent::Changed(EventValue::Bool(as_!(sys::MimiEventDataToggled).checked != sys::MIMI_FALSE))
        }
        sys::MIMI_TYPE_EVENT_DATA_NUMBER_CHANGED => {
            UiEvent::Changed(EventValue::Number(as_!(sys::MimiEventDataNumberChanged).value))
        }
        sys::MIMI_TYPE_EVENT_DATA_SELECTION_CHANGED => {
            let index = as_!(sys::MimiEventDataSelectionChanged).index;
            UiEvent::Changed(EventValue::Index(usize::try_from(index).ok()?))
        }
        sys::MIMI_TYPE_EVENT_DATA_SUBMITTED => UiEvent::Submit,
        sys::MIMI_TYPE_EVENT_DATA_SEARCHED => UiEvent::Search(text(as_!(sys::MimiEventDataSearched).text)),
        sys::MIMI_TYPE_EVENT_DATA_FOCUS_CHANGED => {
            if as_!(sys::MimiEventDataFocusChanged).focused != sys::MIMI_FALSE {
                UiEvent::FocusIn
            } else {
                UiEvent::FocusOut
            }
        }
        sys::MIMI_TYPE_EVENT_DATA_HOVER_CHANGED => {
            UiEvent::Hover(as_!(sys::MimiEventDataHoverChanged).hovered != sys::MIMI_FALSE)
        }
        sys::MIMI_TYPE_EVENT_DATA_WINDOW_CLOSE_REQUESTED => UiEvent::WindowCloseRequested,
        _ => return None,
    }))
}

unsafe extern "C" fn listen(event: *const sys::MimiEventDataBaseHeader, user_data: *mut c_void) {
    let Some(event) = (unsafe { event.as_ref() }) else { return };
    let listener = user_data as *mut Listener;
    if event.r#type == sys::MIMI_TYPE_EVENT_DATA_NODE_RESIZED {
        let resized = unsafe { &*(event as *const _ as *const sys::MimiEventDataNodeResized) };
        let listener = unsafe { &*listener };
        if let Some(calls) = listener.calls.upgrade() {
            calls.resized(listener.id, Size::new(resized.size.width, resized.size.height));
        }
        return;
    }
    match unsafe { decode(event) } {
        // The node is gone, and its handler with it.
        Some(None) => {
            let listener = unsafe { Box::from_raw(listener) };
            if let Some(calls) = listener.calls.upgrade() {
                calls.forget(listener.id);
            }
        }
        Some(Some(event)) => {
            let listener = unsafe { &*listener };
            let Some(calls) = listener.calls.upgrade() else { return };
            let ui = calls.ui();
            mitsuami_model::task::with_current(&ui, || {
                mitsuami_model::reactive::batch(|| (listener.handler)(&event));
            });
            calls.run_tasks();
        }
        None => {}
    }
}

impl Calls {
    fn set(&self, id: NodeId, prop: Prop) {
        let n = node(id);
        let api = self.api;
        match table::carried(&prop) {
            Carried::Text(property, value) => {
                let value = c(&value);
                self.ok(unsafe { (api.mimiSetTextProperty)(n, property, value.as_ptr()) });
            }
            Carried::Path(property, path) => {
                let value = c(&path.to_string_lossy());
                self.ok(unsafe { (api.mimiSetTextProperty)(n, property, value.as_ptr()) });
            }
            Carried::Bool(property, value) => self.ok(unsafe { (api.mimiSetBoolProperty)(n, property, flag(value)) }),
            Carried::Number(property, value) => self.ok(unsafe { (api.mimiSetNumberProperty)(n, property, value) }),
            Carried::Enum(property, value) => self.ok(unsafe { (api.mimiSetEnumProperty)(n, property, value) }),
            Carried::Color(property, value) => {
                self.ok(unsafe { (api.mimiSetColorProperty)(n, property, color_value(value)) });
            }
            Carried::Strings(property, values) => {
                let values: Vec<CString> = values.iter().map(|v| c(v)).collect();
                let pointers: Vec<_> = values.iter().map(|v| v.as_ptr()).collect();
                let count = u32::try_from(pointers.len()).unwrap_or(u32::MAX);
                self.ok(unsafe { (api.mimiSetStringsProperty)(n, property, count, pointers.as_ptr()) });
            }
            Carried::Index(property, index) => self.ok(unsafe { (api.mimiSetIndexProperty)(n, property, index) }),
            Carried::Call(_) if matches!(prop, Prop::Range { .. } | Prop::Step(_)) => {
                // One call takes both: the other half is the one set last.
                let held = self.props.borrow().get(&id).cloned().unwrap_or_default();
                let (mut min, mut max, mut step) = (0.0, 100.0, 0.0);
                for p in held.iter().chain([&prop]) {
                    match p {
                        Prop::Range { min: lo, max: hi } => (min, max) = (*lo, *hi),
                        Prop::Step(s) => step = s.unwrap_or(0.0),
                        _ => {}
                    }
                }
                self.ok(unsafe { (api.mimiSetNumberRange)(n, min, max, step) });
            }
            Carried::Call(call) => self.gap(format!("{} by {call}", prop_name(&prop))),
            Carried::Made(how) => self.gap(format!("{} as {how} sets it", prop_name(&prop))),
            Carried::Elsewhere(why) => self.gap(format!("{}: {why}", prop_name(&prop))),
            Carried::Gap(what) => self.gap(what),
        }
        let mut props = self.props.borrow_mut();
        let held = props.entry(id).or_default();
        held.retain(|p| p.key() != prop.key());
        held.push(prop);
    }
}

/// A prop's name, for a gap.
fn prop_name(prop: &Prop) -> String {
    let debug = format!("{prop:?}");
    debug.split(['(', ' ', '{']).next().unwrap_or("a prop").to_owned()
}

impl Operations for Calls {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn create(&self, kind: WidgetKind, props: Vec<Prop>) -> NodeId {
        let Some(c_kind) = table::node_kind(kind) else {
            self.gap(format!("a node of kind {kind:?}"));
            return self.create(WidgetKind::Container, props);
        };
        if !matches!(
            kind,
            WidgetKind::Window
                | WidgetKind::ScrollView
                | WidgetKind::List
                | WidgetKind::Table
                | WidgetKind::Tree
                | WidgetKind::Native
        ) {
            let info =
                sys::MimiNodeCreateInfo { r#type: sys::MIMI_TYPE_NODE_CREATE_INFO, kind: c_kind, ..Default::default() };
            let mut made = sys::MimiNode::NULL;
            self.ok(unsafe { (self.api.mimiCreateNode)(self.instance, &info, &mut made) });
            let id = id(made);
            for prop in props {
                self.set(id, prop);
            }
            return id;
        }
        self.gap(format!("a {kind:?} made by its own create call"));
        self.create(WidgetKind::Container, props)
    }

    fn create_window(&self, title: String, size: WindowSize) -> NodeId {
        let title = c(&title);
        let (width, height) = match size {
            WindowSize::Fixed(s) => (s.width, s.height),
            other => {
                self.gap(format!("a window sized {other:?}"));
                (800.0, 600.0)
            }
        };
        let info = sys::MimiWindowCreateInfo {
            r#type: sys::MIMI_TYPE_WINDOW_CREATE_INFO,
            title: title.as_ptr(),
            size: sys::MimiExtent2Df { width, height },
            ..Default::default()
        };
        let mut window = sys::MimiNode::NULL;
        self.ok(unsafe { (self.api.mimiCreateWindow)(self.instance, &info, &mut window) });
        id(window)
    }

    fn set_prop(&self, id: NodeId, prop: Prop) {
        self.set(id, prop);
    }

    fn set_style(&self, id: NodeId, style: Style) {
        let laid = crate::layout::laid(&style);
        for gap in &laid.gaps {
            self.gap(*gap);
        }
        let info = laid.info();
        self.ok(unsafe { (self.api.mimiSetLayout)(node(id), &info) });
        // Text alignment and direction are enum properties in C.
        if let Some(align) = style.text_align {
            let value = match align {
                mitsuami_model::widget::TextAlign::Start => sys::MIMI_TEXT_ALIGN_START,
                mitsuami_model::widget::TextAlign::Center => sys::MIMI_TEXT_ALIGN_CENTER,
                mitsuami_model::widget::TextAlign::End => sys::MIMI_TEXT_ALIGN_END,
            };
            self.ok(unsafe { (self.api.mimiSetEnumProperty)(node(id), sys::MIMI_ENUM_PROPERTY_TEXT_ALIGN, value) });
        }
        self.styles.borrow_mut().insert(id, style);
    }

    fn set_a11y(&self, id: NodeId, a11y: A11yProps) {
        let n = node(id);
        let text = |property, value: &Option<String>| {
            let value = c(value.as_deref().unwrap_or(""));
            self.ok(unsafe { (self.api.mimiSetTextProperty)(n, property, value.as_ptr()) });
        };
        text(sys::MIMI_TEXT_PROPERTY_A11Y_LABEL, &a11y.label);
        text(sys::MIMI_TEXT_PROPERTY_A11Y_DESCRIPTION, &a11y.description);
        text(sys::MIMI_TEXT_PROPERTY_A11Y_VALUE, &a11y.value);
        self.ok(unsafe { (self.api.mimiSetBoolProperty)(n, sys::MIMI_BOOL_PROPERTY_A11Y_HIDDEN, flag(a11y.hidden)) });
        if a11y.role.is_some() || a11y.labelled_by.is_some() {
            self.gap("an accessibility role or label node from Rust's A11yProps");
        }
        self.a11y.borrow_mut().insert(id, a11y);
    }

    fn set_test_id(&self, id: NodeId, test_id: String) {
        let value = c(&test_id);
        self.ok(unsafe { (self.api.mimiSetTextProperty)(node(id), sys::MIMI_TEXT_PROPERTY_TEST_ID, value.as_ptr()) });
        self.test_ids.borrow_mut().insert(id, test_id);
    }

    fn add_handler(&self, id: NodeId, handler: Handler) {
        self.handlers.borrow_mut().entry(id).or_default().push(handler.clone());
        let listener = Box::into_raw(Box::new(Listener { calls: self.me.clone(), id, handler })) as *mut c_void;
        let result = unsafe { (self.api.mimiAddNodeListener)(node(id), Some(listen), listener) };
        if result != sys::MIMI_SUCCESS {
            drop(unsafe { Box::from_raw(listener as *mut Listener) });
        }
    }

    fn emit(&self, id: NodeId, event: UiEvent) {
        // To the node's handlers on this side, in the next turn, as the
        // core sends it: a Rust value, which no C event carries.
        self.emitted.borrow_mut().push((id, event));
        self.post();
    }

    fn insert_child(&self, parent: NodeId, child: NodeId, index: Option<usize>) {
        match index {
            Some(index) => {
                let index = u32::try_from(index).unwrap_or(u32::MAX);
                self.ok(unsafe { (self.api.mimiInsertChild)(node(parent), node(child), index) });
            }
            None => self.append_child(parent, child),
        }
    }

    fn append_child(&self, parent: NodeId, child: NodeId) {
        let child = node(child);
        self.ok(unsafe { (self.api.mimiAppendChildren)(node(parent), 1, &child) });
    }

    fn set_children(&self, parent: NodeId, children: Vec<NodeId>) {
        // C has no call for a whole list: each in its place, then the rest
        // destroyed, as the core drops those left out.
        let old = self.children(parent);
        for (i, child) in children.iter().enumerate() {
            self.insert_child(parent, *child, Some(i));
        }
        for gone in old.into_iter().filter(|c| !children.contains(c)) {
            self.destroy(gone);
        }
    }

    fn destroy(&self, id: NodeId) {
        self.ok(unsafe { (self.api.mimiDestroyNode)(node(id)) });
        self.styles.borrow_mut().remove(&id);
        self.a11y.borrow_mut().remove(&id);
        self.props.borrow_mut().remove(&id);
        self.test_ids.borrow_mut().remove(&id);
    }

    fn exists(&self, id: NodeId) -> bool {
        unsafe { (self.api.mimiIsNodeValid)(node(id)) != sys::MIMI_FALSE }
    }

    fn kind(&self, id: NodeId) -> Option<WidgetKind> {
        let mut kind = 0;
        (unsafe { (self.api.mimiGetNodeKind)(node(id), &mut kind) } == sys::MIMI_SUCCESS)
            .then(|| table::widget_kind(kind))
            .flatten()
    }

    fn props(&self, id: NodeId) -> Vec<Prop> {
        self.props.borrow().get(&id).cloned().unwrap_or_default()
    }

    fn style(&self, id: NodeId) -> Option<Style> {
        self.exists(id).then(|| self.styles.borrow().get(&id).cloned().unwrap_or_default())
    }

    fn a11y(&self, id: NodeId) -> Option<A11yProps> {
        self.exists(id).then(|| self.a11y.borrow().get(&id).cloned().unwrap_or_default())
    }

    fn test_id(&self, id: NodeId) -> Option<String> {
        self.test_ids.borrow().get(&id).cloned()
    }

    fn parent(&self, id: NodeId) -> Option<NodeId> {
        let mut parent = sys::MimiNode::NULL;
        let ok = unsafe { (self.api.mimiGetParent)(node(id), &mut parent) } == sys::MIMI_SUCCESS;
        (ok && parent.0 != 0).then(|| self::id(parent))
    }

    fn children(&self, id: NodeId) -> Vec<NodeId> {
        let mut count = 0;
        if unsafe { (self.api.mimiEnumerateChildren)(node(id), 0, &mut count, std::ptr::null_mut()) }
            != sys::MIMI_SUCCESS
        {
            return Vec::new();
        }
        let mut children = vec![sys::MimiNode::NULL; count as usize];
        unsafe { (self.api.mimiEnumerateChildren)(node(id), count, &mut count, children.as_mut_ptr()) };
        children.truncate(count as usize);
        children.into_iter().map(self::id).collect()
    }

    fn frame(&self, id: NodeId) -> Option<Rect> {
        let mut r = sys::MimiRect2Df::default();
        (unsafe { (self.api.mimiGetNodeFrame)(node(id), &mut r) } == sys::MIMI_SUCCESS)
            .then(|| Rect::new(r.offset.x, r.offset.y, r.extent.width, r.extent.height))
    }

    fn visible_rect(&self, id: NodeId) -> Option<Rect> {
        let mut r = sys::MimiRect2Df::default();
        (unsafe { (self.api.mimiGetVisibleRect)(node(id), &mut r) } == sys::MIMI_SUCCESS)
            .then(|| Rect::new(r.offset.x, r.offset.y, r.extent.width, r.extent.height))
    }

    fn window_of(&self, id: NodeId) -> Option<NodeId> {
        let mut at = id;
        loop {
            if self.kind(at) == Some(WidgetKind::Window) {
                return Some(at);
            }
            at = self.parent(at)?;
        }
    }

    fn metrics(&self) -> PlatformMetrics {
        let mut m = sys::MimiPlatformMetrics { r#type: sys::MIMI_TYPE_PLATFORM_METRICS, ..Default::default() };
        self.ok(unsafe { (self.api.mimiGetPlatformMetrics)(self.instance, &mut m) });
        let insets = |i: sys::MimiInsets| Insets { top: i.top, right: i.end, bottom: i.bottom, left: i.start };
        PlatformMetrics {
            scale_factor: m.scaleFactor,
            spacing: SpacingScale {
                xs: m.spacingXs,
                sm: m.spacingSm,
                md: m.spacingMd,
                lg: m.spacingLg,
                xl: m.spacingXl,
                indent: m.spacingIndent,
            },
            font_sizes: FontSizes {
                large_title: m.largeTitleSize,
                title: m.titleSize,
                headline: m.headlineSize,
                body: m.bodySize,
                callout: m.calloutSize,
                caption: m.captionSize,
                monospace: m.monospaceSize,
            },
            dark_mode: m.darkMode != sys::MIMI_FALSE,
            high_contrast: m.highContrast != sys::MIMI_FALSE,
            reduced_motion: m.reducedMotion != sys::MIMI_FALSE,
            tab_insets: insets(m.tabInsets),
            group_insets: insets(m.groupInsets),
            titled_group_insets: insets(m.titledGroupInsets),
            split_divider: m.splitDivider,
            text_area_insets: insets(m.textAreaInsets),
        }
    }

    fn toolkit(&self) -> Toolkit {
        match unsafe { (self.api.mimiGetToolkit)() } {
            sys::MIMI_TOOLKIT_APPKIT => Toolkit::AppKit,
            sys::MIMI_TOOLKIT_WINUI => Toolkit::WinUi,
            sys::MIMI_TOOLKIT_QT => Toolkit::Qt,
            _ => Toolkit::Gtk,
        }
    }

    fn focus(&self, id: NodeId) {
        self.ok(unsafe { (self.api.mimiFocusNode)(node(id)) });
    }

    fn focused(&self, window: NodeId) -> Option<NodeId> {
        let mut focused = sys::MimiNode::NULL;
        let ok = unsafe { (self.api.mimiGetFocusedNode)(node(window), &mut focused) } == sys::MIMI_SUCCESS;
        (ok && focused.0 != 0).then(|| id(focused))
    }

    fn set_tab_index(&self, id: NodeId, index: Option<u32>) {
        let index = index.map_or(-1, |i| i32::try_from(i).unwrap_or(i32::MAX));
        self.ok(unsafe { (self.api.mimiSetTabIndex)(node(id), index) });
    }

    fn select_text(&self, id: NodeId, range: std::ops::Range<usize>) {
        let at = |i: usize| u32::try_from(i).unwrap_or(u32::MAX);
        self.ok(unsafe { (self.api.mimiSelectText)(node(id), at(range.start), at(range.end)) });
    }

    fn present(&self, id: NodeId) {
        self.ok(unsafe { (self.api.mimiPresentWindow)(node(id)) });
    }

    fn scroll_to(&self, id: NodeId, offset: Point) {
        let offset = sys::MimiOffset2Df { x: offset.x, y: offset.y };
        self.ok(unsafe { (self.api.mimiScrollTo)(node(id), offset) });
    }

    fn scroll_into_view(&self, id: NodeId) {
        self.ok(unsafe { (self.api.mimiScrollIntoView)(node(id)) });
    }

    fn scroll_to_row(&self, _id: NodeId, _row: RowKey) {
        self.gap("scrolling to a list's row by its key");
    }

    fn splice_rows(&self, _id: NodeId, _at: usize, _remove: usize, _insert: Vec<RowKey>) {
        self.gap("a list's rows spliced by key");
    }

    fn measured_size(&self, id: Option<NodeId>) -> Size {
        let Some(id) = id else { return Size::ZERO };
        if let Some(size) = self.sizes.borrow().get(&id) {
            return *size;
        }
        self.frame(id).map_or(Size::ZERO, |r| r.size)
    }

    fn observe_size(&self, target: Box<dyn Fn() -> Option<NodeId>>, size: mitsuami_reactive::Signal<Size>) -> u64 {
        let key = self.next_observer.get();
        self.next_observer.set(key + 1);
        self.observers.borrow_mut().insert(key, Observer { target, size, node: None });
        // Its target may be built after this: looked at again each turn.
        self.post();
        key
    }

    fn unobserve_size(&self, id: u64) {
        self.observers.borrow_mut().remove(&id);
    }

    fn set_menu(&self, _menu: MenuBar) {
        self.gap("the app's menus from Rust's MenuBar");
    }

    fn set_window_menu(&self, _window: NodeId, _menu: MenuBar) {
        self.gap("a window's menus from Rust's MenuBar");
    }

    fn set_tray(&self, _tray: TrayIcon) {
        self.gap("the tray icon from Rust's TrayIcon");
    }

    fn spawn(&self, future: LocalFuture, owner: Option<mitsuami_reactive::Owner>) -> TaskHandle {
        let task = self.executor.spawn(future, owner);
        // Polled once the call that spawned it returns, on the instance's
        // thread.
        self.post();
        TaskHandle::new(task, self.ui().downgrade())
    }

    fn cancel_task(&self, task: u64) {
        self.executor.cancel(task);
    }

    fn now(&self) -> Duration {
        self.executor.now()
    }

    fn sleep_until(&self, deadline: Duration) -> Sleep {
        Sleep::until(self.ui(), deadline)
    }

    fn add_timer(&self, deadline: Duration, waker: std::task::Waker) -> u64 {
        let timer = self.executor.add_timer(deadline, waker);
        self.arm_timer();
        timer
    }

    fn remove_timer(&self, deadline: Duration, timer: u64) {
        self.executor.remove_timer(deadline, timer);
    }

    fn clipboard_text(&self) -> Answer<Option<String>> {
        self.gap("the clipboard's text as a future");
        Box::pin(std::future::ready(None))
    }

    fn set_clipboard_text(&self, _text: &str) -> Answer<Result<(), ServiceError>> {
        self.gap("setting the clipboard's text as a future");
        Box::pin(std::future::ready(Err(ServiceError::Unavailable)))
    }

    fn alert(&self, _parent: Option<NodeId>, _alert: Alert) -> Answer<usize> {
        self.gap("an alert as a future");
        Box::pin(std::future::pending())
    }

    fn open_file(&self, _parent: Option<NodeId>, _request: OpenFile) -> Answer<Option<Vec<std::path::PathBuf>>> {
        self.gap("an open dialog as a future");
        Box::pin(std::future::ready(None))
    }

    fn save_file(&self, _parent: Option<NodeId>, _request: SaveFile) -> Answer<Option<std::path::PathBuf>> {
        self.gap("a save dialog as a future");
        Box::pin(std::future::ready(None))
    }

    fn trash(&self, _parent: Option<NodeId>, _paths: Vec<std::path::PathBuf>) -> Answer<Result<(), ServiceError>> {
        self.gap("the trash as a future");
        Box::pin(std::future::ready(Err(ServiceError::Unavailable)))
    }

    fn launch(&self, _parent: Option<NodeId>, _target: Launch) -> Answer<Result<(), ServiceError>> {
        self.gap("launching as a future");
        Box::pin(std::future::ready(Err(ServiceError::Unavailable)))
    }

    fn notify(&self, _notification: Notification) -> Answer<Result<(), ServiceError>> {
        self.gap("a notification as a future");
        Box::pin(std::future::ready(Err(ServiceError::Unavailable)))
    }

    fn withdraw_notification(&self, _id: &str) {
        self.gap("withdrawing a notification");
    }

    fn on_notification_activated(&self, _handler: Rc<dyn Fn(&str)>) {
        self.gap("hearing a notification clicked");
    }

    fn on_reopen(&self, _handler: Rc<dyn Fn(&Reopen)>) {
        self.gap("hearing the app launched again");
    }

    fn tray_shown(&self) -> mitsuami_reactive::Signal<bool> {
        self.gap("whether the tray icon shows");
        mitsuami_reactive::signal(false)
    }

    fn quit(&self) {
        self.gap("quitting from a plug-in");
    }
}
