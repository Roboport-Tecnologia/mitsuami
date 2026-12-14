//! Layout: a node's box, as flexbox and grid lay it out.

use mitsuami::core::style::{Edges, Position, Track};
use mitsuami::core::{Align, FlexDirection, Justify, Length, Spacing};

use super::*;

/// How a length is measured.
pub type MimiLengthUnit = i32;
/// As the layout decides: a zeroed length is auto.
pub const MIMI_LENGTH_UNIT_AUTO: MimiLengthUnit = 0;
/// Points.
pub const MIMI_LENGTH_UNIT_POINTS: MimiLengthUnit = 1;
/// One of the platform's spacings: `value` is a `MimiSpacing`.
pub const MIMI_LENGTH_UNIT_SPACING: MimiLengthUnit = 2;
/// A percentage of the container's.
pub const MIMI_LENGTH_UNIT_PERCENT: MimiLengthUnit = 3;
/// The node's font size.
pub const MIMI_LENGTH_UNIT_EM: MimiLengthUnit = 4;
/// The platform's body font size.
pub const MIMI_LENGTH_UNIT_REM: MimiLengthUnit = 5;
/// The node's natural size: a list's least or most size, as high as its
/// rows.
pub const MIMI_LENGTH_UNIT_MAX_CONTENT: MimiLengthUnit = 6;
/// A fraction of a grid's free space: grid tracks only.
pub const MIMI_LENGTH_UNIT_FR: MimiLengthUnit = 7;

/// The platform's own spacings, which follow its design: a length's
/// `value` with `MIMI_LENGTH_UNIT_SPACING`.
pub type MimiSpacing = i32;
pub const MIMI_SPACING_NONE: MimiSpacing = 0;
pub const MIMI_SPACING_XS: MimiSpacing = 1;
pub const MIMI_SPACING_SM: MimiSpacing = 2;
pub const MIMI_SPACING_MD: MimiSpacing = 3;
pub const MIMI_SPACING_LG: MimiSpacing = 4;
pub const MIMI_SPACING_XL: MimiSpacing = 5;
/// A level of indentation, as the platform's forms indent.
pub const MIMI_SPACING_INDENT: MimiSpacing = 6;

/// A length: `mimiLengthPoints(8)`, `mimiLengthSpacing(MIMI_SPACING_MD)`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MimiLength {
    pub unit: MimiLengthUnit,
    pub value: f32,
}

/// Each side of a box, by where text starts and ends, so they follow the
/// text's direction.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MimiEdges {
    pub top: MimiLength,
    pub end: MimiLength,
    pub bottom: MimiLength,
    pub start: MimiLength,
}

/// A grid track's size: between `min` and `max`. `{fr, fr}` is a plain
/// `1fr`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MimiTrack {
    pub min: MimiLength,
    pub max: MimiLength,
}

/// Which way a container lays out its children.
pub type MimiLayoutDirection = i32;
pub const MIMI_LAYOUT_DIRECTION_COLUMN: MimiLayoutDirection = 0;
pub const MIMI_LAYOUT_DIRECTION_ROW: MimiLayoutDirection = 1;

/// Where children go across a container (`alignItems`), or one child
/// (`alignSelf`).
pub type MimiAlign = i32;
/// The container's own: stretch, for a child its container's.
pub const MIMI_ALIGN_AUTO: MimiAlign = 0;
pub const MIMI_ALIGN_START: MimiAlign = 1;
pub const MIMI_ALIGN_END: MimiAlign = 2;
pub const MIMI_ALIGN_CENTER: MimiAlign = 3;
pub const MIMI_ALIGN_STRETCH: MimiAlign = 4;
pub const MIMI_ALIGN_BASELINE: MimiAlign = 5;

/// Where children go along a container, and the room between them.
pub type MimiJustify = i32;
/// At the start.
pub const MIMI_JUSTIFY_AUTO: MimiJustify = 0;
pub const MIMI_JUSTIFY_START: MimiJustify = 1;
pub const MIMI_JUSTIFY_END: MimiJustify = 2;
pub const MIMI_JUSTIFY_CENTER: MimiJustify = 3;
pub const MIMI_JUSTIFY_STRETCH: MimiJustify = 4;
pub const MIMI_JUSTIFY_SPACE_BETWEEN: MimiJustify = 5;
pub const MIMI_JUSTIFY_SPACE_AROUND: MimiJustify = 6;
pub const MIMI_JUSTIFY_SPACE_EVENLY: MimiJustify = 7;

