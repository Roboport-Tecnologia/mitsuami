//! `MIMI_ROP_testing`: what a test drives an app with, as its user and
//! assistive technology would: finding a node by the name assistive
//! technology reads, acting on it, and asking a window to close. For tests
//! only: enable it in a test's instance, not an app's.

use std::ffi::c_char;

use mitsuami::core::{A11yAction, ActionError, NodeId, WidgetKind};
use mitsuami_ffi::extend::{self, Error, Extension};
use mitsuami_ffi::{
    MIMI_ERROR_CALL_ORDER_INVALID, MIMI_ERROR_FEATURE_UNSUPPORTED, MIMI_ERROR_HANDLE_INVALID, MimiNode, MimiResult,
};

pub static EXTENSION: Extension = Extension {
    name: "MIMI_ROP_testing",
    version: 1,
    number: 12,
    requires: &[],
    functions: &[
        mitsuami_ffi::function!(mimiFindNodeByA11yLabelROP),
        mitsuami_ffi::function!(mimiPerformA11yActionROP),
        mitsuami_ffi::function!(mimiRequestWindowCloseROP),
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
/// Choose the item with id `index` of the node's context menu, or of a
/// menu or split button's menu, without the menu opening.
pub const MIMI_A11Y_ACTION_CONTEXT_MENU_ITEM_ROP: MimiA11yActionROP = 1000011412;
pub const MIMI_A11Y_ACTION_MENU_ITEM_ROP: MimiA11yActionROP = 1000011413;
/// Choose a search field's suggestion `index`.
pub const MIMI_A11Y_ACTION_CHOOSE_SUGGESTION_ROP: MimiA11yActionROP = 1000011414;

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
        let (ui, id) = self::window(window)?;
        let label = unsafe { extend::text(label, "label")? };
        // The tree is the native one's: up to date first, as a capture's.
        ui.commit();
        let found = ui.a11y_tree(id).and_then(|tree| {
            let mut stack = vec![&tree];
            while let Some(at) = stack.pop() {
                if at.name.as_deref() == Some(label.as_str()) {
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
            other => {
                return Err(Error::of("action", "enum", format!("action is {other}, which isn't a MimiA11yActionROP")));
            }
        };
        ui.commit();
        ui.perform(id, &action).map_err(|e| match e {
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
        ui.request_close(id);
        Ok(())
    })
}
