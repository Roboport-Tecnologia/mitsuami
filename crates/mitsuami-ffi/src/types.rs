//! The API's basic types: handles, booleans, versions, structure types,
//! geometry.

use super::*;

/// A boolean, 32 bits as Vulkan's and OpenXR's are, so bindings don't
/// guess C's `bool`. 0 is false and any other value true, as in C's own
/// tests; the library only ever writes `MIMI_TRUE` or `MIMI_FALSE`.
pub type MimiBool32 = u32;
pub const MIMI_TRUE: MimiBool32 = 1;
pub const MIMI_FALSE: MimiBool32 = 0;

/// A version: `MIMI_MAKE_VERSION(major, minor, patch)`.
pub type MimiVersion = u64;

pub type MimiFlags64 = u64;

/// Splits a [`MimiVersion`]: (major, minor, patch).
pub(crate) fn version_parts(v: MimiVersion) -> (u64, u64, u64) {
    (v >> 48, (v >> 32) & 0xffff, v & 0xffff_ffff)
}

pub(crate) const fn make_version(major: u64, minor: u64, patch: u64) -> MimiVersion {
    (major << 48) | (minor << 32) | patch
}

/// The API this library has. Its header says the same in
/// `MIMI_CURRENT_API_VERSION`.
pub(crate) const API_VERSION: MimiVersion = make_version(1, 0, 0);

/// The instance: the app. `MIMI_DEFINE_HANDLE` in the header, so each
/// handle type is its own pointer type on 64-bit targets; under it is an
/// id, never an address.
#[repr(transparent)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MimiInstance(pub u64);

/// A node: a widget or a window. Its id is never reused, so a destroyed
/// node's handle is `MIMI_ERROR_HANDLE_INVALID`, never another node.
///
/// @parent MimiInstance
#[repr(transparent)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MimiNode(pub u64);

/// A timer: made by `mimiCreateTimer`, ended only by `mimiDestroyTimer` (a
/// one-shot timer stops once it has fired) or with the instance.
///
/// @parent MimiInstance
#[repr(transparent)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MimiTimer(pub u64);

/// A one-shot request while it waits for its answer: made by the call
/// that asks (`mimiShowAlert`…), ended by the event that answers it, which
/// names it. `mimiCancelRequest` hurries that answer, as cancelled.
///
/// @parent MimiInstance
#[repr(transparent)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MimiRequest(pub u64);

impl MimiNode {
    pub const NULL: MimiNode = MimiNode(0);

    pub fn id(self) -> NodeId {
        NodeId::from_raw(self.0)
    }
}

impl From<NodeId> for MimiNode {
    fn from(id: NodeId) -> MimiNode {
        MimiNode(id.raw())
    }
}

