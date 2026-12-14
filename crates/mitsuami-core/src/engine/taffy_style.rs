//! A [`Style`] as Taffy lays it out.

use taffy::style_helpers::{TaffyGridLine, TaffyGridSpan};

use crate::style::{Align, Display, Edges, FlexDirection, GridPlacement, Justify, Position, Style, Track};
use crate::units::{Length, ResolveContext, Resolved};

/// A style, as Taffy takes it.
pub(crate) trait ToTaffy {
    /// Resolves units and maps logical edges for the given direction.
    fn to_taffy(&self, cx: &ResolveContext<'_>, rtl: bool) -> taffy::Style;
}

fn dimension(l: Length, cx: &ResolveContext<'_>) -> taffy::Dimension {
    match l.resolve(cx) {
        Resolved::Length(v) => taffy::Dimension::length(v),
        Resolved::Percent(v) => taffy::Dimension::percent(v),
        Resolved::Fr(_) | Resolved::Auto => taffy::Dimension::auto(),
    }
}

fn lpa(l: Length, cx: &ResolveContext<'_>) -> taffy::LengthPercentageAuto {
    match l.resolve(cx) {
        Resolved::Length(v) => taffy::LengthPercentageAuto::length(v),
        Resolved::Percent(v) => taffy::LengthPercentageAuto::percent(v),
        Resolved::Fr(_) | Resolved::Auto => taffy::LengthPercentageAuto::auto(),
    }
}

fn lp(l: Length, cx: &ResolveContext<'_>) -> taffy::LengthPercentage {
    match l.resolve(cx) {
        Resolved::Length(v) => taffy::LengthPercentage::length(v),
        Resolved::Percent(v) => taffy::LengthPercentage::percent(v),
        Resolved::Fr(_) | Resolved::Auto => taffy::LengthPercentage::length(0.0),
    }
}

fn min_track(l: Length, cx: &ResolveContext<'_>) -> taffy::MinTrackSizingFunction {
    if l == Length::MaxContent {
        return taffy::MinTrackSizingFunction::max_content();
    }
    match l.resolve(cx) {
        Resolved::Length(v) => taffy::MinTrackSizingFunction::length(v),
        Resolved::Percent(v) => taffy::MinTrackSizingFunction::percent(v),
        Resolved::Fr(_) | Resolved::Auto => taffy::MinTrackSizingFunction::auto(),
    }
}

fn max_track(l: Length, cx: &ResolveContext<'_>) -> taffy::MaxTrackSizingFunction {
    if l == Length::MaxContent {
        return taffy::MaxTrackSizingFunction::max_content();
    }
    match l.resolve(cx) {
        Resolved::Length(v) => taffy::MaxTrackSizingFunction::length(v),
        Resolved::Percent(v) => taffy::MaxTrackSizingFunction::percent(v),
        Resolved::Fr(v) => taffy::MaxTrackSizingFunction::fr(v),
        Resolved::Auto => taffy::MaxTrackSizingFunction::auto(),
    }
}

fn track(t: Track, cx: &ResolveContext<'_>) -> taffy::TrackSizingFunction {
    match t {
        // `1fr` in CSS is `minmax(auto, 1fr)`.
        Track::Size(l) => taffy::MinMax { min: min_track(l, cx), max: max_track(l, cx) },
        Track::MinMax(min, max) => taffy::MinMax { min: min_track(min, cx), max: max_track(max, cx) },
        Track::MinContent => taffy::MinMax {
            min: taffy::MinTrackSizingFunction::min_content(),
            max: taffy::MaxTrackSizingFunction::min_content(),
        },
        Track::MaxContent => taffy::MinMax {
            min: taffy::MinTrackSizingFunction::max_content(),
            max: taffy::MaxTrackSizingFunction::max_content(),
        },
    }
}

fn placement(p: GridPlacement) -> taffy::Line<taffy::GridPlacement> {
    let start = match p.start {
        Some(line) => taffy::GridPlacement::from_line_index(line),
        None => taffy::GridPlacement::Auto,
    };
    let end = match p.span {
        Some(n) => taffy::GridPlacement::from_span(n),
        None => taffy::GridPlacement::Auto,
    };
    taffy::Line { start, end }
}

fn align_items(a: Align) -> taffy::AlignItems {
    match a {
        Align::Start => taffy::AlignItems::START,
        Align::End => taffy::AlignItems::END,
        Align::Center => taffy::AlignItems::CENTER,
        Align::Stretch => taffy::AlignItems::STRETCH,
        Align::Baseline => taffy::AlignItems::BASELINE,
    }
}

fn justify(j: Justify) -> taffy::JustifyContent {
    match j {
        Justify::Start => taffy::JustifyContent::START,
        Justify::End => taffy::JustifyContent::END,
        Justify::Center => taffy::JustifyContent::CENTER,
        Justify::Stretch => taffy::JustifyContent::STRETCH,
        Justify::SpaceBetween => taffy::JustifyContent::SPACE_BETWEEN,
        Justify::SpaceAround => taffy::JustifyContent::SPACE_AROUND,
        Justify::SpaceEvenly => taffy::JustifyContent::SPACE_EVENLY,
    }
}

impl ToTaffy for Style {
    fn to_taffy(&self, cx: &ResolveContext<'_>, rtl: bool) -> taffy::Style {
        let edges_lpa = |e: &Edges| {
            let (left, right) = if rtl { (e.end, e.start) } else { (e.start, e.end) };
            taffy::Rect { left: lpa(left, cx), right: lpa(right, cx), top: lpa(e.top, cx), bottom: lpa(e.bottom, cx) }
        };
        let edges_lp = |e: &Edges| {
            let (left, right) = if rtl { (e.end, e.start) } else { (e.start, e.end) };
            taffy::Rect { left: lp(left, cx), right: lp(right, cx), top: lp(e.top, cx), bottom: lp(e.bottom, cx) }
        };
        taffy::Style {
            display: match if self.hidden { Display::None } else { self.display } {
                Display::Flex => taffy::Display::Flex,
                Display::Grid => taffy::Display::Grid,
                Display::Block => taffy::Display::Block,
                Display::None => taffy::Display::None,
            },
            direction: if rtl { taffy::Direction::Rtl } else { taffy::Direction::Ltr },
            position: match self.position {
                Position::Relative => taffy::Position::Relative,
                Position::Absolute => taffy::Position::Absolute,
            },
            inset: edges_lpa(&self.inset),
            overflow: taffy::Point {
                x: if self.scroll_x { taffy::Overflow::Scroll } else { taffy::Overflow::Visible },
                y: if self.scroll_y { taffy::Overflow::Scroll } else { taffy::Overflow::Visible },
            },
            scrollbar_width: 0.0,
            size: taffy::Size { width: dimension(self.width, cx), height: dimension(self.height, cx) },
            min_size: taffy::Size { width: lpa(self.min_width, cx), height: lpa(self.min_height, cx) },
            max_size: taffy::Size { width: lpa(self.max_width, cx), height: lpa(self.max_height, cx) },
            aspect_ratio: self.aspect_ratio,
            margin: edges_lpa(&self.margin),
            padding: edges_lp(&self.padding),
            flex_direction: match self.flex_direction {
                FlexDirection::Row => taffy::FlexDirection::Row,
                FlexDirection::Column => taffy::FlexDirection::Column,
                FlexDirection::RowReverse => taffy::FlexDirection::RowReverse,
                FlexDirection::ColumnReverse => taffy::FlexDirection::ColumnReverse,
            },
            flex_wrap: if self.flex_wrap { taffy::FlexWrap::Wrap } else { taffy::FlexWrap::NoWrap },
            flex_grow: self.flex_grow,
            flex_shrink: self.flex_shrink,
            flex_basis: dimension(self.flex_basis, cx),
            align_items: self.align_items.map(align_items),
            align_self: self.align_self.map(align_items),
            justify_self: self.justify_self.map(align_items),
            align_content: self.align_content.map(justify),
            justify_content: self.justify_content.map(justify),
            gap: taffy::Size { width: lp(self.column_gap, cx), height: lp(self.row_gap, cx) },
            grid_template_columns: self
                .grid_template_columns
                .iter()
                .map(|t| taffy::GridTemplateComponent::Single(track(*t, cx)))
                .collect(),
            grid_template_rows: self
                .grid_template_rows
                .iter()
                .map(|t| taffy::GridTemplateComponent::Single(track(*t, cx)))
                .collect(),
            grid_column: placement(self.grid_column),
            grid_row: placement(self.grid_row),
            ..taffy::Style::default()
        }
    }
}