/// How a node is placed.
pub type MimiPosition = i32;
/// In the flow, moved by `inset`.
pub const MIMI_POSITION_RELATIVE: MimiPosition = 0;
/// Out of the flow, `inset` from its container's edges.
pub const MIMI_POSITION_ABSOLUTE: MimiPosition = 1;

/// Which of a `MimiLayoutInfo`'s fields to apply.
pub type MimiLayoutFlags = MimiFlags64;
pub const MIMI_LAYOUT_DIRECTION_BIT: MimiLayoutFlags = 0x1;
pub const MIMI_LAYOUT_WRAP_BIT: MimiLayoutFlags = 0x2;
/// `gap` between rows and between columns.
pub const MIMI_LAYOUT_GAP_BIT: MimiLayoutFlags = 0x4;
pub const MIMI_LAYOUT_ROW_GAP_BIT: MimiLayoutFlags = 0x8;
pub const MIMI_LAYOUT_COLUMN_GAP_BIT: MimiLayoutFlags = 0x10;
pub const MIMI_LAYOUT_PADDING_BIT: MimiLayoutFlags = 0x20;
pub const MIMI_LAYOUT_MARGIN_BIT: MimiLayoutFlags = 0x40;
pub const MIMI_LAYOUT_WIDTH_BIT: MimiLayoutFlags = 0x80;
pub const MIMI_LAYOUT_HEIGHT_BIT: MimiLayoutFlags = 0x100;
pub const MIMI_LAYOUT_MIN_WIDTH_BIT: MimiLayoutFlags = 0x200;
pub const MIMI_LAYOUT_MIN_HEIGHT_BIT: MimiLayoutFlags = 0x400;
pub const MIMI_LAYOUT_MAX_WIDTH_BIT: MimiLayoutFlags = 0x800;
pub const MIMI_LAYOUT_MAX_HEIGHT_BIT: MimiLayoutFlags = 0x1000;
pub const MIMI_LAYOUT_BASIS_BIT: MimiLayoutFlags = 0x2000;
pub const MIMI_LAYOUT_GROW_BIT: MimiLayoutFlags = 0x4000;
pub const MIMI_LAYOUT_SHRINK_BIT: MimiLayoutFlags = 0x8000;
pub const MIMI_LAYOUT_ALIGN_ITEMS_BIT: MimiLayoutFlags = 0x10000;
pub const MIMI_LAYOUT_ALIGN_SELF_BIT: MimiLayoutFlags = 0x20000;
pub const MIMI_LAYOUT_JUSTIFY_CONTENT_BIT: MimiLayoutFlags = 0x40000;
/// `position` and `inset`.
pub const MIMI_LAYOUT_POSITION_BIT: MimiLayoutFlags = 0x80000;
/// `gridRowCount` and `gridRows`: makes it a grid.
pub const MIMI_LAYOUT_GRID_ROWS_BIT: MimiLayoutFlags = 0x100000;
/// `gridColumnCount` and `gridColumns`: makes it a grid.
pub const MIMI_LAYOUT_GRID_COLUMNS_BIT: MimiLayoutFlags = 0x200000;
/// `hidden`: a hidden node takes no room, and keeps its layout for when it
/// shows again.
pub const MIMI_LAYOUT_HIDDEN_BIT: MimiLayoutFlags = 0x400000;

/// `gridRow`: the grid rows a child of a grid takes.
pub const MIMI_LAYOUT_GRID_ROW_BIT: MimiLayoutFlags = 0x800000;
/// `gridColumn`: the grid columns a child of a grid takes.
pub const MIMI_LAYOUT_GRID_COLUMN_BIT: MimiLayoutFlags = 0x1000000;
/// `aspectRatio`: its width over its height, kept as it's laid out.
pub const MIMI_LAYOUT_ASPECT_RATIO_BIT: MimiLayoutFlags = 0x2000000;
/// `justifySelf`: where a grid's child sits across its cell.
pub const MIMI_LAYOUT_JUSTIFY_SELF_BIT: MimiLayoutFlags = 0x4000000;
pub(crate) const ALL_BITS: MimiLayoutFlags = 0x7ffffff;

