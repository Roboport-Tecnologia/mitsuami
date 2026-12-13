//! Grid: `cargo run -p mitsuami --example grid`.
//!
//! - A form: labels in a column as wide as the widest, fields taking the
//!   rest, each pair on its own row.
//! - Cells placed by line and span: a heading across the whole grid, a
//!   tile two rows tall, a tile placed from the end.
//! - A playground: widen a tile across one to three columns, and the
//!   others flow around it.
//!
//! A grid is the core's layout, not a native control: it looks and lays
//! out the same on every platform, and has no platform option.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use mitsuami::prelude::*;

fn heading(text: &str) -> impl View {
    Text::new(text.to_string()).text_style(TextStyle::Headline)
}

/// Labels and fields: the first column as wide as its widest label, the
/// second the rest.
fn form() -> impl View {
    let label = |text: &str| Text::new(text.to_string()).align_self(Align::Center);
    Column::new().gap(Spacing::Md).children((
        heading("A form"),
        Grid::new().columns([Track::MaxContent, Track::from(1.fr())]).gap(Spacing::Sm).children((
            label("Name"),
            TextInput::new().a11y_label("Name"),
            label("Email address"),
            TextInput::new().a11y_label("Email address"),
            label("Role"),
            Select::new("Role").options(vec!["Reader".to_string(), "Editor".into(), "Owner".into()]),
        )),
    ))
}

/// A tile, the platform's own card, named for where it goes.
fn tile(text: &str) -> Group {
    Group::new().child(Text::new(text.to_string()))
}

/// Cells placed by line and span: lines count from 1, and from the end
/// when negative; a span is how many tracks a cell takes.
fn placed() -> impl View {
    Column::new().gap(Spacing::Md).children((
        heading("Placed by line and span"),
        Grid::new()
            .columns([1.fr(), 1.fr(), 1.fr()])
            .rows([Track::MaxContent, Track::from(60.px()), Track::from(60.px())])
            .gap(Spacing::Sm)
            .children((
                tile("Across all three columns").grid_column(GridPlacement::span(3)),
                tile("Two rows tall").grid_row(GridPlacement::span(2)),
                tile("Next in the flow"),
                tile("In the last column").grid_column(GridPlacement::at(-2)),
                tile("Under it, in the flow"),
            )),
    ))
}

/// A tile widened across one to three columns, the others flowing around.
fn playground() -> impl View {
    let span = signal(1.0);
    Column::new().gap(Spacing::Md).children((
        heading("Try it"),
        Slider::new("Columns the first tile takes").range(1.0, 3.0).step(1.0).bind(span),
        Grid::new().columns([1.fr(), 1.fr(), 1.fr()]).gap(Spacing::Sm).children((
            tile("Widened").grid_column(move || GridPlacement::span(span.get() as u16)),
            tile("Two"),
            tile("Three"),
            tile("Four"),
            tile("Five"),
        )),
    ))
}

pub fn page() -> impl View {
    Column::new().padding(Spacing::Xl).gap(Spacing::Xl).children((form(), placed(), playground()))
}

fn main() {
    App::new().window("Grid", WindowSize::FitHeight(560.0), page).run();
}
