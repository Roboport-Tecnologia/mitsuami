//! `MIMI_ROP_testing`: what a test drives an app with, as its user and
//! assistive technology would: finding nodes by what assistive technology
//! reads, reading what it reads of them, acting on them through it, input
//! as the user gives it (keys, typing, scrolling, the pointer, files
//! dragged in, rows dragged), and asking a window to close; and, as the
//! Rust test kit's, scripted platform services the test answers (dialogs,
//! the clipboard, notifications, the menus and the tray). For tests only:
//! enable it in a test's instance, not an app's.

use mitsuami::core::UiCore;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ffi::{CString, c_char, c_void};

use mitsuami::core::backend::SyntheticInput;
use mitsuami::core::services::{AlertStyle, Launch, MenuCheck, MenuItemData, ServiceError};
use mitsuami::core::{A11yAction, A11yNode, ActionError, Key, NodeId, Point, Role, RowDrop, WidgetKind};
use mitsuami_ffi::extend::{self, Error, Extension};
use mitsuami_ffi::{
    MIMI_A11Y_ROLE_NONE, MIMI_ALERT_STYLE_CRITICAL, MIMI_ALERT_STYLE_INFO, MIMI_ALERT_STYLE_WARNING,
    MIMI_ERROR_CALL_ORDER_INVALID, MIMI_ERROR_FEATURE_UNSUPPORTED, MIMI_ERROR_HANDLE_INVALID,
    MIMI_ERROR_SIZE_INSUFFICIENT, MIMI_ERROR_VALIDATION_FAILURE, MIMI_FALSE, MIMI_MENU_TARGET_MENU_BAR,
    MIMI_MENU_TARGET_TRAY, MIMI_REQUEST_OUTCOME_CANCELLED, MIMI_REQUEST_OUTCOME_COMPLETED, MIMI_REQUEST_OUTCOME_FAILED,
    MIMI_REQUEST_OUTCOME_UNAVAILABLE, MIMI_ROW_DROP_AT_END, MIMI_ROW_DROP_BEFORE_ROW, MIMI_ROW_DROP_ONTO_ROW,
    MIMI_TRUE, MIMI_TYPE_FILE_FILTER, MimiA11yRole, MimiAlertStyle, MimiBool32, MimiFileFilter, MimiFlags64,
    MimiInstance, MimiMenuTarget, MimiNode, MimiRect2Df, MimiRequestOutcome, MimiResult, MimiRowDrop, MimiRowKey,
    MimiShortcut, MimiStructureType,
};
use mitsuami_headless::{
    FakeServices, FakeServicesHandle, PendingAlert, PendingLaunch, PendingOpen, PendingSave, PendingTrash,
};

pub static EXTENSION: Extension = Extension {
    name: "MIMI_ROP_testing",
    version: 5,
    number: 12,
    requires: &[],
    functions: &[
        mitsuami_ffi::function!(mimiFindNodeByA11yLabelROP),
        mitsuami_ffi::function!(mimiPerformA11yActionROP),
        mitsuami_ffi::function!(mimiRequestWindowCloseROP),
        mitsuami_ffi::function!(mimiQueryNodesROP),
        mitsuami_ffi::function!(mimiGetA11yStateROP),
        mitsuami_ffi::function!(mimiGetA11yTextROP),
        mitsuami_ffi::function!(mimiPressKeyROP),
        mitsuami_ffi::function!(mimiTypeTextROP),
        mitsuami_ffi::function!(mimiScrollByROP),
        mitsuami_ffi::function!(mimiSetPointerOverROP),
        mitsuami_ffi::function!(mimiClickAtROP),
        mitsuami_ffi::function!(mimiDoubleClickROP),
        mitsuami_ffi::function!(mimiDragFilesROP),
        mitsuami_ffi::function!(mimiMoveRowsROP),
        mitsuami_ffi::function!(mimiEnumerateWindowsROP),
        mitsuami_ffi::function!(mimiUseScriptedServicesROP),
        mitsuami_ffi::function!(mimiGetScriptedRequestCountROP),
        mitsuami_ffi::function!(mimiTakeScriptedRequestROP),
        mitsuami_ffi::function!(mimiGetScriptedRequestInfoROP),
        mitsuami_ffi::function!(mimiAnswerAlertROP),
        mitsuami_ffi::function!(mimiAnswerOpenFileROP),
        mitsuami_ffi::function!(mimiAnswerSaveFileROP),
        mitsuami_ffi::function!(mimiAnswerScriptedRequestROP),
        mitsuami_ffi::function!(mimiGetScriptedClipboardTextROP),
        mitsuami_ffi::function!(mimiSetScriptedClipboardTextROP),
        mitsuami_ffi::function!(mimiEnumerateScriptedNotificationsROP),
        mitsuami_ffi::function!(mimiClickScriptedNotificationROP),
        mitsuami_ffi::function!(mimiSetScriptedNotificationOutcomeROP),
        mitsuami_ffi::function!(mimiChooseMenuItemROP),
        mitsuami_ffi::function!(mimiGetScriptedMenuItemROP),
        mitsuami_ffi::function!(mimiGetScriptedTrayROP),
        mitsuami_ffi::function!(mimiSetScriptedTrayHostROP),
        mitsuami_ffi::function!(mimiClickROP),
    ],
    kinds: &[],
};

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

/// A window: an error for a node that isn't one.
fn window(node: MimiNode) -> extend::Result<(mitsuami::core::Ui, NodeId)> {
    let (ui, id) = extend::node(node)?;
    match ui.kind(id) {
        Some(WidgetKind::Window) => Ok((ui, id)),
        kind => Err(Error::of("window", "kind", format!("window is a {kind:?}, not a window"))),
    }
}