/// Where a grid's child goes along one of its axes, as CSS's `grid-row`
/// and `grid-column`: from line `start` (1 is the first; a negative one
/// counts from the end; 0: where the grid's flow puts it), across `span`
/// tracks (0: one).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MimiGridPlacement {
    pub start: i32,
    pub span: u32,
}

/// Part of a node's layout: the fields `mask` names, as flexbox and CSS
/// grid have them. Fields it doesn't name are left as they were, and
/// aren't read. Chained on a `MimiNodeCreateInfo`, the node is made with
/// it.
///
/// @extends MimiNodeCreateInfo
#[repr(C)]
pub struct MimiLayoutInfo {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub mask: MimiLayoutFlags,
    /// @mask MIMI_LAYOUT_DIRECTION_BIT
    /// @default MIMI_LAYOUT_DIRECTION_COLUMN
    pub direction: MimiLayoutDirection,
    /// @mask MIMI_LAYOUT_WRAP_BIT
    /// @default MIMI_FALSE
    pub wrap: MimiBool32,
    /// @mask MIMI_LAYOUT_GAP_BIT
    /// @default MIMI_LENGTH_UNIT_POINTS,0
    pub gap: MimiLength,
    /// @mask MIMI_LAYOUT_ROW_GAP_BIT
    /// @default MIMI_LENGTH_UNIT_POINTS,0
    pub rowGap: MimiLength,
    /// @mask MIMI_LAYOUT_COLUMN_GAP_BIT
    /// @default MIMI_LENGTH_UNIT_POINTS,0
    pub columnGap: MimiLength,
    /// @mask MIMI_LAYOUT_PADDING_BIT
    /// @default MIMI_LENGTH_UNIT_POINTS,0
    pub padding: MimiEdges,
    /// @mask MIMI_LAYOUT_MARGIN_BIT
    /// @default MIMI_LENGTH_UNIT_POINTS,0
    pub margin: MimiEdges,
    /// @mask MIMI_LAYOUT_WIDTH_BIT
    /// @default MIMI_LENGTH_UNIT_AUTO
    pub width: MimiLength,
    /// @mask MIMI_LAYOUT_HEIGHT_BIT
    /// @default MIMI_LENGTH_UNIT_AUTO
    pub height: MimiLength,
    /// @mask MIMI_LAYOUT_MIN_WIDTH_BIT
    /// @default MIMI_LENGTH_UNIT_AUTO
    pub minWidth: MimiLength,
    /// @mask MIMI_LAYOUT_MIN_HEIGHT_BIT
    /// @default MIMI_LENGTH_UNIT_AUTO
    pub minHeight: MimiLength,
    /// @mask MIMI_LAYOUT_MAX_WIDTH_BIT
    /// @default MIMI_LENGTH_UNIT_AUTO
    pub maxWidth: MimiLength,
    /// @mask MIMI_LAYOUT_MAX_HEIGHT_BIT
    /// @default MIMI_LENGTH_UNIT_AUTO
    pub maxHeight: MimiLength,
    /// @mask MIMI_LAYOUT_BASIS_BIT
    /// @default MIMI_LENGTH_UNIT_AUTO
    pub basis: MimiLength,
    /// How much of the free space it takes; nodes start at 0.
    /// @mask MIMI_LAYOUT_GROW_BIT
    /// @default 0
    pub grow: f32,
    /// How much it gives up when space is short; nodes start at 1.
    /// @mask MIMI_LAYOUT_SHRINK_BIT
    /// @default 1
    pub shrink: f32,
    /// @mask MIMI_LAYOUT_ALIGN_ITEMS_BIT
    /// @default MIMI_ALIGN_AUTO
    pub alignItems: MimiAlign,
    /// @mask MIMI_LAYOUT_ALIGN_SELF_BIT
    /// @default MIMI_ALIGN_AUTO
    pub alignSelf: MimiAlign,
    /// @mask MIMI_LAYOUT_JUSTIFY_CONTENT_BIT
    /// @default MIMI_JUSTIFY_AUTO
    pub justifyContent: MimiJustify,
    /// @mask MIMI_LAYOUT_POSITION_BIT
    /// @default MIMI_POSITION_RELATIVE
    pub position: MimiPosition,
    /// @mask MIMI_LAYOUT_POSITION_BIT
    /// @default MIMI_LENGTH_UNIT_AUTO
    pub inset: MimiEdges,
    /// A node is a grid while it has tracks, its rows' or its columns':
    /// none for both makes it a flex box again.
    ///
    /// @mask MIMI_LAYOUT_GRID_ROWS_BIT
    /// @default 0
    pub gridRowCount: u32,
    /// @len gridRowCount
    /// @mask MIMI_LAYOUT_GRID_ROWS_BIT
    /// @default ""
    pub gridRows: *const MimiTrack,
    /// @mask MIMI_LAYOUT_GRID_COLUMNS_BIT
    /// @default 0
    pub gridColumnCount: u32,
    /// @len gridColumnCount
    /// @mask MIMI_LAYOUT_GRID_COLUMNS_BIT
    /// @default ""
    pub gridColumns: *const MimiTrack,
    /// @mask MIMI_LAYOUT_HIDDEN_BIT
    /// @default MIMI_FALSE
    pub hidden: MimiBool32,
    /// @mask MIMI_LAYOUT_GRID_ROW_BIT
    /// @default 0,0
    pub gridRow: MimiGridPlacement,
    /// @mask MIMI_LAYOUT_GRID_COLUMN_BIT
    /// @default 0,0
    pub gridColumn: MimiGridPlacement,
    /// Its width over its height (16/9: 1.78), which a side the layout
    /// leaves free follows; 0: none.
    ///
    /// @mask MIMI_LAYOUT_ASPECT_RATIO_BIT
    /// @default 0
    pub aspectRatio: f32,
    /// In a grid's cell, where it sits along the row (`alignSelf` is
    /// along the column).
    ///
    /// @mask MIMI_LAYOUT_JUSTIFY_SELF_BIT
    /// @default MIMI_ALIGN_AUTO
    pub justifySelf: MimiAlign,
}

