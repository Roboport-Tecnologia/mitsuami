//! The MIMI_ROP_testing extension to mitsuami's C API, declared for Rust: for a plug-in that
//! builds on it. Generated from the crate's Rust source by mitsuami-ffi-gen: don't edit.

#![allow(unused_imports)]

use core::ffi::{CStr, c_char, c_void};

use crate::*;

/// The extension's name: what an instance enables it by.
pub const EXTENSION_NAME: &CStr = c"MIMI_ROP_testing";

pub const MIMI_TYPE_NODE_QUERY_ROP: MimiStructureType = 1000011001;
pub const MIMI_TYPE_A11Y_STATE_ROP: MimiStructureType = 1000011002;
pub const MIMI_TYPE_SCRIPTED_REQUEST_INFO_ROP: MimiStructureType = 1000011003;
pub const MIMI_TYPE_SCRIPTED_NOTIFICATION_ROP: MimiStructureType = 1000011004;
pub const MIMI_TYPE_SCRIPTED_MENU_ITEM_ROP: MimiStructureType = 1000011005;
pub const MIMI_TYPE_SCRIPTED_TRAY_ROP: MimiStructureType = 1000011006;
/// A request the app made of the scripted services that the test took
/// (`mimiTakeScriptedRequestROP`), until it answers it: 0 is none.
pub type MimiScriptedRequestROP = u64;

/// What `mimiPerformA11yActionROP` does, as assistive technology does it.
/// Its values are in the extension's thousand.
pub type MimiA11yActionROP = i32;
/// Press, click or toggle: the control's own action.
pub const MIMI_A11Y_ACTION_ACTIVATE_ROP: MimiA11yActionROP = 1000011401;
pub const MIMI_A11Y_ACTION_FOCUS_ROP: MimiA11yActionROP = 1000011402;
/// Replace a field's text, choose an option or a tab by its text, move a
/// slider or a number to a number, or set a colour (`#rrggbb`): `value`.
/// A radio group's options, a sidebar's items and document tabs aren't
/// nodes: a query by role and text (`MIMI_A11Y_ROLE_RADIO_BUTTON`,
/// `…_LIST_ITEM`, `…_TAB`) finds their group, sidebar or strip, which this
/// chooses one on by its text, as the Rust test kit's `click` does.
pub const MIMI_A11Y_ACTION_SET_VALUE_ROP: MimiA11yActionROP = 1000011403;
/// Step a slider or a number input up or down.
pub const MIMI_A11Y_ACTION_INCREMENT_ROP: MimiA11yActionROP = 1000011404;
pub const MIMI_A11Y_ACTION_DECREMENT_ROP: MimiA11yActionROP = 1000011405;
pub const MIMI_A11Y_ACTION_SCROLL_INTO_VIEW_ROP: MimiA11yActionROP = 1000011406;
/// Open or close a tree's row.
pub const MIMI_A11Y_ACTION_EXPAND_ROP: MimiA11yActionROP = 1000011407;
pub const MIMI_A11Y_ACTION_COLLAPSE_ROP: MimiA11yActionROP = 1000011408;
/// Select a list's or table's row.
pub const MIMI_A11Y_ACTION_SELECT_ROP: MimiA11yActionROP = 1000011409;
/// Press the header of a table's column `index`.
pub const MIMI_A11Y_ACTION_PRESS_HEADER_ROP: MimiA11yActionROP = 1000011410;
/// Close document tab `index`.
pub const MIMI_A11Y_ACTION_CLOSE_TAB_ROP: MimiA11yActionROP = 1000011411;
/// Choose the item with id `index` of the node's context menu, without the
/// menu opening. On a sidebar, its own (`MIMI_MENU_TARGET_CONTEXT_MENU`):
/// Kirigami's sidebar shows none, as KDE's mostly don't, and refuses it
/// (`FEATURE_UNSUPPORTED`), as a platform ignores a property it has no
/// place for.
/// A menu built as it opens (`MIMI_BOOL_PROPERTY_BUILDS_CONTEXT_MENU`, and
/// `…_BUTTON_MENU` for `MENU_ITEM_ROP`) is built first, as the user's
/// opening builds it: the app hears `MENU_OPENING` during the call.
pub const MIMI_A11Y_ACTION_CONTEXT_MENU_ITEM_ROP: MimiA11yActionROP = 1000011412;
/// Choose the item with id `index` of a menu button's or split button's
/// menu (`MIMI_MENU_TARGET_BUTTON_MENU`), without the menu opening.
pub const MIMI_A11Y_ACTION_MENU_ITEM_ROP: MimiA11yActionROP = 1000011413;
/// Choose a search field's suggestion `index`.
pub const MIMI_A11Y_ACTION_CHOOSE_SUGGESTION_ROP: MimiA11yActionROP = 1000011414;
/// Choose the item with id `index` in one of a sidebar's items' menus
/// (`MIMI_MENU_TARGET_SIDEBAR_ITEM`; ids are unique across its items), on
/// the sidebar, without the menu opening. Version 3.
pub const MIMI_A11Y_ACTION_SIDEBAR_ITEM_MENU_ITEM_ROP: MimiA11yActionROP = 1000011415;
/// Add a list's, table's or tree's row to the selection, keeping the rows
/// selected, as assistive technology does and a Ctrl or Cmd click does
/// (`SELECT_ROP` replaces it). Only in a multiple-selection list:
/// `FEATURE_UNSUPPORTED` in the others. Version 4.
pub const MIMI_A11Y_ACTION_ADD_TO_SELECTION_ROP: MimiA11yActionROP = 1000011416;

