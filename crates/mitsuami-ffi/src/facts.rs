//! What the registry says about each kind of node (DESIGN.md §12a), asked
//! of the tables the library refuses calls by: which properties each
//! takes (each setter's mapping, and the core's `Prop::applies_to`),
//! which events each sends (the core's `UiEvent::sent_by`, and what turns
//! an event on for any node, `turned_on_by`), and the call that makes it
//! with what its create info's `text` sets. The header test hands them to
//! the generator, which writes them into `mimi.xml`.

use mitsuami::core::services::{MenuEntry, Shortcut};
use mitsuami::core::{Color, FileDrop, Key, Prop, UiEvent, WidgetKind};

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
        "MimiTextProperty" => match text_prop(value, b"x", "x").ok()? {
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

/// The core's events an API event stands for, one of each shape: the
/// table's (mitsuami-calls' `events`), which the calls read back.
fn samples(ty: MimiStructureType) -> Option<Vec<UiEvent>> {
    // A surface's handle can't be made here; the nodes that send its size
    // send it.
    let ty = if ty == MIMI_TYPE_EVENT_DATA_SURFACE_READY { MIMI_TYPE_EVENT_DATA_SURFACE_RESIZED } else { ty };
    let samples = mitsuami_calls::events::samples_of(ty);
    (!samples.is_empty()).then_some(samples)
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

/// The kinds `mimiSetMenu` takes a target for: those the prop it sets
/// applies to (`menus::target_prop`), none for one it refuses.
pub fn menu_target_kinds(target: i64) -> Option<Vec<i64>> {
    let target = i32::try_from(target).ok()?;
    if !matches!(
        target,
        MIMI_MENU_TARGET_CONTEXT_MENU
            | MIMI_MENU_TARGET_BUTTON_MENU
            | MIMI_MENU_TARGET_MENU_BAR
            | MIMI_MENU_TARGET_TRAY
            | MIMI_MENU_TARGET_SIDEBAR_ITEM
    ) {
        return None;
    }
    Some(crate::menus::target_prop(target, Vec::new()).map_or_else(Vec::new, |prop| taking(&prop)))
}

/// A setter's value before any set, as its `@param … default=` writes it:
/// what the C nodes that take it start at (`nodes::starting_props`).
pub fn param_default(param: &str) -> Option<String> {
    let start = |kind| crate::nodes::starting_props(kind);
    let range = |kind| {
        start(kind).into_iter().find_map(|p| match p {
            Prop::Range { min, max } => Some((min, max)),
            _ => None,
        })
    };
    // Every kind that takes a range starts it alike.
    let (min, max) = range(WidgetKind::Slider)?;
    assert_eq!(range(WidgetKind::NumberInput), Some((min, max)), "sliders and number inputs start alike");
    match param {
        "mimiSetNumberRange.min" => Some(min.to_string()),
        "mimiSetNumberRange.max" => Some(max.to_string()),
        // No step: the platform's, which 0 says.
        "mimiSetNumberRange.step" => Some("0".into()),
        _ => None,
    }
}

/// The core's prop a bool property sets to `on`, for tests that compare
/// the registry's defaults with what a platform shows.
pub fn bool_property(property: i64, on: bool) -> Option<Prop> {
    crate::props::bool_prop(i32::try_from(property).ok()?, on).ok().flatten()
}

/// The `MimiMenuTarget` a struct's menu's choices come with, as its
/// `@target` says: the event the platform reports a sidebar's items' with,
/// as `MENU_ITEM_CHOSEN` maps it, or the target the tray's are sent with.
pub fn menu_target(member: &str) -> Option<i64> {
    let event = match member {
        "MimiSidebarItem.menuItems" => UiEvent::SidebarItemMenuItem(0),
        "MimiTrayInfo.items" => return Some(i64::from(crate::menus::TRAY_TARGET)),
        _ => return None,
    };
    crate::events::menu_target(&event).map(i64::from)
}

/// The `MimiMenuTarget` of the menu a bool property says is built each time
/// it opens; `None` for the other properties.
pub fn built_menu(property: i64) -> Option<i64> {
    crate::menus::built_menu(i32::try_from(property).ok()?).map(i64::from)
}

/// What a `MimiLayoutInfo` member is before any set, as its `@default`
/// writes it: the core's starting style, which every node has (a length
/// as `UNIT,value`, the unit alone for auto; edges as one length, every
/// side's; a grid placement as `start,span`).
pub fn layout_default(member: &str) -> Option<String> {
    use mitsuami::core::Length;
    use mitsuami::core::style::{Edges, FlexDirection, Position, Style};
    let s = Style::default();
    let length = |l: Length| match l {
        Length::Auto => "MIMI_LENGTH_UNIT_AUTO".to_string(),
        Length::Px(v) => format!("MIMI_LENGTH_UNIT_POINTS,{v}"),
        Length::Percent(v) => format!("MIMI_LENGTH_UNIT_PERCENT,{v}"),
        Length::Em(v) => format!("MIMI_LENGTH_UNIT_EM,{v}"),
        Length::Rem(v) => format!("MIMI_LENGTH_UNIT_REM,{v}"),
        Length::Fr(v) => format!("MIMI_LENGTH_UNIT_FR,{v}"),
        Length::MaxContent => "MIMI_LENGTH_UNIT_MAX_CONTENT".to_string(),
        other => panic!("a starting length C can't write: {other:?}"),
    };
    let edges = |e: Edges| {
        assert!(e.start == e.end && e.start == e.top && e.start == e.bottom, "edges that differ: {e:?}");
        length(e.start)
    };
    let flag = |b: bool| if b { "MIMI_TRUE" } else { "MIMI_FALSE" }.to_string();
    let align = |a: Option<mitsuami::core::Align>| match a {
        None => "MIMI_ALIGN_AUTO".to_string(),
        Some(a) => panic!("a starting alignment C's default doesn't name: {a:?}"),
    };
    let placement =
        |p: mitsuami::core::style::GridPlacement| format!("{},{}", p.start.unwrap_or(0), p.span.unwrap_or(0));
    Some(match member {
        "direction" => match s.flex_direction {
            FlexDirection::Column => "MIMI_LAYOUT_DIRECTION_COLUMN",
            _ => "MIMI_LAYOUT_DIRECTION_ROW",
        }
        .to_string(),
        "wrap" => flag(s.flex_wrap),
        "gap" => {
            assert_eq!(s.row_gap, s.column_gap, "a gap is both");
            length(s.row_gap)
        }
        "rowGap" => length(s.row_gap),
        "columnGap" => length(s.column_gap),
        "padding" => edges(s.padding),
        "margin" => edges(s.margin),
        "width" => length(s.width),
        "height" => length(s.height),
        "minWidth" => length(s.min_width),
        "minHeight" => length(s.min_height),
        "maxWidth" => length(s.max_width),
        "maxHeight" => length(s.max_height),
        "basis" => length(s.flex_basis),
        "grow" => s.flex_grow.to_string(),
        "shrink" => s.flex_shrink.to_string(),
        "alignItems" => align(s.align_items),
        "alignSelf" => align(s.align_self),
        "justifySelf" => align(s.justify_self),
        "justifyContent" => match s.justify_content {
            None => "MIMI_JUSTIFY_AUTO".to_string(),
            Some(j) => panic!("a starting justification C's default doesn't name: {j:?}"),
        },
        "alignContent" => match s.align_content {
            None => "MIMI_JUSTIFY_AUTO".to_string(),
            Some(j) => panic!("a starting line alignment C's default doesn't name: {j:?}"),
        },
        "display" => match s.display {
            mitsuami::core::style::Display::Flex => "MIMI_DISPLAY_FLEX".to_string(),
            other => panic!("a starting display C's default doesn't name: {other:?}"),
        },
        "position" => match s.position {
            Position::Relative => "MIMI_POSITION_RELATIVE",
            Position::Absolute => "MIMI_POSITION_ABSOLUTE",
        }
        .to_string(),
        "inset" => edges(s.inset),
        "gridRowCount" => s.grid_template_rows.len().to_string(),
        "gridColumnCount" => s.grid_template_columns.len().to_string(),
        "gridRows" | "gridColumns" => "\"\"".to_string(),
        "hidden" => flag(s.hidden),
        "gridRow" => placement(s.grid_row),
        "gridColumn" => placement(s.grid_column),
        "aspectRatio" => s.aspect_ratio.unwrap_or(0.0).to_string(),
        _ => return None,
    })
}