in_structure!(MimiLayoutInfo = MIMI_TYPE_LAYOUT_INFO);

fn grid_placement(at: MimiGridPlacement, what: &str) -> Result<mitsuami::core::style::GridPlacement> {
    let start = match at.start {
        0 => None,
        line => Some(
            i16::try_from(line)
                .map_err(|_| Error::of(what, "range", format!("{what}.start is {line}: a grid has fewer lines")))?,
        ),
    };
    let span = match at.span {
        0 => None,
        tracks => Some(
            u16::try_from(tracks)
                .map_err(|_| Error::of(what, "range", format!("{what}.span is {tracks}: a grid has fewer tracks")))?,
        ),
    };
    Ok(mitsuami::core::style::GridPlacement { start, span })
}

fn length(l: MimiLength, what: &str) -> Result<Length> {
    // NaN or an infinity would reach the layout, and every frame from it.
    if !l.value.is_finite() {
        return Err(Error::of(what, "finite", format!("{what} is {}: lengths are finite", l.value)));
    }
    Ok(match l.unit {
        MIMI_LENGTH_UNIT_AUTO => Length::Auto,
        MIMI_LENGTH_UNIT_POINTS => Length::Px(l.value),
        MIMI_LENGTH_UNIT_SPACING => Length::Token(match l.value {
            v if v == MIMI_SPACING_NONE as f32 => Spacing::None,
            v if v == MIMI_SPACING_XS as f32 => Spacing::Xs,
            v if v == MIMI_SPACING_SM as f32 => Spacing::Sm,
            v if v == MIMI_SPACING_MD as f32 => Spacing::Md,
            v if v == MIMI_SPACING_LG as f32 => Spacing::Lg,
            v if v == MIMI_SPACING_XL as f32 => Spacing::Xl,
            v if v == MIMI_SPACING_INDENT as f32 => Spacing::Indent,
            v => {
                return Err(Error::of(what, "enum", format!("{what} is a spacing of {v}, which isn't a MimiSpacing")));
            }
        }),
        MIMI_LENGTH_UNIT_PERCENT => Length::Percent(l.value),
        MIMI_LENGTH_UNIT_EM => Length::Em(l.value),
        MIMI_LENGTH_UNIT_REM => Length::Rem(l.value),
        MIMI_LENGTH_UNIT_MAX_CONTENT => Length::MaxContent,
        MIMI_LENGTH_UNIT_FR => Length::Fr(l.value),
        other => {
            return Err(Error::of(
                &format!("{what}.unit"),
                "enum",
                format!("{what}.unit is {other}, which isn't a MimiLengthUnit"),
            ));
        }
    })
}

