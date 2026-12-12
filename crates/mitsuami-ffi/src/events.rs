//! Events: what happens, delivered to the instance's callback as a struct
//! whose `type` says which.

use std::task::Poll;

use mitsuami::core::{Color, EventValue, Prop, UiEvent};

use super::*;

/// What every event starts with: switch on `type`, then cast to the event's
/// own struct (`MIMI_TYPE_EVENT_DATA_CLICKED`: `MimiEventDataClicked`).
#[repr(C)]
pub struct MimiEventDataBaseHeader {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
}

/// The instance has started: make the windows. The first event.
#[repr(C)]
pub struct MimiEventDataInstanceReady {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub instance: MimiInstance,
}

// Each event about a node starts with the node and the app's data for
// it. Written out, not made by a macro, so cbindgen sees them.

/// A node is gone: destroyed by the app, with its parent, or with the
/// instance. The last event that names it: free its `nodeUserData`
/// here. It comes after the call or the turn that destroyed it.
#[repr(C)]
pub struct MimiEventDataNodeDestroyed {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The `userData` the node was made with.
    pub nodeUserData: *mut c_void,
}

/// A button, a toggle button or a container that reports clicks
/// (`MIMI_BOOL_PROPERTY_CLICKABLE`) was clicked.
#[repr(C)]
pub struct MimiEventDataClicked {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The `userData` the node was made with.
    pub nodeUserData: *mut c_void,
}

/// A container that reports it (`MIMI_BOOL_PROPERTY_DOUBLE_CLICKABLE`)
/// was double-clicked.
#[repr(C)]
pub struct MimiEventDataDoubleClicked {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The `userData` the node was made with.
    pub nodeUserData: *mut c_void,
}

/// The user changed a text field's text.
#[repr(C)]
pub struct MimiEventDataTextChanged {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The `userData` the node was made with.
    pub nodeUserData: *mut c_void,
    pub text: *const c_char,
}

/// The user turned a checkbox, a switch or a toggle button on or off.
#[repr(C)]
pub struct MimiEventDataToggled {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The `userData` the node was made with.
    pub nodeUserData: *mut c_void,
    pub checked: MimiBool32,
}

/// The user changed a slider's or a number field's value.
#[repr(C)]
pub struct MimiEventDataNumberChanged {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The `userData` the node was made with.
    pub nodeUserData: *mut c_void,
    pub value: f64,
}

/// The user chose an option of a drop-down or a radio group, a tab, or
/// a document tab: `index` is which.
#[repr(C)]
pub struct MimiEventDataSelectionChanged {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The `userData` the node was made with.
    pub nodeUserData: *mut c_void,
    pub index: u32,
}

/// The user chose a colour in a colour well.
#[repr(C)]
pub struct MimiEventDataColorChanged {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The `userData` the node was made with.
    pub nodeUserData: *mut c_void,
    pub color: MimiColor,
}

/// Return in a text field.
#[repr(C)]
pub struct MimiEventDataSubmitted {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The `userData` the node was made with.
    pub nodeUserData: *mut c_void,
}

/// A search field searches, when its platform does: `text` is what for.
#[repr(C)]
pub struct MimiEventDataSearched {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The `userData` the node was made with.
    pub nodeUserData: *mut c_void,
    pub text: *const c_char,
}

/// The user picked a search field's suggestion: `index` is which.
#[repr(C)]
pub struct MimiEventDataSuggestionChosen {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The `userData` the node was made with.
    pub nodeUserData: *mut c_void,
    pub index: u32,
}

/// The node took the keyboard focus, or lost it.
#[repr(C)]
pub struct MimiEventDataFocusChanged {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The `userData` the node was made with.
    pub nodeUserData: *mut c_void,
    pub focused: MimiBool32,
}

/// The pointer came over a container that reports it
/// (`MIMI_BOOL_PROPERTY_REPORTS_HOVER`), or left.
#[repr(C)]
pub struct MimiEventDataHoverChanged {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The `userData` the node was made with.
    pub nodeUserData: *mut c_void,
    pub hovered: MimiBool32,
}

/// A key the node takes (`mimiSetKeys`) was pressed: `index` is its
/// place in the list the app gave.
#[repr(C)]
pub struct MimiEventDataKeyPressed {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The `userData` the node was made with.
    pub nodeUserData: *mut c_void,
    pub index: u32,
}