/// The first node in `window` (in reading order) that assistive technology
/// reads by `label`, as a screen reader's search finds it: `*node` is it,
/// or `MIMI_NULL_HANDLE` when none is. A control's own name: a button's
/// label, a field's accessible label, a text's text.
///
/// # Safety
/// `label` is a NUL-terminated string; `node` is valid for a write.
///
/// @errors node FUNCTION_UNSUPPORTED
/// @param window kinds=MIMI_NODE_KIND_WINDOW
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiFindNodeByA11yLabelROP(
    window: MimiNode,
    label: *const c_char,
    node: *mut MimiNode,
) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiFindNodeByA11yLabelROP", &[("window", window.0)], || {
        let out = unsafe { extend::out_ref(node, "node")? };
        *out = MimiNode::NULL;
        let (ui, id) = self::window(window)?;
        let label = unsafe { extend::text(label, "label")? };
        // The tree is the native one's: up to date first, as a capture's.
        ui.core().commit();
        let found = ui.core().a11y_tree(id).and_then(|tree| {
            let mut stack = vec![&tree];
            while let Some(at) = stack.pop() {
                if same_text(at.name.as_ref(), &label) {
                    return Some(at.id);
                }
                stack.extend(at.children.iter().rev());
            }
            None
        });
        *out = found.map_or(MimiNode::NULL, MimiNode::from);
        Ok(())
    })
}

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
/// # Safety
/// `value` is null or a NUL-terminated string.
///
/// @errors node FUNCTION_UNSUPPORTED FEATURE_UNSUPPORTED
/// @param node kinds=all
/// @param value optional
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiPerformA11yActionROP(
    node: MimiNode,
    action: MimiA11yActionROP,
    index: u32,
    value: *const c_char,
) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiPerformA11yActionROP", &[("node", node.0)], || {
        let (ui, id) = extend::node(node)?;
        let index = index as usize;
        let action = match action {
            MIMI_A11Y_ACTION_ACTIVATE_ROP => A11yAction::Activate,
            MIMI_A11Y_ACTION_FOCUS_ROP => A11yAction::Focus,
            MIMI_A11Y_ACTION_SET_VALUE_ROP => A11yAction::SetValue(unsafe { extend::text(value, "value")? }),
            MIMI_A11Y_ACTION_INCREMENT_ROP => A11yAction::Increment,
            MIMI_A11Y_ACTION_DECREMENT_ROP => A11yAction::Decrement,
            MIMI_A11Y_ACTION_SCROLL_INTO_VIEW_ROP => A11yAction::ScrollIntoView,
            MIMI_A11Y_ACTION_EXPAND_ROP => A11yAction::Expand,
            MIMI_A11Y_ACTION_COLLAPSE_ROP => A11yAction::Collapse,
            MIMI_A11Y_ACTION_SELECT_ROP => A11yAction::Select,
            MIMI_A11Y_ACTION_PRESS_HEADER_ROP => A11yAction::PressHeader(index),
            MIMI_A11Y_ACTION_CLOSE_TAB_ROP => A11yAction::CloseTab(index),
            MIMI_A11Y_ACTION_CONTEXT_MENU_ITEM_ROP => A11yAction::ContextMenuItem(index as u32),
            MIMI_A11Y_ACTION_MENU_ITEM_ROP => A11yAction::MenuItem(index as u32),
            MIMI_A11Y_ACTION_CHOOSE_SUGGESTION_ROP => A11yAction::ChooseSuggestion(index),
            MIMI_A11Y_ACTION_SIDEBAR_ITEM_MENU_ITEM_ROP => A11yAction::SidebarItemMenuItem(index as u32),
            MIMI_A11Y_ACTION_ADD_TO_SELECTION_ROP => A11yAction::AddToSelection,
            other => {
                return Err(Error::of("action", "enum", format!("action is {other}, which isn't a MimiA11yActionROP")));
            }
        };
        // A menu built as it opens is built now, as the user's opening
        // does (`MENU_OPENING`, which the app answers with `mimiSetMenu`),
        // and reaches the platform first: as the Rust test kit does.
        let props = ui.props(id);
        let on_open = match &action {
            A11yAction::ContextMenuItem(_) => mitsuami::core::find_prop!(props, ContextMenuOnOpen).flatten(),
            A11yAction::MenuItem(_) => mitsuami::core::find_prop!(props, MenuOnOpen).flatten(),
            _ => None,
        };
        if let (Some(on_open), A11yAction::ContextMenuItem(item) | A11yAction::MenuItem(item)) = (on_open, &action) {
            let menu = on_open.build();
            if mitsuami::core::services::menu_item_by_id(&menu, *item).is_none() {
                return Err(Error::new(
                    MIMI_ERROR_FEATURE_UNSUPPORTED,
                    "built-menu-item",
                    format!("the menu the app built as it opened has no item {item}"),
                ));
            }
        }
        ui.core().commit();
        ui.core().perform(id, &action).map_err(|e| match e {
            ActionError::UnknownNode => Error::new(MIMI_ERROR_HANDLE_INVALID, "node", "the platform has no such node"),
            ActionError::Disabled => Error::new(MIMI_ERROR_CALL_ORDER_INVALID, "disabled", "the node is disabled"),
            ActionError::ReadOnly => Error::new(MIMI_ERROR_CALL_ORDER_INVALID, "read-only", "the field is read-only"),
            ActionError::NotShown => not_shown(),
            other => Error::new(
                MIMI_ERROR_FEATURE_UNSUPPORTED,
                "unsupported",
                format!("the node doesn't take that action: {other:?}"),
            ),
        })
    })
}

/// Asks a window to close as its close button does: the app hears
/// `MIMI_TYPE_EVENT_DATA_WINDOW_CLOSE_REQUESTED`, and decides.
///
/// @errors node FUNCTION_UNSUPPORTED
/// @param window kinds=MIMI_NODE_KIND_WINDOW
#[unsafe(no_mangle)]
pub extern "C" fn mimiRequestWindowCloseROP(window: MimiNode) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiRequestWindowCloseROP", &[("window", window.0)], || {
        let (ui, id) = self::window(window)?;
        ui.core().request_close(id);
        Ok(())
    })
}

pub const MIMI_TYPE_NODE_QUERY_ROP: MimiStructureType = 1000011001;
pub const MIMI_TYPE_A11Y_STATE_ROP: MimiStructureType = 1000011002;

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

/// What `mimiQueryNodesROP` looks for.
#[repr(C)]
pub struct MimiNodeQueryROP {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub kind: MimiNodeQueryKindROP,
    /// For `MIMI_NODE_QUERY_KIND_ROLE_ROP`; else ignored.
    pub role: MimiA11yRole,
    /// The text, name or test id; NULL for a role's any name.
    ///
    /// @optional
    pub text: *const c_char,
}

mitsuami_ffi::mimi_structure!(MimiNodeQueryROP = MIMI_TYPE_NODE_QUERY_ROP);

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

/// What assistive technology reads of a node, but its text
/// (`mimiGetA11yTextROP`).
///
/// @returnedonly
#[repr(C)]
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

/// Text as people see it: without the invisible marks Fluent isolates a
/// message's values in (U+2066 to U+2069), as the Rust test kit compares.
fn visible(text: &str) -> String {
    text.chars().filter(|c| !('\u{2066}'..='\u{2069}').contains(c)).collect()
}

fn same_text(name: Option<&String>, text: &str) -> bool {
    name.is_some_and(|name| name == text || visible(name) == visible(text))
}

/// A node's entry in the tree assistive technology reads of its window,
/// up to date; `None` when it isn't in it.
fn a11y_node(ui: &mitsuami::core::Ui, id: NodeId) -> Option<A11yNode> {
    ui.core().commit();
    let tree = ui.core().a11y_tree(ui.window_of(id)?)?;
    let mut stack = vec![tree];
    while let Some(at) = stack.pop() {
        if at.id == id {
            return Some(at);
        }
        stack.extend(at.children);
    }
    None
}

/// The nodes in `window` that `query` finds, in reading order, by the
/// two-call idiom: as the Rust test kit's `get_by_role`, `get_by_text`,
/// `get_by_label` and `get_by_test_id` find them.
///
/// # Safety
/// `query` points to a `MimiNodeQueryROP`; `nodeCountOutput` is valid for a
/// write; `nodes` holds `nodeCapacityInput` handles.
///
/// @errors node FUNCTION_UNSUPPORTED SIZE_INSUFFICIENT
/// @param window kinds=MIMI_NODE_KIND_WINDOW
/// @param nodes optional len=nodeCapacityInput
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiQueryNodesROP(
    window: MimiNode,
    query: *const MimiNodeQueryROP,
    nodeCapacityInput: u32,
    nodeCountOutput: *mut u32,
    nodes: *mut MimiNode,
) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiQueryNodesROP", &[("window", window.0)], || {
        let (query, _) = unsafe { extend::input(query, "query", &[])? };
        let (ui, id) = self::window(window)?;
        let text = (!query.text.is_null()).then(|| unsafe { extend::text(query.text, "query.text") }).transpose()?;
        let needs_text =
            || text.clone().ok_or_else(|| Error::of("query.text", "null", "query.text is NULL: this kind needs one"));
        let matches: Box<dyn Fn(&A11yNode) -> bool> = match query.kind {
            MIMI_NODE_QUERY_KIND_ROLE_ROP => {
                let role = extend::a11y_role(query.role, "query.role")?
                    .ok_or_else(|| Error::of("query.role", "enum", "query.role is MIMI_A11Y_ROLE_DEFAULT"))?;
                Box::new(move |n| n.role == role && text.as_ref().is_none_or(|t| same_text(n.name.as_ref(), t)))
            }
            MIMI_NODE_QUERY_KIND_TEXT_ROP => {
                let text = needs_text()?;
                Box::new(move |n| {
                    matches!(n.role, Role::StaticText | Role::Heading | Role::Button | Role::Checkbox | Role::Switch)
                        && same_text(n.name.as_ref(), &text)
                })
            }
            MIMI_NODE_QUERY_KIND_LABEL_ROP => {
                let text = needs_text()?;
                Box::new(move |n| n.role != Role::StaticText && same_text(n.name.as_ref(), &text))
            }
            MIMI_NODE_QUERY_KIND_TEST_ID_ROP => {
                let text = needs_text()?;
                Box::new(move |n| n.test_id.as_ref() == Some(&text))
            }
            other => {
                return Err(Error::of(
                    "query.kind",
                    "enum",
                    format!("query.kind is {other}, which isn't a MimiNodeQueryKindROP"),
                ));
            }
        };
        ui.core().commit();
        let mut found = Vec::new();
        if let Some(tree) = ui.core().a11y_tree(id) {
            let mut stack = vec![&tree];
            while let Some(at) = stack.pop() {
                if matches(at) {
                    found.push(MimiNode::from(at.id));
                }
                stack.extend(at.children.iter().rev());
            }
        }
        unsafe { extend::write_array(&found, nodeCapacityInput, nodeCountOutput, nodes) }
    })
}

