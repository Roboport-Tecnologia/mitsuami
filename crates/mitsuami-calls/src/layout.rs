//! The table between a [`Style`] and a `MimiLayoutInfo`, both ways.
//!
//! One description per layout field and value: [`changes`] reads a
//! `MimiLayoutInfo` into changes to a style (mitsuami-ffi's `mimiSetLayout`),
//! and [`laid`] writes a style out as one (mitsuami-ffi's `mimiGetLayout`, and
//! a plug-in's views through the calls). Each enum's values are matched
//! both ways here, the model's side with no `_` arm, so a value the model
//! gains doesn't build until the C API has it, or this table says it's a
//! gap. What the C API has no value for is said in [`Laid::gaps`]: a
//! style's own scrolling, which C gives a scroll view.

use mitsuami_model::style::{Align, Display, Edges, FlexDirection, GridPlacement, Justify, Position, Style, Track};
use mitsuami_model::units::{Length, Spacing};
use mitsuami_sys as sys;

/// A field the C API can't take, as mitsuami-ffi reports it: the field's
/// path, what was checked, and why.
#[derive(Clone, Debug, PartialEq)]
pub struct Refusal {
    pub field: String,
    pub check: &'static str,
    pub message: String,
}

impl Refusal {
    fn of(field: &str, check: &'static str, message: impl Into<String>) -> Refusal {
        Refusal { field: field.to_string(), check, message: message.into() }
    }
}

/// Every field's bit.
pub const ALL_BITS: sys::MimiLayoutFlags = sys::MIMI_LAYOUT_DIRECTION_BIT
    | sys::MIMI_LAYOUT_WRAP_BIT
    | sys::MIMI_LAYOUT_GAP_BIT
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
    | sys::MIMI_LAYOUT_GRID_ROWS_BIT
    | sys::MIMI_LAYOUT_GRID_COLUMNS_BIT
    | sys::MIMI_LAYOUT_HIDDEN_BIT
    | sys::MIMI_LAYOUT_GRID_ROW_BIT
    | sys::MIMI_LAYOUT_GRID_COLUMN_BIT
    | sys::MIMI_LAYOUT_ASPECT_RATIO_BIT
    | sys::MIMI_LAYOUT_JUSTIFY_SELF_BIT
    | sys::MIMI_LAYOUT_DISPLAY_BIT
    | sys::MIMI_LAYOUT_ALIGN_CONTENT_BIT;

// Each enum both ways. The model's side matches with no `_` arm.

fn direction_value(direction: FlexDirection) -> sys::MimiLayoutDirection {
    match direction {
        FlexDirection::Column => sys::MIMI_LAYOUT_DIRECTION_COLUMN,
        FlexDirection::Row => sys::MIMI_LAYOUT_DIRECTION_ROW,
        FlexDirection::RowReverse => sys::MIMI_LAYOUT_DIRECTION_ROW_REVERSE,
        FlexDirection::ColumnReverse => sys::MIMI_LAYOUT_DIRECTION_COLUMN_REVERSE,
    }
}

fn direction(value: sys::MimiLayoutDirection, what: &str) -> Result<FlexDirection, Refusal> {
    [FlexDirection::Column, FlexDirection::Row, FlexDirection::RowReverse, FlexDirection::ColumnReverse]
        .into_iter()
        .find(|d| direction_value(*d) == value)
        .ok_or_else(|| Refusal::of(what, "enum", format!("{what} is {value}, which isn't a MimiLayoutDirection")))
}

fn align_value(align: Option<Align>) -> sys::MimiAlign {
    match align {
        None => sys::MIMI_ALIGN_AUTO,
        Some(Align::Start) => sys::MIMI_ALIGN_START,
        Some(Align::End) => sys::MIMI_ALIGN_END,
        Some(Align::Center) => sys::MIMI_ALIGN_CENTER,
        Some(Align::Stretch) => sys::MIMI_ALIGN_STRETCH,
        Some(Align::Baseline) => sys::MIMI_ALIGN_BASELINE,
    }
}