/// A scroll view's offset changed, by the user or `mimiScrollTo`.
#[repr(C)]
pub struct MimiEventDataScrolled {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The `userData` the node was made with.
    pub nodeUserData: *mut c_void,
    pub offset: MimiOffset2Df,
}

/// The user dismissed a popover (a click outside it, Escape), or it
/// showed.
#[repr(C)]
pub struct MimiEventDataPopoverShownChanged {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The `userData` the node was made with.
    pub nodeUserData: *mut c_void,
    pub shown: MimiBool32,
}

/// The user asked to close a document tab: `index` is which. It stays
/// until the app takes it away.
#[repr(C)]
pub struct MimiEventDataTabCloseRequested {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The `userData` the node was made with.
    pub nodeUserData: *mut c_void,
    pub index: u32,
}

/// The user moved a document tab from `fromIndex` to `toIndex`. It's
/// shown there already, and the titles and the chosen tab follow.
#[repr(C)]
pub struct MimiEventDataTabMoved {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The `userData` the node was made with.
    pub nodeUserData: *mut c_void,
    pub fromIndex: u32,
    pub toIndex: u32,
}

/// The user asked for a new document tab.
#[repr(C)]
pub struct MimiEventDataNewTabRequested {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The `userData` the node was made with.
    pub nodeUserData: *mut c_void,
}

/// The user asked to close a window: its close button, Escape on a
/// modal one, quitting. It stays until the app destroys it, unless it
/// was made with `MIMI_WINDOW_CREATE_DESTROY_ON_CLOSE_BIT`.
#[repr(C)]
pub struct MimiEventDataWindowCloseRequested {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The `userData` the node was made with.
    pub nodeUserData: *mut c_void,
}

/// A window's content was resized, by the user or the platform.
#[repr(C)]
pub struct MimiEventDataWindowResized {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The `userData` the node was made with.
    pub nodeUserData: *mut c_void,
    pub size: MimiExtent2Df,
}

/// A window became the active one, taking keys, or stopped being it.
#[repr(C)]
pub struct MimiEventDataWindowActiveChanged {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The `userData` the node was made with.
    pub nodeUserData: *mut c_void,
    pub active: MimiBool32,
}

/// The user or the platform put a window in full screen or took it
/// out; not sent for the app's own `MIMI_BOOL_PROPERTY_FULL_SCREEN`.
#[repr(C)]
pub struct MimiEventDataWindowFullScreenChanged {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The `userData` the node was made with.
    pub nodeUserData: *mut c_void,
    pub fullScreen: MimiBool32,
}

/// The user or the platform maximized a window or restored it; not sent
/// for the app's own `MIMI_BOOL_PROPERTY_MAXIMIZED`.
#[repr(C)]
pub struct MimiEventDataWindowMaximizedChanged {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The `userData` the node was made with.
    pub nodeUserData: *mut c_void,
    pub maximized: MimiBool32,
}

/// A window's restored frame changed, as it showed or as the user moved
/// or resized it: what `mimiGetWindowFrame` gives.
#[repr(C)]
pub struct MimiEventDataWindowFrameChanged {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The `userData` the node was made with.
    pub nodeUserData: *mut c_void,
    pub frame: MimiRect2Df,
    pub hasPosition: MimiBool32,
}

/// Calls the instance's callback with `event`, a struct that starts with
/// `type` and `next`.
pub(crate) fn emit<T>(event: &T) {
    let callback = STATE.with(|s| s.borrow().as_ref().map(|s| (s.callback, s.user)));
    if let Some((Some(callback), user)) = callback {
        unsafe { callback((event as *const T).cast(), user as *mut c_void) };
    }
}

fn flag(on: bool) -> MimiBool32 {
    if on { MIMI_TRUE } else { MIMI_FALSE }
}

/// Starts delivering a node's events, with `user` as its `nodeUserData`,
/// and its `NODE_DESTROYED` when it goes.
pub(crate) fn watch(ui: &Ui, id: NodeId, user: *mut c_void) {
    STATE.with(|s| {
        if let Some(s) = s.borrow_mut().as_mut() {
            s.nodes.insert(id.raw(), user as usize);
        }
    });
    let gone = Gone(id.raw());
    ui.on_event(id, move |event| {
        let _ = &gone;
        deliver(id, event);
    });
}

/// Kept by a node's handler, which the core drops with the node: then its
/// `NODE_DESTROYED` waits for the core's turn to end.
struct Gone(u64);