/// What assistive technology reads of a node, its text aside: its role,
/// whether it's shown, enabled, focused, checked, selected, open, and
/// where. A node it doesn't read (hidden, or on a page not shown) has
/// only its focus.
///
/// # Safety
/// `state` points to a `MimiA11yStateROP`, its `type` set.
///
/// @errors node FUNCTION_UNSUPPORTED
/// @param node kinds=all
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetA11yStateROP(node: MimiNode, state: *mut MimiA11yStateROP) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiGetA11yStateROP", &[("node", node.0)], || {
        let out = unsafe { crate::out_struct(state, "state", MIMI_TYPE_A11Y_STATE_ROP)? };
        let (ui, id) = extend::node(node)?;
        let found = a11y_node(&ui, id);
        let focused = ui.core().native_state(id).is_some_and(|s| s.focused);
        let mut flags = if focused { MIMI_A11Y_STATE_FOCUSED_BIT_ROP } else { 0 };
        let (role, level, frame) = match &found {
            Some(n) => {
                let tri = |value: Option<bool>, has, on| match value {
                    Some(true) => has | on,
                    Some(false) => has,
                    None => 0,
                };
                flags |= MIMI_A11Y_STATE_SHOWN_BIT_ROP
                    | tri(n.checked, MIMI_A11Y_STATE_CHECKABLE_BIT_ROP, MIMI_A11Y_STATE_CHECKED_BIT_ROP)
                    | tri(n.selected, MIMI_A11Y_STATE_SELECTABLE_BIT_ROP, MIMI_A11Y_STATE_SELECTED_BIT_ROP)
                    | tri(n.expanded, MIMI_A11Y_STATE_EXPANDABLE_BIT_ROP, MIMI_A11Y_STATE_EXPANDED_BIT_ROP);
                for (on, bit) in [
                    (n.enabled, MIMI_A11Y_STATE_ENABLED_BIT_ROP),
                    (n.mixed, MIMI_A11Y_STATE_MIXED_BIT_ROP),
                    (n.read_only, MIMI_A11Y_STATE_READ_ONLY_BIT_ROP),
                    (n.password, MIMI_A11Y_STATE_PASSWORD_BIT_ROP),
                    (n.invalid, MIMI_A11Y_STATE_INVALID_BIT_ROP),
                    (n.busy, MIMI_A11Y_STATE_BUSY_BIT_ROP),
                ] {
                    if on {
                        flags |= bit;
                    }
                }
                (extend::a11y_role_of(n.role), n.level.unwrap_or(0) as u32, n.frame.into())
            }
            None => (MIMI_A11Y_ROLE_NONE, 0, MimiRect2Df::default()),
        };
        (out.flags, out.role, out.level, out.frame) = (flags, role, level, frame);
        Ok(())
    })
}

/// One of a node's texts, as assistive technology reads it, by the
/// two-call idiom: empty when it has none, or isn't shown.
///
/// # Safety
/// `textCountOutput` is valid for a write; `text` holds
/// `textCapacityInput` bytes.
///
/// @errors node FUNCTION_UNSUPPORTED SIZE_INSUFFICIENT
/// @param node kinds=all
/// @param text optional len=textCapacityInput
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetA11yTextROP(
    node: MimiNode,
    which: MimiA11yTextROP,
    textCapacityInput: u32,
    textCountOutput: *mut u32,
    text: *mut c_char,
) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiGetA11yTextROP", &[("node", node.0)], || {
        let (ui, id) = extend::node(node)?;
        let found = a11y_node(&ui, id);
        let value = match which {
            MIMI_A11Y_TEXT_NAME_ROP => found.and_then(|n| n.name),
            MIMI_A11Y_TEXT_DESCRIPTION_ROP => found.and_then(|n| n.description),
            MIMI_A11Y_TEXT_VALUE_ROP => found.and_then(|n| n.value),
            other => {
                return Err(Error::of("which", "enum", format!("which is {other}, which isn't a MimiA11yTextROP")));
            }
        };
        unsafe { extend::write_string(&value.unwrap_or_default(), textCapacityInput, textCountOutput, text) }
    })
}

/// Sends input to a node through the platform, as the user gives it.
fn synthesize(node: MimiNode, input: SyntheticInput) -> extend::Result<()> {
    let (ui, id) = extend::node(node)?;
    ui.core().commit();
    ui.core().synthesize(id, &input).map_err(|e| match e {
        ActionError::UnknownNode => Error::new(MIMI_ERROR_HANDLE_INVALID, "node", "the platform has no such node"),
        ActionError::Disabled => Error::new(MIMI_ERROR_CALL_ORDER_INVALID, "disabled", "the node is disabled"),
        ActionError::NotShown => not_shown(),
        other => Error::new(
            MIMI_ERROR_FEATURE_UNSUPPORTED,
            "unsupported",
            format!("the node doesn't take that input: {other:?}"),
        ),
    })
}

/// A node not shown: a state of the node's, as a disabled one's is, not a
/// missing feature.
fn not_shown() -> Error {
    Error::new(
        MIMI_ERROR_CALL_ORDER_INVALID,
        "not-shown",
        "the node isn't shown: it's hidden (its style, a tab's page not chosen) or folded away (a sidebar in a narrow window)",
    )
}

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
/// # Safety
/// `key` points to a `MimiShortcut`.
///
/// @errors node FUNCTION_UNSUPPORTED FEATURE_UNSUPPORTED
/// @param node kinds=all
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiPressKeyROP(node: MimiNode, key: *const MimiShortcut) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiPressKeyROP", &[("node", node.0)], || {
        let key = &unsafe { extend::array(key, 1, "key")? }[0];
        let shortcut = extend::shortcut(key, "key")?;
        let input = match shortcut {
            mitsuami::core::services::Shortcut { key, primary: false, shift: false, alt: false } => {
                SyntheticInput::Key(key)
            }
            shortcut => SyntheticInput::Shortcut(shortcut),
        };
        synthesize(node, input)
    })
}

/// Types `text` into a node a key at a time, as the keyboard does: each
/// character a key pressed, where the caret is. Where a text the app set
/// leaves the caret is the platform's (GTK's at its end, Qt's at its
/// start), as it is for a user: `MIMI_A11Y_ACTION_SET_VALUE_ROP` replaces
/// the whole text instead.
///
/// # Safety
/// `text` is a NUL-terminated string.
///
/// @errors node FUNCTION_UNSUPPORTED FEATURE_UNSUPPORTED
/// @param node kinds=all
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiTypeTextROP(node: MimiNode, text: *const c_char) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiTypeTextROP", &[("node", node.0)], || {
        let text = unsafe { extend::text(text, "text")? };
        text.chars().try_for_each(|c| synthesize(node, SyntheticInput::Key(Key::Char(c))))
    })
}

/// Scrolls a scroll view, list, table or tree as the wheel or trackpad
/// does, by `dx` and `dy` points (positive: towards the content's end).
///
/// @errors node FUNCTION_UNSUPPORTED FEATURE_UNSUPPORTED
/// @param node kinds=all
#[unsafe(no_mangle)]
pub extern "C" fn mimiScrollByROP(node: MimiNode, dx: f32, dy: f32) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiScrollByROP", &[("node", node.0)], || {
        extend::finite("dx and dy", &[f64::from(dx), f64::from(dy)])?;
        synthesize(node, SyntheticInput::Scroll { dx, dy })
    })
}

/// The pointer comes over a node that reports hover, or leaves it,
/// through the platform's own hover handling. A real pointer over a node
/// is over those around it too: send each, outermost first as it comes
/// in, innermost first as it leaves.
///
/// @errors node FUNCTION_UNSUPPORTED FEATURE_UNSUPPORTED
/// @param node kinds=all
#[unsafe(no_mangle)]
pub extern "C" fn mimiSetPointerOverROP(node: MimiNode, over: MimiBool32) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiSetPointerOverROP", &[("node", node.0)], || {
        synthesize(
            node,
            if extend::boolean(over) { SyntheticInput::PointerEnter } else { SyntheticInput::PointerLeave },
        )
    })
}

/// Clicks the primary button at a point in a drawn node, in its own
/// coordinates: where pointer handling is the app's. Other controls take
/// `MIMI_A11Y_ACTION_ACTIVATE_ROP`.
///
/// @errors node FUNCTION_UNSUPPORTED FEATURE_UNSUPPORTED
/// @param node kinds=MIMI_NODE_KIND_DRAWN
#[unsafe(no_mangle)]
pub extern "C" fn mimiClickAtROP(node: MimiNode, x: f32, y: f32) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiClickAtROP", &[("node", node.0)], || {
        extend::finite("x and y", &[f64::from(x), f64::from(y)])?;
        synthesize(node, SyntheticInput::Click(Point::new(x, y)))
    })
}

