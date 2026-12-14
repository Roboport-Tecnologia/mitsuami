//! Layout style: the CSS flexbox / grid property set, in abstract units.

use crate::units::Length;
use crate::widget::TextAlign;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Display {
    #[default]
    Flex,
    Grid,
    Block,
    /// Not laid out and not visible.
    None,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FlexDirection {
    Row,
    /// The default, as in React Native: app UIs stack vertically far more often.
    #[default]
    Column,
    RowReverse,
    ColumnReverse,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Start,
    End,
    Center,
    Stretch,
    Baseline,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Justify {
    Start,
    End,
    Center,
    Stretch,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Position {
    #[default]
    Relative,
    Absolute,
}

/// Layout direction. Styles use logical edges (`start` / `end`), so the same
/// style works for left-to-right and right-to-left locales.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextDirection {
    #[default]
    Inherit,
    Ltr,
    Rtl,
}

/// Four edges in logical order: inline start/end, block top/bottom.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Edges {
    pub start: Length,
    pub end: Length,
    pub top: Length,
    pub bottom: Length,
}

impl Edges {
    pub fn all(v: Length) -> Edges {
        Edges { start: v, end: v, top: v, bottom: v }
    }

    pub fn zero() -> Edges {
        Edges::all(Length::Px(0.0))
    }
}

/// Where an item sits on one grid axis.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GridPlacement {
    /// 1-based line to start at; negative counts from the end. `None` = auto-placed.
    pub start: Option<i16>,
    /// Number of tracks to span.
    pub span: Option<u16>,
}

impl GridPlacement {
    pub fn at(line: i16) -> GridPlacement {
        GridPlacement { start: Some(line), span: None }
    }

    pub fn span(tracks: u16) -> GridPlacement {
        GridPlacement { start: None, span: Some(tracks) }
    }

    pub fn at_span(line: i16, tracks: u16) -> GridPlacement {
        GridPlacement { start: Some(line), span: Some(tracks) }
    }
}

/// A grid track size: a length (`Fr` allowed), or a `minmax` pair.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Track {
    Size(Length),
    MinMax(Length, Length),
    MinContent,
    MaxContent,
}

impl From<Length> for Track {
    fn from(l: Length) -> Track {
        Track::Size(l)
    }
}

/// `repeat(3, 1.fr())`
pub fn repeat(count: usize, track: impl Into<Track>) -> Vec<Track> {
    vec![track.into(); count]
}

#[derive(Clone, Debug, PartialEq)]
pub struct Style {
    pub display: Display,
    /// Hidden nodes act like `display: none` but keep their `display`.
    pub hidden: bool,
    pub position: Position,
    pub direction: TextDirection,
    /// `Text` only: where its lines go, resolved against `direction`.
    pub text_align: Option<TextAlign>,
    /// Content may overflow along these axes and is scrolled natively.
    /// Set by `ScrollView`; also lets it shrink below its content size.
    pub scroll_x: bool,
    pub scroll_y: bool,
    pub inset: Edges,

    pub width: Length,
    pub height: Length,
    pub min_width: Length,
    pub min_height: Length,
    pub max_width: Length,
    pub max_height: Length,
    pub aspect_ratio: Option<f32>,

    pub margin: Edges,
    pub padding: Edges,

    pub flex_direction: FlexDirection,
    pub flex_wrap: bool,
    pub flex_grow: f32,
    pub flex_shrink: f32,
    pub flex_basis: Length,

    pub align_items: Option<Align>,
    pub align_self: Option<Align>,
    /// Alignment inside a grid cell along the inline axis.
    pub justify_self: Option<Align>,
    pub align_content: Option<Justify>,
    pub justify_content: Option<Justify>,
    pub row_gap: Length,
    pub column_gap: Length,

    pub grid_template_columns: Vec<Track>,
    pub grid_template_rows: Vec<Track>,
    pub grid_column: GridPlacement,
    pub grid_row: GridPlacement,
}

impl Default for Style {
    fn default() -> Style {
        Style {
            display: Display::Flex,
            hidden: false,
            position: Position::Relative,
            direction: TextDirection::Inherit,
            text_align: None,
            scroll_x: false,
            scroll_y: false,
            inset: Edges::default(),
            width: Length::Auto,
            height: Length::Auto,
            min_width: Length::Auto,
            min_height: Length::Auto,
            max_width: Length::Auto,
            max_height: Length::Auto,
            aspect_ratio: None,
            margin: Edges::zero(),
            padding: Edges::zero(),
            flex_direction: FlexDirection::Column,
            flex_wrap: false,
            flex_grow: 0.0,
            flex_shrink: 1.0,
            flex_basis: Length::Auto,
            align_items: None,
            align_self: None,
            justify_self: None,
            align_content: None,
            justify_content: None,
            row_gap: Length::Px(0.0),
            column_gap: Length::Px(0.0),
            grid_template_columns: Vec::new(),
            grid_template_rows: Vec::new(),
            grid_column: GridPlacement::default(),
            grid_row: GridPlacement::default(),
        }
    }
}

// ------------------------------------------------------------------ to Taffy

impl Style {
    /// Takes no space and is not shown.
    pub fn is_hidden(&self) -> bool {
        self.hidden || self.display == Display::None
    }
}

macro_rules! static_value {
    ($($t:ty),*) => {$(
        impl mitsuami_reactive::IntoValue<$t> for $t {
            fn into_value(self) -> mitsuami_reactive::Value<$t> {
                mitsuami_reactive::Value::Static(self)
            }
        }
    )*};
}

static_value!(Display, FlexDirection, Align, Justify, Position, TextDirection, GridPlacement);
