//! Events: what happens, delivered to the instance's callback as a struct
//! whose `type` says which.

use mitsuami::core::UiCore;
use std::task::Poll;

use std::collections::HashSet;

use mitsuami::core::{EventValue, Prop, UiEvent, WidgetKind};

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

/// An embedded instance's app is done: its last window closed, or
/// `mimiRequestExit`. Every node has sent `NODE_DESTROYED` and its other
/// calls fail now: destroy it, which may be done in this callback. The
/// last event. A running instance's end is `mimiRunInstance` returning.
#[repr(C)]
pub struct MimiEventDataInstanceEnded {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub instance: MimiInstance,
}

/// How every event about a node starts: after `type` and `next`, the node
/// and its `userData` (what it was made with, or what `mimiSetNodeUserData`
/// set since). `mimiGetEventNode` gives it for any
/// event, so an app that keeps an object per node sends each event to its
/// object without a case per event type.
///
/// @returnedonly
#[repr(C)]
pub struct MimiEventDataNodeHeader {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// The node the event is about; `MIMI_NULL_HANDLE` in an event about
    /// none.
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
}

/// Whether an event is about a node, and so starts as
/// `MimiEventDataNodeHeader` does: by its number, in the core's range or
/// an extension's thousand, node events are 101 to 199 and only they (the
/// instance's are 100, requests' answers 200 to 299, the others' from
/// 300). The generator checks every event, the core's and each
/// extension's, against it.
pub(crate) fn is_node_event(ty: MimiStructureType) -> bool {
    const EXTENSIONS: MimiStructureType = 1_000_000_000;
    let offset = if ty >= EXTENSIONS { (ty - EXTENSIONS) % 1000 } else { ty };
    (101..=199).contains(&offset)
}