/// Clicks a box that hears clicks (`MIMI_BOOL_PROPERTY_CLICKABLE`), through
/// the platform's own handling, as a mouse does: it isn't a control
/// assistive technology presses. Those take `MIMI_A11Y_ACTION_ACTIVATE_ROP`,
/// and a drawn node `mimiClickAtROP`. Version 5.
///
/// @errors node FUNCTION_UNSUPPORTED FEATURE_UNSUPPORTED
/// @param node kinds=MIMI_NODE_KIND_CONTAINER,MIMI_NODE_KIND_GROUP
#[unsafe(no_mangle)]
pub extern "C" fn mimiClickROP(node: MimiNode) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiClickROP", &[("node", node.0)], || {
        synthesize(node, SyntheticInput::SingleClick)
    })
}

/// Double-clicks a node that reports double clicks, through the
/// platform's own handling.
///
/// @errors node FUNCTION_UNSUPPORTED FEATURE_UNSUPPORTED
/// @param node kinds=all
#[unsafe(no_mangle)]
pub extern "C" fn mimiDoubleClickROP(node: MimiNode) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiDoubleClickROP", &[("node", node.0)], || {
        synthesize(node, SyntheticInput::DoubleClick)
    })
}

/// Files dragged from the file manager come over a node that takes them
/// (`mimiSetFileDrop`), leave it, or are dropped on it, through the
/// platform's own drag handling. `paths` (`pathCount` of them) are ignored
/// as they leave.
///
/// # Safety
/// `paths` holds `pathCount` NUL-terminated paths.
///
/// @errors node FUNCTION_UNSUPPORTED FEATURE_UNSUPPORTED
/// @param node kinds=all
/// @param paths optional len=pathCount path
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiDragFilesROP(
    node: MimiNode,
    drag: MimiFileDragROP,
    pathCount: u32,
    paths: *const *const c_char,
) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiDragFilesROP", &[("node", node.0)], || {
        let files = || -> extend::Result<Vec<std::path::PathBuf>> {
            unsafe { extend::array(paths, pathCount, "paths")? }
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let what = format!("paths[{i}]");
                    if p.is_null() {
                        return Err(Error::of(&what, "null", format!("{what} is NULL")));
                    }
                    unsafe { extend::path(*p, &what) }
                })
                .collect()
        };
        let input = match drag {
            MIMI_FILE_DRAG_ENTER_ROP => SyntheticInput::DragFiles(files()?),
            MIMI_FILE_DRAG_LEAVE_ROP => SyntheticInput::DragLeave,
            MIMI_FILE_DRAG_DROP_ROP => SyntheticInput::DropFiles(files()?),
            other => {
                return Err(Error::of("drag", "enum", format!("drag is {other}, which isn't a MimiFileDragROP")));
            }
        };
        synthesize(node, input)
    })
}

/// Drags rows of a list or tree that moves them (`MimiRowMoveFlags`;
/// tables don't move rows) within it and drops them onto a row, before one,
/// or at the end (`targetRow` ignored), through its own drop handling: the
/// app hears `MIMI_TYPE_EVENT_DATA_ROWS_MOVED` where the platform takes
/// the drop. Nothing starts a real drag.
///
/// # Safety
/// `rows` holds `rowCount` keys.
///
/// @errors node FUNCTION_UNSUPPORTED FEATURE_UNSUPPORTED
/// @param node kinds=MIMI_NODE_KIND_LIST,MIMI_NODE_KIND_TREE
/// @param rows len=rowCount
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiMoveRowsROP(
    node: MimiNode,
    rowCount: u32,
    rows: *const MimiRowKey,
    drop: MimiRowDrop,
    targetRow: MimiRowKey,
) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiMoveRowsROP", &[("node", node.0)], || {
        let keys = unsafe { extend::array(rows, rowCount, "rows")? };
        if keys.is_empty() {
            return Err(Error::of("rowCount", "empty", "rowCount is 0: drag at least one row"));
        }
        let rows = keys
            .iter()
            .enumerate()
            .map(|(i, k)| extend::row_key(node, *k, &format!("rows[{i}]")))
            .collect::<extend::Result<Vec<_>>>()?;
        let to = match drop {
            MIMI_ROW_DROP_ONTO_ROW => RowDrop::On(extend::row_key(node, targetRow, "targetRow")?),
            MIMI_ROW_DROP_BEFORE_ROW => RowDrop::Before(extend::row_key(node, targetRow, "targetRow")?),
            MIMI_ROW_DROP_AT_END => RowDrop::End,
            other => {
                return Err(Error::of("drop", "enum", format!("drop is {other}, which isn't a MimiRowDrop")));
            }
        };
        synthesize(node, SyntheticInput::MoveRows { rows, to })
    })
}

/// Every open window, oldest first, by the two-call idiom: the app's own,
/// and those it opened itself (a dialog, an About window). The Rust test
/// kit's `window_titled` finds one among them by its title
/// (`mimiGetA11yTextROP`'s name).
///
/// # Safety
/// `windowCountOutput` is valid for a write; `windows` holds
/// `windowCapacityInput` handles.
///
/// @errors HANDLE_INVALID WRONG_THREAD CALL_ORDER_INVALID FUNCTION_UNSUPPORTED SIZE_INSUFFICIENT
/// @param windows optional len=windowCapacityInput
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiEnumerateWindowsROP(
    instance: MimiInstance,
    windowCapacityInput: u32,
    windowCountOutput: *mut u32,
    windows: *mut MimiNode,
) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiEnumerateWindowsROP", &[("instance", instance.0)], || {
        let ui = extend::instance_ui(instance)?;
        let found: Vec<MimiNode> = ui.core().windows().into_iter().map(|w| MimiNode(w.raw())).collect();
        unsafe { extend::write_array(&found, windowCapacityInput, windowCountOutput, windows) }
    })
}

pub const MIMI_TYPE_SCRIPTED_REQUEST_INFO_ROP: MimiStructureType = 1000011003;
pub const MIMI_TYPE_SCRIPTED_NOTIFICATION_ROP: MimiStructureType = 1000011004;
pub const MIMI_TYPE_SCRIPTED_MENU_ITEM_ROP: MimiStructureType = 1000011005;
pub const MIMI_TYPE_SCRIPTED_TRAY_ROP: MimiStructureType = 1000011006;

/// A request the app made of the scripted services that the test took
/// (`mimiTakeScriptedRequestROP`), until it answers it: 0 is none.
pub type MimiScriptedRequestROP = u64;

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

pub type MimiScriptedRequestFlagsROP = MimiFlags64;
/// An open dialog that takes several items.
pub const MIMI_SCRIPTED_REQUEST_MULTIPLE_BIT_ROP: MimiScriptedRequestFlagsROP = 0x1;
/// An open dialog that chooses folders, not files.
pub const MIMI_SCRIPTED_REQUEST_DIRECTORIES_BIT_ROP: MimiScriptedRequestFlagsROP = 0x2;

/// What a scripted request asks, as the app asked it. Its texts and arrays
/// live until the request is answered or the instance ends.
///
/// @returnedonly
#[repr(C)]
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
    ///
    /// @len buttonCount
    pub buttons: *const *const c_char,
    /// An alert's destructive button's index; -1: none.
    pub destructiveButton: i32,
    pub filterCount: u32,
    /// A dialog's filters.
    ///
    /// @len filterCount
    pub filters: *const MimiFileFilter,
    /// A save dialog's suggested name; NULL: none.
    pub defaultName: *const c_char,
    /// The folder a dialog opens in; NULL: the platform's choice.
    ///
    /// @path
    pub startFolder: *const c_char,
    pub pathCount: u32,
    /// A trash's items, or the one path a launch opens.
    ///
    /// @len pathCount
    /// @path
    pub paths: *const *const c_char,
    /// The URL a launch opens; NULL: it opens a path.
    pub url: *const c_char,
}

