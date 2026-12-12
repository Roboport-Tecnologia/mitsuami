//! What the registry says about each kind of node (DESIGN.md §12a), asked
//! of the tables the library refuses calls by: which properties each
//! takes (each setter's mapping, and the core's `Prop::applies_to`),
//! which events each sends (the core's `UiEvent::sent_by`, and what turns
//! an event on for any node, `turned_on_by`), and the call that makes it
//! with what its create info's `text` sets. The header test hands them to
//! the generator, which writes them into `mimi.xml`.

use std::path::PathBuf;

use mitsuami::core::services::{MenuEntry, Shortcut};
use mitsuami::core::{
    Color, ColumnSort, EventValue, FileDrop, Key, Point, PointerEvent, PointerKind, Prop, RowDrop, RowKey, Size,
    SortOrder, SurfaceInput, SurfaceSize, UiEvent, WidgetKind, WindowFrame,
};

use super::*;

/// Every kind of node the API makes, and the core's kind for it.
pub(crate) fn kinds() -> Vec<(MimiNodeKind, WidgetKind)> {
    let mut all = nodes::KINDS.to_vec();
    all.push((MIMI_NODE_KIND_DRAWN, WidgetKind::Custom(<drawn::FfiDrawn as mitsuami::core::CustomWidget>::NAME)));
    all
}

/// The kinds that take `prop`.
fn taking(prop: &Prop) -> Vec<i64> {
    kinds().into_iter().filter(|(_, k)| prop.applies_to(*k)).map(|(n, _)| i64::from(n)).collect()
}

fn every_kind() -> Vec<i64> {
    kinds().into_iter().map(|(n, _)| i64::from(n)).collect()
}

/// The kinds of node a property goes on, `None` for an enum that isn't a
/// property's, or a value that isn't one of its properties.
#[doc(hidden)]
pub fn property_kinds(enum_name: &str, value: i64) -> Option<Vec<i64>> {
    let value = i32::try_from(value).ok()?;
    let prop = match enum_name {
        "MimiTextProperty" => match text_prop(value, "x".into()).ok()? {
            Some(prop) => prop,
            // Accessibility and the test id.
            None => return Some(every_kind()),
        },
        "MimiBoolProperty" => match bool_prop(value, true).ok()? {
            Some(prop) => prop,
            None => {
                return Some(match value {
                    MIMI_BOOL_PROPERTY_BUILDS_BUTTON_MENU => taking(&Prop::MenuOnOpen(None)),
                    MIMI_BOOL_PROPERTY_BUILDS_CONTEXT_MENU => taking(&Prop::ContextMenuOnOpen(None)),
                    _ => every_kind(),
                });
            }
        },
        "MimiNumberProperty" => number_prop(value, 1.0).ok()?,
        "MimiEnumProperty" => match enum_target(value, 0).or_else(|_| enum_target(value, 1)).ok()? {
            EnumTarget::Prop(prop) => prop,
            // Style, which any node has.
            EnumTarget::Align(_) | EnumTarget::Direction(_) => return Some(every_kind()),
        },
        "MimiColorProperty" => color_prop(value, Color::Rgba(0, 0, 0, 255)).ok()?,
        "MimiStringsProperty" => match strings_prop(value, Vec::new()).ok()? {
            Some(prop) => prop,
            None => Prop::TabTitles(Vec::new()),
        },
        "MimiIndexProperty" => match value {
            MIMI_INDEX_PROPERTY_SELECTED => Prop::SelectedIndex(None),
            _ => return None,
        },
        _ => return None,
    };
    Some(taking(&prop))
}

/// What turns an event on for any node that takes it, by the name of the
/// property or the call that does.
fn turners() -> Vec<(Prop, &'static str)> {
    vec![
        (Prop::Click(true), "MIMI_BOOL_PROPERTY_CLICKABLE"),
        (Prop::DoubleClick(true), "MIMI_BOOL_PROPERTY_DOUBLE_CLICKABLE"),
        (Prop::Hover(true), "MIMI_BOOL_PROPERTY_REPORTS_HOVER"),
        (Prop::Keys(vec![Shortcut::new(Key::Enter)]), "mimiSetKeys"),
        (Prop::ContextMenu(vec![MenuEntry::Separator]), "mimiSetMenu"),
        (Prop::FileDrop(Some(FileDrop { extensions: None, folders: false })), "mimiSetFileDrop"),
    ]
}