/// How `MimiNodeQueryROP` finds nodes, as the Rust test kit's queries do:
/// by what users and assistive technology perceive.
pub type MimiNodeQueryKindROP = i32;
/// A role (`role`), and, unless `text` is NULL, the exact name.
pub const MIMI_NODE_QUERY_KIND_ROLE_ROP: MimiNodeQueryKindROP = 1000011421;
/// Visible text (`text`): a text, a heading, or a control's caption.
pub const MIMI_NODE_QUERY_KIND_TEXT_ROP: MimiNodeQueryKindROP = 1000011422;
/// The name assistive technology reads (`text`), of anything but a text:
/// for form fields.
pub const MIMI_NODE_QUERY_KIND_LABEL_ROP: MimiNodeQueryKindROP = 1000011423;
/// The last resort: a test id the app set (`text`).
pub const MIMI_NODE_QUERY_KIND_TEST_ID_ROP: MimiNodeQueryKindROP = 1000011424;

/// Which of a node's texts `mimiGetA11yTextROP` reads.
pub type MimiA11yTextROP = i32;
/// Its name: a button's label, a field's accessible label, a text's text.
pub const MIMI_A11Y_TEXT_NAME_ROP: MimiA11yTextROP = 1000011431;
/// Its description: a tooltip, a field's error.
pub const MIMI_A11Y_TEXT_DESCRIPTION_ROP: MimiA11yTextROP = 1000011432;
/// Its value: a field's text, a slider's number, a choice's option.
pub const MIMI_A11Y_TEXT_VALUE_ROP: MimiA11yTextROP = 1000011433;

/// Where files dragged from the file manager are, for `mimiDragFilesROP`.
pub type MimiFileDragROP = i32;
/// They come over the node.
pub const MIMI_FILE_DRAG_ENTER_ROP: MimiFileDragROP = 1000011441;
/// They leave it without being dropped.
pub const MIMI_FILE_DRAG_LEAVE_ROP: MimiFileDragROP = 1000011442;
/// They're dropped on it, having come over it first, as a real drop.
pub const MIMI_FILE_DRAG_DROP_ROP: MimiFileDragROP = 1000011443;

/// What a scripted request asks for.
pub type MimiScriptedRequestKindROP = i32;
/// An alert (`mimiShowAlert`): answered with the button chosen.
pub const MIMI_SCRIPTED_REQUEST_KIND_ALERT_ROP: MimiScriptedRequestKindROP = 1000011451;
/// An open dialog: answered with the paths chosen, or none.
pub const MIMI_SCRIPTED_REQUEST_KIND_OPEN_FILE_ROP: MimiScriptedRequestKindROP = 1000011452;
/// A save dialog: answered with the path chosen, or none.
pub const MIMI_SCRIPTED_REQUEST_KIND_SAVE_FILE_ROP: MimiScriptedRequestKindROP = 1000011453;
/// Items to move to the trash. Nothing has been moved: the test does what
/// it wants the platform to have done, then answers.
pub const MIMI_SCRIPTED_REQUEST_KIND_TRASH_ROP: MimiScriptedRequestKindROP = 1000011454;
/// A file, folder or URL to open in another app.
pub const MIMI_SCRIPTED_REQUEST_KIND_LAUNCH_ROP: MimiScriptedRequestKindROP = 1000011455;

pub type MimiA11yStateFlagsROP = MimiFlags64;
/// It's in what assistive technology reads: shown, not hidden. Without it,
/// the rest is empty.
pub const MIMI_A11Y_STATE_SHOWN_BIT_ROP: MimiA11yStateFlagsROP = 0x1;
pub const MIMI_A11Y_STATE_ENABLED_BIT_ROP: MimiA11yStateFlagsROP = 0x2;
/// It has the keyboard focus, as the platform says.
pub const MIMI_A11Y_STATE_FOCUSED_BIT_ROP: MimiA11yStateFlagsROP = 0x4;
/// It checks (a checkbox, a switch, a toggle button): `CHECKED` says how.
pub const MIMI_A11Y_STATE_CHECKABLE_BIT_ROP: MimiA11yStateFlagsROP = 0x8;
pub const MIMI_A11Y_STATE_CHECKED_BIT_ROP: MimiA11yStateFlagsROP = 0x10;
/// A checkbox in the mixed state, whatever `CHECKED` says.
pub const MIMI_A11Y_STATE_MIXED_BIT_ROP: MimiA11yStateFlagsROP = 0x20;
/// A row, which `SELECTED` says is selected or not.
pub const MIMI_A11Y_STATE_SELECTABLE_BIT_ROP: MimiA11yStateFlagsROP = 0x40;
pub const MIMI_A11Y_STATE_SELECTED_BIT_ROP: MimiA11yStateFlagsROP = 0x80;
/// A tree's item that opens, which `EXPANDED` says is open or not.
pub const MIMI_A11Y_STATE_EXPANDABLE_BIT_ROP: MimiA11yStateFlagsROP = 0x100;
pub const MIMI_A11Y_STATE_EXPANDED_BIT_ROP: MimiA11yStateFlagsROP = 0x200;
/// A text field shown but not editable.
pub const MIMI_A11Y_STATE_READ_ONLY_BIT_ROP: MimiA11yStateFlagsROP = 0x400;
/// A text field that hides its text, which isn't its value.
pub const MIMI_A11Y_STATE_PASSWORD_BIT_ROP: MimiA11yStateFlagsROP = 0x800;
/// A text field with an error, which is its description.
pub const MIMI_A11Y_STATE_INVALID_BIT_ROP: MimiA11yStateFlagsROP = 0x1000;
/// A tree's item whose children are being read.
pub const MIMI_A11Y_STATE_BUSY_BIT_ROP: MimiA11yStateFlagsROP = 0x2000;