fn edges(e: MimiEdges, what: &str) -> Result<Edges> {
    Ok(Edges {
        top: length(e.top, &format!("{what}.top"))?,
        end: length(e.end, &format!("{what}.end"))?,
        bottom: length(e.bottom, &format!("{what}.bottom"))?,
        start: length(e.start, &format!("{what}.start"))?,
    })
}

fn align(value: MimiAlign, what: &str) -> Result<Option<Align>> {
    Ok(Some(match value {
        MIMI_ALIGN_AUTO => return Ok(None),
        MIMI_ALIGN_START => Align::Start,
        MIMI_ALIGN_END => Align::End,
        MIMI_ALIGN_CENTER => Align::Center,
        MIMI_ALIGN_STRETCH => Align::Stretch,
        MIMI_ALIGN_BASELINE => Align::Baseline,
        other => return Err(Error::of(what, "enum", format!("{what} is {other}, which isn't a MimiAlign"))),
    }))
}

/// # Safety
/// `tracks` points to `count` tracks.
unsafe fn tracks(tracks: *const MimiTrack, count: u32, what: &str) -> Result<Vec<Track>> {
    unsafe { array(tracks, count, what)? }
        .iter()
        .map(|t| {
            Ok(match (length(t.min, what)?, length(t.max, what)?) {
                // A fraction can't be a least size: `{fr, fr}` is CSS's
                // plain `1fr`, which starts from its content's least size.
                (Length::Fr(min), Length::Fr(max)) if min == max => Track::Size(Length::Fr(min)),
                (min, max) => Track::MinMax(min, max),
            })
        })
        .collect()
}

/// A change to a node's style.
type Change = Box<dyn Fn(&mut mitsuami::core::style::Style)>;

/// A layout read and checked, to apply to a node.
pub(crate) struct Layout(Vec<Change>);

impl Layout {
    pub fn apply(self, ui: &Ui, id: NodeId) {
        ui.update_style(id, |s| {
            for change in &self.0 {
                change(s);
            }
        });
    }
}