pub type MimiScriptedMenuItemFlagsROP = MimiFlags64;
pub const MIMI_SCRIPTED_MENU_ITEM_ENABLED_BIT_ROP: MimiScriptedMenuItemFlagsROP = 0x1;
/// It shows a check mark, alone or as one of a group of radio items:
/// `CHECKED` says if it's checked.
pub const MIMI_SCRIPTED_MENU_ITEM_CHECKABLE_BIT_ROP: MimiScriptedMenuItemFlagsROP = 0x2;
pub const MIMI_SCRIPTED_MENU_ITEM_CHECKED_BIT_ROP: MimiScriptedMenuItemFlagsROP = 0x4;
/// One of a group of radio items.
pub const MIMI_SCRIPTED_MENU_ITEM_RADIO_BIT_ROP: MimiScriptedMenuItemFlagsROP = 0x8;

/// A menu bar's or the tray's item, as the scripted services hold it. Its
/// title lives until the next `mimiGetScriptedMenuItemROP`.
///
/// @returnedonly
#[repr(C)]
pub struct MimiScriptedMenuItemROP {
    pub r#type: MimiStructureType,
    pub next: *mut c_void,
    pub flags: MimiScriptedMenuItemFlagsROP,
    pub title: *const c_char,
}

/// A notification showing. Its texts live until the next
/// `mimiEnumerateScriptedNotificationsROP`.
///
/// @returnedonly
#[repr(C)]
pub struct MimiScriptedNotificationROP {
    pub r#type: MimiStructureType,
    pub next: *mut c_void,
    /// What names it: the app's, or the one the core gave it.
    pub id: *const c_char,
    pub title: *const c_char,
    /// NULL: none.
    pub body: *const c_char,
}

pub type MimiScriptedTrayFlagsROP = MimiFlags64;
/// The app shows a tray icon.
pub const MIMI_SCRIPTED_TRAY_SHOWN_BIT_ROP: MimiScriptedTrayFlagsROP = 0x1;

/// The tray icon the app shows, as the scripted services hold it. Its texts
/// live until the next `mimiGetScriptedTrayROP`; NULL with none.
///
/// @returnedonly
#[repr(C)]
pub struct MimiScriptedTrayROP {
    pub r#type: MimiStructureType,
    pub next: *mut c_void,
    pub flags: MimiScriptedTrayFlagsROP,
    pub title: *const c_char,
    /// Empty: none.
    pub tooltip: *const c_char,
}

/// A request taken, waiting for the test's answer, and what its info
/// points to.
enum Taken {
    Alert(PendingAlert),
    Open(PendingOpen),
    Save(PendingSave),
    Trash(PendingTrash),
    Launch(PendingLaunch),
}

/// What a request's info points to, kept until it's answered.
#[derive(Default)]
struct InfoMemory {
    strings: Vec<CString>,
    buttons: Vec<*const c_char>,
    filters: Vec<MimiFileFilter>,
    extensions: Vec<Vec<*const c_char>>,
    paths: Vec<*const c_char>,
}

/// The scripted services of the instance that asked for them.
struct Scripted {
    instance: u64,
    handle: FakeServicesHandle,
    next: u64,
    taken: BTreeMap<u64, (Taken, InfoMemory)>,
    /// What the last calls that give texts point to.
    notifications: Vec<[Option<CString>; 3]>,
    item: Option<CString>,
    tray: Option<[CString; 2]>,
}

thread_local! {
    static SCRIPTED: RefCell<Option<Scripted>> = const { RefCell::new(None) };
}

/// Runs `f` on `instance`'s scripted services: an error if it didn't ask
/// for them.
fn scripted<R>(instance: MimiInstance, f: impl FnOnce(&mut Scripted) -> extend::Result<R>) -> extend::Result<R> {
    extend::instance_ui(instance)?;
    SCRIPTED.with(|s| match s.borrow_mut().as_mut().filter(|s| s.instance == instance.0) {
        Some(scripted) => f(scripted),
        None => Err(Error::new(
            MIMI_ERROR_CALL_ORDER_INVALID,
            "not-scripted",
            "the instance's services are the platform's: call mimiUseScriptedServicesROP before it's ready",
        )),
    })
}

/// Gives the instance the Rust test kit's scripted platform services from
/// its start: no real dialog, clipboard, notification, trash, launch, app
/// menu or tray. What the app asks of them waits for the test's answer
/// (`mimiTakeScriptedRequestROP`), as every Rust test's do. Call it before
/// `INSTANCE_READY` (before `mimiRunInstance`, or an embedded instance's
/// first turn): the app's first calls already reach them.
///
/// @errors HANDLE_INVALID WRONG_THREAD CALL_ORDER_INVALID FUNCTION_UNSUPPORTED
#[unsafe(no_mangle)]
pub extern "C" fn mimiUseScriptedServicesROP(instance: MimiInstance) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiUseScriptedServicesROP", &[("instance", instance.0)], || {
        extend::when_attached(instance, "mimiUseScriptedServicesROP", move |ui| {
            let (services, handle) = FakeServices::new();
            ui.core().set_services(Box::new(services));
            let scripted = Scripted {
                instance: instance.0,
                handle,
                next: 1,
                taken: BTreeMap::new(),
                notifications: Vec::new(),
                item: None,
                tray: None,
            };
            SCRIPTED.with(|s| *s.borrow_mut() = Some(scripted));
            // What waits is let go of with the run, cancelled.
            ui.core().on_ending(|| drop(SCRIPTED.with(|s| s.borrow_mut().take())));
        })
    })
}

/// How many requests wait to be taken, of any kind.
///
/// # Safety
/// `count` is valid for a write.
///
/// @errors HANDLE_INVALID WRONG_THREAD CALL_ORDER_INVALID FUNCTION_UNSUPPORTED
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetScriptedRequestCountROP(instance: MimiInstance, count: *mut u32) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiGetScriptedRequestCountROP", &[("instance", instance.0)], || {
        let count = unsafe { extend::out_ref(count, "count")? };
        *count = scripted(instance, |s| Ok(s.handle.pending_requests() as u32))?;
        Ok(())
    })
}

/// Takes the oldest request of `kind` still waiting: `*request` is it, or 0
/// when none is. It waits for the test's answer (`mimiAnswerAlertROP` and
/// the others); one never answered is cancelled as the instance ends.
///
/// # Safety
/// `request` is valid for a write.
///
/// @errors HANDLE_INVALID WRONG_THREAD CALL_ORDER_INVALID FUNCTION_UNSUPPORTED
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiTakeScriptedRequestROP(
    instance: MimiInstance,
    kind: MimiScriptedRequestKindROP,
    request: *mut MimiScriptedRequestROP,
) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiTakeScriptedRequestROP", &[("instance", instance.0)], || {
        let request = unsafe { extend::out_ref(request, "request")? };
        *request = scripted(instance, |s| {
            let taken = match kind {
                MIMI_SCRIPTED_REQUEST_KIND_ALERT_ROP => s.handle.take_alert().map(Taken::Alert),
                MIMI_SCRIPTED_REQUEST_KIND_OPEN_FILE_ROP => s.handle.take_open_file().map(Taken::Open),
                MIMI_SCRIPTED_REQUEST_KIND_SAVE_FILE_ROP => s.handle.take_save_file().map(Taken::Save),
                MIMI_SCRIPTED_REQUEST_KIND_TRASH_ROP => s.handle.take_trash().map(Taken::Trash),
                MIMI_SCRIPTED_REQUEST_KIND_LAUNCH_ROP => s.handle.take_launch().map(Taken::Launch),
                other => {
                    return Err(Error::of(
                        "kind",
                        "enum",
                        format!("kind is {other}, which isn't a MimiScriptedRequestKindROP"),
                    ));
                }
            };
            Ok(taken.map_or(0, |taken| {
                let id = s.next;
                s.next += 1;
                s.taken.insert(id, (taken, InfoMemory::default()));
                id
            }))
        })?;
        Ok(())
    })
}

fn c_text(text: &str) -> CString {
    CString::new(text.replace('\0', "")).unwrap_or_default()
}

/// The request `request` names: an error if it isn't one waiting.
fn taken(s: &mut Scripted, request: MimiScriptedRequestROP) -> extend::Result<&mut (Taken, InfoMemory)> {
    s.taken.get_mut(&request).ok_or_else(|| {
        Error::new(MIMI_ERROR_HANDLE_INVALID, "request", format!("request {request} isn't one taken and unanswered"))
    })
}

