//! Layout: a node's box, as flexbox and grid lay it out.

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
/// A percentage of the window's content's width.
pub const MIMI_LENGTH_UNIT_VW: MimiLengthUnit = 8;
/// A percentage of the window's content's height.
pub const MIMI_LENGTH_UNIT_VH: MimiLengthUnit = 9;
/// A percentage of the window's content's smaller side.
pub const MIMI_LENGTH_UNIT_VMIN: MimiLengthUnit = 10;
/// A percentage of the window's content's larger side.
pub const MIMI_LENGTH_UNIT_VMAX: MimiLengthUnit = 11;
/// Its content's least size: grid tracks only, as both a track's least and
/// its most.
pub const MIMI_LENGTH_UNIT_MIN_CONTENT: MimiLengthUnit = 12;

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
/// A row from its end: the first child at the end of the text's
/// direction.
pub const MIMI_LAYOUT_DIRECTION_ROW_REVERSE: MimiLayoutDirection = 2;
/// A column from the bottom: the first child last.
pub const MIMI_LAYOUT_DIRECTION_COLUMN_REVERSE: MimiLayoutDirection = 3;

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

/// How a container lays out its children.
pub type MimiDisplay = i32;
/// In a row or a column (`direction`).
pub const MIMI_DISPLAY_FLEX: MimiDisplay = 0;
/// In a grid's tracks (`gridRows`, `gridColumns`).
pub const MIMI_DISPLAY_GRID: MimiDisplay = 1;
/// One below the other, each as wide as the container, as a page's
/// paragraphs.
pub const MIMI_DISPLAY_BLOCK: MimiDisplay = 2;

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
/// `display`: a flex box, a grid or a block.
pub const MIMI_LAYOUT_DISPLAY_BIT: MimiLayoutFlags = 0x8000000;
/// `alignContent`: where a wrapped flex box's lines go across it.
pub const MIMI_LAYOUT_ALIGN_CONTENT_BIT: MimiLayoutFlags = 0x10000000;
pub(crate) const ALL_BITS: MimiLayoutFlags = mitsuami_calls::layout::ALL_BITS;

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
    /// How it lays out its children. Setting a grid's tracks makes it a
    /// grid too, and none left a flex box again.
    ///
    /// @mask MIMI_LAYOUT_DISPLAY_BIT
    /// @default MIMI_DISPLAY_FLEX
    pub display: MimiDisplay,
    /// Where a wrapped flex box's lines go across it, and the room between
    /// them.
    ///
    /// @mask MIMI_LAYOUT_ALIGN_CONTENT_BIT
    /// @default MIMI_JUSTIFY_AUTO
    pub alignContent: MimiJustify,
}

in_structure!(MimiLayoutInfo = MIMI_TYPE_LAYOUT_INFO);

/// A change to a node's style.
type Change = mitsuami_calls::layout::Change;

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

// mitsuami-sys declares these from the header this crate generates: the
// same layout, which the table reads.
const _: () = {
    use std::mem::{align_of, size_of};
    assert!(size_of::<MimiLayoutInfo>() == size_of::<mitsuami_calls::sys::MimiLayoutInfo>());
    assert!(align_of::<MimiLayoutInfo>() == align_of::<mitsuami_calls::sys::MimiLayoutInfo>());
    assert!(size_of::<MimiTrack>() == size_of::<mitsuami_calls::sys::MimiTrack>());
    assert!(align_of::<MimiTrack>() == align_of::<mitsuami_calls::sys::MimiTrack>());
};

/// Reads and checks a `MimiLayoutInfo`, changing nothing yet: by the
/// table (mitsuami-calls' `layout`), which `mimiGetLayout` and a plug-in's
/// views read the other way.
///
/// # Safety
/// `info` points to a valid `MimiLayoutInfo`.
pub(crate) unsafe fn read(info: *const MimiLayoutInfo, what: &str) -> Result<Layout> {
    let (l, _) = unsafe { input(info, what, &[])? };
    let on = |bit: MimiLayoutFlags| l.mask & bit != 0;
    let tracks =
        |on: bool, ptr: *const MimiTrack, count: u32, field: &str| -> Result<&[mitsuami_calls::sys::MimiTrack]> {
            if !on {
                return Ok(&[]);
            }
            let tracks = unsafe { array(ptr, count, &format!("{what}.{field}"))? };
            // SAFETY: the same struct, checked above.
            Ok(unsafe { std::slice::from_raw_parts(tracks.as_ptr().cast(), tracks.len()) })
        };
    let rows = tracks(on(MIMI_LAYOUT_GRID_ROWS_BIT), l.gridRows, l.gridRowCount, "gridRows")?;
    let columns = tracks(on(MIMI_LAYOUT_GRID_COLUMNS_BIT), l.gridColumns, l.gridColumnCount, "gridColumns")?;
    // SAFETY: the same struct, checked above.
    let info = unsafe { &*(l as *const MimiLayoutInfo).cast::<mitsuami_calls::sys::MimiLayoutInfo>() };
    let changes = mitsuami_calls::layout::changes(info, rows, columns, what)
        .map_err(|r| Error::of(&r.field, r.check, r.message))?;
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

/// Where a node was laid out, in points from its parent's top left (in a
/// scroll view, its content's; in a tab view, its page's), as of the last
/// layout (the end of the last turn). `mimiGetVisibleRect` says where it
/// shows in its window.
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