/// Reads and checks a `MimiLayoutInfo`, changing nothing yet.
///
/// # Safety
/// `info` points to a valid `MimiLayoutInfo`.
pub(crate) unsafe fn read(info: *const MimiLayoutInfo, what: &str) -> Result<Layout> {
    let (l, _) = unsafe { input(info, what, &[])? };
    let mask = l.mask;
    if mask & !ALL_BITS != 0 {
        return Err(Error::of(
            &format!("{what}.mask"),
            "bits",
            format!("{what}.mask has unknown bits {:#x}", mask & !ALL_BITS),
        ));
    }
    let on = |bit: MimiLayoutFlags| mask & bit != 0;
    let mut changes: Vec<Change> = Vec::new();
    if on(MIMI_LAYOUT_DIRECTION_BIT) {
        let direction = match l.direction {
            MIMI_LAYOUT_DIRECTION_COLUMN => FlexDirection::Column,
            MIMI_LAYOUT_DIRECTION_ROW => FlexDirection::Row,
            other => {
                return Err(Error::of(
                    &format!("{what}.direction"),
                    "enum",
                    format!("{what}.direction is {other}, which isn't a MimiLayoutDirection"),
                ));
            }
        };
        changes.push(Box::new(move |s| s.flex_direction = direction));
    }
    if on(MIMI_LAYOUT_WRAP_BIT) {
        let wrap = boolean(l.wrap);
        changes.push(Box::new(move |s| s.flex_wrap = wrap));
    }
    if on(MIMI_LAYOUT_GAP_BIT) {
        let gap = length(l.gap, &format!("{what}.gap"))?;
        changes.push(Box::new(move |s| (s.row_gap, s.column_gap) = (gap, gap)));
    }
    if on(MIMI_LAYOUT_ROW_GAP_BIT) {
        let gap = length(l.rowGap, &format!("{what}.rowGap"))?;
        changes.push(Box::new(move |s| s.row_gap = gap));
    }
    if on(MIMI_LAYOUT_COLUMN_GAP_BIT) {
        let gap = length(l.columnGap, &format!("{what}.columnGap"))?;
        changes.push(Box::new(move |s| s.column_gap = gap));
    }
    if on(MIMI_LAYOUT_PADDING_BIT) {
        let padding = edges(l.padding, &format!("{what}.padding"))?;
        changes.push(Box::new(move |s| s.padding = padding));
    }
    if on(MIMI_LAYOUT_MARGIN_BIT) {
        let margin = edges(l.margin, &format!("{what}.margin"))?;
        changes.push(Box::new(move |s| s.margin = margin));
    }
    macro_rules! size {
        ($bit:ident, $field:ident, $style:ident) => {
            if on($bit) {
                let value = length(l.$field, &format!("{what}.{}", stringify!($field)))?;
                changes.push(Box::new(move |s| s.$style = value));
            }
        };
    }
    size!(MIMI_LAYOUT_WIDTH_BIT, width, width);
    size!(MIMI_LAYOUT_HEIGHT_BIT, height, height);
    size!(MIMI_LAYOUT_MIN_WIDTH_BIT, minWidth, min_width);
    size!(MIMI_LAYOUT_MIN_HEIGHT_BIT, minHeight, min_height);
    size!(MIMI_LAYOUT_MAX_WIDTH_BIT, maxWidth, max_width);
    size!(MIMI_LAYOUT_MAX_HEIGHT_BIT, maxHeight, max_height);
    size!(MIMI_LAYOUT_BASIS_BIT, basis, flex_basis);
    if on(MIMI_LAYOUT_GROW_BIT) {
        finite(&format!("{what}.grow"), &[l.grow as f64])?;
        let grow = l.grow.max(0.0);
        changes.push(Box::new(move |s| s.flex_grow = grow));
    }
    if on(MIMI_LAYOUT_SHRINK_BIT) {
        finite(&format!("{what}.shrink"), &[l.shrink as f64])?;
        let shrink = l.shrink.max(0.0);
        changes.push(Box::new(move |s| s.flex_shrink = shrink));
    }
    if on(MIMI_LAYOUT_ALIGN_ITEMS_BIT) {
        let value = align(l.alignItems, &format!("{what}.alignItems"))?;
        changes.push(Box::new(move |s| s.align_items = value));
    }
    if on(MIMI_LAYOUT_ALIGN_SELF_BIT) {
        let value = align(l.alignSelf, &format!("{what}.alignSelf"))?;
        changes.push(Box::new(move |s| s.align_self = value));
    }
    if on(MIMI_LAYOUT_JUSTIFY_CONTENT_BIT) {
        let justify = match l.justifyContent {
            MIMI_JUSTIFY_AUTO => None,
            MIMI_JUSTIFY_START => Some(Justify::Start),
            MIMI_JUSTIFY_END => Some(Justify::End),
            MIMI_JUSTIFY_CENTER => Some(Justify::Center),
            MIMI_JUSTIFY_STRETCH => Some(Justify::Stretch),
            MIMI_JUSTIFY_SPACE_BETWEEN => Some(Justify::SpaceBetween),
            MIMI_JUSTIFY_SPACE_AROUND => Some(Justify::SpaceAround),
            MIMI_JUSTIFY_SPACE_EVENLY => Some(Justify::SpaceEvenly),
            other => {
                return Err(Error::of(
                    &format!("{what}.justifyContent"),
                    "enum",
                    format!("{what}.justifyContent is {other}, which isn't a MimiJustify"),
                ));
            }
        };
        changes.push(Box::new(move |s| s.justify_content = justify));
    }
    if on(MIMI_LAYOUT_POSITION_BIT) {
        let position = match l.position {
            MIMI_POSITION_RELATIVE => Position::Relative,
            MIMI_POSITION_ABSOLUTE => Position::Absolute,
            other => {
                return Err(Error::of(
                    &format!("{what}.position"),
                    "enum",
                    format!("{what}.position is {other}, which isn't a MimiPosition"),
                ));
            }
        };
        let inset = edges(l.inset, &format!("{what}.inset"))?;
        changes.push(Box::new(move |s| (s.position, s.inset) = (position, inset)));
    }
    if on(MIMI_LAYOUT_GRID_ROWS_BIT) {
        let rows = unsafe { tracks(l.gridRows, l.gridRowCount, &format!("{what}.gridRows"))? };
        changes.push(Box::new(move |s| {
            s.display = mitsuami::core::style::Display::Grid;
            s.grid_template_rows = rows.clone();
            ungrid(s);
        }));
    }
    if on(MIMI_LAYOUT_GRID_COLUMNS_BIT) {
        let columns = unsafe { tracks(l.gridColumns, l.gridColumnCount, &format!("{what}.gridColumns"))? };
        changes.push(Box::new(move |s| {
            s.display = mitsuami::core::style::Display::Grid;
            s.grid_template_columns = columns.clone();
            ungrid(s);
        }));
    }
    for (bit, at, field) in
        [(MIMI_LAYOUT_GRID_ROW_BIT, l.gridRow, "gridRow"), (MIMI_LAYOUT_GRID_COLUMN_BIT, l.gridColumn, "gridColumn")]
    {
        if on(bit) {
            let placement = grid_placement(at, &format!("{what}.{field}"))?;
            match field {
                "gridRow" => changes.push(Box::new(move |s| s.grid_row = placement)),
                _ => changes.push(Box::new(move |s| s.grid_column = placement)),
            }
        }
    }
    if on(MIMI_LAYOUT_ASPECT_RATIO_BIT) {
        finite(&format!("{what}.aspectRatio"), &[f64::from(l.aspectRatio)])?;
        if l.aspectRatio < 0.0 {
            return Err(Error::of(
                &format!("{what}.aspectRatio"),
                "negative",
                format!("{what}.aspectRatio is negative: a width over a height, or 0 for none"),
            ));
        }
        let ratio = (l.aspectRatio > 0.0).then_some(l.aspectRatio);
        changes.push(Box::new(move |s| s.aspect_ratio = ratio));
    }
    if on(MIMI_LAYOUT_JUSTIFY_SELF_BIT) {
        let value = align(l.justifySelf, &format!("{what}.justifySelf"))?;
        changes.push(Box::new(move |s| s.justify_self = value));
    }
    if on(MIMI_LAYOUT_HIDDEN_BIT) {
        let hidden = boolean(l.hidden);
        changes.push(Box::new(move |s| s.hidden = hidden));
    }
    Ok(Layout(changes))
}