fn align(value: sys::MimiAlign, what: &str) -> Result<Option<Align>, Refusal> {
    [None, Some(Align::Start), Some(Align::End), Some(Align::Center), Some(Align::Stretch), Some(Align::Baseline)]
        .into_iter()
        .find(|a| align_value(*a) == value)
        .ok_or_else(|| Refusal::of(what, "enum", format!("{what} is {value}, which isn't a MimiAlign")))
}

fn justify_value(justify: Option<Justify>) -> sys::MimiJustify {
    match justify {
        None => sys::MIMI_JUSTIFY_AUTO,
        Some(Justify::Start) => sys::MIMI_JUSTIFY_START,
        Some(Justify::End) => sys::MIMI_JUSTIFY_END,
        Some(Justify::Center) => sys::MIMI_JUSTIFY_CENTER,
        Some(Justify::Stretch) => sys::MIMI_JUSTIFY_STRETCH,
        Some(Justify::SpaceBetween) => sys::MIMI_JUSTIFY_SPACE_BETWEEN,
        Some(Justify::SpaceAround) => sys::MIMI_JUSTIFY_SPACE_AROUND,
        Some(Justify::SpaceEvenly) => sys::MIMI_JUSTIFY_SPACE_EVENLY,
    }
}

fn justify(value: sys::MimiJustify, what: &str) -> Result<Option<Justify>, Refusal> {
    [
        None,
        Some(Justify::Start),
        Some(Justify::End),
        Some(Justify::Center),
        Some(Justify::Stretch),
        Some(Justify::SpaceBetween),
        Some(Justify::SpaceAround),
        Some(Justify::SpaceEvenly),
    ]
    .into_iter()
    .find(|j| justify_value(*j) == value)
    .ok_or_else(|| Refusal::of(what, "enum", format!("{what} is {value}, which isn't a MimiJustify")))
}

fn position_value(position: Position) -> sys::MimiPosition {
    match position {
        Position::Relative => sys::MIMI_POSITION_RELATIVE,
        Position::Absolute => sys::MIMI_POSITION_ABSOLUTE,
    }
}

fn position(value: sys::MimiPosition, what: &str) -> Result<Position, Refusal> {
    [Position::Relative, Position::Absolute]
        .into_iter()
        .find(|p| position_value(*p) == value)
        .ok_or_else(|| Refusal::of(what, "enum", format!("{what} is {value}, which isn't a MimiPosition")))
}

/// How a container lays out its children, as C has it: `None` is a flex
/// box's display, hidden (`hidden`).
fn display_value(display: Display) -> sys::MimiDisplay {
    match display {
        Display::Flex | Display::None => sys::MIMI_DISPLAY_FLEX,
        Display::Grid => sys::MIMI_DISPLAY_GRID,
        Display::Block => sys::MIMI_DISPLAY_BLOCK,
    }
}

fn display(value: sys::MimiDisplay, what: &str) -> Result<Display, Refusal> {
    [Display::Flex, Display::Grid, Display::Block]
        .into_iter()
        .find(|d| display_value(*d) == value)
        .ok_or_else(|| Refusal::of(what, "enum", format!("{what} is {value}, which isn't a MimiDisplay")))
}

fn spacing_value(spacing: Spacing) -> sys::MimiSpacing {
    match spacing {
        Spacing::None => sys::MIMI_SPACING_NONE,
        Spacing::Xs => sys::MIMI_SPACING_XS,
        Spacing::Sm => sys::MIMI_SPACING_SM,
        Spacing::Md => sys::MIMI_SPACING_MD,
        Spacing::Lg => sys::MIMI_SPACING_LG,
        Spacing::Xl => sys::MIMI_SPACING_XL,
        Spacing::Indent => sys::MIMI_SPACING_INDENT,
    }
}

const SPACINGS: [Spacing; 7] =
    [Spacing::None, Spacing::Xs, Spacing::Sm, Spacing::Md, Spacing::Lg, Spacing::Xl, Spacing::Indent];