pub type MimiScriptedRequestFlagsROP = MimiFlags64;
/// An open dialog that takes several items.
pub const MIMI_SCRIPTED_REQUEST_MULTIPLE_BIT_ROP: MimiScriptedRequestFlagsROP = 0x1;
/// An open dialog that chooses folders, not files.
pub const MIMI_SCRIPTED_REQUEST_DIRECTORIES_BIT_ROP: MimiScriptedRequestFlagsROP = 0x2;

pub type MimiScriptedMenuItemFlagsROP = MimiFlags64;
pub const MIMI_SCRIPTED_MENU_ITEM_ENABLED_BIT_ROP: MimiScriptedMenuItemFlagsROP = 0x1;
/// It shows a check mark, alone or as one of a group of radio items:
/// `CHECKED` says if it's checked.
pub const MIMI_SCRIPTED_MENU_ITEM_CHECKABLE_BIT_ROP: MimiScriptedMenuItemFlagsROP = 0x2;
pub const MIMI_SCRIPTED_MENU_ITEM_CHECKED_BIT_ROP: MimiScriptedMenuItemFlagsROP = 0x4;
/// One of a group of radio items.
pub const MIMI_SCRIPTED_MENU_ITEM_RADIO_BIT_ROP: MimiScriptedMenuItemFlagsROP = 0x8;

pub type MimiScriptedTrayFlagsROP = MimiFlags64;
/// The app shows a tray icon.
pub const MIMI_SCRIPTED_TRAY_SHOWN_BIT_ROP: MimiScriptedTrayFlagsROP = 0x1;

/// What `mimiQueryNodesROP` looks for.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiNodeQueryROP {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub kind: MimiNodeQueryKindROP,
    /// For `MIMI_NODE_QUERY_KIND_ROLE_ROP`; else ignored.
    pub role: MimiA11yRole,
    /// The text, name or test id; NULL for a role's any name.
    pub text: *const c_char,
}

impl Default for MimiNodeQueryROP {
    fn default() -> MimiNodeQueryROP {
        MimiNodeQueryROP { r#type: MIMI_TYPE_NODE_QUERY_ROP, ..unsafe { core::mem::zeroed() } }
    }
}

/// What assistive technology reads of a node, but its text
/// (`mimiGetA11yTextROP`).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiA11yStateROP {
    pub r#type: MimiStructureType,
    pub next: *mut c_void,
    pub flags: MimiA11yStateFlagsROP,
    /// What it reads out as; `MIMI_A11Y_ROLE_NONE` when not shown.
    pub role: MimiA11yRole,
    /// A tree's item: how deep, 1 at the top; else 0.
    pub level: u32,
    /// Where it is, in its window's coordinates.
    pub frame: MimiRect2Df,
}

impl Default for MimiA11yStateROP {
    fn default() -> MimiA11yStateROP {
        MimiA11yStateROP { r#type: MIMI_TYPE_A11Y_STATE_ROP, ..unsafe { core::mem::zeroed() } }
    }
}

/// What a scripted request asks, as the app asked it. Its texts and arrays
/// live until the request is answered or the instance ends.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiScriptedRequestInfoROP {
    pub r#type: MimiStructureType,
    pub next: *mut c_void,
    pub kind: MimiScriptedRequestKindROP,
    pub flags: MimiScriptedRequestFlagsROP,
    /// The window it shows on; `MIMI_NULL_HANDLE`: none named.
    pub window: MimiNode,
    /// An alert's or a dialog's title; NULL: none.
    pub title: *const c_char,
    /// An alert's message; NULL: none.
    pub message: *const c_char,
    /// An alert's style.
    pub style: MimiAlertStyle,
    pub buttonCount: u32,
    /// An alert's buttons, as it shows them (its default one when it gave
    /// none), first the default.
    pub buttons: *const *const c_char,
    /// An alert's destructive button's index; -1: none.
    pub destructiveButton: i32,
    pub filterCount: u32,
    /// A dialog's filters.
    pub filters: *const MimiFileFilter,
    /// A save dialog's suggested name; NULL: none.
    pub defaultName: *const c_char,
    /// The folder a dialog opens in; NULL: the platform's choice.
    pub startFolder: *const c_char,
    pub pathCount: u32,
    /// A trash's items, or the one path a launch opens.
    pub paths: *const *const c_char,
    /// The URL a launch opens; NULL: it opens a path.
    pub url: *const c_char,
}

