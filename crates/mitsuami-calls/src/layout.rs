//! A [`Style`] as `mimiSetLayout` takes it.
//!
//! The other way from mitsuami-ffi's `mimiSetLayout` and `mimiGetLayout`.
//! What the C API has no value for is said in [`Laid::gaps`]: lengths that
//! are shares of the window, reversed directions, a track of its least
//! content (DESIGN.md §14, "What the API lacks today").

use mitsuami_model::style::{Align, Display, Edges, FlexDirection, GridPlacement, Justify, Position, Style, Track};
use mitsuami_model::units::{Length, Spacing};
use mitsuami_sys as sys;

/// A style as the C API takes it: the layout, its grid's tracks (which the
/// layout points to while it's set), and what didn't fit.
pub struct Laid {
    pub info: sys::MimiLayoutInfo,
    pub rows: Vec<sys::MimiTrack>,
    pub columns: Vec<sys::MimiTrack>,
    pub gaps: Vec<&'static str>,
}

impl Laid {
    /// The layout, pointing to its tracks: valid while `self` is.
    pub fn info(&self) -> sys::MimiLayoutInfo {
        let mut info = self.info;
        info.gridRows = self.rows.as_ptr();
        info.gridColumns = self.columns.as_ptr();
        info
    }
}

/// Every field a style sets, by its bit.
const ALL: sys::MimiLayoutFlags = sys::MIMI_LAYOUT_DIRECTION_BIT
    | sys::MIMI_LAYOUT_WRAP_BIT
    | sys::MIMI_LAYOUT_ROW_GAP_BIT
    | sys::MIMI_LAYOUT_COLUMN_GAP_BIT
    | sys::MIMI_LAYOUT_PADDING_BIT
    | sys::MIMI_LAYOUT_MARGIN_BIT
    | sys::MIMI_LAYOUT_WIDTH_BIT
    | sys::MIMI_LAYOUT_HEIGHT_BIT
    | sys::MIMI_LAYOUT_MIN_WIDTH_BIT
    | sys::MIMI_LAYOUT_MIN_HEIGHT_BIT
    | sys::MIMI_LAYOUT_MAX_WIDTH_BIT
    | sys::MIMI_LAYOUT_MAX_HEIGHT_BIT
    | sys::MIMI_LAYOUT_BASIS_BIT
    | sys::MIMI_LAYOUT_GROW_BIT
    | sys::MIMI_LAYOUT_SHRINK_BIT
    | sys::MIMI_LAYOUT_ALIGN_ITEMS_BIT
    | sys::MIMI_LAYOUT_ALIGN_SELF_BIT
    | sys::MIMI_LAYOUT_JUSTIFY_CONTENT_BIT
    | sys::MIMI_LAYOUT_POSITION_BIT
    | sys::MIMI_LAYOUT_HIDDEN_BIT
    | sys::MIMI_LAYOUT_GRID_ROW_BIT
    | sys::MIMI_LAYOUT_GRID_COLUMN_BIT
    | sys::MIMI_LAYOUT_ASPECT_RATIO_BIT
    | sys::MIMI_LAYOUT_JUSTIFY_SELF_BIT;

/// `style` as the C API takes it.
pub fn laid(style: &Style) -> Laid {
    let mut gaps = Vec::new();
    let mut length = |l: Length| length_of(l, &mut gaps);
    let s = style;
    let edges = |e: Edges, length: &mut dyn FnMut(Length) -> sys::MimiLength| sys::MimiEdges {
        top: length(e.top),
        end: length(e.end),
        bottom: length(e.bottom),
        start: length(e.start),
    };
    let padding = edges(s.padding, &mut length);
    let margin = edges(s.margin, &mut length);
    let inset = edges(s.inset, &mut length);
    let mut info = sys::MimiLayoutInfo {
        r#type: sys::MIMI_TYPE_LAYOUT_INFO,
        mask: ALL,
        direction: match s.flex_direction {
            FlexDirection::Column => sys::MIMI_LAYOUT_DIRECTION_COLUMN,
            FlexDirection::Row => sys::MIMI_LAYOUT_DIRECTION_ROW,
            FlexDirection::ColumnReverse => sys::MIMI_LAYOUT_DIRECTION_COLUMN,
            FlexDirection::RowReverse => sys::MIMI_LAYOUT_DIRECTION_ROW,
        },
        wrap: flag(s.flex_wrap),
        gap: length(s.row_gap),
        rowGap: length(s.row_gap),
        columnGap: length(s.column_gap),
        padding,
        margin,
        width: length(s.width),
        height: length(s.height),
        minWidth: length(s.min_width),
        minHeight: length(s.min_height),
        maxWidth: length(s.max_width),
        maxHeight: length(s.max_height),
        basis: length(s.flex_basis),
        grow: s.flex_grow,
        shrink: s.flex_shrink,
        alignItems: align_of(s.align_items),
        alignSelf: align_of(s.align_self),
        justifyContent: match s.justify_content {
            None => sys::MIMI_JUSTIFY_AUTO,
            Some(Justify::Start) => sys::MIMI_JUSTIFY_START,
            Some(Justify::End) => sys::MIMI_JUSTIFY_END,
            Some(Justify::Center) => sys::MIMI_JUSTIFY_CENTER,
            Some(Justify::Stretch) => sys::MIMI_JUSTIFY_STRETCH,
            Some(Justify::SpaceBetween) => sys::MIMI_JUSTIFY_SPACE_BETWEEN,
            Some(Justify::SpaceAround) => sys::MIMI_JUSTIFY_SPACE_AROUND,
            Some(Justify::SpaceEvenly) => sys::MIMI_JUSTIFY_SPACE_EVENLY,
        },
        position: match s.position {
            Position::Relative => sys::MIMI_POSITION_RELATIVE,
            Position::Absolute => sys::MIMI_POSITION_ABSOLUTE,
        },
        inset,
        hidden: flag(s.hidden || s.display == Display::None),
        gridRow: placement_of(s.grid_row),
        gridColumn: placement_of(s.grid_column),
        aspectRatio: s.aspect_ratio.unwrap_or(0.0),
        justifySelf: align_of(s.justify_self),
        ..Default::default()
    };
    let rows: Vec<_> = s.grid_template_rows.iter().map(|t| track_of(t, &mut gaps)).collect();
    let columns: Vec<_> = s.grid_template_columns.iter().map(|t| track_of(t, &mut gaps)).collect();
    info.gridRowCount = u32::try_from(rows.len()).unwrap_or(u32::MAX);
    info.gridColumnCount = u32::try_from(columns.len()).unwrap_or(u32::MAX);
    // Always: a node is a grid while it has tracks, so none takes a grid
    // that was back to a flex box.
    info.mask |= sys::MIMI_LAYOUT_GRID_ROWS_BIT | sys::MIMI_LAYOUT_GRID_COLUMNS_BIT;
    if s.display == Display::Grid && rows.is_empty() && columns.is_empty() {
        gaps.push("a grid with no tracks of its own");
    }
    if s.align_content.is_some() {
        gaps.push("a wrapped flex's line alignment (align-content)");
    }
    if matches!(s.flex_direction, FlexDirection::RowReverse | FlexDirection::ColumnReverse) {
        gaps.push("a reversed direction");
    }
    if s.display == Display::Block {
        gaps.push("block layout");
    }
    if s.scroll_x || s.scroll_y {
        gaps.push("a style's scrolling (a scroll view's, in C)");
    }
    Laid { info, rows, columns, gaps }
}