/// A length as the C API has it, or the gap it is.
pub fn length_value(length: Length) -> Result<sys::MimiLength, &'static str> {
    let of = |unit, value| Ok(sys::MimiLength { unit, value });
    match length {
        Length::Auto => of(sys::MIMI_LENGTH_UNIT_AUTO, 0.0),
        Length::Px(v) => of(sys::MIMI_LENGTH_UNIT_POINTS, v),
        Length::Token(spacing) => of(sys::MIMI_LENGTH_UNIT_SPACING, spacing_value(spacing) as f32),
        Length::Percent(v) => of(sys::MIMI_LENGTH_UNIT_PERCENT, v),
        Length::Em(v) => of(sys::MIMI_LENGTH_UNIT_EM, v),
        Length::Rem(v) => of(sys::MIMI_LENGTH_UNIT_REM, v),
        Length::MaxContent => of(sys::MIMI_LENGTH_UNIT_MAX_CONTENT, 0.0),
        Length::Fr(v) => of(sys::MIMI_LENGTH_UNIT_FR, v),
        Length::Vw(v) => of(sys::MIMI_LENGTH_UNIT_VW, v),
        Length::Vh(v) => of(sys::MIMI_LENGTH_UNIT_VH, v),
        Length::Vmin(v) => of(sys::MIMI_LENGTH_UNIT_VMIN, v),
        Length::Vmax(v) => of(sys::MIMI_LENGTH_UNIT_VMAX, v),
    }
}

/// A C length as the model has it.
pub fn length(l: sys::MimiLength, what: &str) -> Result<Length, Refusal> {
    // NaN or an infinity would reach the layout, and every frame from it.
    if !l.value.is_finite() {
        return Err(Refusal::of(what, "finite", format!("{what} is {}: lengths are finite", l.value)));
    }
    Ok(match l.unit {
        sys::MIMI_LENGTH_UNIT_AUTO => Length::Auto,
        sys::MIMI_LENGTH_UNIT_POINTS => Length::Px(l.value),
        sys::MIMI_LENGTH_UNIT_SPACING => {
            Length::Token(SPACINGS.into_iter().find(|s| spacing_value(*s) as f32 == l.value).ok_or_else(|| {
                Refusal::of(what, "enum", format!("{what} is a spacing of {}, which isn't a MimiSpacing", l.value))
            })?)
        }
        sys::MIMI_LENGTH_UNIT_PERCENT => Length::Percent(l.value),
        sys::MIMI_LENGTH_UNIT_EM => Length::Em(l.value),
        sys::MIMI_LENGTH_UNIT_REM => Length::Rem(l.value),
        sys::MIMI_LENGTH_UNIT_MAX_CONTENT => Length::MaxContent,
        sys::MIMI_LENGTH_UNIT_FR => Length::Fr(l.value),
        sys::MIMI_LENGTH_UNIT_VW => Length::Vw(l.value),
        sys::MIMI_LENGTH_UNIT_VH => Length::Vh(l.value),
        sys::MIMI_LENGTH_UNIT_VMIN => Length::Vmin(l.value),
        sys::MIMI_LENGTH_UNIT_VMAX => Length::Vmax(l.value),
        sys::MIMI_LENGTH_UNIT_MIN_CONTENT => {
            return Err(Refusal::of(
                &format!("{what}.unit"),
                "min-content",
                format!("{what}.unit is MIMI_LENGTH_UNIT_MIN_CONTENT, which only a grid track takes"),
            ));
        }
        other => {
            return Err(Refusal::of(
                &format!("{what}.unit"),
                "enum",
                format!("{what}.unit is {other}, which isn't a MimiLengthUnit"),
            ));
        }
    })
}

fn edges(e: sys::MimiEdges, what: &str) -> Result<Edges, Refusal> {
    Ok(Edges {
        top: length(e.top, &format!("{what}.top"))?,
        end: length(e.end, &format!("{what}.end"))?,
        bottom: length(e.bottom, &format!("{what}.bottom"))?,
        start: length(e.start, &format!("{what}.start"))?,
    })
}