impl Default for MimiScriptedRequestInfoROP {
    fn default() -> MimiScriptedRequestInfoROP {
        MimiScriptedRequestInfoROP { r#type: MIMI_TYPE_SCRIPTED_REQUEST_INFO_ROP, ..unsafe { core::mem::zeroed() } }
    }
}

/// A menu bar's or the tray's item, as the scripted services hold it. Its
/// title lives until the next `mimiGetScriptedMenuItemROP`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiScriptedMenuItemROP {
    pub r#type: MimiStructureType,
    pub next: *mut c_void,
    pub flags: MimiScriptedMenuItemFlagsROP,
    pub title: *const c_char,
}

impl Default for MimiScriptedMenuItemROP {
    fn default() -> MimiScriptedMenuItemROP {
        MimiScriptedMenuItemROP { r#type: MIMI_TYPE_SCRIPTED_MENU_ITEM_ROP, ..unsafe { core::mem::zeroed() } }
    }
}

/// A notification showing. Its texts live until the next
/// `mimiEnumerateScriptedNotificationsROP`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiScriptedNotificationROP {
    pub r#type: MimiStructureType,
    pub next: *mut c_void,
    /// What names it: the app's, or the one the core gave it.
    pub id: *const c_char,
    pub title: *const c_char,
    /// NULL: none.
    pub body: *const c_char,
}

impl Default for MimiScriptedNotificationROP {
    fn default() -> MimiScriptedNotificationROP {
        MimiScriptedNotificationROP { r#type: MIMI_TYPE_SCRIPTED_NOTIFICATION_ROP, ..unsafe { core::mem::zeroed() } }
    }
}

/// The tray icon the app shows, as the scripted services hold it. Its texts
/// live until the next `mimiGetScriptedTrayROP`; NULL with none.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiScriptedTrayROP {
    pub r#type: MimiStructureType,
    pub next: *mut c_void,
    pub flags: MimiScriptedTrayFlagsROP,
    pub title: *const c_char,
    /// Empty: none.
    pub tooltip: *const c_char,
}