/// The core's events an API event stands for, one of each shape.
fn samples(ty: MimiStructureType) -> Option<Vec<UiEvent>> {
    let row = RowKey(1);
    Some(match ty {
        MIMI_TYPE_EVENT_DATA_CLICKED => vec![UiEvent::Click],
        MIMI_TYPE_EVENT_DATA_DOUBLE_CLICKED => vec![UiEvent::DoubleClick],
        MIMI_TYPE_EVENT_DATA_TEXT_CHANGED => vec![UiEvent::Changed(EventValue::Text(String::new()))],
        MIMI_TYPE_EVENT_DATA_TOGGLED => vec![UiEvent::Changed(EventValue::Bool(true))],
        MIMI_TYPE_EVENT_DATA_NUMBER_CHANGED => vec![UiEvent::Changed(EventValue::Number(0.0))],
        MIMI_TYPE_EVENT_DATA_SELECTION_CHANGED => vec![UiEvent::Changed(EventValue::Index(0))],
        MIMI_TYPE_EVENT_DATA_COLOR_CHANGED => vec![UiEvent::Changed(EventValue::Color(Color::Rgba(0, 0, 0, 255)))],
        MIMI_TYPE_EVENT_DATA_SUBMITTED => vec![UiEvent::Submit],
        MIMI_TYPE_EVENT_DATA_SEARCHED => vec![UiEvent::Search(String::new())],
        MIMI_TYPE_EVENT_DATA_SUGGESTION_CHOSEN => vec![UiEvent::SuggestionChosen(0)],
        MIMI_TYPE_EVENT_DATA_FOCUS_CHANGED => vec![UiEvent::FocusIn],
        MIMI_TYPE_EVENT_DATA_HOVER_CHANGED => vec![UiEvent::Hover(true)],
        MIMI_TYPE_EVENT_DATA_KEY_PRESSED => vec![UiEvent::Key(Shortcut::new(Key::Enter))],
        MIMI_TYPE_EVENT_DATA_SCROLLED => vec![UiEvent::Scrolled(Point::ZERO)],
        MIMI_TYPE_EVENT_DATA_POPOVER_SHOWN_CHANGED => vec![UiEvent::PopoverShownChanged(true)],
        MIMI_TYPE_EVENT_DATA_TAB_CLOSE_REQUESTED => vec![UiEvent::TabCloseRequested(0)],
        MIMI_TYPE_EVENT_DATA_TAB_MOVED => vec![UiEvent::TabMoved { from: 0, to: 1 }],
        MIMI_TYPE_EVENT_DATA_NEW_TAB_REQUESTED => vec![UiEvent::NewTabRequested],
        MIMI_TYPE_EVENT_DATA_WINDOW_CLOSE_REQUESTED => vec![UiEvent::WindowCloseRequested],
        MIMI_TYPE_EVENT_DATA_WINDOW_RESIZED => vec![UiEvent::WindowResized(Size::ZERO)],
        MIMI_TYPE_EVENT_DATA_WINDOW_ACTIVE_CHANGED => vec![UiEvent::WindowActiveChanged(true)],
        MIMI_TYPE_EVENT_DATA_WINDOW_FULL_SCREEN_CHANGED => vec![UiEvent::FullScreenChanged(true)],
        MIMI_TYPE_EVENT_DATA_WINDOW_MAXIMIZED_CHANGED => vec![UiEvent::MaximizedChanged(true)],
        MIMI_TYPE_EVENT_DATA_WINDOW_FRAME_CHANGED => {
            vec![UiEvent::FrameChanged(WindowFrame { position: None, size: Size::ZERO })]
        }
        MIMI_TYPE_EVENT_DATA_MENU_ITEM_CHOSEN => vec![UiEvent::MenuItem(0), UiEvent::ContextMenuItem(0)],
        MIMI_TYPE_EVENT_DATA_FILES_DROPPED => vec![UiEvent::FilesDropped(vec![PathBuf::new()])],
        MIMI_TYPE_EVENT_DATA_FILE_DROP_HOVER_CHANGED => vec![UiEvent::DropHover(true)],
        MIMI_TYPE_EVENT_DATA_SIDEBAR_SHOWN_CHANGED => vec![UiEvent::SidebarShownChanged(true)],
        MIMI_TYPE_EVENT_DATA_SIDEBAR_ITEM_ACTIVATED => vec![UiEvent::SidebarItemActivated(0)],
        MIMI_TYPE_EVENT_DATA_ROW_SELECTION_CHANGED => vec![UiEvent::Changed(EventValue::Rows(vec![row]))],
        MIMI_TYPE_EVENT_DATA_ROW_ACTIVATED => vec![UiEvent::RowActivated(row)],
        MIMI_TYPE_EVENT_DATA_ROWS_MOVED => vec![UiEvent::RowsMoved { rows: vec![row], to: RowDrop::End }],
        MIMI_TYPE_EVENT_DATA_TABLE_SORT_CHANGED => {
            vec![UiEvent::Changed(EventValue::Sort(ColumnSort { column: 0, order: SortOrder::Ascending }))]
        }
        MIMI_TYPE_EVENT_DATA_TREE_ROW_EXPANDED_CHANGED => vec![UiEvent::RowExpanded(row, true)],
        MIMI_TYPE_EVENT_DATA_DRAWN_POINTER => {
            vec![UiEvent::Pointer(PointerEvent { kind: PointerKind::Down, position: Point::ZERO })]
        }
        MIMI_TYPE_EVENT_DATA_SURFACE_READY | MIMI_TYPE_EVENT_DATA_SURFACE_RESIZED => {
            vec![UiEvent::SurfaceResized(SurfaceSize::default())]
        }
        MIMI_TYPE_EVENT_DATA_SURFACE_KEY
        | MIMI_TYPE_EVENT_DATA_SURFACE_TEXT
        | MIMI_TYPE_EVENT_DATA_SURFACE_PREEDIT
        | MIMI_TYPE_EVENT_DATA_SURFACE_DELETE_SURROUNDING
        | MIMI_TYPE_EVENT_DATA_SURFACE_POINTER_MOVED
        | MIMI_TYPE_EVENT_DATA_SURFACE_POINTER_LEFT
        | MIMI_TYPE_EVENT_DATA_SURFACE_BUTTON
        | MIMI_TYPE_EVENT_DATA_SURFACE_SCROLL
        | MIMI_TYPE_EVENT_DATA_SURFACE_MOTION
        | MIMI_TYPE_EVENT_DATA_SURFACE_RAW_MOTION => vec![UiEvent::SurfaceInput(SurfaceInput::Text(String::new()))],
        MIMI_TYPE_EVENT_DATA_POINTER_LOCK_ENDED => vec![UiEvent::PointerLockEnded],
        MIMI_TYPE_EVENT_DATA_KEYBOARD_GRAB_ENDED => vec![UiEvent::KeyboardGrabEnded],
        _ => return None,
    })
}