fn placement_value(at: GridPlacement) -> sys::MimiGridPlacement {
    sys::MimiGridPlacement { start: at.start.map_or(0, i32::from), span: at.span.map_or(0, u32::from) }
}

fn placement(at: sys::MimiGridPlacement, what: &str) -> Result<GridPlacement, Refusal> {
    let start = match at.start {
        0 => None,
        line => Some(
            i16::try_from(line)
                .map_err(|_| Refusal::of(what, "range", format!("{what}.start is {line}: a grid has fewer lines")))?,
        ),
    };
    let span = match at.span {
        0 => None,
        tracks => Some(
            u16::try_from(tracks)
                .map_err(|_| Refusal::of(what, "range", format!("{what}.span is {tracks}: a grid has fewer tracks")))?,
        ),
    };
    Ok(GridPlacement { start, span })
}

/// A grid's track as the C API has it, a size as its least and most, or
/// the gap it is.
pub fn track_value(track: &Track) -> Result<sys::MimiTrack, &'static str> {
    let (min, max) = match track {
        Track::Size(length) => (*length, *length),
        Track::MinMax(min, max) => (*min, *max),
        Track::MaxContent => (Length::MaxContent, Length::MaxContent),
        Track::MinContent => {
            let least = sys::MimiLength { unit: sys::MIMI_LENGTH_UNIT_MIN_CONTENT, value: 0.0 };
            return Ok(sys::MimiTrack { min: least, max: least });
        }
    };
    Ok(sys::MimiTrack { min: length_value(min)?, max: length_value(max)? })
}

fn track(t: &sys::MimiTrack, what: &str) -> Result<Track, Refusal> {
    let least = sys::MIMI_LENGTH_UNIT_MIN_CONTENT;
    match (t.min.unit, t.max.unit) {
        (a, b) if a == least && b == least => return Ok(Track::MinContent),
        (a, b) if a == least || b == least => {
            return Err(Refusal::of(
                what,
                "min-content",
                format!(
                    "{what} has MIMI_LENGTH_UNIT_MIN_CONTENT at one end: a track of its least content has it at both"
                ),
            ));
        }
        (sys::MIMI_LENGTH_UNIT_MAX_CONTENT, sys::MIMI_LENGTH_UNIT_MAX_CONTENT) => return Ok(Track::MaxContent),
        _ => {}
    }
    Ok(match (length(t.min, what)?, length(t.max, what)?) {
        // A fraction can't be a least size: `{fr, fr}` is CSS's plain
        // `1fr`, which starts from its content's least size.
        (Length::Fr(min), Length::Fr(max)) if min == max => Track::Size(Length::Fr(min)),
        (min, max) => Track::MinMax(min, max),
    })
}

fn finite(what: &str, value: f32) -> Result<f32, Refusal> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(Refusal::of(what, "finite", format!("{what} takes finite numbers, not {value}")))
    }
}

/// A change to a node's style.
pub type Change = Box<dyn Fn(&mut Style)>;