impl Default for MimiScriptedTrayROP {
    fn default() -> MimiScriptedTrayROP {
        MimiScriptedTrayROP { r#type: MIMI_TYPE_SCRIPTED_TRAY_ROP, ..unsafe { core::mem::zeroed() } }
    }
}

/// The extension's functions, as an instance that enabled it has them.
#[derive(Clone, Copy)]
pub struct Functions {
    /// Answers an alert as the user would: `button` is the index of the one
    /// chosen, among those `mimiGetScriptedRequestInfoROP` gives.
    pub mimiAnswerAlertROP:
        unsafe extern "C" fn(instance: MimiInstance, request: MimiScriptedRequestROP, button: u32) -> MimiResult,
    /// Answers an open dialog as the user would: with the `pathCount` items
    /// chosen, or cancelled with none. More than one only where it takes
    /// several.
    ///
    /// `paths` holds `pathCount` NUL-terminated paths, in the platform's own
    /// encoding.
    pub mimiAnswerOpenFileROP: unsafe extern "C" fn(
        instance: MimiInstance,
        request: MimiScriptedRequestROP,
        pathCount: u32,
        paths: *const *const c_char,
    ) -> MimiResult,
    /// Answers a save dialog as the user would: with the path chosen, or
    /// cancelled with NULL.
    ///
    /// `path` is NULL or a NUL-terminated path, in the platform's own encoding.
    pub mimiAnswerSaveFileROP: unsafe extern "C" fn(
        instance: MimiInstance,
        request: MimiScriptedRequestROP,
        path: *const c_char,
    ) -> MimiResult,
    /// Answers a trash or a launch as the platform would: done
    /// (`MIMI_REQUEST_OUTCOME_COMPLETED`), the user said no, unavailable, or
    /// failed with `message` saying why.
    ///
    /// `message` is NULL or a NUL-terminated string.
    pub mimiAnswerScriptedRequestROP: unsafe extern "C" fn(
        instance: MimiInstance,
        request: MimiScriptedRequestROP,
        outcome: MimiRequestOutcome,
        message: *const c_char,
    ) -> MimiResult,
    /// Chooses the menu bar's (`MIMI_MENU_TARGET_MENU_BAR`: the app's, or a
    /// window's own) or the tray's (`…_TRAY`) item with the app's id `item`,
    /// as a click or its shortcut would: the app hears it. Its other menus'
    /// items have `MIMI_A11Y_ACTION_CONTEXT_MENU_ITEM_ROP` and the others.
    /// `FEATURE_UNSUPPORTED` without such an item; `CALL_ORDER_INVALID` while
    /// it's disabled.
    pub mimiChooseMenuItemROP:
        unsafe extern "C" fn(instance: MimiInstance, target: MimiMenuTarget, item: u32) -> MimiResult,
    /// Clicks the primary button at a point in a drawn node, in its own
    /// coordinates: where pointer handling is the app's. Other controls take
    /// `MIMI_A11Y_ACTION_ACTIVATE_ROP`.
    pub mimiClickAtROP: unsafe extern "C" fn(node: MimiNode, x: f32, y: f32) -> MimiResult,
    /// Clicks a box that hears clicks (`MIMI_BOOL_PROPERTY_CLICKABLE`), through
    /// the platform's own handling, as a mouse does: it isn't a control
    /// assistive technology presses. Those take `MIMI_A11Y_ACTION_ACTIVATE_ROP`,
    /// and a drawn node `mimiClickAtROP`. Version 5.
    pub mimiClickROP: unsafe extern "C" fn(node: MimiNode) -> MimiResult,
    /// Clicks the notification with this id, as the user would: it goes from
    /// those showing and the app hears it. `FEATURE_UNSUPPORTED` if none shows
    /// with it.
    ///
    /// `id` is a NUL-terminated string.
    pub mimiClickScriptedNotificationROP: unsafe extern "C" fn(instance: MimiInstance, id: *const c_char) -> MimiResult,
    /// Double-clicks a node that reports double clicks, through the
    /// platform's own handling.
    pub mimiDoubleClickROP: unsafe extern "C" fn(node: MimiNode) -> MimiResult,
    /// Files dragged from the file manager come over a node that takes them
    /// (`mimiSetFileDrop`), leave it, or are dropped on it, through the
    /// platform's own drag handling. `paths` (`pathCount` of them) are ignored
    /// as they leave.
    ///
    /// `paths` holds `pathCount` NUL-terminated paths.
    pub mimiDragFilesROP: unsafe extern "C" fn(
        node: MimiNode,
        drag: MimiFileDragROP,
        pathCount: u32,
        paths: *const *const c_char,
    ) -> MimiResult,
    /// The notifications showing, oldest first, by the two-call idiom: those
    /// withdrawn or clicked are gone, and one replaced by another with its id
    /// is where it was, with the new text.
    ///
    /// `notificationCountOutput` is valid for a write; `notifications` holds
    /// `notificationCapacityInput` structures.
    pub mimiEnumerateScriptedNotificationsROP: unsafe extern "C" fn(
        instance: MimiInstance,
        notificationCapacityInput: u32,
        notificationCountOutput: *mut u32,
        notifications: *mut MimiScriptedNotificationROP,
    ) -> MimiResult,
    /// Every open window, oldest first, by the two-call idiom: the app's own,
    /// and those it opened itself (a dialog, an About window). The Rust test
    /// kit's `window_titled` finds one among them by its title
    /// (`mimiGetA11yTextROP`'s name).
    ///
    /// `windowCountOutput` is valid for a write; `windows` holds
    /// `windowCapacityInput` handles.
    pub mimiEnumerateWindowsROP: unsafe extern "C" fn(
        instance: MimiInstance,
        windowCapacityInput: u32,
        windowCountOutput: *mut u32,
        windows: *mut MimiNode,
    ) -> MimiResult,
    /// The first node in `window` (in reading order) that assistive technology
    /// reads by `label`, as a screen reader's search finds it: `*node` is it,
    /// or `MIMI_NULL_HANDLE` when none is. A control's own name: a button's
    /// label, a field's accessible label, a text's text.
    ///
    /// `label` is a NUL-terminated string; `node` is valid for a write.
    pub mimiFindNodeByA11yLabelROP:
        unsafe extern "C" fn(window: MimiNode, label: *const c_char, node: *mut MimiNode) -> MimiResult,
    /// What assistive technology reads of a node, its text aside: its role,
    /// whether it's shown, enabled, focused, checked, selected, open, and
    /// where. A node it doesn't read (hidden, or on a page not shown) has
    /// only its focus.
    ///
    /// `state` points to a `MimiA11yStateROP`, its `type` set.
    pub mimiGetA11yStateROP: unsafe extern "C" fn(node: MimiNode, state: *mut MimiA11yStateROP) -> MimiResult,
    /// One of a node's texts, as assistive technology reads it, by the
    /// two-call idiom: empty when it has none, or isn't shown.
    ///
    /// `textCountOutput` is valid for a write; `text` holds
    /// `textCapacityInput` bytes.
    pub mimiGetA11yTextROP: unsafe extern "C" fn(
        node: MimiNode,
        which: MimiA11yTextROP,
        textCapacityInput: u32,
        textCountOutput: *mut u32,
        text: *mut c_char,
    ) -> MimiResult,
    /// The scripted clipboard's text, by the two-call idiom: `*hasText` says
    /// whether it holds any.
    ///
    /// `hasText` and `textCountOutput` are valid for a write; `text` holds
    /// `textCapacityInput` bytes.
    pub mimiGetScriptedClipboardTextROP: unsafe extern "C" fn(
        instance: MimiInstance,
        hasText: *mut MimiBool32,
        textCapacityInput: u32,
        textCountOutput: *mut u32,
        text: *mut c_char,
    ) -> MimiResult,
    /// The menu bar's or the tray's item with the app's id `item`, as the app
    /// set it. `FEATURE_UNSUPPORTED` without such an item.
    ///
    /// `state` points to a `MimiScriptedMenuItemROP`, valid for a write.
    pub mimiGetScriptedMenuItemROP: unsafe extern "C" fn(
        instance: MimiInstance,
        target: MimiMenuTarget,
        item: u32,
        state: *mut MimiScriptedMenuItemROP,
    ) -> MimiResult,
    /// How many requests wait to be taken, of any kind.
    ///
    /// `count` is valid for a write.
    pub mimiGetScriptedRequestCountROP: unsafe extern "C" fn(instance: MimiInstance, count: *mut u32) -> MimiResult,
    /// What a request the test took asks, as the app asked it.
    ///
    /// `info` points to a `MimiScriptedRequestInfoROP`, valid for a write.
    pub mimiGetScriptedRequestInfoROP: unsafe extern "C" fn(
        instance: MimiInstance,
        request: MimiScriptedRequestROP,
        info: *mut MimiScriptedRequestInfoROP,
    ) -> MimiResult,
    /// The tray icon the app shows: `MIMI_SCRIPTED_TRAY_SHOWN_BIT_ROP` with one,
    /// and its title and tooltip.
    ///
    /// `tray` points to a `MimiScriptedTrayROP`, valid for a write.
    pub mimiGetScriptedTrayROP:
        unsafe extern "C" fn(instance: MimiInstance, tray: *mut MimiScriptedTrayROP) -> MimiResult,
    /// Drags rows of a list or tree that moves them (`MimiRowMoveFlags`;
    /// tables don't move rows) within it and drops them onto a row, before one,
    /// or at the end (`targetRow` ignored), through its own drop handling: the
    /// app hears `MIMI_TYPE_EVENT_DATA_ROWS_MOVED` where the platform takes
    /// the drop. Nothing starts a real drag.
    ///
    /// `rows` holds `rowCount` keys.
    pub mimiMoveRowsROP: unsafe extern "C" fn(
        node: MimiNode,
        rowCount: u32,
        rows: *const MimiRowKey,
        drop: MimiRowDrop,
        targetRow: MimiRowKey,
    ) -> MimiResult,
    /// Acts on a node as assistive technology does, through the platform's own
    /// accessibility (its click, its value set, its row selected), so the app
    /// hears what the user's doing it would send. `index` and `value` are the
    /// action's, where it takes one (see `MimiA11yActionROP`); else 0 and
    /// NULL. Its events come during the call. A node that isn't shown is
    /// `CALL_ORDER_INVALID`, as a disabled one is: one hidden (its style, a
    /// tab view's page not chosen, or round it), which neither the user nor
    /// assistive technology reaches, or one the platform folds away (a
    /// sidebar in a narrow window) and so refuses.
    ///
    /// `value` is null or a NUL-terminated string.
    pub mimiPerformA11yActionROP:
        unsafe extern "C" fn(node: MimiNode, action: MimiA11yActionROP, index: u32, value: *const c_char) -> MimiResult,
    /// Presses a key and releases it on a node, with the modifiers `key`
    /// holds, as the keyboard does: focused on the node, where it takes focus,
    /// else on the window's focus. Shortcuts take it first (the nodes' keys,
    /// `mimiSetKeys`, and the menus'), then the focused control; a key nothing
    /// takes is `FEATURE_UNSUPPORTED`. A node that isn't shown is
    /// `CALL_ORDER_INVALID`, as a disabled one is: hidden (its style, a tab
    /// view's page not chosen, or round it), or folded away by the platform
    /// (a sidebar in a narrow window). A text field takes its editing keys
    /// (Ctrl+A), and passes the others on, as a user's do.
    ///
    /// `key` points to a `MimiShortcut`.
    pub mimiPressKeyROP: unsafe extern "C" fn(node: MimiNode, key: *const MimiShortcut) -> MimiResult,
    /// The nodes in `window` that `query` finds, in reading order, by the
    /// two-call idiom: as the Rust test kit's `get_by_role`, `get_by_text`,
    /// `get_by_label` and `get_by_test_id` find them.
    ///
    /// `query` points to a `MimiNodeQueryROP`; `nodeCountOutput` is valid for a
    /// write; `nodes` holds `nodeCapacityInput` handles.
    pub mimiQueryNodesROP: unsafe extern "C" fn(
        window: MimiNode,
        query: *const MimiNodeQueryROP,
        nodeCapacityInput: u32,
        nodeCountOutput: *mut u32,
        nodes: *mut MimiNode,
    ) -> MimiResult,
    /// Asks a window to close as its close button does: the app hears
    /// `MIMI_TYPE_EVENT_DATA_WINDOW_CLOSE_REQUESTED`, and decides.
    pub mimiRequestWindowCloseROP: unsafe extern "C" fn(window: MimiNode) -> MimiResult,
    /// Scrolls a scroll view, list, table or tree as the wheel or trackpad
    /// does, by `dx` and `dy` points (positive: towards the content's end).
    pub mimiScrollByROP: unsafe extern "C" fn(node: MimiNode, dx: f32, dy: f32) -> MimiResult,
    /// The pointer comes over a node that reports hover, or leaves it,
    /// through the platform's own hover handling. A real pointer over a node
    /// is over those around it too: send each, outermost first as it comes
    /// in, innermost first as it leaves.
    pub mimiSetPointerOverROP: unsafe extern "C" fn(node: MimiNode, over: MimiBool32) -> MimiResult,
    /// Puts text on the scripted clipboard, as another app copying it would.
    ///
    /// `text` is a NUL-terminated string.
    pub mimiSetScriptedClipboardTextROP:
        unsafe extern "C" fn(instance: MimiInstance, text: *const c_char) -> MimiResult,
    /// What showing a notification answers from now on: shown
    /// (`MIMI_REQUEST_OUTCOME_COMPLETED`, at first), the user turned the app's
    /// notifications off (`…_CANCELLED`), or there's nothing to show them
    /// (`…_UNAVAILABLE`).
    pub mimiSetScriptedNotificationOutcomeROP:
        unsafe extern "C" fn(instance: MimiInstance, outcome: MimiRequestOutcome) -> MimiResult,
    /// The tray's host goes away (`MIMI_FALSE`, as when a Linux panel quits)
    /// or comes back: the app hears whether its icon shows.
    pub mimiSetScriptedTrayHostROP: unsafe extern "C" fn(instance: MimiInstance, running: MimiBool32) -> MimiResult,
    /// Takes the oldest request of `kind` still waiting: `*request` is it, or 0
    /// when none is. It waits for the test's answer (`mimiAnswerAlertROP` and
    /// the others); one never answered is cancelled as the instance ends.
    ///
    /// `request` is valid for a write.
    pub mimiTakeScriptedRequestROP: unsafe extern "C" fn(
        instance: MimiInstance,
        kind: MimiScriptedRequestKindROP,
        request: *mut MimiScriptedRequestROP,
    ) -> MimiResult,
    /// Types `text` into a node a key at a time, as the keyboard does: each
    /// character a key pressed, where the caret is. Where a text the app set
    /// leaves the caret is the platform's (GTK's at its end, Qt's at its
    /// start), as it is for a user: `MIMI_A11Y_ACTION_SET_VALUE_ROP` replaces
    /// the whole text instead.
    ///
    /// `text` is a NUL-terminated string.
    pub mimiTypeTextROP: unsafe extern "C" fn(node: MimiNode, text: *const c_char) -> MimiResult,
    /// Gives the instance the Rust test kit's scripted platform services from
    /// its start: no real dialog, clipboard, notification, trash, launch, app
    /// menu or tray. What the app asks of them waits for the test's answer
    /// (`mimiTakeScriptedRequestROP`), as every Rust test's do. Call it before
    /// `INSTANCE_READY` (before `mimiRunInstance`, or an embedded instance's
    /// first turn): the app's first calls already reach them.
    pub mimiUseScriptedServicesROP: unsafe extern "C" fn(instance: MimiInstance) -> MimiResult,
}

impl Functions {
    /// The extension's functions, from `instance`: what
    /// `mimiGetInstanceProcAddr` answered for the first it doesn't have (the instance
    /// didn't enable the extension, or the library hasn't it).
    pub fn load(instance: MimiInstance) -> core::result::Result<Functions, MimiResult> {
        let find = |name: &'static CStr| {
            let mut function: PFN_mimiVoidFunction = None;
            let result = unsafe { (api().mimiGetInstanceProcAddr)(instance, name.as_ptr(), &mut function) };
            function.ok_or(if result < 0 { result } else { MIMI_ERROR_FUNCTION_UNSUPPORTED })
        };
        Ok(Functions {
            mimiAnswerAlertROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        request: MimiScriptedRequestROP,
                        button: u32,
                    ) -> MimiResult,
                >(find(c"mimiAnswerAlertROP")?)
            },
            mimiAnswerOpenFileROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        request: MimiScriptedRequestROP,
                        pathCount: u32,
                        paths: *const *const c_char,
                    ) -> MimiResult,
                >(find(c"mimiAnswerOpenFileROP")?)
            },
            mimiAnswerSaveFileROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        request: MimiScriptedRequestROP,
                        path: *const c_char,
                    ) -> MimiResult,
                >(find(c"mimiAnswerSaveFileROP")?)
            },
            mimiAnswerScriptedRequestROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        request: MimiScriptedRequestROP,
                        outcome: MimiRequestOutcome,
                        message: *const c_char,
                    ) -> MimiResult,
                >(find(c"mimiAnswerScriptedRequestROP")?)
            },
            mimiChooseMenuItemROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(instance: MimiInstance, target: MimiMenuTarget, item: u32) -> MimiResult,
                >(find(c"mimiChooseMenuItemROP")?)
            },
            mimiClickAtROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(node: MimiNode, x: f32, y: f32) -> MimiResult,
                >(find(c"mimiClickAtROP")?)
            },
            mimiClickROP: unsafe {
                core::mem::transmute::<unsafe extern "C" fn(), unsafe extern "C" fn(node: MimiNode) -> MimiResult>(
                    find(c"mimiClickROP")?,
                )
            },
            mimiClickScriptedNotificationROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(instance: MimiInstance, id: *const c_char) -> MimiResult,
                >(find(c"mimiClickScriptedNotificationROP")?)
            },
            mimiDoubleClickROP: unsafe {
                core::mem::transmute::<unsafe extern "C" fn(), unsafe extern "C" fn(node: MimiNode) -> MimiResult>(
                    find(c"mimiDoubleClickROP")?,
                )
            },
            mimiDragFilesROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        node: MimiNode,
                        drag: MimiFileDragROP,
                        pathCount: u32,
                        paths: *const *const c_char,
                    ) -> MimiResult,
                >(find(c"mimiDragFilesROP")?)
            },
            mimiEnumerateScriptedNotificationsROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        notificationCapacityInput: u32,
                        notificationCountOutput: *mut u32,
                        notifications: *mut MimiScriptedNotificationROP,
                    ) -> MimiResult,
                >(find(c"mimiEnumerateScriptedNotificationsROP")?)
            },
            mimiEnumerateWindowsROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        windowCapacityInput: u32,
                        windowCountOutput: *mut u32,
                        windows: *mut MimiNode,
                    ) -> MimiResult,
                >(find(c"mimiEnumerateWindowsROP")?)
            },
            mimiFindNodeByA11yLabelROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(window: MimiNode, label: *const c_char, node: *mut MimiNode) -> MimiResult,
                >(find(c"mimiFindNodeByA11yLabelROP")?)
            },
            mimiGetA11yStateROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(node: MimiNode, state: *mut MimiA11yStateROP) -> MimiResult,
                >(find(c"mimiGetA11yStateROP")?)
            },
            mimiGetA11yTextROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        node: MimiNode,
                        which: MimiA11yTextROP,
                        textCapacityInput: u32,
                        textCountOutput: *mut u32,
                        text: *mut c_char,
                    ) -> MimiResult,
                >(find(c"mimiGetA11yTextROP")?)
            },
            mimiGetScriptedClipboardTextROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        hasText: *mut MimiBool32,
                        textCapacityInput: u32,
                        textCountOutput: *mut u32,
                        text: *mut c_char,
                    ) -> MimiResult,
                >(find(c"mimiGetScriptedClipboardTextROP")?)
            },
            mimiGetScriptedMenuItemROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        target: MimiMenuTarget,
                        item: u32,
                        state: *mut MimiScriptedMenuItemROP,
                    ) -> MimiResult,
                >(find(c"mimiGetScriptedMenuItemROP")?)
            },
            mimiGetScriptedRequestCountROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(instance: MimiInstance, count: *mut u32) -> MimiResult,
                >(find(c"mimiGetScriptedRequestCountROP")?)
            },
            mimiGetScriptedRequestInfoROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        request: MimiScriptedRequestROP,
                        info: *mut MimiScriptedRequestInfoROP,
                    ) -> MimiResult,
                >(find(c"mimiGetScriptedRequestInfoROP")?)
            },
            mimiGetScriptedTrayROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(instance: MimiInstance, tray: *mut MimiScriptedTrayROP) -> MimiResult,
                >(find(c"mimiGetScriptedTrayROP")?)
            },
            mimiMoveRowsROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        node: MimiNode,
                        rowCount: u32,
                        rows: *const MimiRowKey,
                        drop: MimiRowDrop,
                        targetRow: MimiRowKey,
                    ) -> MimiResult,
                >(find(c"mimiMoveRowsROP")?)
            },
            mimiPerformA11yActionROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        node: MimiNode,
                        action: MimiA11yActionROP,
                        index: u32,
                        value: *const c_char,
                    ) -> MimiResult,
                >(find(c"mimiPerformA11yActionROP")?)
            },
            mimiPressKeyROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(node: MimiNode, key: *const MimiShortcut) -> MimiResult,
                >(find(c"mimiPressKeyROP")?)
            },
            mimiQueryNodesROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        window: MimiNode,
                        query: *const MimiNodeQueryROP,
                        nodeCapacityInput: u32,
                        nodeCountOutput: *mut u32,
                        nodes: *mut MimiNode,
                    ) -> MimiResult,
                >(find(c"mimiQueryNodesROP")?)
            },
            mimiRequestWindowCloseROP: unsafe {
                core::mem::transmute::<unsafe extern "C" fn(), unsafe extern "C" fn(window: MimiNode) -> MimiResult>(
                    find(c"mimiRequestWindowCloseROP")?,
                )
            },
            mimiScrollByROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(node: MimiNode, dx: f32, dy: f32) -> MimiResult,
                >(find(c"mimiScrollByROP")?)
            },
            mimiSetPointerOverROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(node: MimiNode, over: MimiBool32) -> MimiResult,
                >(find(c"mimiSetPointerOverROP")?)
            },
            mimiSetScriptedClipboardTextROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(instance: MimiInstance, text: *const c_char) -> MimiResult,
                >(find(c"mimiSetScriptedClipboardTextROP")?)
            },
            mimiSetScriptedNotificationOutcomeROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(instance: MimiInstance, outcome: MimiRequestOutcome) -> MimiResult,
                >(find(c"mimiSetScriptedNotificationOutcomeROP")?)
            },
            mimiSetScriptedTrayHostROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(instance: MimiInstance, running: MimiBool32) -> MimiResult,
                >(find(c"mimiSetScriptedTrayHostROP")?)
            },
            mimiTakeScriptedRequestROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        kind: MimiScriptedRequestKindROP,
                        request: *mut MimiScriptedRequestROP,
                    ) -> MimiResult,
                >(find(c"mimiTakeScriptedRequestROP")?)
            },
            mimiTypeTextROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(node: MimiNode, text: *const c_char) -> MimiResult,
                >(find(c"mimiTypeTextROP")?)
            },
            mimiUseScriptedServicesROP: unsafe {
                core::mem::transmute::<unsafe extern "C" fn(), unsafe extern "C" fn(instance: MimiInstance) -> MimiResult>(
                    find(c"mimiUseScriptedServicesROP")?,
                )
            },
        })
    }
}
