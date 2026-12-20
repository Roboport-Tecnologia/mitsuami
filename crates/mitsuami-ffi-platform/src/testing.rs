//! `MIMI_ROP_testing`: what a test drives an app with, as its user and
//! assistive technology would: finding nodes by what assistive technology
//! reads, reading what it reads of them, acting on them through it, input
//! as the user gives it (keys, typing, scrolling, the pointer, files
//! dragged in, rows dragged), and asking a window to close. For tests
//! only: enable it in a test's instance, not an app's.

use mitsuami::core::UiCore;
use std::ffi::{c_char, c_void};

use mitsuami::core::backend::SyntheticInput;
use mitsuami::core::{A11yAction, A11yNode, ActionError, Key, NodeId, Point, Role, RowDrop, WidgetKind};
use mitsuami_ffi::extend::{self, Error, Extension};
use mitsuami_ffi::{
    MIMI_A11Y_ROLE_NONE, MIMI_ERROR_CALL_ORDER_INVALID, MIMI_ERROR_FEATURE_UNSUPPORTED, MIMI_ERROR_HANDLE_INVALID,
    MIMI_ROW_DROP_AT_END, MIMI_ROW_DROP_BEFORE_ROW, MIMI_ROW_DROP_ONTO_ROW, MimiA11yRole, MimiBool32, MimiFlags64,
    MimiNode, MimiRect2Df, MimiResult, MimiRowDrop, MimiRowKey, MimiShortcut, MimiStructureType,
};

pub static EXTENSION: Extension = Extension {
    name: "MIMI_ROP_testing",
    version: 4,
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
/// NULL. Its events come during the call.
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
        other => Error::new(
            MIMI_ERROR_FEATURE_UNSUPPORTED,
            "unsupported",
            format!("the node doesn't take that input: {other:?}"),
        ),
    })
}

/// Presses a key and releases it on a node, with the modifiers `key`
/// holds, as the keyboard does: focused on the node, where it takes focus,
/// else on the window's focus. Shortcuts take it first (the nodes' keys,
/// `mimiSetKeys`, and the menus'), then the focused control; a key nothing
/// takes is `FEATURE_UNSUPPORTED`. A text field takes its editing keys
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