/// The changes `info` asks for, checked: the fields its `mask` names, each
/// named `what.<field>` in a refusal. `rows` and `columns` are its grid's
/// tracks, read by the caller from `gridRows` and `gridColumns`.
pub fn changes(
    info: &sys::MimiLayoutInfo,
    rows: &[sys::MimiTrack],
    columns: &[sys::MimiTrack],
    what: &str,
) -> Result<Vec<Change>, Refusal> {
    let l = info;
    let mask = l.mask;
    if mask & !ALL_BITS != 0 {
        return Err(Refusal::of(
            &format!("{what}.mask"),
            "bits",
            format!("{what}.mask has unknown bits {:#x}", mask & !ALL_BITS),
        ));
    }
    let on = |bit: sys::MimiLayoutFlags| mask & bit != 0;
    let field = |name: &str| format!("{what}.{name}");
    let mut changes: Vec<Change> = Vec::new();
    if on(sys::MIMI_LAYOUT_DIRECTION_BIT) {
        let direction = direction(l.direction, &field("direction"))?;
        changes.push(Box::new(move |s| s.flex_direction = direction));
    }
    if on(sys::MIMI_LAYOUT_WRAP_BIT) {
        let wrap = l.wrap != sys::MIMI_FALSE;
        changes.push(Box::new(move |s| s.flex_wrap = wrap));
    }
    if on(sys::MIMI_LAYOUT_GAP_BIT) {
        let gap = length(l.gap, &field("gap"))?;
        changes.push(Box::new(move |s| (s.row_gap, s.column_gap) = (gap, gap)));
    }
    if on(sys::MIMI_LAYOUT_ROW_GAP_BIT) {
        let gap = length(l.rowGap, &field("rowGap"))?;
        changes.push(Box::new(move |s| s.row_gap = gap));
    }
    if on(sys::MIMI_LAYOUT_COLUMN_GAP_BIT) {
        let gap = length(l.columnGap, &field("columnGap"))?;
        changes.push(Box::new(move |s| s.column_gap = gap));
    }
    if on(sys::MIMI_LAYOUT_PADDING_BIT) {
        let padding = edges(l.padding, &field("padding"))?;
        changes.push(Box::new(move |s| s.padding = padding));
    }
    if on(sys::MIMI_LAYOUT_MARGIN_BIT) {
        let margin = edges(l.margin, &field("margin"))?;
        changes.push(Box::new(move |s| s.margin = margin));
    }
    macro_rules! size {
        ($bit:ident, $field:ident, $style:ident) => {
            if on(sys::$bit) {
                let value = length(l.$field, &field(stringify!($field)))?;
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
    if on(sys::MIMI_LAYOUT_GROW_BIT) {
        let grow = finite(&field("grow"), l.grow)?.max(0.0);
        changes.push(Box::new(move |s| s.flex_grow = grow));
    }
    if on(sys::MIMI_LAYOUT_SHRINK_BIT) {
        let shrink = finite(&field("shrink"), l.shrink)?.max(0.0);
        changes.push(Box::new(move |s| s.flex_shrink = shrink));
    }
    if on(sys::MIMI_LAYOUT_ALIGN_ITEMS_BIT) {
        let value = align(l.alignItems, &field("alignItems"))?;
        changes.push(Box::new(move |s| s.align_items = value));
    }
    if on(sys::MIMI_LAYOUT_ALIGN_SELF_BIT) {
        let value = align(l.alignSelf, &field("alignSelf"))?;
        changes.push(Box::new(move |s| s.align_self = value));
    }
    if on(sys::MIMI_LAYOUT_JUSTIFY_CONTENT_BIT) {
        let value = justify(l.justifyContent, &field("justifyContent"))?;
        changes.push(Box::new(move |s| s.justify_content = value));
    }
    if on(sys::MIMI_LAYOUT_POSITION_BIT) {
        let position = position(l.position, &field("position"))?;
        let inset = edges(l.inset, &field("inset"))?;
        changes.push(Box::new(move |s| (s.position, s.inset) = (position, inset)));
    }
    if on(sys::MIMI_LAYOUT_GRID_ROWS_BIT) {
        let what = field("gridRows");
        let rows = rows.iter().map(|t| track(t, &what)).collect::<Result<Vec<_>, _>>()?;
        changes.push(Box::new(move |s| {
            s.display = Display::Grid;
            s.grid_template_rows = rows.clone();
            ungrid(s);
        }));
    }
    if on(sys::MIMI_LAYOUT_GRID_COLUMNS_BIT) {
        let what = field("gridColumns");
        let columns = columns.iter().map(|t| track(t, &what)).collect::<Result<Vec<_>, _>>()?;
        changes.push(Box::new(move |s| {
            s.display = Display::Grid;
            s.grid_template_columns = columns.clone();
            ungrid(s);
        }));
    }
    if on(sys::MIMI_LAYOUT_GRID_ROW_BIT) {
        let at = placement(l.gridRow, &field("gridRow"))?;
        changes.push(Box::new(move |s| s.grid_row = at));
    }
    if on(sys::MIMI_LAYOUT_GRID_COLUMN_BIT) {
        let at = placement(l.gridColumn, &field("gridColumn"))?;
        changes.push(Box::new(move |s| s.grid_column = at));
    }
    if on(sys::MIMI_LAYOUT_ASPECT_RATIO_BIT) {
        let what = field("aspectRatio");
        let ratio = finite(&what, l.aspectRatio)?;
        if ratio < 0.0 {
            return Err(Refusal::of(
                &what,
                "negative",
                format!("{what} is negative: a width over a height, or 0 for none"),
            ));
        }
        let ratio = (ratio > 0.0).then_some(ratio);
        changes.push(Box::new(move |s| s.aspect_ratio = ratio));
    }
    if on(sys::MIMI_LAYOUT_JUSTIFY_SELF_BIT) {
        let value = align(l.justifySelf, &field("justifySelf"))?;
        changes.push(Box::new(move |s| s.justify_self = value));
    }
    if on(sys::MIMI_LAYOUT_HIDDEN_BIT) {
        let hidden = l.hidden != sys::MIMI_FALSE;
        changes.push(Box::new(move |s| s.hidden = hidden));
    }
    if on(sys::MIMI_LAYOUT_ALIGN_CONTENT_BIT) {
        let value = justify(l.alignContent, &field("alignContent"))?;
        changes.push(Box::new(move |s| s.align_content = value));
    }
    // After the tracks, which make it a grid or a flex box: said, it wins.
    if on(sys::MIMI_LAYOUT_DISPLAY_BIT) {
        let display = display(l.display, &field("display"))?;
        changes.push(Box::new(move |s| s.display = display));
    }
    Ok(changes)
}

/// A grid with no tracks left is a flex box again: C has no other way
/// back from a grid, which a Rust style has (its `display`).
fn ungrid(s: &mut Style) {
    if s.grid_template_rows.is_empty() && s.grid_template_columns.is_empty() {
        s.display = Display::Flex;
    }
}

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

/// `style` as the C API takes it: every field, its `mask` naming each but
/// `gap` (`rowGap` and `columnGap` are set apart). A grid's tracks are in
/// `rows` and `columns`, which the info points to only through
/// [`Laid::info`].
pub fn laid(style: &Style) -> Laid {
    let mut gaps = Vec::new();
    let s = style;
    let mut length = |l: Length| {
        length_value(l).unwrap_or_else(|gap| {
            gaps.push(gap);
            sys::MimiLength { unit: sys::MIMI_LENGTH_UNIT_AUTO, value: 0.0 }
        })
    };
    let mut edges = |e: Edges| sys::MimiEdges {
        top: length(e.top),
        end: length(e.end),
        bottom: length(e.bottom),
        start: length(e.start),
    };
    let (padding, margin, inset) = (edges(s.padding), edges(s.margin), edges(s.inset));
    let mut info = sys::MimiLayoutInfo {
        r#type: sys::MIMI_TYPE_LAYOUT_INFO,
        mask: ALL_BITS & !sys::MIMI_LAYOUT_GAP_BIT,
        direction: direction_value(s.flex_direction),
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
        alignItems: align_value(s.align_items),
        alignSelf: align_value(s.align_self),
        justifyContent: justify_value(s.justify_content),
        position: position_value(s.position),
        inset,
        hidden: flag(s.hidden || s.display == Display::None),
        gridRow: placement_value(s.grid_row),
        gridColumn: placement_value(s.grid_column),
        aspectRatio: s.aspect_ratio.unwrap_or(0.0),
        justifySelf: align_value(s.justify_self),
        display: display_value(s.display),
        alignContent: justify_value(s.align_content),
        ..Default::default()
    };
    let mut tracks = |all: &[Track]| -> Vec<sys::MimiTrack> {
        all.iter()
            .map(|t| {
                let auto = sys::MimiLength { unit: sys::MIMI_LENGTH_UNIT_AUTO, value: 0.0 };
                match track_value(t) {
                    // C refuses the whole layout for one track it can't lay
                    // out: that track is auto, so the grid still lands.
                    Ok(t) if !(t.min.value.is_finite() && t.max.value.is_finite()) => {
                        gaps.push(NOT_FINITE);
                        sys::MimiTrack { min: auto, max: auto }
                    }
                    Ok(t) => t,
                    Err(gap) => {
                        gaps.push(gap);
                        sys::MimiTrack { min: auto, max: auto }
                    }
                }
            })
            .collect()
    };
    let rows = tracks(&s.grid_template_rows);
    let columns = tracks(&s.grid_template_columns);
    info.gridRowCount = u32::try_from(rows.len()).unwrap_or(u32::MAX);
    info.gridColumnCount = u32::try_from(columns.len()).unwrap_or(u32::MAX);
    // C refuses the whole layout for one value it can't lay out (NaN, an
    // infinity, a negative ratio), where the core hands it to Taffy as it
    // is: that field is left out, so the rest of the style lands.
    let finite = |l: &sys::MimiLength| l.value.is_finite();
    let all_finite = |e: &sys::MimiEdges| [e.top, e.end, e.bottom, e.start].iter().all(finite);
    let bad = [
        (sys::MIMI_LAYOUT_ROW_GAP_BIT, !finite(&info.rowGap), NOT_FINITE),
        (sys::MIMI_LAYOUT_COLUMN_GAP_BIT, !finite(&info.columnGap), NOT_FINITE),
        (sys::MIMI_LAYOUT_PADDING_BIT, !all_finite(&info.padding), NOT_FINITE),
        (sys::MIMI_LAYOUT_MARGIN_BIT, !all_finite(&info.margin), NOT_FINITE),
        (sys::MIMI_LAYOUT_POSITION_BIT, !all_finite(&info.inset), NOT_FINITE),
        (sys::MIMI_LAYOUT_WIDTH_BIT, !finite(&info.width), NOT_FINITE),
        (sys::MIMI_LAYOUT_HEIGHT_BIT, !finite(&info.height), NOT_FINITE),
        (sys::MIMI_LAYOUT_MIN_WIDTH_BIT, !finite(&info.minWidth), NOT_FINITE),
        (sys::MIMI_LAYOUT_MIN_HEIGHT_BIT, !finite(&info.minHeight), NOT_FINITE),
        (sys::MIMI_LAYOUT_MAX_WIDTH_BIT, !finite(&info.maxWidth), NOT_FINITE),
        (sys::MIMI_LAYOUT_MAX_HEIGHT_BIT, !finite(&info.maxHeight), NOT_FINITE),
        (sys::MIMI_LAYOUT_BASIS_BIT, !finite(&info.basis), NOT_FINITE),
        (sys::MIMI_LAYOUT_GROW_BIT, !info.grow.is_finite(), "a style's flex grow that isn't finite (left out)"),
        (sys::MIMI_LAYOUT_SHRINK_BIT, !info.shrink.is_finite(), "a style's flex shrink that isn't finite (left out)"),
        (
            sys::MIMI_LAYOUT_ASPECT_RATIO_BIT,
            !(info.aspectRatio.is_finite() && info.aspectRatio >= 0.0),
            "a style's aspect ratio that's negative or not finite (left out)",
        ),
    ];
    for (bit, bad, gap) in bad {
        if bad {
            info.mask &= !bit;
            gaps.push(gap);
        }
    }
    if s.scroll_x || s.scroll_y {
        gaps.push("a style's scrolling (a scroll view's, in C)");
    }
    Laid { info, rows, columns, gaps }
}

/// A length that isn't finite, which C refuses.
const NOT_FINITE: &str = "a style's length that isn't finite (left out)";

fn flag(on: bool) -> sys::MimiBool32 {
    if on { sys::MIMI_TRUE } else { sys::MIMI_FALSE }
}