/// What a request the test took asks, as the app asked it.
///
/// # Safety
/// `info` points to a `MimiScriptedRequestInfoROP`, valid for a write.
///
/// @errors HANDLE_INVALID WRONG_THREAD CALL_ORDER_INVALID FUNCTION_UNSUPPORTED
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetScriptedRequestInfoROP(
    instance: MimiInstance,
    request: MimiScriptedRequestROP,
    info: *mut MimiScriptedRequestInfoROP,
) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiGetScriptedRequestInfoROP", &[("instance", instance.0)], || {
        let info = unsafe { crate::out_struct(info, "info", MIMI_TYPE_SCRIPTED_REQUEST_INFO_ROP)? };
        scripted(instance, |s| {
            let (taken, memory) = taken(s, request)?;
            *memory = InfoMemory::default();
            let mut keep = |text: CString| {
                let ptr = text.as_ptr();
                memory.strings.push(text);
                ptr
            };
            let mut out = MimiScriptedRequestInfoROP {
                r#type: MIMI_TYPE_SCRIPTED_REQUEST_INFO_ROP,
                next: info.next,
                kind: 0,
                flags: 0,
                window: MimiNode::NULL,
                title: std::ptr::null(),
                message: std::ptr::null(),
                style: MIMI_ALERT_STYLE_INFO,
                buttonCount: 0,
                buttons: std::ptr::null(),
                destructiveButton: -1,
                filterCount: 0,
                filters: std::ptr::null(),
                defaultName: std::ptr::null(),
                startFolder: std::ptr::null(),
                pathCount: 0,
                paths: std::ptr::null(),
                url: std::ptr::null(),
            };
            let (window, filters) = match taken {
                Taken::Alert(alert) => {
                    let a = &alert.request;
                    out.kind = MIMI_SCRIPTED_REQUEST_KIND_ALERT_ROP;
                    out.title = keep(c_text(&a.title));
                    out.message = a.message.as_deref().map_or(std::ptr::null(), |m| keep(c_text(m)));
                    out.style = match a.style {
                        AlertStyle::Info => MIMI_ALERT_STYLE_INFO,
                        AlertStyle::Warning => MIMI_ALERT_STYLE_WARNING,
                        AlertStyle::Critical => MIMI_ALERT_STYLE_CRITICAL,
                    };
                    let buttons: Vec<*const c_char> = a.effective_buttons().iter().map(|b| keep(c_text(b))).collect();
                    out.destructiveButton = a.destructive.map_or(-1, |d| d as i32);
                    memory.buttons = buttons;
                    (alert.parent, Vec::new())
                }
                Taken::Open(open) => {
                    let o = &open.request;
                    out.kind = MIMI_SCRIPTED_REQUEST_KIND_OPEN_FILE_ROP;
                    out.flags = if o.multiple { MIMI_SCRIPTED_REQUEST_MULTIPLE_BIT_ROP } else { 0 }
                        | if o.directories { MIMI_SCRIPTED_REQUEST_DIRECTORIES_BIT_ROP } else { 0 };
                    out.title = o.title.as_deref().map_or(std::ptr::null(), |t| keep(c_text(t)));
                    out.startFolder = o.start_folder.as_deref().map_or(std::ptr::null(), |f| keep(extend::c_path(f)));
                    (open.parent, o.filters.clone())
                }
                Taken::Save(save) => {
                    let o = &save.request;
                    out.kind = MIMI_SCRIPTED_REQUEST_KIND_SAVE_FILE_ROP;
                    out.title = o.title.as_deref().map_or(std::ptr::null(), |t| keep(c_text(t)));
                    out.defaultName = o.default_name.as_deref().map_or(std::ptr::null(), |n| keep(c_text(n)));
                    out.startFolder = o.start_folder.as_deref().map_or(std::ptr::null(), |f| keep(extend::c_path(f)));
                    (save.parent, o.filters.clone())
                }
                Taken::Trash(trash) => {
                    out.kind = MIMI_SCRIPTED_REQUEST_KIND_TRASH_ROP;
                    let paths: Vec<*const c_char> = trash.request.iter().map(|p| keep(extend::c_path(p))).collect();
                    memory.paths = paths;
                    (trash.parent, Vec::new())
                }
                Taken::Launch(launch) => {
                    out.kind = MIMI_SCRIPTED_REQUEST_KIND_LAUNCH_ROP;
                    match &launch.request {
                        Launch::Path(path) => {
                            let path = keep(extend::c_path(path));
                            memory.paths = vec![path];
                        }
                        Launch::Url(url) => out.url = keep(c_text(url)),
                    }
                    (launch.parent, Vec::new())
                }
            };
            out.window = window.map_or(MimiNode::NULL, |w| MimiNode(w.raw()));
            for filter in &filters {
                let name = keep(c_text(&filter.name));
                let extensions: Vec<*const c_char> = filter.extensions.iter().map(|e| keep(c_text(e))).collect();
                memory.filters.push(MimiFileFilter {
                    r#type: MIMI_TYPE_FILE_FILTER,
                    next: std::ptr::null(),
                    name,
                    extensionCount: extensions.len() as u32,
                    extensions: extensions.as_ptr(),
                });
                memory.extensions.push(extensions);
            }
            out.buttonCount = memory.buttons.len() as u32;
            out.buttons = if memory.buttons.is_empty() { std::ptr::null() } else { memory.buttons.as_ptr() };
            out.filterCount = memory.filters.len() as u32;
            out.filters = if memory.filters.is_empty() { std::ptr::null() } else { memory.filters.as_ptr() };
            out.pathCount = memory.paths.len() as u32;
            out.paths = if memory.paths.is_empty() { std::ptr::null() } else { memory.paths.as_ptr() };
            *info = out;
            Ok(())
        })
    })
}

/// Takes the request out to answer it, if it's of the kind `pick` takes.
fn answer(
    instance: MimiInstance,
    request: MimiScriptedRequestROP,
    what: &str,
    pick: impl FnOnce(Taken) -> std::result::Result<Box<dyn FnOnce()>, (Box<Taken>, String)>,
) -> extend::Result<()> {
    let respond = scripted(instance, |s| {
        taken(s, request)?;
        let (taken, memory) = s.taken.remove(&request).expect("checked");
        match pick(taken) {
            Ok(respond) => Ok(respond),
            Err((taken, why)) => {
                s.taken.insert(request, (*taken, memory));
                Err(Error::new(MIMI_ERROR_VALIDATION_FAILURE, "kind", format!("{what}: {why}")))
            }
        }
    })?;
    // Outside the borrow: the app's answer may ask the services again.
    respond();
    Ok(())
}

/// Answers an alert as the user would: `button` is the index of the one
/// chosen, among those `mimiGetScriptedRequestInfoROP` gives.
///
/// @errors HANDLE_INVALID WRONG_THREAD CALL_ORDER_INVALID FUNCTION_UNSUPPORTED VALIDATION_FAILURE
#[unsafe(no_mangle)]
pub extern "C" fn mimiAnswerAlertROP(
    instance: MimiInstance,
    request: MimiScriptedRequestROP,
    button: u32,
) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiAnswerAlertROP", &[("instance", instance.0)], || {
        answer(instance, request, "mimiAnswerAlertROP", |taken| match taken {
            Taken::Alert(alert) if (button as usize) < alert.request.effective_buttons().len() => {
                Ok(Box::new(move || alert.respond(button as usize)))
            }
            Taken::Alert(alert) => {
                let count = alert.request.effective_buttons().len();
                Err((Box::new(Taken::Alert(alert)), format!("button is {button}, but the alert has {count}")))
            }
            other => Err((Box::new(other), "the request isn't an alert".to_owned())),
        })
    })
}

/// Answers an open dialog as the user would: with the `pathCount` items
/// chosen, or cancelled with none. More than one only where it takes
/// several.
///
/// # Safety
/// `paths` holds `pathCount` NUL-terminated paths, in the platform's own
/// encoding.
///
/// @errors HANDLE_INVALID WRONG_THREAD CALL_ORDER_INVALID FUNCTION_UNSUPPORTED VALIDATION_FAILURE
/// @param paths len=pathCount path
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiAnswerOpenFileROP(
    instance: MimiInstance,
    request: MimiScriptedRequestROP,
    pathCount: u32,
    paths: *const *const c_char,
) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiAnswerOpenFileROP", &[("instance", instance.0)], || {
        let given = unsafe { extend::array(paths, pathCount, "paths")? };
        let chosen = given
            .iter()
            .enumerate()
            .map(|(i, p)| unsafe { extend::path(*p, &format!("paths[{i}]")) })
            .collect::<extend::Result<Vec<_>>>()?;
        answer(instance, request, "mimiAnswerOpenFileROP", |taken| match taken {
            Taken::Open(open) if chosen.len() > 1 && !open.request.multiple => {
                Err((Box::new(Taken::Open(open)), format!("{} paths, but the dialog takes one", chosen.len())))
            }
            Taken::Open(open) => {
                let answer = (!chosen.is_empty()).then_some(chosen);
                Ok(Box::new(move || open.respond(answer)))
            }
            other => Err((Box::new(other), "the request isn't an open dialog".to_owned())),
        })
    })
}