/// What a struct is: every struct the app and the library exchange starts
/// with its type and a `next` pointer for structs chained on it.
pub type MimiStructureType = i32;
pub const MIMI_TYPE_UNKNOWN: MimiStructureType = 0;
pub const MIMI_TYPE_INSTANCE_CREATE_INFO: MimiStructureType = 1;
pub const MIMI_TYPE_DEBUG_MESSENGER_CREATE_INFO: MimiStructureType = 2;
pub const MIMI_TYPE_DEBUG_MESSENGER_CALLBACK_DATA: MimiStructureType = 3;
pub const MIMI_TYPE_EXTENSION_PROPERTIES: MimiStructureType = 4;
pub const MIMI_TYPE_EXTENSION_REGISTRATION_INFO: MimiStructureType = 5;
pub const MIMI_TYPE_REQUEST_CREATE_INFO: MimiStructureType = 6;
pub const MIMI_TYPE_EXTENSION_LOAD_INFO: MimiStructureType = 7;
pub const MIMI_TYPE_TOOLKIT_SELECTION_INFO: MimiStructureType = 8;
pub const MIMI_TYPE_NODE_CREATE_INFO: MimiStructureType = 10;
pub const MIMI_TYPE_WINDOW_CREATE_INFO: MimiStructureType = 11;
pub const MIMI_TYPE_SCROLL_VIEW_CREATE_INFO: MimiStructureType = 12;
pub const MIMI_TYPE_LAYOUT_INFO: MimiStructureType = 13;
pub const MIMI_TYPE_ALERT_INFO: MimiStructureType = 20;
pub const MIMI_TYPE_OPEN_FILE_DIALOG_INFO: MimiStructureType = 21;
pub const MIMI_TYPE_SAVE_FILE_DIALOG_INFO: MimiStructureType = 22;
pub const MIMI_TYPE_LAUNCH_INFO: MimiStructureType = 23;
pub const MIMI_TYPE_TRASH_INFO: MimiStructureType = 24;
pub const MIMI_TYPE_NOTIFICATION_INFO: MimiStructureType = 25;
pub const MIMI_TYPE_TIMER_CREATE_INFO: MimiStructureType = 26;
pub const MIMI_TYPE_TRAY_INFO: MimiStructureType = 27;
pub const MIMI_TYPE_FILE_DROP_INFO: MimiStructureType = 28;
pub const MIMI_TYPE_MENU_ITEM: MimiStructureType = 29;
pub const MIMI_TYPE_SIDEBAR_SECTION: MimiStructureType = 32;
pub const MIMI_TYPE_SIDEBAR_ITEM: MimiStructureType = 33;
pub const MIMI_TYPE_IMAGE_PIXELS: MimiStructureType = 34;
pub const MIMI_TYPE_LIST_CREATE_INFO: MimiStructureType = 35;
pub const MIMI_TYPE_TABLE_COLUMN: MimiStructureType = 36;
pub const MIMI_TYPE_TABLE_CREATE_INFO: MimiStructureType = 37;
pub const MIMI_TYPE_TREE_ITEM: MimiStructureType = 38;
pub const MIMI_TYPE_TREE_CREATE_INFO: MimiStructureType = 39;
pub const MIMI_TYPE_DRAWN_CREATE_INFO: MimiStructureType = 40;
pub const MIMI_TYPE_PLATFORM_METRICS: MimiStructureType = 41;
pub const MIMI_TYPE_NUMBER_FORMAT: MimiStructureType = 42;
pub const MIMI_TYPE_DATE_TIME_FORMAT: MimiStructureType = 43;
pub const MIMI_TYPE_ALERT_BUTTON: MimiStructureType = 30;
pub const MIMI_TYPE_FILE_FILTER: MimiStructureType = 31;
pub const MIMI_TYPE_EVENT_DATA_INSTANCE_READY: MimiStructureType = 100;
pub const MIMI_TYPE_EVENT_DATA_NODE_DESTROYED: MimiStructureType = 101;
pub const MIMI_TYPE_EVENT_DATA_CLICKED: MimiStructureType = 102;
pub const MIMI_TYPE_EVENT_DATA_DOUBLE_CLICKED: MimiStructureType = 103;
pub const MIMI_TYPE_EVENT_DATA_TEXT_CHANGED: MimiStructureType = 104;
pub const MIMI_TYPE_EVENT_DATA_TOGGLED: MimiStructureType = 105;
pub const MIMI_TYPE_EVENT_DATA_NUMBER_CHANGED: MimiStructureType = 106;
pub const MIMI_TYPE_EVENT_DATA_SELECTION_CHANGED: MimiStructureType = 107;
pub const MIMI_TYPE_EVENT_DATA_COLOR_CHANGED: MimiStructureType = 108;
pub const MIMI_TYPE_EVENT_DATA_SUBMITTED: MimiStructureType = 109;
pub const MIMI_TYPE_EVENT_DATA_SEARCHED: MimiStructureType = 110;
pub const MIMI_TYPE_EVENT_DATA_SUGGESTION_CHOSEN: MimiStructureType = 111;
pub const MIMI_TYPE_EVENT_DATA_FOCUS_CHANGED: MimiStructureType = 112;
pub const MIMI_TYPE_EVENT_DATA_HOVER_CHANGED: MimiStructureType = 113;
pub const MIMI_TYPE_EVENT_DATA_KEY_PRESSED: MimiStructureType = 114;
pub const MIMI_TYPE_EVENT_DATA_SCROLLED: MimiStructureType = 115;
pub const MIMI_TYPE_EVENT_DATA_POPOVER_SHOWN_CHANGED: MimiStructureType = 116;
pub const MIMI_TYPE_EVENT_DATA_TAB_CLOSE_REQUESTED: MimiStructureType = 117;
pub const MIMI_TYPE_EVENT_DATA_TAB_MOVED: MimiStructureType = 118;
pub const MIMI_TYPE_EVENT_DATA_NEW_TAB_REQUESTED: MimiStructureType = 119;
pub const MIMI_TYPE_EVENT_DATA_WINDOW_CLOSE_REQUESTED: MimiStructureType = 120;
pub const MIMI_TYPE_EVENT_DATA_WINDOW_RESIZED: MimiStructureType = 121;
pub const MIMI_TYPE_EVENT_DATA_WINDOW_ACTIVE_CHANGED: MimiStructureType = 122;
pub const MIMI_TYPE_EVENT_DATA_WINDOW_FULL_SCREEN_CHANGED: MimiStructureType = 123;
pub const MIMI_TYPE_EVENT_DATA_WINDOW_MAXIMIZED_CHANGED: MimiStructureType = 124;
pub const MIMI_TYPE_EVENT_DATA_WINDOW_FRAME_CHANGED: MimiStructureType = 125;
pub const MIMI_TYPE_EVENT_DATA_NODE_RESIZED: MimiStructureType = 126;
pub const MIMI_TYPE_EVENT_DATA_MENU_ITEM_CHOSEN: MimiStructureType = 127;
pub const MIMI_TYPE_EVENT_DATA_MENU_OPENING: MimiStructureType = 128;
pub const MIMI_TYPE_EVENT_DATA_FILES_DROPPED: MimiStructureType = 129;
pub const MIMI_TYPE_EVENT_DATA_FILE_DROP_HOVER_CHANGED: MimiStructureType = 130;
pub const MIMI_TYPE_EVENT_DATA_SIDEBAR_SHOWN_CHANGED: MimiStructureType = 131;
pub const MIMI_TYPE_EVENT_DATA_SIDEBAR_ITEM_ACTIVATED: MimiStructureType = 132;
pub const MIMI_TYPE_EVENT_DATA_ROW_SELECTION_CHANGED: MimiStructureType = 133;
pub const MIMI_TYPE_EVENT_DATA_ROW_ACTIVATED: MimiStructureType = 134;
pub const MIMI_TYPE_EVENT_DATA_ROWS_MOVED: MimiStructureType = 135;
pub const MIMI_TYPE_EVENT_DATA_TABLE_SORT_CHANGED: MimiStructureType = 136;
pub const MIMI_TYPE_EVENT_DATA_TREE_ROW_EXPANDED_CHANGED: MimiStructureType = 137;
pub const MIMI_TYPE_EVENT_DATA_DRAWN_POINTER: MimiStructureType = 138;
pub const MIMI_TYPE_EVENT_DATA_DRAWN_ACTION: MimiStructureType = 139;
pub const MIMI_TYPE_EVENT_DATA_SURFACE_READY: MimiStructureType = 140;
pub const MIMI_TYPE_EVENT_DATA_SURFACE_RESIZED: MimiStructureType = 141;
pub const MIMI_TYPE_EVENT_DATA_SURFACE_KEY: MimiStructureType = 142;
pub const MIMI_TYPE_EVENT_DATA_SURFACE_TEXT: MimiStructureType = 143;
pub const MIMI_TYPE_EVENT_DATA_SURFACE_PREEDIT: MimiStructureType = 144;
pub const MIMI_TYPE_EVENT_DATA_SURFACE_DELETE_SURROUNDING: MimiStructureType = 145;
pub const MIMI_TYPE_EVENT_DATA_SURFACE_POINTER_MOVED: MimiStructureType = 146;
pub const MIMI_TYPE_EVENT_DATA_SURFACE_POINTER_LEFT: MimiStructureType = 147;
pub const MIMI_TYPE_EVENT_DATA_SURFACE_BUTTON: MimiStructureType = 148;
pub const MIMI_TYPE_EVENT_DATA_SURFACE_SCROLL: MimiStructureType = 149;
pub const MIMI_TYPE_EVENT_DATA_SURFACE_MOTION: MimiStructureType = 150;
pub const MIMI_TYPE_EVENT_DATA_SURFACE_RAW_MOTION: MimiStructureType = 151;
pub const MIMI_TYPE_EVENT_DATA_POINTER_LOCK_ENDED: MimiStructureType = 152;
pub const MIMI_TYPE_EVENT_DATA_KEYBOARD_GRAB_ENDED: MimiStructureType = 153;
pub const MIMI_TYPE_EVENT_DATA_ALERT_ANSWERED: MimiStructureType = 200;
pub const MIMI_TYPE_EVENT_DATA_FILE_DIALOG_ANSWERED: MimiStructureType = 201;
pub const MIMI_TYPE_EVENT_DATA_CLIPBOARD_TEXT_RECEIVED: MimiStructureType = 202;
pub const MIMI_TYPE_EVENT_DATA_REQUEST_FINISHED: MimiStructureType = 203;
pub const MIMI_TYPE_EVENT_DATA_TIMER_FIRED: MimiStructureType = 300;
pub const MIMI_TYPE_EVENT_DATA_POSTED: MimiStructureType = 301;
pub const MIMI_TYPE_EVENT_DATA_LANGUAGE_CHANGED: MimiStructureType = 302;
pub const MIMI_TYPE_EVENT_DATA_NOTIFICATION_ACTIVATED: MimiStructureType = 303;
pub const MIMI_TYPE_EVENT_DATA_REOPENED: MimiStructureType = 304;
pub const MIMI_TYPE_EVENT_DATA_INSTANCE_ENDED: MimiStructureType = 305;