impl Drop for Gone {
    fn drop(&mut self) {
        let id = self.0;
        let _ = STATE.try_with(|s| {
            if let Ok(mut s) = s.try_borrow_mut()
                && let Some(s) = s.as_mut()
                && s.nodes.contains_key(&id)
            {
                s.destroyed.push_back(id);
                if let Some(waker) = s.waker.take() {
                    waker.wake();
                }
            }
        });
    }
}

/// Delivers the `NODE_DESTROYED` events waiting, forgetting those nodes.
pub(crate) fn deliver_destroyed() {
    loop {
        let next = STATE.with(|s| {
            let mut s = s.borrow_mut();
            let s = s.as_mut()?;
            let id = s.destroyed.pop_front()?;
            s.tab_titles.remove(&id);
            Some((id, s.nodes.remove(&id).unwrap_or(0)))
        });
        let Some((id, user)) = next else { break };
        windows::forget(id);
        emit(&MimiEventDataNodeDestroyed {
            r#type: MIMI_TYPE_EVENT_DATA_NODE_DESTROYED,
            next: std::ptr::null(),
            node: MimiNode(id),
            nodeUserData: user as *mut c_void,
        });
    }
}

/// The run is over: the instance lets go of its `Ui` (which the platform
/// may keep), so later calls fail, and every node still alive is gone to
/// the app: each sends `NODE_DESTROYED`, newest first, so a node's
/// children come before it.
pub(crate) fn end() {
    STATE.with(|s| {
        if let Some(s) = s.borrow_mut().as_mut() {
            s.ui = None;
            let mut left: Vec<u64> = s.nodes.keys().copied().filter(|id| !s.destroyed.contains(id)).collect();
            left.sort_unstable_by(|a, b| b.cmp(a));
            s.destroyed.extend(left);
        }
    });
    deliver_destroyed();
}

/// A task on the `Ui` that delivers `NODE_DESTROYED` events when the turn
/// that destroyed their nodes is over. It ends with the instance.
pub(crate) async fn destroyed_task() {
    std::future::poll_fn(|cx| {
        let alive = STATE.with(|s| match s.borrow_mut().as_mut() {
            Some(s) => {
                s.waker = Some(cx.waker().clone());
                true
            }
            None => false,
        });
        if !alive {
            return Poll::Ready(());
        }
        deliver_destroyed();
        Poll::Pending
    })
    .await
}