/// Answers a save dialog as the user would: with the path chosen, or
/// cancelled with NULL.
///
/// # Safety
/// `path` is NULL or a NUL-terminated path, in the platform's own encoding.
///
/// @errors HANDLE_INVALID WRONG_THREAD CALL_ORDER_INVALID FUNCTION_UNSUPPORTED VALIDATION_FAILURE
/// @param path optional path
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiAnswerSaveFileROP(
    instance: MimiInstance,
    request: MimiScriptedRequestROP,
    path: *const c_char,
) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiAnswerSaveFileROP", &[("instance", instance.0)], || {
        let chosen = (!path.is_null()).then(|| unsafe { extend::path(path, "path") }).transpose()?;
        answer(instance, request, "mimiAnswerSaveFileROP", |taken| match taken {
            Taken::Save(save) => Ok(Box::new(move || save.respond(chosen))),
            other => Err((Box::new(other), "the request isn't a save dialog".to_owned())),
        })
    })
}

/// What a request's outcome is as a service's answer.
fn outcome(outcome: MimiRequestOutcome, message: *const c_char) -> extend::Result<Result<(), ServiceError>> {
    match outcome {
        MIMI_REQUEST_OUTCOME_COMPLETED => Ok(Ok(())),
        MIMI_REQUEST_OUTCOME_CANCELLED => Ok(Err(ServiceError::Cancelled)),
        MIMI_REQUEST_OUTCOME_UNAVAILABLE => Ok(Err(ServiceError::Unavailable)),
        MIMI_REQUEST_OUTCOME_FAILED => {
            let why = if message.is_null() { String::new() } else { unsafe { extend::text(message, "message")? } };
            Ok(Err(ServiceError::Failed(why)))
        }
        other => Err(Error::of("outcome", "enum", format!("outcome is {other}, which isn't a MimiRequestOutcome"))),
    }
}

/// Answers a trash or a launch as the platform would: done
/// (`MIMI_REQUEST_OUTCOME_COMPLETED`), the user said no, unavailable, or
/// failed with `message` saying why.
///
/// # Safety
/// `message` is NULL or a NUL-terminated string.
///
/// @errors HANDLE_INVALID WRONG_THREAD CALL_ORDER_INVALID FUNCTION_UNSUPPORTED VALIDATION_FAILURE
/// @param message optional
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiAnswerScriptedRequestROP(
    instance: MimiInstance,
    request: MimiScriptedRequestROP,
    outcome: MimiRequestOutcome,
    message: *const c_char,
) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiAnswerScriptedRequestROP", &[("instance", instance.0)], || {
        let result = self::outcome(outcome, message)?;
        answer(instance, request, "mimiAnswerScriptedRequestROP", |taken| match taken {
            Taken::Trash(trash) => Ok(Box::new(move || trash.respond(result))),
            Taken::Launch(launch) => Ok(Box::new(move || launch.respond(result))),
            other => {
                Err((Box::new(other), "the request isn't a trash or a launch: answer it with its own call".to_owned()))
            }
        })
    })
}

/// The scripted clipboard's text, by the two-call idiom: `*hasText` says
/// whether it holds any.
///
/// # Safety
/// `hasText` and `textCountOutput` are valid for a write; `text` holds
/// `textCapacityInput` bytes.
///
/// @errors HANDLE_INVALID WRONG_THREAD CALL_ORDER_INVALID FUNCTION_UNSUPPORTED SIZE_INSUFFICIENT
/// @param text optional len=textCapacityInput
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetScriptedClipboardTextROP(
    instance: MimiInstance,
    hasText: *mut MimiBool32,
    textCapacityInput: u32,
    textCountOutput: *mut u32,
    text: *mut c_char,
) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiGetScriptedClipboardTextROP", &[("instance", instance.0)], || {
        let has = unsafe { extend::out_ref(hasText, "hasText")? };
        let held = scripted(instance, |s| Ok(s.handle.clipboard()))?;
        *has = if held.is_some() { MIMI_TRUE } else { MIMI_FALSE };
        unsafe { extend::write_string(&held.unwrap_or_default(), textCapacityInput, textCountOutput, text) }
    })
}

/// Puts text on the scripted clipboard, as another app copying it would.
///
/// # Safety
/// `text` is a NUL-terminated string.
///
/// @errors HANDLE_INVALID WRONG_THREAD CALL_ORDER_INVALID FUNCTION_UNSUPPORTED
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiSetScriptedClipboardTextROP(instance: MimiInstance, text: *const c_char) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiSetScriptedClipboardTextROP", &[("instance", instance.0)], || {
        let text = unsafe { extend::text(text, "text")? };
        scripted(instance, |s| {
            s.handle.set_clipboard(&text);
            Ok(())
        })
    })
}

/// The notifications showing, oldest first, by the two-call idiom: those
/// withdrawn or clicked are gone, and one replaced by another with its id
/// is where it was, with the new text.
///
/// # Safety
/// `notificationCountOutput` is valid for a write; `notifications` holds
/// `notificationCapacityInput` structures.
///
/// @errors HANDLE_INVALID WRONG_THREAD CALL_ORDER_INVALID FUNCTION_UNSUPPORTED SIZE_INSUFFICIENT
/// @param notifications optional len=notificationCapacityInput
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiEnumerateScriptedNotificationsROP(
    instance: MimiInstance,
    notificationCapacityInput: u32,
    notificationCountOutput: *mut u32,
    notifications: *mut MimiScriptedNotificationROP,
) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiEnumerateScriptedNotificationsROP", &[("instance", instance.0)], || {
        let count = unsafe { extend::out_ref(notificationCountOutput, "notificationCountOutput")? };
        scripted(instance, |s| {
            s.notifications = s
                .handle
                .notifications()
                .iter()
                .map(|n| [n.id.as_deref().map(c_text), Some(c_text(&n.title)), n.body.as_deref().map(c_text)])
                .collect();
            let showing = s.notifications.len();
            *count = showing as u32;
            if notificationCapacityInput == 0 {
                return Ok(());
            }
            if (notificationCapacityInput as usize) < showing {
                return Err(Error::new(
                    MIMI_ERROR_SIZE_INSUFFICIENT,
                    "capacity",
                    format!("notificationCapacityInput is {notificationCapacityInput}, and {showing} are needed"),
                ));
            }
            if notifications.is_null() {
                return Err(Error::of("notifications", "null", "notifications is NULL with a capacity"));
            }
            let out = unsafe { std::slice::from_raw_parts_mut(notifications, showing) };
            if let Some(i) = out.iter().position(|slot| slot.r#type != MIMI_TYPE_SCRIPTED_NOTIFICATION_ROP) {
                return Err(Error::of(
                    "notifications",
                    "type",
                    format!("notifications[{i}].type isn't MIMI_TYPE_SCRIPTED_NOTIFICATION_ROP"),
                ));
            }
            let ptr = |t: &Option<CString>| t.as_ref().map_or(std::ptr::null(), |t| t.as_ptr());
            for (slot, [id, title, body]) in out.iter_mut().zip(&s.notifications) {
                (slot.id, slot.title, slot.body) = (ptr(id), ptr(title), ptr(body));
            }
            Ok(())
        })
    })
}

/// Clicks the notification with this id, as the user would: it goes from
/// those showing and the app hears it. `FEATURE_UNSUPPORTED` if none shows
/// with it.
///
/// # Safety
/// `id` is a NUL-terminated string.
///
/// @errors HANDLE_INVALID WRONG_THREAD CALL_ORDER_INVALID FUNCTION_UNSUPPORTED
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiClickScriptedNotificationROP(instance: MimiInstance, id: *const c_char) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiClickScriptedNotificationROP", &[("instance", instance.0)], || {
        let id = unsafe { extend::text(id, "id")? };
        let handle = scripted(instance, |s| Ok(s.handle.clone()))?;
        match handle.click_notification(&id) {
            true => Ok(()),
            false => {
                Err(Error::new(MIMI_ERROR_FEATURE_UNSUPPORTED, "notification", format!("no notification {id} shows")))
            }
        }
    })
}