/// What every struct the app passes in starts with: for walking `next`
/// chains.
#[repr(C)]
pub struct MimiBaseInStructure {
    pub r#type: MimiStructureType,
    pub next: *const MimiBaseInStructure,
}

/// A size, in points.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MimiExtent2Df {
    pub width: f32,
    pub height: f32,
}

/// A position, in points.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MimiOffset2Df {
    pub x: f32,
    pub y: f32,
}

/// A rectangle, in points.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MimiRect2Df {
    pub offset: MimiOffset2Df,
    pub extent: MimiExtent2Df,
}

impl From<mitsuami::core::Rect> for MimiRect2Df {
    fn from(r: mitsuami::core::Rect) -> MimiRect2Df {
        MimiRect2Df {
            offset: MimiOffset2Df { x: r.origin.x, y: r.origin.y },
            extent: MimiExtent2Df { width: r.size.width, height: r.size.height },
        }
    }
}

impl From<mitsuami::core::Size> for MimiExtent2Df {
    fn from(s: mitsuami::core::Size) -> MimiExtent2Df {
        MimiExtent2Df { width: s.width, height: s.height }
    }
}

/// A structure type's name (`"MIMI_TYPE_EVENT_DATA_CLICKED"`), for the
/// trace. The tests check it names every one the registry has.
#[doc(hidden)]
pub fn structure_type_name(value: MimiStructureType) -> Option<&'static str> {
    Some(match value {
        MIMI_TYPE_UNKNOWN => "MIMI_TYPE_UNKNOWN",
        MIMI_TYPE_INSTANCE_CREATE_INFO => "MIMI_TYPE_INSTANCE_CREATE_INFO",
        MIMI_TYPE_DEBUG_MESSENGER_CREATE_INFO => "MIMI_TYPE_DEBUG_MESSENGER_CREATE_INFO",
        MIMI_TYPE_DEBUG_MESSENGER_CALLBACK_DATA => "MIMI_TYPE_DEBUG_MESSENGER_CALLBACK_DATA",
        MIMI_TYPE_EXTENSION_PROPERTIES => "MIMI_TYPE_EXTENSION_PROPERTIES",
        MIMI_TYPE_TOOLKIT_SELECTION_INFO => "MIMI_TYPE_TOOLKIT_SELECTION_INFO",
        MIMI_TYPE_NODE_CREATE_INFO => "MIMI_TYPE_NODE_CREATE_INFO",
        MIMI_TYPE_WINDOW_CREATE_INFO => "MIMI_TYPE_WINDOW_CREATE_INFO",
        MIMI_TYPE_SCROLL_VIEW_CREATE_INFO => "MIMI_TYPE_SCROLL_VIEW_CREATE_INFO",
        MIMI_TYPE_LAYOUT_INFO => "MIMI_TYPE_LAYOUT_INFO",
        MIMI_TYPE_ALERT_INFO => "MIMI_TYPE_ALERT_INFO",
        MIMI_TYPE_OPEN_FILE_DIALOG_INFO => "MIMI_TYPE_OPEN_FILE_DIALOG_INFO",
        MIMI_TYPE_SAVE_FILE_DIALOG_INFO => "MIMI_TYPE_SAVE_FILE_DIALOG_INFO",
        MIMI_TYPE_LAUNCH_INFO => "MIMI_TYPE_LAUNCH_INFO",
        MIMI_TYPE_TRASH_INFO => "MIMI_TYPE_TRASH_INFO",
        MIMI_TYPE_NOTIFICATION_INFO => "MIMI_TYPE_NOTIFICATION_INFO",
        MIMI_TYPE_TIMER_CREATE_INFO => "MIMI_TYPE_TIMER_CREATE_INFO",
        MIMI_TYPE_TRAY_INFO => "MIMI_TYPE_TRAY_INFO",
        MIMI_TYPE_FILE_DROP_INFO => "MIMI_TYPE_FILE_DROP_INFO",
        MIMI_TYPE_MENU_ITEM => "MIMI_TYPE_MENU_ITEM",
        MIMI_TYPE_SIDEBAR_SECTION => "MIMI_TYPE_SIDEBAR_SECTION",
        MIMI_TYPE_SIDEBAR_ITEM => "MIMI_TYPE_SIDEBAR_ITEM",
        MIMI_TYPE_IMAGE_PIXELS => "MIMI_TYPE_IMAGE_PIXELS",
        MIMI_TYPE_LIST_CREATE_INFO => "MIMI_TYPE_LIST_CREATE_INFO",
        MIMI_TYPE_TABLE_COLUMN => "MIMI_TYPE_TABLE_COLUMN",
        MIMI_TYPE_TABLE_CREATE_INFO => "MIMI_TYPE_TABLE_CREATE_INFO",
        MIMI_TYPE_TREE_ITEM => "MIMI_TYPE_TREE_ITEM",
        MIMI_TYPE_TREE_CREATE_INFO => "MIMI_TYPE_TREE_CREATE_INFO",
        MIMI_TYPE_DRAWN_CREATE_INFO => "MIMI_TYPE_DRAWN_CREATE_INFO",
        MIMI_TYPE_PLATFORM_METRICS => "MIMI_TYPE_PLATFORM_METRICS",
        MIMI_TYPE_NUMBER_FORMAT => "MIMI_TYPE_NUMBER_FORMAT",
        MIMI_TYPE_DATE_TIME_FORMAT => "MIMI_TYPE_DATE_TIME_FORMAT",
        MIMI_TYPE_ALERT_BUTTON => "MIMI_TYPE_ALERT_BUTTON",
        MIMI_TYPE_FILE_FILTER => "MIMI_TYPE_FILE_FILTER",
        MIMI_TYPE_EVENT_DATA_INSTANCE_READY => "MIMI_TYPE_EVENT_DATA_INSTANCE_READY",
        MIMI_TYPE_EVENT_DATA_NODE_DESTROYED => "MIMI_TYPE_EVENT_DATA_NODE_DESTROYED",
        MIMI_TYPE_EVENT_DATA_CLICKED => "MIMI_TYPE_EVENT_DATA_CLICKED",
        MIMI_TYPE_EVENT_DATA_DOUBLE_CLICKED => "MIMI_TYPE_EVENT_DATA_DOUBLE_CLICKED",
        MIMI_TYPE_EVENT_DATA_TEXT_CHANGED => "MIMI_TYPE_EVENT_DATA_TEXT_CHANGED",
        MIMI_TYPE_EVENT_DATA_TOGGLED => "MIMI_TYPE_EVENT_DATA_TOGGLED",
        MIMI_TYPE_EVENT_DATA_NUMBER_CHANGED => "MIMI_TYPE_EVENT_DATA_NUMBER_CHANGED",
        MIMI_TYPE_EVENT_DATA_SELECTION_CHANGED => "MIMI_TYPE_EVENT_DATA_SELECTION_CHANGED",
        MIMI_TYPE_EVENT_DATA_COLOR_CHANGED => "MIMI_TYPE_EVENT_DATA_COLOR_CHANGED",
        MIMI_TYPE_EVENT_DATA_SUBMITTED => "MIMI_TYPE_EVENT_DATA_SUBMITTED",
        MIMI_TYPE_EVENT_DATA_SEARCHED => "MIMI_TYPE_EVENT_DATA_SEARCHED",
        MIMI_TYPE_EVENT_DATA_SUGGESTION_CHOSEN => "MIMI_TYPE_EVENT_DATA_SUGGESTION_CHOSEN",
        MIMI_TYPE_EVENT_DATA_FOCUS_CHANGED => "MIMI_TYPE_EVENT_DATA_FOCUS_CHANGED",
        MIMI_TYPE_EVENT_DATA_HOVER_CHANGED => "MIMI_TYPE_EVENT_DATA_HOVER_CHANGED",
        MIMI_TYPE_EVENT_DATA_KEY_PRESSED => "MIMI_TYPE_EVENT_DATA_KEY_PRESSED",
        MIMI_TYPE_EVENT_DATA_SCROLLED => "MIMI_TYPE_EVENT_DATA_SCROLLED",
        MIMI_TYPE_EVENT_DATA_POPOVER_SHOWN_CHANGED => "MIMI_TYPE_EVENT_DATA_POPOVER_SHOWN_CHANGED",
        MIMI_TYPE_EVENT_DATA_TAB_CLOSE_REQUESTED => "MIMI_TYPE_EVENT_DATA_TAB_CLOSE_REQUESTED",
        MIMI_TYPE_EVENT_DATA_TAB_MOVED => "MIMI_TYPE_EVENT_DATA_TAB_MOVED",
        MIMI_TYPE_EVENT_DATA_NEW_TAB_REQUESTED => "MIMI_TYPE_EVENT_DATA_NEW_TAB_REQUESTED",
        MIMI_TYPE_EVENT_DATA_WINDOW_CLOSE_REQUESTED => "MIMI_TYPE_EVENT_DATA_WINDOW_CLOSE_REQUESTED",
        MIMI_TYPE_EVENT_DATA_WINDOW_RESIZED => "MIMI_TYPE_EVENT_DATA_WINDOW_RESIZED",
        MIMI_TYPE_EVENT_DATA_WINDOW_ACTIVE_CHANGED => "MIMI_TYPE_EVENT_DATA_WINDOW_ACTIVE_CHANGED",
        MIMI_TYPE_EVENT_DATA_WINDOW_FULL_SCREEN_CHANGED => "MIMI_TYPE_EVENT_DATA_WINDOW_FULL_SCREEN_CHANGED",
        MIMI_TYPE_EVENT_DATA_WINDOW_MAXIMIZED_CHANGED => "MIMI_TYPE_EVENT_DATA_WINDOW_MAXIMIZED_CHANGED",
        MIMI_TYPE_EVENT_DATA_WINDOW_FRAME_CHANGED => "MIMI_TYPE_EVENT_DATA_WINDOW_FRAME_CHANGED",
        MIMI_TYPE_EVENT_DATA_NODE_RESIZED => "MIMI_TYPE_EVENT_DATA_NODE_RESIZED",
        MIMI_TYPE_EVENT_DATA_MENU_ITEM_CHOSEN => "MIMI_TYPE_EVENT_DATA_MENU_ITEM_CHOSEN",
        MIMI_TYPE_EVENT_DATA_MENU_OPENING => "MIMI_TYPE_EVENT_DATA_MENU_OPENING",
        MIMI_TYPE_EVENT_DATA_FILES_DROPPED => "MIMI_TYPE_EVENT_DATA_FILES_DROPPED",
        MIMI_TYPE_EVENT_DATA_FILE_DROP_HOVER_CHANGED => "MIMI_TYPE_EVENT_DATA_FILE_DROP_HOVER_CHANGED",
        MIMI_TYPE_EVENT_DATA_SIDEBAR_SHOWN_CHANGED => "MIMI_TYPE_EVENT_DATA_SIDEBAR_SHOWN_CHANGED",
        MIMI_TYPE_EVENT_DATA_SIDEBAR_ITEM_ACTIVATED => "MIMI_TYPE_EVENT_DATA_SIDEBAR_ITEM_ACTIVATED",
        MIMI_TYPE_EVENT_DATA_ROW_SELECTION_CHANGED => "MIMI_TYPE_EVENT_DATA_ROW_SELECTION_CHANGED",
        MIMI_TYPE_EVENT_DATA_ROW_ACTIVATED => "MIMI_TYPE_EVENT_DATA_ROW_ACTIVATED",
        MIMI_TYPE_EVENT_DATA_ROWS_MOVED => "MIMI_TYPE_EVENT_DATA_ROWS_MOVED",
        MIMI_TYPE_EVENT_DATA_TABLE_SORT_CHANGED => "MIMI_TYPE_EVENT_DATA_TABLE_SORT_CHANGED",
        MIMI_TYPE_EVENT_DATA_TREE_ROW_EXPANDED_CHANGED => "MIMI_TYPE_EVENT_DATA_TREE_ROW_EXPANDED_CHANGED",
        MIMI_TYPE_EVENT_DATA_DRAWN_POINTER => "MIMI_TYPE_EVENT_DATA_DRAWN_POINTER",
        MIMI_TYPE_EVENT_DATA_DRAWN_ACTION => "MIMI_TYPE_EVENT_DATA_DRAWN_ACTION",
        MIMI_TYPE_EVENT_DATA_SURFACE_READY => "MIMI_TYPE_EVENT_DATA_SURFACE_READY",
        MIMI_TYPE_EVENT_DATA_SURFACE_RESIZED => "MIMI_TYPE_EVENT_DATA_SURFACE_RESIZED",
        MIMI_TYPE_EVENT_DATA_SURFACE_KEY => "MIMI_TYPE_EVENT_DATA_SURFACE_KEY",
        MIMI_TYPE_EVENT_DATA_SURFACE_TEXT => "MIMI_TYPE_EVENT_DATA_SURFACE_TEXT",
        MIMI_TYPE_EVENT_DATA_SURFACE_PREEDIT => "MIMI_TYPE_EVENT_DATA_SURFACE_PREEDIT",
        MIMI_TYPE_EVENT_DATA_SURFACE_DELETE_SURROUNDING => "MIMI_TYPE_EVENT_DATA_SURFACE_DELETE_SURROUNDING",
        MIMI_TYPE_EVENT_DATA_SURFACE_POINTER_MOVED => "MIMI_TYPE_EVENT_DATA_SURFACE_POINTER_MOVED",
        MIMI_TYPE_EVENT_DATA_SURFACE_POINTER_LEFT => "MIMI_TYPE_EVENT_DATA_SURFACE_POINTER_LEFT",
        MIMI_TYPE_EVENT_DATA_SURFACE_BUTTON => "MIMI_TYPE_EVENT_DATA_SURFACE_BUTTON",
        MIMI_TYPE_EVENT_DATA_SURFACE_SCROLL => "MIMI_TYPE_EVENT_DATA_SURFACE_SCROLL",
        MIMI_TYPE_EVENT_DATA_SURFACE_MOTION => "MIMI_TYPE_EVENT_DATA_SURFACE_MOTION",
        MIMI_TYPE_EVENT_DATA_SURFACE_RAW_MOTION => "MIMI_TYPE_EVENT_DATA_SURFACE_RAW_MOTION",
        MIMI_TYPE_EVENT_DATA_POINTER_LOCK_ENDED => "MIMI_TYPE_EVENT_DATA_POINTER_LOCK_ENDED",
        MIMI_TYPE_EVENT_DATA_KEYBOARD_GRAB_ENDED => "MIMI_TYPE_EVENT_DATA_KEYBOARD_GRAB_ENDED",
        MIMI_TYPE_EVENT_DATA_ALERT_ANSWERED => "MIMI_TYPE_EVENT_DATA_ALERT_ANSWERED",
        MIMI_TYPE_EVENT_DATA_FILE_DIALOG_ANSWERED => "MIMI_TYPE_EVENT_DATA_FILE_DIALOG_ANSWERED",
        MIMI_TYPE_EVENT_DATA_CLIPBOARD_TEXT_RECEIVED => "MIMI_TYPE_EVENT_DATA_CLIPBOARD_TEXT_RECEIVED",
        MIMI_TYPE_EVENT_DATA_REQUEST_FINISHED => "MIMI_TYPE_EVENT_DATA_REQUEST_FINISHED",
        MIMI_TYPE_EVENT_DATA_TIMER_FIRED => "MIMI_TYPE_EVENT_DATA_TIMER_FIRED",
        MIMI_TYPE_EVENT_DATA_POSTED => "MIMI_TYPE_EVENT_DATA_POSTED",
        MIMI_TYPE_EVENT_DATA_LANGUAGE_CHANGED => "MIMI_TYPE_EVENT_DATA_LANGUAGE_CHANGED",
        MIMI_TYPE_EVENT_DATA_NOTIFICATION_ACTIVATED => "MIMI_TYPE_EVENT_DATA_NOTIFICATION_ACTIVATED",
        MIMI_TYPE_EVENT_DATA_REOPENED => "MIMI_TYPE_EVENT_DATA_REOPENED",
        MIMI_TYPE_EVENT_DATA_INSTANCE_ENDED => "MIMI_TYPE_EVENT_DATA_INSTANCE_ENDED",
        _ => return None,
    })
}