/// Sends the event for `event` on node `id`, if the API has one.
fn deliver(id: NodeId, event: &UiEvent) {
    let node = MimiNode(id.raw());
    let nodeUserData = user_data(id);
    let next = std::ptr::null();
    macro_rules! send {
        ($name:ident, $tag:ident $(, $field:ident: $value:expr)*) => {
            emit(&$name { r#type: $tag, next, node, nodeUserData $(, $field: $value)* })
        };
    }
    match event {
        UiEvent::Click => send!(MimiEventDataClicked, MIMI_TYPE_EVENT_DATA_CLICKED),
        UiEvent::DoubleClick => send!(MimiEventDataDoubleClicked, MIMI_TYPE_EVENT_DATA_DOUBLE_CLICKED),
        UiEvent::Changed(EventValue::Text(text)) => {
            let text = c_string(text);
            send!(MimiEventDataTextChanged, MIMI_TYPE_EVENT_DATA_TEXT_CHANGED, text: text.as_ptr())
        }
        UiEvent::Changed(EventValue::Bool(on)) => {
            send!(MimiEventDataToggled, MIMI_TYPE_EVENT_DATA_TOGGLED, checked: flag(*on))
        }
        UiEvent::Changed(EventValue::Number(value)) => {
            send!(MimiEventDataNumberChanged, MIMI_TYPE_EVENT_DATA_NUMBER_CHANGED, value: *value)
        }
        UiEvent::Changed(EventValue::Index(index)) => {
            let index = u32::try_from(*index).unwrap_or(u32::MAX);
            send!(MimiEventDataSelectionChanged, MIMI_TYPE_EVENT_DATA_SELECTION_CHANGED, index: index)
        }
        UiEvent::Changed(EventValue::Color(Color::Rgba(r, g, b, a))) => {
            let color = MimiColor { semantic: MIMI_SEMANTIC_COLOR_NONE, r: *r, g: *g, b: *b, a: *a };
            send!(MimiEventDataColorChanged, MIMI_TYPE_EVENT_DATA_COLOR_CHANGED, color: color)
        }
        UiEvent::Submit => send!(MimiEventDataSubmitted, MIMI_TYPE_EVENT_DATA_SUBMITTED),
        UiEvent::Search(text) => {
            let text = c_string(text);
            send!(MimiEventDataSearched, MIMI_TYPE_EVENT_DATA_SEARCHED, text: text.as_ptr())
        }
        UiEvent::SuggestionChosen(index) => {
            let index = u32::try_from(*index).unwrap_or(u32::MAX);
            send!(MimiEventDataSuggestionChosen, MIMI_TYPE_EVENT_DATA_SUGGESTION_CHOSEN, index: index)
        }
        UiEvent::FocusIn | UiEvent::FocusOut => {
            let focused = flag(*event == UiEvent::FocusIn);
            send!(MimiEventDataFocusChanged, MIMI_TYPE_EVENT_DATA_FOCUS_CHANGED, focused: focused)
        }
        UiEvent::Hover(over) => {
            send!(MimiEventDataHoverChanged, MIMI_TYPE_EVENT_DATA_HOVER_CHANGED, hovered: flag(*over))
        }
        UiEvent::Key(shortcut) => {
            let keys = ui().ok().and_then(|ui| {
                ui.props(id).into_iter().find_map(|p| match p {
                    Prop::Keys(keys) => Some(keys),
                    _ => None,
                })
            });
            let Some(index) = keys.and_then(|k| k.iter().position(|s| s == shortcut)) else { return };
            send!(MimiEventDataKeyPressed, MIMI_TYPE_EVENT_DATA_KEY_PRESSED, index: index as u32)
        }
        UiEvent::Scrolled(at) => {
            let offset = MimiOffset2Df { x: at.x, y: at.y };
            send!(MimiEventDataScrolled, MIMI_TYPE_EVENT_DATA_SCROLLED, offset: offset)
        }
        UiEvent::PopoverShownChanged(shown) => {
            send!(MimiEventDataPopoverShownChanged, MIMI_TYPE_EVENT_DATA_POPOVER_SHOWN_CHANGED, shown: flag(*shown))
        }
        UiEvent::TabCloseRequested(index) => {
            let index = u32::try_from(*index).unwrap_or(u32::MAX);
            send!(MimiEventDataTabCloseRequested, MIMI_TYPE_EVENT_DATA_TAB_CLOSE_REQUESTED, index: index)
        }
        UiEvent::TabMoved { from, to } => send!(
            MimiEventDataTabMoved,
            MIMI_TYPE_EVENT_DATA_TAB_MOVED,
            fromIndex: u32::try_from(*from).unwrap_or(u32::MAX),
            toIndex: u32::try_from(*to).unwrap_or(u32::MAX)
        ),
        UiEvent::NewTabRequested => send!(MimiEventDataNewTabRequested, MIMI_TYPE_EVENT_DATA_NEW_TAB_REQUESTED),
        UiEvent::WindowCloseRequested => {
            send!(MimiEventDataWindowCloseRequested, MIMI_TYPE_EVENT_DATA_WINDOW_CLOSE_REQUESTED);
            windows::closed(id);
        }
        UiEvent::WindowResized(size) => {
            send!(MimiEventDataWindowResized, MIMI_TYPE_EVENT_DATA_WINDOW_RESIZED, size: (*size).into())
        }
        UiEvent::WindowActiveChanged(on) => {
            send!(MimiEventDataWindowActiveChanged, MIMI_TYPE_EVENT_DATA_WINDOW_ACTIVE_CHANGED, active: flag(*on))
        }
        UiEvent::FullScreenChanged(on) => send!(
            MimiEventDataWindowFullScreenChanged,
            MIMI_TYPE_EVENT_DATA_WINDOW_FULL_SCREEN_CHANGED,
            fullScreen: flag(*on)
        ),
        UiEvent::MaximizedChanged(on) => send!(
            MimiEventDataWindowMaximizedChanged,
            MIMI_TYPE_EVENT_DATA_WINDOW_MAXIMIZED_CHANGED,
            maximized: flag(*on)
        ),
        UiEvent::FrameChanged(frame) => {
            let (frame, has_position) = windows::frame_of(frame);
            send!(
                MimiEventDataWindowFrameChanged,
                MIMI_TYPE_EVENT_DATA_WINDOW_FRAME_CHANGED,
                frame: frame,
                hasPosition: flag(has_position)
            )
        }
        _ => {}
    }
}