/// The node an event is about, with its `userData`, as `header`: for any
/// event, so an app or binding needn't know which events name a node.
/// `header->node` is `MIMI_NULL_HANDLE` for an event about none (and for
/// a menu item chosen from the app's own menu bar or the tray). `header->type`
/// is the event's. Any thread may call it.
///
/// # Safety
/// `event` points to an event the callback was given, while the callback
/// runs; `header` is valid for a write.
///
/// @thread any
/// @errors VALIDATION_FAILURE RUNTIME_FAILURE
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetEventNode(
    event: *const MimiEventDataBaseHeader,
    header: *mut MimiEventDataNodeHeader,
) -> MimiResult {
    api("mimiGetEventNode", &[], || {
        let out = unsafe { out_ref(header, "header")? };
        let event = unsafe { event.as_ref() }.ok_or_else(|| Error::of("event", "null", "event is NULL"))?;
        let (node, nodeUserData) = if is_node_event(event.r#type) {
            let start = unsafe { &*(event as *const MimiEventDataBaseHeader as *const MimiEventDataNodeHeader) };
            (start.node, start.nodeUserData)
        } else {
            (MimiNode::NULL, std::ptr::null_mut())
        };
        *out = MimiEventDataNodeHeader { r#type: event.r#type, next: std::ptr::null(), node, nodeUserData };
        Ok(())
    })
}

/// How every answer to a request starts: after `type` and `next`, the
/// request, the `userData` it was made with, and how it ended.
/// `mimiGetEventRequest` gives it for any event, so an app or binding that
/// keeps what waits for each request finds it without a case per answer,
/// an extension's answers too.
///
/// @returnedonly
#[repr(C)]
pub struct MimiEventDataRequestHeader {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// The request answered; `MIMI_NULL_HANDLE` in an event that answers
    /// none.
    pub request: MimiRequest,
    /// The `userData` the request was made with.
    pub userData: *mut c_void,
    pub outcome: MimiRequestOutcome,
}

/// Whether an event answers a request, and so starts as
/// `MimiEventDataRequestHeader` does: by its number, in the core's range or
/// an extension's thousand, answers are 200 to 299 and only they. The
/// generator checks every event against it.
pub(crate) fn is_request_answer(ty: MimiStructureType) -> bool {
    const EXTENSIONS: MimiStructureType = 1_000_000_000;
    let offset = if ty >= EXTENSIONS { (ty - EXTENSIONS) % 1000 } else { ty };
    (200..=299).contains(&offset)
}

/// The request an event answers, with its `userData` and outcome, as
/// `header`: for any event, so an app or binding needn't know which events
/// answer requests. `header->request` is `MIMI_NULL_HANDLE` for an event
/// that answers none. `header->type` is the event's. Any thread may call
/// it.
///
/// # Safety
/// `event` points to an event the callback was given, while the callback
/// runs; `header` is valid for a write.
///
/// @thread any
/// @errors VALIDATION_FAILURE RUNTIME_FAILURE
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetEventRequest(
    event: *const MimiEventDataBaseHeader,
    header: *mut MimiEventDataRequestHeader,
) -> MimiResult {
    api("mimiGetEventRequest", &[], || {
        let out = unsafe { out_ref(header, "header")? };
        let event = unsafe { event.as_ref() }.ok_or_else(|| Error::of("event", "null", "event is NULL"))?;
        *out = if is_request_answer(event.r#type) {
            let start = unsafe { &*(event as *const MimiEventDataBaseHeader as *const MimiEventDataRequestHeader) };
            MimiEventDataRequestHeader {
                r#type: event.r#type,
                next: std::ptr::null(),
                request: start.request,
                userData: start.userData,
                outcome: start.outcome,
            }
        } else {
            MimiEventDataRequestHeader {
                r#type: event.r#type,
                next: std::ptr::null(),
                request: MimiRequest(0),
                userData: std::ptr::null_mut(),
                outcome: MIMI_REQUEST_OUTCOME_COMPLETED,
            }
        };
        Ok(())
    })
}

// Each event about a node starts as `MimiEventDataNodeHeader` does. Written
// out, not made by a macro or nested, so cbindgen sees them and C reads
// `event->node` as it reads any field.

/// A node is gone: destroyed by the app, with its parent, or with the
/// instance. The last event that names it: free its `nodeUserData`
/// here. It comes after the call or the turn that destroyed it, and once
/// a node is destroyed it's the only event about it the app gets.
#[repr(C)]
pub struct MimiEventDataNodeDestroyed {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    /// The instance it was of, which `mimiGetNodeInstance` can't give for
    /// a node that's gone: for undoing what the node's code set on it (a
    /// menu bar, a tray).
    pub instance: MimiInstance,
}

/// A button, a toggle button or a container that reports clicks
/// (`MIMI_BOOL_PROPERTY_CLICKABLE`) was clicked.
#[repr(C)]
pub struct MimiEventDataClicked {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
}

/// A container that reports it (`MIMI_BOOL_PROPERTY_DOUBLE_CLICKABLE`)
/// was double-clicked.
#[repr(C)]
pub struct MimiEventDataDoubleClicked {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
}

/// The user changed a text field's text.
#[repr(C)]
pub struct MimiEventDataTextChanged {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    /// @reports MIMI_TEXT_PROPERTY_VALUE
    pub text: *const c_char,
}

/// The user turned a checkbox, a switch or a toggle button on or off.
#[repr(C)]
pub struct MimiEventDataToggled {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    /// @reports MIMI_BOOL_PROPERTY_CHECKED
    pub checked: MimiBool32,
}

/// The user changed a slider's or a number field's value.
#[repr(C)]
pub struct MimiEventDataNumberChanged {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    /// @reports MIMI_NUMBER_PROPERTY_VALUE
    pub value: f64,
}

/// The user chose an option of a drop-down or a radio group, a tab, a
/// document tab, or a sidebar's item: `index` is which (a sidebar's counts
/// its items across its sections). Not sent for the app's own
/// `MIMI_INDEX_PROPERTY_SELECTED`. A sidebar with no item chosen when its
/// window shows may send it for its first item on GTK, which focuses a
/// window's first control as it shows it, and a list that takes focus
/// selects the row focus lands on, as the user's choice: the app hears it
/// as one.
#[repr(C)]
pub struct MimiEventDataSelectionChanged {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    /// @reports MIMI_INDEX_PROPERTY_SELECTED
    pub index: u32,
}

/// The user chose a colour in a colour well.
#[repr(C)]
pub struct MimiEventDataColorChanged {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    /// @reports MIMI_COLOR_PROPERTY_COLOR_WELL
    pub color: MimiColor,
}

/// Return in a text field.
#[repr(C)]
pub struct MimiEventDataSubmitted {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
}

/// A search field searches, when its platform does: `text` is what for.
#[repr(C)]
pub struct MimiEventDataSearched {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub text: *const c_char,
}

/// The user picked a search field's suggestion: `index` is which.
#[repr(C)]
pub struct MimiEventDataSuggestionChosen {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub index: u32,
}

/// The node took the keyboard focus, or lost it.
#[repr(C)]
pub struct MimiEventDataFocusChanged {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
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
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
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
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub index: u32,
}

/// A scroll view's offset changed, by the user or `mimiScrollTo`.
#[repr(C)]
pub struct MimiEventDataScrolled {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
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
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    /// @reports MIMI_BOOL_PROPERTY_POPOVER_SHOWN
    pub shown: MimiBool32,
}

/// The user asked to close a document tab: `index` is which. It stays
/// until the app takes it away.
#[repr(C)]
pub struct MimiEventDataTabCloseRequested {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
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
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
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
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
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
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
}

/// A window's content was resized, by the user or the platform.
#[repr(C)]
pub struct MimiEventDataWindowResized {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub size: MimiExtent2Df,
}

/// A window became the active one, taking keys, or stopped being it.
#[repr(C)]
pub struct MimiEventDataWindowActiveChanged {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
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
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    /// @reports MIMI_BOOL_PROPERTY_FULL_SCREEN
    pub fullScreen: MimiBool32,
}

/// The user or the platform maximized a window or restored it; not sent
/// for the app's own `MIMI_BOOL_PROPERTY_MAXIMIZED`.
#[repr(C)]
pub struct MimiEventDataWindowMaximizedChanged {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    /// @reports MIMI_BOOL_PROPERTY_MAXIMIZED
    pub maximized: MimiBool32,
}

/// A window's restored frame changed, as it showed or as the user moved
/// or resized it: what `mimiGetWindowFrame` gives.
#[repr(C)]
pub struct MimiEventDataWindowFrameChanged {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub frame: MimiRect2Df,
    pub hasPosition: MimiBool32,
}

/// A node that reports it (`MIMI_BOOL_PROPERTY_REPORTS_SIZE`) was laid out at
/// another size: sent once when the property is set, then on each change.
#[repr(C)]
pub struct MimiEventDataNodeResized {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub size: MimiExtent2Df,
}

/// The user chose a menu item: by a click or its shortcut. `node` is the node
/// whose context menu or button menu it was, the sidebar whose item's, the
/// window whose menu bar, or `MIMI_NULL_HANDLE` for the app's menu bar and
/// the tray. `menu` says which of them: each has its own ids.
#[repr(C)]
pub struct MimiEventDataMenuItemChosen {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub menu: MimiMenuTarget,
    /// The `id` the item was given.
    pub itemId: u32,
}

/// A menu the app builds as it opens (`MIMI_BOOL_PROPERTY_BUILDS_CONTEXT_MENU`, `…_BUTTON_MENU`) is
/// opening: set it with `mimiSetMenu` before returning, and that's the menu
/// shown.
#[repr(C)]
pub struct MimiEventDataMenuOpening {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub menu: MimiMenuTarget,
}

/// Files or folders were dropped on a node that takes them (`mimiSetFileDrop`).
/// The paths live until the callback returns.
#[repr(C)]
pub struct MimiEventDataFilesDropped {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub pathCount: u32,
    /// Paths in the platform's own encoding, not necessarily UTF-8: on
    /// Unix their bytes, on Windows WTF-8.
    ///
    /// @len pathCount
    /// @path
    pub paths: *const *const c_char,
}

/// Files the node takes are over it, or have left.
#[repr(C)]
pub struct MimiEventDataFileDropHoverChanged {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub hovering: MimiBool32,
}

/// The user showed or hid a window's sidebar (where the platform lets them,
/// a toggle or a drag); not sent for the app's own
/// `MIMI_BOOL_PROPERTY_SIDEBAR_SHOWN`.
#[repr(C)]
pub struct MimiEventDataSidebarShownChanged {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    /// @reports MIMI_BOOL_PROPERTY_SIDEBAR_SHOWN
    pub shown: MimiBool32,
}

/// The user activated a sidebar's item (a double-click, or Return) where
/// the platform's sidebars have it: `index` counts its items across its
/// sections. Choosing one is `MIMI_TYPE_EVENT_DATA_SELECTION_CHANGED`.
#[repr(C)]
pub struct MimiEventDataSidebarItemActivated {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub index: u32,
}

/// An alert was answered: `buttonIndex` is the button chosen. With
/// `MIMI_REQUEST_OUTCOME_CANCELLED` (cancelled by the app, or the instance
/// ended first), it's 0.
#[repr(C)]
pub struct MimiEventDataAlertAnswered {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// The request answered: its handle ends with this event.
    pub request: MimiRequest,
    /// The `userData` the request was made with.
    pub userData: *mut c_void,
    pub outcome: MimiRequestOutcome,
    pub buttonIndex: u32,
}

/// An open or save dialog was answered: the paths chosen, none if the user
/// cancelled (`MIMI_REQUEST_OUTCOME_CANCELLED`). They live until the callback
/// returns.
#[repr(C)]
pub struct MimiEventDataFileDialogAnswered {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// The request answered: its handle ends with this event.
    pub request: MimiRequest,
    /// The `userData` the request was made with.
    pub userData: *mut c_void,
    pub outcome: MimiRequestOutcome,
    pub pathCount: u32,
    /// Paths in the platform's own encoding, not necessarily UTF-8: on
    /// Unix their bytes, on Windows WTF-8.
    ///
    /// @len pathCount
    /// @path
    pub paths: *const *const c_char,
}

/// The clipboard's text, as `mimiRequestClipboardText` asked: NULL if it holds
/// none.
#[repr(C)]
pub struct MimiEventDataClipboardTextReceived {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// The request answered: its handle ends with this event.
    pub request: MimiRequest,
    /// The `userData` the request was made with.
    pub userData: *mut c_void,
    pub outcome: MimiRequestOutcome,
    /// @optional
    pub text: *const c_char,
}

/// A launch, a move to the trash, a notification or a capture is done:
/// `outcome` says how, and with `MIMI_REQUEST_OUTCOME_FAILED`, `message` why.
#[repr(C)]
pub struct MimiEventDataRequestFinished {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// The request answered: its handle ends with this event.
    pub request: MimiRequest,
    /// The `userData` the request was made with.
    pub userData: *mut c_void,
    /// How it went.
    pub outcome: MimiRequestOutcome,
    /// Which kind of request it was.
    pub requestType: MimiRequestType,
    /// With `MIMI_REQUEST_OUTCOME_FAILED`, why; else NULL.
    pub message: *const c_char,
}

/// A timer's time came.
#[repr(C)]
pub struct MimiEventDataTimerFired {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub timer: MimiTimer,
    /// The `userData` the timer was made with.
    pub userData: *mut c_void,
}

/// What `mimiPostEvent` posted, from whichever thread, now on the instance's.
#[repr(C)]
pub struct MimiEventDataPosted {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// The `userData` it was posted with.
    pub userData: *mut c_void,
}

/// The app's language changed, or its translations did: translate what's
/// shown again. `language` is a BCP 47 tag.
#[repr(C)]
pub struct MimiEventDataLanguageChanged {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub language: *const c_char,
}

/// The user clicked a notification the app showed: `id` is the id it was shown
/// with.
#[repr(C)]
pub struct MimiEventDataNotificationActivated {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub id: *const c_char,
}

/// The app was launched again while it runs as a single instance
/// (`MIMI_INSTANCE_CREATE_SINGLE_INSTANCE_BIT`), or asked to open files: the
/// new launch's arguments and the files, which live until the callback returns.
#[repr(C)]
pub struct MimiEventDataReopened {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub argumentCount: u32,
    /// In the platform's own encoding, as paths are, not necessarily
    /// UTF-8: a file's name in an argument needn't be (on Unix their
    /// bytes, on Windows WTF-8). Text, not paths: a binding gives them as
    /// its language gives a program's own arguments, as they are.
    ///
    /// @len argumentCount
    /// @encoding platform
    pub arguments: *const *const c_char,
    pub fileCount: u32,
    /// Paths in the platform's own encoding, not necessarily UTF-8: on
    /// Unix their bytes, on Windows WTF-8.
    ///
    /// @len fileCount
    /// @path
    pub files: *const *const c_char,
    /// The folder the new launch was started in, which relative files and
    /// arguments are from; NULL where the platform doesn't say.
    ///
    /// @path
    /// @optional
    pub workingDirectory: *const c_char,
}

/// Calls the instance's callback with `event`, a struct that starts with
/// `type` and `next`.
pub(crate) fn emit<T>(event: &T) {
    emit_raw((event as *const T).cast());
}

/// [`emit`] for an event by its header: an extension's own, which only it
/// knows the rest of. A node's listeners hear it first, in the order they
/// were added, then the app.
pub(crate) fn emit_raw(event: *const MimiEventDataBaseHeader) {
    // Nothing about a node that's destroyed but its NODE_DESTROYED: an
    // event its code queued that turn (a size, a row shown) would name a
    // node the app can no longer use.
    if about_a_destroyed_node(event) {
        return;
    }
    emit_to(event, None);
}

/// [`emit_raw`], to `listeners` rather than the node's as they are now
/// (`NODE_DESTROYED`'s, taken from the node first).
fn emit_to(event: *const MimiEventDataBaseHeader, listeners: Option<Vec<(Listener, usize)>>) {
    trace_event(event);
    struct Inside;
    impl Drop for Inside {
        fn drop(&mut self) {
            CALLBACKS.with(|c| c.set(c.get() - 1));
        }
    }
    CALLBACKS.with(|c| c.set(c.get() + 1));
    let _inside = Inside;
    // What isn't the app's goes to whoever it's for, alone.
    if let Some((listener, user)) = instead_of_the_app(event) {
        unsafe { listener(event, user as *mut c_void) };
        return;
    }
    // The app's, read first: a listener may destroy the instance (as
    // INSTANCE_ENDED's may), and the app still hears the event.
    let callback = STATE.with(|s| s.borrow().as_ref().map(|s| (s.callback, s.user)));
    for (listener, user) in listeners.unwrap_or_else(|| listeners_of(event)) {
        unsafe { listener(event, user as *mut c_void) };
    }
    // Events about no node: a plug-in's instance listeners hear them too.
    if !is_node_event(unsafe { (*event).r#type }) {
        let all = STATE.with(|s| s.borrow().as_ref().map(|s| s.instance_listeners.clone())).unwrap_or_default();
        for (listener, user) in all {
            unsafe { listener(event, user as *mut c_void) };
        }
    }
    if let Some((Some(callback), user)) = callback {
        unsafe { callback(event, user as *mut c_void) };
    }
}

/// The `userData` a listener was added to `node` with: where what follows
/// a node keeps its state, found again from the node alone, as the app
/// finds its own in an event's `nodeUserData`. `pfnListener` is the key,
/// so each finds only its own. `*found` says whether `node` has that
/// listener; without it, or once the node is gone, it's false and
/// `*userData` NULL, and nothing is said to the messenger, as
/// `mimiIsNodeValid` says nothing: asking is how a control's functions
/// tell their own nodes from others. Added twice, the first.
///
/// # Safety
/// `found` and `userData` are valid for writes.
///
/// @errors VALIDATION_FAILURE WRONG_THREAD CALL_ORDER_INVALID RUNTIME_FAILURE
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetNodeListenerData(
    node: MimiNode,
    pfnListener: PFN_mimiNodeListener,
    found: *mut MimiBool32,
    userData: *mut *mut c_void,
) -> MimiResult {
    api("mimiGetNodeListenerData", &[("node", node.0)], || {
        let found = unsafe { out_ref(found, "found")? };
        let data = unsafe { out_ref(userData, "userData")? };
        (*found, *data) = (MIMI_FALSE, std::ptr::null_mut());
        let listener = pfnListener.ok_or_else(|| Error::of("pfnListener", "null", "pfnListener is NULL"))?;
        ui()?;
        // A node that's gone has none: no error, it's what's asked.
        if kinds::node("mimiGetNodeListenerData", "node", node).is_err() {
            return Ok(());
        }
        let added = STATE.with(|s| {
            let s = s.borrow();
            let listeners = s.as_ref()?.listeners.get(&node.0)?;
            listeners.iter().find(|(l, _)| std::ptr::fn_addr_eq(*l, listener)).map(|(_, user)| *user)
        });
        if let Some(user) = added {
            (*found, *data) = (MIMI_TRUE, user as *mut c_void);
        }
        Ok(())
    })
}

/// Tells each node's listeners the node is gone to them, newest node
/// first, and forgets them: the instance is being destroyed, and the
/// run's end didn't tell them.
pub(crate) fn end_listeners() {
    let instance = SHARED.lock().ok().and_then(|s| s.as_ref().map(|s| s.instance)).unwrap_or(0);
    // Sorted once, newest last; listeners added meanwhile come in another
    // round.
    let mut ids: Vec<u64> = Vec::new();
    loop {
        if ids.is_empty() {
            ids =
                STATE.with(|s| s.borrow().as_ref().map(|s| s.listeners.keys().copied().collect()).unwrap_or_default());
            if ids.is_empty() {
                break;
            }
            ids.sort_unstable();
        }
        let Some(id) = ids.pop() else { break };
        let next = STATE.with(|s| {
            let mut s = s.borrow_mut();
            let s = s.as_mut()?;
            Some((s.listeners.remove(&id)?, s.nodes.get(&id).copied().unwrap_or(0)))
        });
        let Some((listeners, user)) = next else { continue };
        let event = MimiEventDataNodeDestroyed {
            r#type: MIMI_TYPE_EVENT_DATA_NODE_DESTROYED,
            next: std::ptr::null(),
            node: MimiNode(id),
            nodeUserData: user as *mut c_void,
            instance: MimiInstance(instance),
        };
        in_callback_do(|| {
            for (listener, data) in listeners {
                unsafe { listener((&raw const event).cast(), data as *mut c_void) };
            }
        });
    }
}

/// Runs `f`, a callback that isn't the event callback but may make its
/// calls (`mimiPostCallback`'s).
pub(crate) fn in_callback_do(f: impl FnOnce()) {
    struct Inside;
    impl Drop for Inside {
        fn drop(&mut self) {
            CALLBACKS.with(|c| c.set(c.get() - 1));
        }
    }
    CALLBACKS.with(|c| c.set(c.get() + 1));
    let _inside = Inside;
    f();
}

/// The listener that hears `event` in the app's place, if it's a request's
/// answer, a timer's firing, or a choice of the app's menu bar's or the
/// tray's, that one was set for (`mimiSetRequestListener`,
/// `mimiSetTimerListener`, `mimiSetMenuListener`). An answer is a
/// request's last event, so its listener goes with it.
fn instead_of_the_app(event: *const MimiEventDataBaseHeader) -> Option<(Listener, usize)> {
    // SAFETY: every event starts with the base header, answers with the
    // request header, and a timer's with its timer.
    let ty = unsafe { (*event).r#type };
    if is_request_answer(ty) {
        let request = unsafe { (*event.cast::<MimiEventDataRequestHeader>()).request.0 };
        STATE.with(|s| s.borrow_mut().as_mut()?.request_listeners.remove(&request))
    } else if ty == MIMI_TYPE_EVENT_DATA_TIMER_FIRED {
        let timer = unsafe { (*event.cast::<MimiEventDataTimerFired>()).timer.0 };
        STATE.with(|s| s.borrow().as_ref()?.timer_listeners.get(&timer).copied())
    } else if ty == MIMI_TYPE_EVENT_DATA_MENU_ITEM_CHOSEN {
        // A window's menu bar's choice is the window's, which its node
        // listeners hear; the app's and the tray's are about no node.
        let chosen = unsafe { &*event.cast::<MimiEventDataMenuItemChosen>() };
        if chosen.node.0 != 0 {
            return None;
        }
        STATE.with(|s| s.borrow().as_ref()?.menu_listeners.get(&chosen.menu).copied())
    } else {
        None
    }
}

/// What listens to the node `event` is about (`mimiAddNodeListener`), as
/// it is now: a listener may add another, which hears the next event.
fn listeners_of(event: *const MimiEventDataBaseHeader) -> Vec<(Listener, usize)> {
    // SAFETY: every event starts with the base header, and node events
    // with the node header.
    if !is_node_event(unsafe { (*event).r#type }) {
        return Vec::new();
    }
    let node = unsafe { (*event.cast::<MimiEventDataNodeHeader>()).node.0 };
    STATE.with(|s| s.borrow().as_ref().and_then(|s| s.listeners.get(&node).cloned())).unwrap_or_default()
}

/// Calls `pfnListener` with each of the instance's events that's about no
/// node (a notification clicked, the app launched again, its language
/// changed), before the app's callback, which hears them too: for a
/// plug-in, whose views hear what the app hears. Events a listener takes
/// in the app's place (a request's answer, a timer's, the app's menus'
/// choices with `mimiSetMenuListener`) aren't these. `userData` is the
/// listener's; `mimiRemoveInstanceListener` takes it away.
///
/// @errors VALIDATION_FAILURE HANDLE_INVALID WRONG_THREAD CALL_ORDER_INVALID RUNTIME_FAILURE
/// @param userData optional
#[unsafe(no_mangle)]
pub extern "C" fn mimiAddInstanceListener(
    instance: MimiInstance,
    pfnListener: PFN_mimiNodeListener,
    userData: *mut c_void,
) -> MimiResult {
    api("mimiAddInstanceListener", &[("instance", instance.0)], || {
        nodes::instance_ui(instance)?;
        let listener = pfnListener.ok_or_else(|| Error::of("pfnListener", "null", "pfnListener is NULL"))?;
        STATE.with(|s| {
            if let Some(s) = s.borrow_mut().as_mut() {
                s.instance_listeners.push((listener, userData as usize));
            }
        });
        Ok(())
    })
}

/// Takes away an instance listener `mimiAddInstanceListener` added, by its
/// function and `userData`; added twice, once. One that isn't there
/// changes nothing.
///
/// @errors VALIDATION_FAILURE HANDLE_INVALID WRONG_THREAD CALL_ORDER_INVALID RUNTIME_FAILURE
/// @param userData optional
#[unsafe(no_mangle)]
pub extern "C" fn mimiRemoveInstanceListener(
    instance: MimiInstance,
    pfnListener: PFN_mimiNodeListener,
    userData: *mut c_void,
) -> MimiResult {
    api("mimiRemoveInstanceListener", &[("instance", instance.0)], || {
        nodes::instance_ui(instance)?;
        let listener = pfnListener.ok_or_else(|| Error::of("pfnListener", "null", "pfnListener is NULL"))?;
        STATE.with(|s| {
            if let Some(s) = s.borrow_mut().as_mut() {
                let at = s
                    .instance_listeners
                    .iter()
                    .position(|(l, u)| std::ptr::fn_addr_eq(*l, listener) && *u == userData as usize);
                if let Some(at) = at {
                    s.instance_listeners.remove(at);
                }
            }
        });
        Ok(())
    })
}

/// A node's listener: `PFN_mimiNodeListener`, non-null.
pub(crate) type Listener = unsafe extern "C" fn(*const MimiEventDataBaseHeader, *mut c_void);

/// A node's listener, called with each event about a node before the
/// app's callback is: what made a control out of nodes (an extension)
/// follows them with it, as the app follows its own with `userData`. It
/// may make the calls the event callback may. Strings and arrays in the
/// event live until it returns.
pub type PFN_mimiNodeListener =
    Option<unsafe extern "C" fn(event: *const MimiEventDataBaseHeader, userData: *mut c_void)>;

/// Calls `pfnListener` with each event about `node` from now on, before
/// the app's callback gets it, `MIMI_TYPE_EVENT_DATA_NODE_DESTROYED`
/// last: for extensions, whose controls are made of nodes the app hears
/// from too. `userData` is the listener's own; the node's stays the
/// app's. A node has as many listeners as were added, called in that
/// order, and they go with it: there's no removing one. A listener hears
/// an event; it can't keep it from the app.
///
/// @errors node
#[unsafe(no_mangle)]
pub extern "C" fn mimiAddNodeListener(
    node: MimiNode,
    pfnListener: PFN_mimiNodeListener,
    userData: *mut c_void,
) -> MimiResult {
    api("mimiAddNodeListener", &[("node", node.0)], || {
        let (ui, id) = kinds::node("mimiAddNodeListener", "node", node)?;
        let listener = pfnListener.ok_or_else(|| Error::of("pfnListener", "null", "pfnListener is NULL"))?;
        // A node the API didn't make (a host's own) sends its events from
        // now on, with no `userData`.
        let watched = STATE.with(|s| s.borrow().as_ref().is_some_and(|s| s.nodes.contains_key(&id.raw())));
        if !watched {
            watch(&ui, id, std::ptr::null_mut());
        }
        STATE.with(|s| {
            if let Some(s) = s.borrow_mut().as_mut() {
                s.listeners.entry(id.raw()).or_default().push((listener, userData as usize));
            }
        });
        Ok(())
    })
}

/// Whether `event` is a node event (101 to 199 in its thousand) about a
/// node that's destroyed, and isn't its `NODE_DESTROYED`. Not one naming
/// no node.
fn about_a_destroyed_node(event: *const MimiEventDataBaseHeader) -> bool {
    // SAFETY: every event starts with the base header, and node events
    // with the node header.
    let r#type = unsafe { (*event).r#type };
    if r#type == MIMI_TYPE_EVENT_DATA_NODE_DESTROYED || !(101..=199).contains(&r#type.rem_euclid(1000)) {
        return false;
    }
    let node = unsafe { (*event.cast::<MimiEventDataNodeHeader>()).node.0 };
    // No node: the app's own (its menu bar's, its tray's).
    if node == 0 {
        return false;
    }
    STATE.with(|s| {
        let s = s.borrow();
        let Some(s) = s.as_ref() else { return true };
        s.destroyed_set.contains(&node)
            || s.gone.contains(&node)
            || s.ui.as_ref().and_then(|ui| ui.upgrade()).is_none_or(|ui| !ui.exists(NodeId::from_raw(node)))
    })
}

thread_local! {
    /// How deep in the event callback the thread is.
    static CALLBACKS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Whether the thread is in the event callback.
pub(crate) fn in_callback() -> bool {
    CALLBACKS.with(|c| c.get() > 0)
}

/// At VERBOSE: an event about to be delivered, with the node it's about.
fn trace_event(event: *const MimiEventDataBaseHeader) {
    if !crate::tracing() {
        return;
    }
    let messenger = current_messenger();
    if messenger.is_none_or(|m| m.severities & MIMI_DEBUG_MESSAGE_SEVERITY_VERBOSE_BIT == 0) {
        return;
    }
    let ty = unsafe { (*event).r#type };
    let name = structure_type_name(ty).map_or_else(|| ty.to_string(), str::to_string);
    let node =
        is_node_event(ty).then(|| unsafe { (*(event as *const MimiEventDataNodeHeader)).node.0 }).filter(|n| *n != 0);
    let text = match node {
        Some(node) => format!("{name} for node {node}"),
        None => name,
    };
    let message = Message { function: "pfnEventCallback", check: "event", result: MIMI_SUCCESS, text: &text, node };
    report(messenger, MIMI_DEBUG_MESSAGE_SEVERITY_VERBOSE_BIT, &message);
}

pub(crate) fn flag(on: bool) -> MimiBool32 {
    if on { MIMI_TRUE } else { MIMI_FALSE }
}

thread_local! {
    /// Scopes disposed with their nodes: what extensions' controls keep.
    static OWNED: RefCell<HashMap<u64, Vec<mitsuami::reactive::Owner>>> = RefCell::new(HashMap::new());
}

/// Disposes `owner` when node `id` goes.
pub(crate) fn dispose_with(id: NodeId, owner: mitsuami::reactive::Owner) {
    OWNED.with(|o| o.borrow_mut().entry(id.raw()).or_default().push(owner));
}

fn dispose_owned(id: u64) {
    for owner in OWNED.with(|o| o.borrow_mut().remove(&id)).unwrap_or_default() {
        owner.dispose();
    }
}

/// Every scope kept with a node goes: the instance has.
pub(crate) fn dispose_all_owned() {
    let all: Vec<_> = OWNED.with(|o| o.borrow_mut().drain().flat_map(|(_, v)| v).collect());
    for owner in all {
        owner.dispose();
    }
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
                if s.destroyed_set.insert(id) {
                    s.destroyed.push_back(id);
                }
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
            s.destroyed_set.remove(&id);
            // As the run ends the core keeps it: gone to the app from here.
            if s.ended {
                s.gone.insert(id);
            }
            s.tab_titles.remove(&id);
            s.tab_wanted.remove(&id);
            if let Some(owner) = s.sizes.remove(&id) {
                owner.dispose();
            }
            // Its listeners hear it once: taken now, as an instance
            // destroyed from this event tells the listeners left theirs.
            let listeners = s.listeners.remove(&id).unwrap_or_default();
            Some((id, s.nodes.remove(&id).unwrap_or(0), listeners))
        });
        let Some((id, user, listeners)) = next else { break };
        windows::forget(id);
        rows::forget(id);
        drawn::forget(id);
        dispose_owned(id);
        requests::node_gone(id);
        surfaces::forget(id);
        let instance = SHARED.lock().ok().and_then(|s| s.as_ref().map(|s| s.instance)).unwrap_or(0);
        let event = MimiEventDataNodeDestroyed {
            r#type: MIMI_TYPE_EVENT_DATA_NODE_DESTROYED,
            next: std::ptr::null(),
            node: MimiNode(id),
            nodeUserData: user as *mut c_void,
            instance: MimiInstance(instance),
        };
        emit_to((&raw const event).cast(), Some(listeners));
        // Its name lasts until its last event, for messages about it.
        STATE.with(|s| {
            if let Some(s) = s.borrow_mut().as_mut() {
                s.names.remove(&id);
                s.shown.remove(&id);
                s.listeners.remove(&id);
            }
        });
    }
}

/// The run is over: every node still alive is gone to the app, and each
/// sends `NODE_DESTROYED`, newest first, so a node's children come before
/// it; then the instance lets go of its `Ui` (which the platform may
/// keep), so later calls fail. Once: a second call does nothing.
pub(crate) fn end() {
    let again = STATE.with(|s| s.borrow_mut().as_mut().is_some_and(|s| std::mem::replace(&mut s.ended, true)));
    if again {
        return;
    }
    // Its plug-ins first, while everything they made is whole; then what's
    // pending gets its answer, then what was posted; the nodes'
    // NODE_DESTROYED come last, the last events naming them.
    // No request or timer starts from here: it would get its answer after
    // INSTANCE_ENDED, or never.
    crate::start_ending();
    let instance = SHARED.lock().ok().and_then(|s| s.as_ref().map(|s| s.instance)).unwrap_or(0);
    plugins::instance_ending(MimiInstance(instance));
    requests::cancel_all();
    timers::stop_all();
    let instance = SHARED.lock().ok().and_then(|s| s.as_ref().map(|s| s.instance)).unwrap_or(0);
    timers::end_posts(instance);
    // An extension's request made by what was posted can't be refused.
    requests::cancel_all();
    warn_left_out();
    // The `Ui` stays while the nodes hear their end, as a Rust app's
    // cleanups have theirs: a node's handler may still destroy, set and
    // read nodes. Nothing new is made (`not_ending`); what an extension
    // made meanwhile is swept up after.
    loop {
        let queued = STATE.with(|s| {
            let mut s = s.borrow_mut();
            let Some(s) = s.as_mut() else { return false };
            // Every node left, those the core dropped as the run ended
            // among them (queued oldest first): newest first, so a node's
            // children come before it.
            let mut all: Vec<u64> = s.destroyed.drain(..).collect();
            let queued = &mut s.destroyed_set;
            all.extend(s.nodes.keys().copied().filter(|id| queued.insert(*id)));
            all.sort_unstable_by(|a, b| b.cmp(a));
            let any = !all.is_empty();
            s.destroyed.extend(all);
            any
        });
        if !queued {
            break;
        }
        deliver_destroyed();
    }
    STATE.with(|s| {
        if let Some(s) = s.borrow_mut().as_mut() {
            s.ui = None;
        }
    });
    // What a node's listener asked for as it heard its end: answered
    // before INSTANCE_ENDED, not after it, or never.
    requests::cancel_all();
}

/// Warns about the nodes the app made that were in no window when the run
/// ended: a window's content goes with it, but a node left out of every
/// window was likely forgotten.
fn warn_left_out() {
    if !heard(MIMI_DEBUG_MESSAGE_SEVERITY_WARNING_BIT) {
        return;
    }
    let Ok(ui) = ui() else { return };
    let mut left: Vec<u64> = STATE.with(|s| {
        let s = s.borrow();
        let Some(s) = s.as_ref() else { return Vec::new() };
        s.nodes.keys().copied().filter(|id| !s.destroyed_set.contains(id)).collect()
    });
    left.retain(|id| {
        let id = NodeId::from_raw(*id);
        ui.exists(id) && ui.window_of(id).is_none() && ui.kind(id) != Some(mitsuami::core::WidgetKind::Window)
    });
    // One warning per tree left out, about its top node.
    left.retain(|id| ui.parent(NodeId::from_raw(*id)).is_none());
    left.sort_unstable();
    for id in left {
        warn(
            "mimiRunInstance",
            "nodes-left-out",
            Some(id),
            "the run ended with this node in no window, alive: destroy what isn't shown",
        );
    }
}

/// Warns about buttons and images just put in a window that assistive
/// technology can't name: no label, no accessible label, nothing they're
/// labelled by. Run once the turn that put them there is over.
pub(crate) fn check_names() {
    use mitsuami::core::a11y::{A11yNode, Role};
    let Ok(ui) = ui() else { return };
    let ids: Vec<u64> =
        STATE.with(|s| s.borrow_mut().as_mut().map(|s| std::mem::take(&mut s.unnamed_check))).unwrap_or_default();
    // Only what reads as a button needs a name: an image or icon without
    // one is decorative, as Rust's are. Reading names takes a window's
    // whole accessibility tree, so it's read only for them: not for every
    // row a log or a chat adds.
    let nameable = |role: Role| matches!(role, Role::Button | Role::ToggleButton | Role::MenuButton);
    let ids: HashSet<u64> = ids
        .into_iter()
        .filter(|id| {
            let id = NodeId::from_raw(*id);
            match ui.core().a11y_role(id) {
                Some(role) => nameable(role),
                None => ui.kind(id).is_some_and(|kind| {
                    matches!(
                        kind,
                        WidgetKind::Button
                            | WidgetKind::ToggleButton
                            | WidgetKind::MenuButton
                            | WidgetKind::SplitButton
                            | WidgetKind::GpuSurface
                            // Custom widgets bring their own role.
                            | WidgetKind::Custom(_)
                            | WidgetKind::Native
                    )
                }),
            }
        })
        .collect();
    let mut windows: Vec<NodeId> = ids.iter().filter_map(|id| ui.window_of(NodeId::from_raw(*id))).collect();
    windows.sort_unstable();
    windows.dedup();
    fn walk(node: &A11yNode, ids: &HashSet<u64>, found: &mut Vec<(u64, Role)>) {
        let named = node.name.as_deref().is_some_and(|n| !n.trim().is_empty());
        let nameable = matches!(node.role, Role::Button | Role::ToggleButton | Role::MenuButton);
        if nameable && !named && ids.contains(&node.id.raw()) {
            found.push((node.id.raw(), node.role));
        }
        for child in &node.children {
            walk(child, ids, found);
        }
    }
    let mut found = Vec::new();
    // The accessibility tree is the native tree's: bring it up to date
    // first, as a capture does.
    if !windows.is_empty() {
        ui.core().commit();
    }
    for window in windows {
        if let Some(tree) = ui.core().a11y_tree(window) {
            walk(&tree, &ids, &mut found);
        }
    }
    for (id, _) in found {
        warn(
            "accessibility",
            "unnamed",
            Some(id),
            "a button with no name assistive technology can read: give it a label, \
             MIMI_TEXT_PROPERTY_A11Y_LABEL or mimiSetA11yLabelledBy",
        );
    }
}

/// Starts hearing what the platform tells the instance: the language
/// changing, a notification clicked, the app launched again.
pub(crate) fn listen(ui: &Ui) {
    let owner = mitsuami::reactive::Owner::new_root();
    owner.with(|| {
        // An effect, not a watch: it runs again for new translations in the
        // same language too. Not for the language it starts in.
        let first = std::cell::Cell::new(true);
        mitsuami::reactive::effect(move || {
            let language = c_string(&mitsuami::core::l10n::language().to_string());
            if first.replace(false) {
                return;
            }
            emit(&MimiEventDataLanguageChanged {
                r#type: MIMI_TYPE_EVENT_DATA_LANGUAGE_CHANGED,
                next: std::ptr::null(),
                language: language.as_ptr(),
            });
        });
        ui.on_notification_activated(|id| {
            let id = c_string(id);
            emit(&MimiEventDataNotificationActivated {
                r#type: MIMI_TYPE_EVENT_DATA_NOTIFICATION_ACTIVATED,
                next: std::ptr::null(),
                id: id.as_ptr(),
            });
        });
        ui.on_reopen(|reopen| {
            let args: Vec<std::ffi::CString> = reopen.args().iter().map(|a| paths::c_os(a)).collect();
            let files: Vec<std::ffi::CString> = reopen.files().iter().map(|f| paths::c_path(f)).collect();
            let cwd = reopen.cwd().map(paths::c_path);
            let args: Vec<*const c_char> = args.iter().map(|a| a.as_ptr()).collect();
            let files_ptrs: Vec<*const c_char> = files.iter().map(|f| f.as_ptr()).collect();
            emit(&MimiEventDataReopened {
                r#type: MIMI_TYPE_EVENT_DATA_REOPENED,
                next: std::ptr::null(),
                argumentCount: args.len() as u32,
                arguments: args.as_ptr(),
                fileCount: files_ptrs.len() as u32,
                files: files_ptrs.as_ptr(),
                workingDirectory: cwd.as_ref().map_or(std::ptr::null(), |c| c.as_ptr()),
            });
        });
    });
    STATE.with(|s| {
        if let Some(s) = s.borrow_mut().as_mut() {
            s.observers.push(owner);
        }
    });
}

/// A task on the `Ui` that delivers `NODE_DESTROYED` events when the turn
/// that destroyed their nodes is over. It ends with the instance.
pub(crate) async fn destroyed_task(instance: u64) {
    std::future::poll_fn(|cx| {
        // A host's `Ui` outlives the instance: the next one has its own.
        if !crate::is_live(instance) {
            return Poll::Ready(());
        }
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

/// Sends `event` about `node` to its listeners as the core's would go, and
/// changes nothing in the core: for the parity test, which checks that
/// the calls read every event C carries back as it was.
#[doc(hidden)]
pub fn send_to_listeners(node: MimiNode, event: &UiEvent) {
    deliver(NodeId::from_raw(node.0), event);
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
        UiEvent::Changed(EventValue::Color(color)) => {
            send!(MimiEventDataColorChanged, MIMI_TYPE_EVENT_DATA_COLOR_CHANGED, color: props::color_value(*color))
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
        UiEvent::ContextMenuItem(item) | UiEvent::MenuItem(item) | UiEvent::SidebarItemMenuItem(item) => send!(
            MimiEventDataMenuItemChosen,
            MIMI_TYPE_EVENT_DATA_MENU_ITEM_CHOSEN,
            menu: menu_target(event).expect("a node's menu's event"),
            itemId: *item
        ),
        UiEvent::FilesDropped(dropped) => {
            let paths: Vec<std::ffi::CString> = dropped.iter().map(|p| paths::c_path(p)).collect();
            let pointers: Vec<*const c_char> = paths.iter().map(|p| p.as_ptr()).collect();
            send!(
                MimiEventDataFilesDropped,
                MIMI_TYPE_EVENT_DATA_FILES_DROPPED,
                pathCount: pointers.len() as u32,
                paths: pointers.as_ptr()
            )
        }
        UiEvent::SidebarShownChanged(shown) => send!(
            MimiEventDataSidebarShownChanged,
            MIMI_TYPE_EVENT_DATA_SIDEBAR_SHOWN_CHANGED,
            shown: flag(*shown)
        ),
        UiEvent::SidebarItemActivated(index) => send!(
            MimiEventDataSidebarItemActivated,
            MIMI_TYPE_EVENT_DATA_SIDEBAR_ITEM_ACTIVATED,
            index: u32::try_from(*index).unwrap_or(u32::MAX)
        ),
        UiEvent::SurfaceReady(_)
        | UiEvent::SurfaceResized(_)
        | UiEvent::SurfaceInput(_)
        | UiEvent::PointerLockEnded
        | UiEvent::KeyboardGrabEnded => surfaces::deliver(id, event),
        UiEvent::DropHover(over) => send!(
            MimiEventDataFileDropHoverChanged,
            MIMI_TYPE_EVENT_DATA_FILE_DROP_HOVER_CHANGED,
            hovering: flag(*over)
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
        // Sent by the modules that own them, from their own listeners:
        // lists' and tables' rows (`rows`, `tables`, `trees`), a drawn
        // node's pointer (`drawn`).
        UiEvent::Changed(EventValue::Rows(_) | EventValue::Sort(_))
        | UiEvent::RowActivated(_)
        | UiEvent::RowsMoved { .. }
        | UiEvent::RowExpanded(..)
        | UiEvent::Pointer(_) => {}
        // The core's own, which no app hears (mitsuami-calls' `events`
        // table says why of each).
        UiEvent::MetricsChanged
        | UiEvent::RowShown(_)
        | UiEvent::RowHidden(_)
        | UiEvent::RowWidth(_)
        | UiEvent::RowHeight(..)
        | UiEvent::ColumnWidths(_)
        | UiEvent::TreeIndent(_)
        | UiEvent::ViewportInsets(_)
        | UiEvent::Remeasure
        | UiEvent::Custom(_) => {}
    }
}

thread_local! {
    static ENDING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// While alive, the event delivered is `INSTANCE_ENDED`, from whose
/// callback the instance may be destroyed.
pub(crate) struct Ending;

impl Ending {
    pub(crate) fn new() -> Ending {
        ENDING.with(|e| e.set(true));
        Ending
    }

    pub(crate) fn now() -> bool {
        ENDING.with(|e| e.get())
    }
}

impl Drop for Ending {
    fn drop(&mut self) {
        ENDING.with(|e| e.set(false));
    }
}

/// The menu a node's chosen item came from, as `MENU_ITEM_CHOSEN` says it.
pub(crate) fn menu_target(event: &UiEvent) -> Option<MimiMenuTarget> {
    match event {
        UiEvent::ContextMenuItem(_) => Some(MIMI_MENU_TARGET_CONTEXT_MENU),
        UiEvent::MenuItem(_) => Some(MIMI_MENU_TARGET_BUTTON_MENU),
        UiEvent::SidebarItemMenuItem(_) => Some(MIMI_MENU_TARGET_SIDEBAR_ITEM),
        _ => None,
    }
}