/// Changes the parts of a node's layout `layoutInfo.mask` names, and
/// leaves the rest.
///
/// # Safety
/// `layoutInfo` points to a valid `MimiLayoutInfo`.
///
/// @errors node
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiSetLayout(node: MimiNode, layoutInfo: *const MimiLayoutInfo) -> MimiResult {
    api("mimiSetLayout", &[("node", node.0)], || {
        kinds::node("mimiSetLayout", "node", node)?;
        let layout = unsafe { read(layoutInfo, "layoutInfo")? };
        let (ui, id) = crate::node(node)?;
        layout.apply(&ui, id);
        Ok(())
    })
}

/// Where a node was laid out, in points from its window's content's top
/// left, as of the last layout (the end of the last turn).
///
/// # Safety
/// `frame` is valid for a write.
///
/// @errors node
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetNodeFrame(node: MimiNode, frame: *mut MimiRect2Df) -> MimiResult {
    api("mimiGetNodeFrame", &[("node", node.0)], || {
        kinds::node("mimiGetNodeFrame", "node", node)?;
        let out = unsafe { out_ref(frame, "frame")? };
        let (ui, id) = crate::node(node)?;
        *out = ui
            .frame(id)
            .ok_or_else(|| Error::new(MIMI_ERROR_CALL_ORDER_INVALID, "not-laid-out", "the node isn't laid out"))?
            .into();
        Ok(())
    })
}

/// A grid with no tracks left is a flex box again: C has no other way
/// back from a grid, which a Rust style has (its `display`).
fn ungrid(s: &mut mitsuami::core::style::Style) {
    if s.grid_template_rows.is_empty() && s.grid_template_columns.is_empty() {
        s.display = mitsuami::core::style::Display::Flex;
    }
}