/// For a node event, by its structure type: the kinds that send it by
/// themselves, and what turns it on for any node that takes it.
#[doc(hidden)]
pub fn event(ty: i64) -> Option<(Vec<i64>, Vec<String>)> {
    let ty = MimiStructureType::try_from(ty).ok()?;
    let names = |n: &[&str]| n.iter().map(|s| s.to_string()).collect();
    // What the library sends, not the core.
    match ty {
        MIMI_TYPE_EVENT_DATA_NODE_DESTROYED => return Some((every_kind(), Vec::new())),
        MIMI_TYPE_EVENT_DATA_NODE_RESIZED => return Some((Vec::new(), names(&["MIMI_BOOL_PROPERTY_REPORTS_SIZE"]))),
        MIMI_TYPE_EVENT_DATA_MENU_OPENING => {
            let turn = ["MIMI_BOOL_PROPERTY_BUILDS_CONTEXT_MENU", "MIMI_BOOL_PROPERTY_BUILDS_BUTTON_MENU"];
            return Some((Vec::new(), names(&turn)));
        }
        MIMI_TYPE_EVENT_DATA_DRAWN_ACTION => return Some((vec![i64::from(MIMI_NODE_KIND_DRAWN)], Vec::new())),
        _ => {}
    }
    let samples = samples(ty)?;
    let sent: Vec<i64> =
        kinds().into_iter().filter(|(_, k)| samples.iter().any(|e| e.sent_by(*k))).map(|(n, _)| i64::from(n)).collect();
    let mut turned: Vec<String> = turners()
        .into_iter()
        .filter(|(prop, _)| samples.iter().any(|e| e.turned_on_by(prop)))
        .map(|(_, name)| name.to_string())
        .collect();
    // A window's menu bar sends its items' choices from the window.
    if ty == MIMI_TYPE_EVENT_DATA_MENU_ITEM_CHOSEN {
        turned.push("mimiSetMenuBar".to_string());
    }
    Some((sent, turned))
}

/// For a kind of node: the call that makes it, and the text property its
/// create info's `text` sets.
#[doc(hidden)]
pub fn kind(kind: i64) -> Option<(String, Option<i64>)> {
    let (_, widget) = kinds().into_iter().find(|(n, _)| i64::from(*n) == kind)?;
    Some((nodes::create_call(widget).to_string(), nodes::text_property(widget).map(i64::from)))
}

/// Whether the enum property `property` takes `value`.
#[doc(hidden)]
pub fn enum_property_takes(property: i64, value: i64) -> bool {
    let (Ok(property), Ok(value)) = (i32::try_from(property), i32::try_from(value)) else { return false };
    enum_target(property, value).is_ok()
}

/// The kinds of node `command`'s node parameter `param` takes, from the
/// table the library refuses a call by; `None` for one it has no line
/// for.
#[doc(hidden)]
pub fn command_kinds(command: &str, param: &str) -> Option<Vec<i64>> {
    let takes = kinds::takes(command, param)?;
    Some(kinds().into_iter().filter(|(_, k)| takes.takes(*k)).map(|(n, _)| i64::from(n)).collect())
}