/// What showing a notification answers from now on: shown
/// (`MIMI_REQUEST_OUTCOME_COMPLETED`, at first), the user turned the app's
/// notifications off (`…_CANCELLED`), or there's nothing to show them
/// (`…_UNAVAILABLE`).
///
/// @errors HANDLE_INVALID WRONG_THREAD CALL_ORDER_INVALID FUNCTION_UNSUPPORTED VALIDATION_FAILURE
#[unsafe(no_mangle)]
pub extern "C" fn mimiSetScriptedNotificationOutcomeROP(
    instance: MimiInstance,
    outcome: MimiRequestOutcome,
) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiSetScriptedNotificationOutcomeROP", &[("instance", instance.0)], || {
        let error = match outcome {
            MIMI_REQUEST_OUTCOME_COMPLETED => None,
            MIMI_REQUEST_OUTCOME_CANCELLED => Some(ServiceError::Cancelled),
            MIMI_REQUEST_OUTCOME_UNAVAILABLE => Some(ServiceError::Unavailable),
            other => {
                return Err(Error::of(
                    "outcome",
                    "enum",
                    format!("outcome is {other}: showing a notification completes, is cancelled or is unavailable"),
                ));
            }
        };
        scripted(instance, |s| {
            s.handle.set_notification_error(error);
            Ok(())
        })
    })
}

/// The path to the menu bar's or the tray's item with the app's id `item`,
/// and the item as the scripted services hold it.
fn menu_item(s: &Scripted, target: MimiMenuTarget, item: u32) -> extend::Result<Option<(Vec<String>, MenuItemData)>> {
    if !matches!(target, MIMI_MENU_TARGET_MENU_BAR | MIMI_MENU_TARGET_TRAY) {
        return Err(Error::of(
            "target",
            "enum",
            format!("target is {target}: the scripted services hold the menu bar's and the tray's menus"),
        ));
    }
    let Some(path) = extend::menu_item_path(target, item) else { return Ok(None) };
    let titles: Vec<&str> = path.iter().map(String::as_str).collect();
    let found = match target {
        MIMI_MENU_TARGET_TRAY => s.handle.tray_item(&titles),
        _ => s.handle.menu_item(&titles),
    };
    Ok(found.map(|found| (path, found)))
}

/// Chooses the menu bar's (`MIMI_MENU_TARGET_MENU_BAR`: the app's, or a
/// window's own) or the tray's (`…_TRAY`) item with the app's id `item`,
/// as a click or its shortcut would: the app hears it. Its other menus'
/// items have `MIMI_A11Y_ACTION_CONTEXT_MENU_ITEM_ROP` and the others.
/// `FEATURE_UNSUPPORTED` without such an item; `CALL_ORDER_INVALID` while
/// it's disabled.
///
/// @errors HANDLE_INVALID WRONG_THREAD CALL_ORDER_INVALID FUNCTION_UNSUPPORTED VALIDATION_FAILURE
#[unsafe(no_mangle)]
pub extern "C" fn mimiChooseMenuItemROP(instance: MimiInstance, target: MimiMenuTarget, item: u32) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiChooseMenuItemROP", &[("instance", instance.0)], || {
        let (handle, path) = scripted(instance, |s| match menu_item(s, target, item)? {
            None => Err(Error::new(MIMI_ERROR_FEATURE_UNSUPPORTED, "item", format!("the menu has no item {item}"))),
            Some((_, found)) if !found.enabled => {
                Err(Error::new(MIMI_ERROR_CALL_ORDER_INVALID, "disabled", format!("item {item} is disabled")))
            }
            Some((path, _)) => Ok((s.handle.clone(), path)),
        })?;
        // Outside the borrow: the app hears it, and may change the menus.
        let titles: Vec<&str> = path.iter().map(String::as_str).collect();
        match target {
            MIMI_MENU_TARGET_TRAY => handle.choose_tray_item(&titles),
            _ => handle.choose_menu_item(&titles),
        };
        Ok(())
    })
}

/// The menu bar's or the tray's item with the app's id `item`, as the app
/// set it. `FEATURE_UNSUPPORTED` without such an item.
///
/// # Safety
/// `state` points to a `MimiScriptedMenuItemROP`, valid for a write.
///
/// @errors HANDLE_INVALID WRONG_THREAD CALL_ORDER_INVALID FUNCTION_UNSUPPORTED VALIDATION_FAILURE
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetScriptedMenuItemROP(
    instance: MimiInstance,
    target: MimiMenuTarget,
    item: u32,
    state: *mut MimiScriptedMenuItemROP,
) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiGetScriptedMenuItemROP", &[("instance", instance.0)], || {
        let state = unsafe { crate::out_struct(state, "state", MIMI_TYPE_SCRIPTED_MENU_ITEM_ROP)? };
        scripted(instance, |s| {
            let Some((_, found)) = menu_item(s, target, item)? else {
                return Err(Error::new(MIMI_ERROR_FEATURE_UNSUPPORTED, "item", format!("the menu has no item {item}")));
            };
            let checked = |on: bool| if on { MIMI_SCRIPTED_MENU_ITEM_CHECKED_BIT_ROP } else { 0 };
            let check = match found.check {
                MenuCheck::None => 0,
                MenuCheck::Check(on) => MIMI_SCRIPTED_MENU_ITEM_CHECKABLE_BIT_ROP | checked(on),
                MenuCheck::Radio(on) => {
                    MIMI_SCRIPTED_MENU_ITEM_CHECKABLE_BIT_ROP | MIMI_SCRIPTED_MENU_ITEM_RADIO_BIT_ROP | checked(on)
                }
            };
            let title = c_text(&found.title);
            *state = MimiScriptedMenuItemROP {
                r#type: MIMI_TYPE_SCRIPTED_MENU_ITEM_ROP,
                next: state.next,
                flags: check | if found.enabled { MIMI_SCRIPTED_MENU_ITEM_ENABLED_BIT_ROP } else { 0 },
                title: title.as_ptr(),
            };
            s.item = Some(title);
            Ok(())
        })
    })
}

/// The tray icon the app shows: `MIMI_SCRIPTED_TRAY_SHOWN_BIT_ROP` with one,
/// and its title and tooltip.
///
/// # Safety
/// `tray` points to a `MimiScriptedTrayROP`, valid for a write.
///
/// @errors HANDLE_INVALID WRONG_THREAD CALL_ORDER_INVALID FUNCTION_UNSUPPORTED
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetScriptedTrayROP(instance: MimiInstance, tray: *mut MimiScriptedTrayROP) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiGetScriptedTrayROP", &[("instance", instance.0)], || {
        let tray = unsafe { crate::out_struct(tray, "tray", MIMI_TYPE_SCRIPTED_TRAY_ROP)? };
        scripted(instance, |s| {
            let shown = s.handle.tray();
            s.tray = shown.as_ref().map(|t| [c_text(&t.title), c_text(&t.tooltip)]);
            let ptr = |i: usize| s.tray.as_ref().map_or(std::ptr::null(), |t| t[i].as_ptr());
            *tray = MimiScriptedTrayROP {
                r#type: MIMI_TYPE_SCRIPTED_TRAY_ROP,
                next: tray.next,
                flags: if shown.is_some() { MIMI_SCRIPTED_TRAY_SHOWN_BIT_ROP } else { 0 },
                title: ptr(0),
                tooltip: ptr(1),
            };
            Ok(())
        })
    })
}

/// The tray's host goes away (`MIMI_FALSE`, as when a Linux panel quits)
/// or comes back: the app hears whether its icon shows.
///
/// @errors HANDLE_INVALID WRONG_THREAD CALL_ORDER_INVALID FUNCTION_UNSUPPORTED
#[unsafe(no_mangle)]
pub extern "C" fn mimiSetScriptedTrayHostROP(instance: MimiInstance, running: MimiBool32) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiSetScriptedTrayHostROP", &[("instance", instance.0)], || {
        let handle = scripted(instance, |s| Ok(s.handle.clone()))?;
        handle.set_tray_host(extend::boolean(running));
        Ok(())
    })
}