fn flag(on: bool) -> sys::MimiBool32 {
    if on { sys::MIMI_TRUE } else { sys::MIMI_FALSE }
}

fn length_of(length: Length, gaps: &mut Vec<&'static str>) -> sys::MimiLength {
    let of = |unit, value| sys::MimiLength { unit, value };
    match length {
        Length::Auto => of(sys::MIMI_LENGTH_UNIT_AUTO, 0.0),
        Length::Px(v) => of(sys::MIMI_LENGTH_UNIT_POINTS, v),
        Length::Token(spacing) => of(
            sys::MIMI_LENGTH_UNIT_SPACING,
            match spacing {
                Spacing::None => sys::MIMI_SPACING_NONE,
                Spacing::Xs => sys::MIMI_SPACING_XS,
                Spacing::Sm => sys::MIMI_SPACING_SM,
                Spacing::Md => sys::MIMI_SPACING_MD,
                Spacing::Lg => sys::MIMI_SPACING_LG,
                Spacing::Xl => sys::MIMI_SPACING_XL,
                Spacing::Indent => sys::MIMI_SPACING_INDENT,
            } as f32,
        ),
        Length::Percent(v) => of(sys::MIMI_LENGTH_UNIT_PERCENT, v),
        Length::Em(v) => of(sys::MIMI_LENGTH_UNIT_EM, v),
        Length::Rem(v) => of(sys::MIMI_LENGTH_UNIT_REM, v),
        Length::MaxContent => of(sys::MIMI_LENGTH_UNIT_MAX_CONTENT, 0.0),
        Length::Fr(v) => of(sys::MIMI_LENGTH_UNIT_FR, v),
        Length::Vw(_) | Length::Vh(_) | Length::Vmin(_) | Length::Vmax(_) => {
            gaps.push("a length that's a share of the window");
            of(sys::MIMI_LENGTH_UNIT_AUTO, 0.0)
        }
    }
}

fn align_of(align: Option<Align>) -> sys::MimiAlign {
    match align {
        None => sys::MIMI_ALIGN_AUTO,
        Some(Align::Start) => sys::MIMI_ALIGN_START,
        Some(Align::End) => sys::MIMI_ALIGN_END,
        Some(Align::Center) => sys::MIMI_ALIGN_CENTER,
        Some(Align::Stretch) => sys::MIMI_ALIGN_STRETCH,
        Some(Align::Baseline) => sys::MIMI_ALIGN_BASELINE,
    }
}

fn placement_of(at: GridPlacement) -> sys::MimiGridPlacement {
    sys::MimiGridPlacement { start: at.start.map_or(0, i32::from), span: at.span.map_or(0, u32::from) }
}

fn track_of(track: &Track, gaps: &mut Vec<&'static str>) -> sys::MimiTrack {
    let (min, max) = match track {
        Track::Size(length) => (*length, *length),
        Track::MinMax(min, max) => (*min, *max),
        Track::MaxContent => (Length::MaxContent, Length::MaxContent),
        Track::MinContent => {
            gaps.push("a track of its least content");
            (Length::Auto, Length::Auto)
        }
    };
    sys::MimiTrack { min: length_of(min, gaps), max: length_of(max, gaps) }
}
