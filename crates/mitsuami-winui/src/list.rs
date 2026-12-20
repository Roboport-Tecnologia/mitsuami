//! `List` and `Table`: a XAML `ListView` whose items are the row keys
//! (boxed strings). WinUI has no table, so a table is built as Fluent apps
//! (File Explorer, Files) build one: the list view under a header row of
//! column buttons, each row's cells side by side at the columns' widths.
//!
//! The list view virtualises its containers: it realises `ListViewItem`s
//! for the rows in view (and its cache) and recycles them as rows scroll
//! away, raising `ContainerContentChanging` both times. We report the rows
//! realised (`RowShown`, `RowHidden`), comparing them with the rows
//! reported once the dispatcher is free (and at the end of each `apply`),
//! so a row whose container is recycled and realised again at once keeps
//! its state. Each container's content is a `Canvas` cell (the item
//! template's root) that holds the
//! row's host once the core sends it, and is as high as it, or the
//! estimate until then.
//!
//! XAML raises its events while it lays out, which can be inside our own
//! `apply` (`UpdateLayout`): handlers only touch the list's own data, XAML
//! objects, and emit.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;

use mitsuami_core::{
    ColumnData, ColumnSort, EventValue, ListStyle, NodeId, Point, Rect, RowDrop, RowKey, RowMoves, SelectionMode,
    SortOrder, UiEvent,
};
use windows_core::{EventRevoker, IInspectable, IUnknown, Interface};

use crate::backend::{Events, boxed};
use crate::bindings as w;
use crate::later;

mod edge;
mod mark;
mod track;
mod tree;

pub(crate) use tree::Tree;

type R<T> = windows_core::Result<T>;

/// The data format rows dragged within their list carry: a marker only,
/// as XAML reads a package's data asynchronously and a drag over the list
/// needs to know at once. The rows are kept here, from `DragItemsStarting`.
const ROW_FORMAT: &str = "br.com.roboport.mitsuami.row";

thread_local! {
    /// The rows being dragged within a list, and that list.
    static DRAGGED: RefCell<Option<(NodeId, Vec<RowKey>)>> = const { RefCell::new(None) };
}

/// Each container shows a `Canvas`, our cell: XAML creates it from the
/// item template (content set on a container directly is replaced by the
/// item when XAML prepares it).
const ITEM_TEMPLATE: &str =
    r#"<DataTemplate xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"><Canvas/></DataTemplate>"#;

/// Rows exactly as high as their cells, with nothing around them.
const ITEM_STYLE: &str = r#"<Style xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" TargetType="ListViewItem">
    <Setter Property="Padding" Value="0"/>
    <Setter Property="Margin" Value="0"/>
    <Setter Property="MinHeight" Value="0"/>
    <Setter Property="HorizontalContentAlignment" Value="Stretch"/>
    <Setter Property="VerticalContentAlignment" Value="Stretch"/>
</Style>"#;

/// A framed list: a card's border and background, which follow the theme.
/// Without `BasedOn`, the default style still gives the template (as for
/// `ITEM_STYLE`).
const FRAMED_STYLE: &str = r#"<Style xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" TargetType="ListView">
    <Setter Property="BorderThickness" Value="1"/>
    <Setter Property="BorderBrush" Value="{ThemeResource CardStrokeColorDefaultBrush}"/>
    <Setter Property="Background" Value="{ThemeResource CardBackgroundFillColorDefaultBrush}"/>
    <Setter Property="CornerRadius" Value="{ThemeResource ControlCornerRadius}"/>
</Style>"#;

/// A plain list: the default style's.
const PLAIN_STYLE: &str =
    r#"<Style xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" TargetType="ListView"/>"#;

/// The framed style's border, on each side.
const FRAME_BORDER: f32 = 1.0;

/// A framed table: the card's border and background around its header and
/// rows, which are in a `Grid`.
const FRAMED_TABLE_STYLE: &str = r#"<Style xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" TargetType="Grid">
    <Setter Property="BorderThickness" Value="1"/>
    <Setter Property="BorderBrush" Value="{ThemeResource CardStrokeColorDefaultBrush}"/>
    <Setter Property="Background" Value="{ThemeResource CardBackgroundFillColorDefaultBrush}"/>
    <Setter Property="CornerRadius" Value="{ThemeResource ControlCornerRadius}"/>
</Style>"#;

const PLAIN_TABLE_STYLE: &str =
    r#"<Style xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" TargetType="Grid"/>"#;

/// A table: its header above its rows.
const TABLE_ROOT: &str = r#"<Grid xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation">
    <Grid.RowDefinitions><RowDefinition Height="32"/><RowDefinition Height="*"/></Grid.RowDefinitions>
</Grid>"#;

/// The header row's height (`TABLE_ROOT`'s first row).
const HEADER_HEIGHT: f64 = 32.0;
/// A table's rows are at least as high as a `ListViewItem`
/// (`ListViewItemMinHeight`), which a list's rows are not held to.
const TABLE_ROW_MIN: f64 = 40.0;
/// Room at each side of a cell's content, as in a column header's title.
const CELL_PADDING: f64 = 12.0;
/// A column without a width, and the narrowest the user can make one.
const COLUMN_WIDTH: f64 = 120.0;
const COLUMN_MIN: f64 = 2.0 * CELL_PADDING + 16.0;
/// The gripper at a header's trailing edge that resizes its column.
const GRIPPER: f64 = 8.0;

/// How many rows a change must touch, at least, to replace a list's items
/// at once (`set_rows`): fewer keep their containers.
const REPLACE_ALL_FROM: usize = 64;

/// Glyphs of Segoe Fluent Icons: the sort's chevron, up or down.
const ASCENDING: &str = "\u{E70E}";
const DESCENDING: &str = "\u{E70D}";

/// A column's header: a borderless button with its title and the sort's
/// glyph, as Fluent tables have. The title is set as text, not markup: one
/// starting with `{` would be read as a markup extension, and fail.
fn header_markup() -> String {
    format!(
        r#"<Button xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" Background="Transparent" BorderThickness="0" CornerRadius="0" Padding="{CELL_PADDING},0,{CELL_PADDING},0" HorizontalContentAlignment="Stretch" VerticalContentAlignment="Center" HorizontalAlignment="Stretch" VerticalAlignment="Stretch">
    <Grid>
        <TextBlock TextTrimming="CharacterEllipsis" Margin="0,0,16,0" VerticalAlignment="Center"/>
        <FontIcon Glyph="" FontSize="10" HorizontalAlignment="Right" VerticalAlignment="Center"/>
    </Grid>
</Button>"#
    )
}

/// The gripper: transparent, but hit-testable, with the divider line down
/// its middle.
const GRIPPER_MARKUP: &str = r#"<Border xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" Background="Transparent">
    <Border Width="1" Margin="0,8,0,8" HorizontalAlignment="Center" Background="{ThemeResource DividerStrokeColorDefaultBrush}"/>
</Border>"#;

/// A cell: its row, and its column (a list's is 0).
type Slot = (RowKey, usize);

/// A table's header, and the column the gripper being dragged resizes.
struct Header {
    canvas: w::Canvas,
    /// Each column's button and the glyph in it, and its gripper.
    columns: Vec<(w::Button, w::FontIcon, w::Border)>,
    revokers: Vec<EventRevoker>,
    /// The column being resized, where the drag started and its width then.
    drag: Option<(usize, f64, f64)>,
}

#[derive(Default)]
struct Data {
    /// A table's header; none for a list.
    header: Option<Header>,
    /// Tables only: the columns as sent, the widths the user gave some,
    /// the columns' widths now (their cells' content's and padding), the
    /// widths last reported, the sort shown, and how far the rows are
    /// scrolled sideways (the header follows).
    columns: Vec<ColumnData>,
    resized: Vec<Option<f64>>,
    widths: Vec<f64>,
    reported: Vec<f32>,
    sort: Option<ColumnSort>,
    sideways: f64,
    rows: Vec<RowKey>,
    /// The objects in the view's `Items`, one per row.
    items: Vec<IInspectable>,
    index: HashMap<RowKey, usize>,
    /// The mounted hosts (a list's rows', a table's cells'), and their
    /// heights.
    hosts: HashMap<Slot, (NodeId, w::UIElement)>,
    /// One past the highest column hosted, which a row's hosts are looked
    /// up to (`row_hosts`): cells may come before their columns do.
    host_columns: usize,
    heights: HashMap<Slot, f64>,
    /// Tables with a column that fills its rows only: the shown rows'
    /// heights without those cells, as reported.
    bare_heights: HashMap<RowKey, f64>,
    /// The cells of the rows realised, with how many containers each is
    /// realised in.
    /// The row each container was last realised for.
    container_rows: HashMap<usize, RowKey>,
    /// The names given the containers (`name_rows`), by container.
    names: HashMap<usize, String>,
    cells: HashMap<RowKey, w::Canvas>,
    bound: HashMap<RowKey, usize>,
    /// The rows reported shown, and the selection last reported or set.
    shown: HashSet<RowKey>,
    selection: Vec<RowKey>,
    report_queued: bool,
    estimate: Option<f64>,
    /// Without the app's estimate: the first row measured.
    learned: Option<f64>,
    /// Each row's container's height as XAML last laid it out, its margins
    /// in, and how much higher than its cell a container was last: what a
    /// row takes in the list (`natural_height`).
    slots: HashMap<RowKey, f64>,
    extra: f64,
    /// The natural height last measured.
    natural: f64,
    mode: SelectionMode,
    /// XAML can't tell `Automatic` from `Plain`.
    style: Option<ListStyle>,
    /// The list's width, and the width last reported for rows.
    width: Option<f32>,
    row_width: Option<f32>,
    scroll: Option<w::IScrollViewer>,
    /// Scrolled to the end: it stays there as the rows realised there are
    /// measured (`keep_at_end`), until its rows change. The scrollable
    /// height last seen tells XAML's moves, as rows above the view are
    /// measured, from scrolls.
    at_end: bool,
    extent: f64,
    /// Where a row's content starts in its container: after the check box
    /// `ListViewItem`s show with multiple selection, else 0.
    inset: f64,
    /// Set while the backend changes the items or the selection: XAML
    /// reports selections in between (items removed) that aren't the
    /// user's.
    muted: bool,
    /// The rows' files, as the app gave them (`Prop::RowFiles`), and by row.
    files: Option<Vec<(RowKey, PathBuf)>>,
    file_of: HashMap<RowKey, PathBuf>,
    /// Where rows dragged within it can go (`Prop::RowMoves`).
    moves: Option<RowMoves>,
    /// Scrolls while its own rows are dragged near an edge.
    edge: edge::EdgeScroll,
    /// Shows where they'd land.
    mark: mark::DropMark,
    /// Follows the pointer between `DragOver`s.
    track: track::Tracker,
    /// A tree's: where its rows dragged land, and what resting over a
    /// folder does. A tree reports its rows' width itself.
    tree: Option<Rc<dyn tree::Landing>>,
}

impl Data {
    fn estimate(&self) -> f64 {
        self.estimate.or(self.learned).unwrap_or(32.0)
    }

    fn is_table(&self) -> bool {
        self.header.is_some()
    }

    fn is_tree(&self) -> bool {
        self.tree.is_some()
    }

    /// A row's cell height: as measured last (a table's highest cell's, and
    /// at least a `ListViewItem`'s height), else the estimate. Never 0
    /// while a new host waits for its height: rows above the view that
    /// shrank and grew back made XAML shift the offset to keep the rows in
    /// view still, a little further down every layout pass.
    fn height(&self, key: RowKey) -> f64 {
        if !self.is_table() {
            return self.heights.get(&(key, 0)).copied().unwrap_or_else(|| self.estimate());
        }
        let cells = (0..self.columns.len()).filter_map(|c| self.heights.get(&(key, c)).copied());
        cells.reduce(f64::max).unwrap_or_else(|| self.estimate()).max(TABLE_ROW_MIN)
    }

    /// A row's height without its cells that fill it, if it has any: its
    /// other cells' highest, and at least a `ListViewItem`'s height.
    fn bare_height(&self, key: RowKey) -> Option<f64> {
        if !self.columns.iter().any(|c| c.fills_row) {
            return None;
        }
        let others = self.columns.iter().enumerate().filter(|(_, c)| !c.fills_row);
        let cells = others.filter_map(|(column, _)| self.heights.get(&(key, column)).copied());
        Some(cells.fold(TABLE_ROW_MIN, f64::max))
    }

    /// The room at each side of a column's cells: none for one whose cells
    /// fill their rows.
    fn padding(&self, column: usize) -> f64 {
        if self.columns.get(column).is_some_and(|c| c.fills_row) { 0.0 } else { CELL_PADDING }
    }

    /// Where a table's column starts, in a row.
    fn column_x(&self, column: usize) -> f64 {
        self.widths.iter().take(column).sum()
    }

    /// How wide a table's rows are: its columns', or the list's if wider.
    fn rows_width(&self) -> f64 {
        let columns: f64 = self.widths.iter().sum();
        columns.max(self.available() as f64)
    }

    /// The room the rows' content has: the list's width, less a frame's
    /// border and the check box.
    fn available(&self) -> f32 {
        (self.inside() - self.inset as f32).max(0.0)
    }

    /// How high the list is with all its rows: as XAML laid out the
    /// containers of the rows it realised, the others as high as their
    /// cells and what their containers add, and the header and a frame's
    /// border.
    fn natural_height(&self) -> f64 {
        let border = if self.style.is_some_and(ListStyle::framed) { 2.0 * FRAME_BORDER as f64 } else { 0.0 };
        let header = if self.is_table() { HEADER_HEIGHT } else { 0.0 };
        let rows = self.rows.iter().map(|key| match self.slots.get(key) {
            Some(slot) => *slot,
            None => self.height(*key) + self.extra,
        });
        border + header + rows.sum::<f64>()
    }

    /// The list's width, less a frame's border.
    fn inside(&self) -> f32 {
        let border = if self.style.is_some_and(ListStyle::framed) { 2.0 * FRAME_BORDER } else { 0.0 };
        (self.width.unwrap_or(0.0) - border).max(0.0)
    }
}

/// Whether a scroll viewer is at the end of its content, with something to
/// scroll.
fn at_end(scroll: &w::IScrollViewer) -> bool {
    let end = scroll.ScrollableHeight().unwrap_or(0.0);
    end > 0.0 && scroll.VerticalOffset().unwrap_or(0.0) >= end - 0.5
}

/// Sizes a table's row cell, and places its cells' hosts: across at their
/// columns, each centred in the row's height.
fn place_row(d: &Data, key: RowKey) {
    let Some(cell) = d.cells.get(&key) else { return };
    let height = d.height(key);
    set_height(cell, height);
    if !d.is_table() {
        return;
    }
    if let Ok(fe) = cell.cast::<w::IFrameworkElement>() {
        _ = fe.SetWidth(d.rows_width());
    }
    for column in 0..d.columns.len() {
        let Some((_, host)) = d.hosts.get(&(key, column)) else { continue };
        let own = d.heights.get(&(key, column)).copied().unwrap_or(0.0);
        _ = w::Canvas::SetLeft(host, d.column_x(column) + d.padding(column));
        _ = w::Canvas::SetTop(host, ((height - own) / 2.0).round().max(0.0));
    }
}

/// Sizes a table's columns: each as wide as the user made it, or else the
/// app, or else the default; the ones that expand share what's left of
/// the table's width. Returns the widths their cells get if they changed.
fn size_columns(d: &mut Data) -> Option<Vec<f32>> {
    let mut widths: Vec<f64> = d
        .columns
        .iter()
        .zip(&d.resized)
        .map(|(c, resized)| resized.or(c.width.map(f64::from)).unwrap_or(COLUMN_WIDTH).max(COLUMN_MIN))
        .collect();
    let expanding: Vec<usize> = (0..widths.len()).filter(|i| d.columns[*i].expand && d.resized[*i].is_none()).collect();
    let left = d.available() as f64 - widths.iter().sum::<f64>();
    if left > 0.0 && !expanding.is_empty() {
        let share = (left / expanding.len() as f64).floor();
        for i in expanding {
            widths[i] += share;
        }
    }
    d.widths = widths;
    let cells: Vec<f32> = d.widths.iter().enumerate().map(|(c, w)| (w - 2.0 * d.padding(c)).max(0.0) as f32).collect();
    (cells != d.reported).then(|| {
        d.reported = cells.clone();
        cells
    })
}

/// Puts a table's header buttons and grippers over their columns (past
/// the rows' check boxes), moved with the rows' sideways scroll, and shows
/// the sort.
fn place_header(d: &Data) {
    let Some(header) = &d.header else { return };
    for (column, (button, icon, gripper)) in header.columns.iter().enumerate() {
        let (x, width) = (d.inset + d.column_x(column) - d.sideways, d.widths.get(column).copied().unwrap_or(0.0));
        if let Ok(fe) = button.cast::<w::IFrameworkElement>() {
            _ = fe.SetWidth(width);
            _ = fe.SetHeight(HEADER_HEIGHT);
        }
        _ = w::Canvas::SetLeft(button, x);
        if let Ok(fe) = gripper.cast::<w::IFrameworkElement>() {
            _ = fe.SetWidth(GRIPPER);
            _ = fe.SetHeight(HEADER_HEIGHT);
        }
        _ = w::Canvas::SetLeft(gripper, x + width - GRIPPER / 2.0);
        let glyph = match d.sort.filter(|s| s.column == column).map(|s| s.order) {
            Some(SortOrder::Ascending) => ASCENDING,
            Some(SortOrder::Descending) => DESCENDING,
            None => "",
        };
        _ = icon.cast::<w::IFontIcon>().and_then(|i| i.SetGlyph(glyph));
    }
    // The header shows only what's above the rows.
    if let Ok(clip) = w::RectangleGeometry::new() {
        let rect = w::Rect { x: 0.0, y: 0.0, width: d.inside(), height: HEADER_HEIGHT as f32 };
        if clip.cast::<w::IRectangleGeometry>().and_then(|g| g.SetRect(rect)).is_ok() {
            _ = header.canvas.cast::<w::IUIElement>().and_then(|e| e.SetClip(&clip));
        }
    }
}

/// Lays a table out again after its columns changed: the header, every
/// realised row, and the widths reported if they changed.
fn relayout(data: &Rc<RefCell<Data>>, events: &Events, id: NodeId) {
    let widths = {
        let mut d = data.borrow_mut();
        if !d.is_table() {
            return;
        }
        let widths = size_columns(&mut d);
        place_header(&d);
        for key in d.cells.keys().copied().collect::<Vec<_>>() {
            place_row(&d, key);
        }
        widths
    };
    if let Some(widths) = widths {
        events.emit(id, UiEvent::ColumnWidths(widths));
    }
}

/// The user pressed a column's header: sorts as tables do (the same column
/// the other way round, another one ascending), shows it and reports it.
fn press(data: &Rc<RefCell<Data>>, events: &Events, id: NodeId, column: usize) -> bool {
    let sort = {
        let mut d = data.borrow_mut();
        if !d.columns.get(column).is_some_and(|c| c.sortable) {
            return false;
        }
        let order = match d.sort {
            Some(sort) if sort.column == column => sort.order.reversed(),
            _ => SortOrder::Ascending,
        };
        let sort = ColumnSort { column, order };
        d.sort = Some(sort);
        place_header(&d);
        sort
    };
    events.emit(id, UiEvent::Changed(EventValue::Sort(sort)));
    true
}

pub(crate) struct List {
    pub view: w::ListView,
    /// A table's `Grid` of its header and the list view: the node's
    /// element. None for a list, whose element is the view.
    pub root: Option<w::Grid>,
    id: NodeId,
    events: Events,
    data: Rc<RefCell<Data>>,
    /// The scroll offset last reported.
    pub offset: Rc<Cell<Point>>,
    revokers: RefCell<Vec<EventRevoker>>,
}

/// The files dragging these rows carries: XAML's dragged items, which are
/// the selected rows when a selected row is dragged, else that row.
/// Where rows dragged within the list land: `RowMoves::target` of where
/// the pointer proposes, the rows in the list's order. `None`: refused.
fn drop_target(d: &Data, dragged: &[RowKey], proposed: RowDrop<RowKey>) -> Option<(Vec<RowKey>, RowDrop<RowKey>)> {
    let moves = d.moves?;
    let mut rows: Vec<RowKey> = dragged.iter().filter(|row| d.index.contains_key(row)).copied().collect();
    rows.sort_by_key(|row| d.index[row]);
    let to = moves.target(&rows, proposed)?;
    (!rows.is_empty()).then_some((rows, to))
}

/// Where a drag over the list proposes to drop: onto the row under the
/// pointer in its middle half, before it in its top quarter, before the
/// next row in its bottom quarter (at the end past the last row), and at
/// the end where no row is.
fn proposed(view: &w::ListView, d: &Data, at: w::Point, key: ItemKey) -> RowDrop<RowKey> {
    let Some((row, y, height)) = row_under(view, at, key) else { return RowDrop::End };
    let Some(index) = d.index.get(&row).copied() else { return RowDrop::End };
    if height <= 0.0 || (y >= height / 4.0 && y <= height * 3.0 / 4.0) {
        RowDrop::On(row)
    } else if y < height / 4.0 {
        RowDrop::Before(row)
    } else {
        d.rows.get(index + 1).map_or(RowDrop::End, |next| RowDrop::Before(*next))
    }
}

/// The row under a drag's pointer, at `at` in the list, the pointer's
/// height in it and the row's height. A drag's `OriginalSource` is the
/// list view itself, not the row under it, so the rows XAML has made are
/// each asked where they are. `key` reads an item's row: a list's item,
/// or a tree's node.
fn row_under(view: &w::ListView, at: w::Point, key: ItemKey) -> Option<(RowKey, f64, f64)> {
    container_under(view, at, key).map(|(row, _, y, height)| (row, y, height))
}

/// The container of the row under a drag's pointer, at `at` in the list,
/// with its row, and the pointer's height in it and its own.
fn container_under(view: &w::ListView, at: w::Point, key: ItemKey) -> Option<(RowKey, w::UIElement, f64, f64)> {
    let list = view.cast::<w::UIElement>().ok()?;
    let panel = view.cast::<w::IItemsControl>().ok()?.ItemsPanelRoot().ok()?;
    let mapping = view.cast::<w::IItemContainerMapping>().ok()?;
    let children = panel.cast::<w::IPanel>().ok()?.Children().ok()?;
    for container in (0..children.Size().unwrap_or(0)).filter_map(|i| children.GetAt(i).ok()) {
        let height = container.cast::<w::IFrameworkElement>().and_then(|e| e.ActualHeight()).unwrap_or(0.0);
        let top = container.TransformToVisual(&list).and_then(|t| t.TransformPoint(w::Point { x: 0.0, y: 0.0 }));
        let Ok(top) = top else { continue };
        let y = f64::from(at.y - top.y);
        if (0.0..height).contains(&y)
            && let Ok(item) = mapping.ItemFromContainer(&container.cast::<w::DependencyObject>().ok()?)
            && let Some(row) = key(&item)
        {
            return Some((row, container, y, height));
        }
    }
    None
}

/// Where a drop at `to` shows over the list (`mark`), the pointer over
/// the row in `under`, or below every row. A line starts at `line_x`:
/// a list's edge, the drop's level in a tree.
fn mark_for(
    view: &w::ListView,
    under: Option<(RowKey, w::UIElement, f64, f64)>,
    to: &RowDrop<RowKey>,
    line_x: f64,
) -> Option<mark::Mark> {
    let list = view.cast::<w::UIElement>().ok()?;
    let rect = |container: &w::UIElement| -> Option<(f64, f64, f64, f64)> {
        let at = container.TransformToVisual(&list).ok()?.TransformPoint(w::Point { x: 0.0, y: 0.0 }).ok()?;
        let fe = container.cast::<w::IFrameworkElement>().ok()?;
        Some((f64::from(at.x), f64::from(at.y), fe.ActualWidth().ok()?, fe.ActualHeight().ok()?))
    };
    let Some((row, container, _, _)) = under else {
        // Below the rows: under the last one there is.
        let panel = view.cast::<w::IItemsControl>().ok()?.ItemsPanelRoot().ok()?;
        let children = panel.cast::<w::IPanel>().ok()?.Children().ok()?;
        let bottom = (0..children.Size().unwrap_or(0))
            .filter_map(|i| children.GetAt(i).ok())
            .filter_map(|c| rect(&c))
            .map(|(_, y, _, height)| y + height)
            .fold(0.0, f64::max);
        return Some(mark::Mark::Line { x: line_x, y: bottom });
    };
    let (x, top, width, height) = rect(&container)?;
    Some(match to {
        // Only the middle of the row under the pointer drops onto it.
        RowDrop::On(r) if *r == row => mark::Mark::Ring { x, y: top, width, height },
        RowDrop::Before(r) if *r == row => mark::Mark::Line { x: line_x, y: top },
        // The next row, or the end of a folder or of the rows: under it.
        RowDrop::On(_) | RowDrop::Before(_) | RowDrop::End => mark::Mark::Line { x: line_x, y: top + height },
    })
}

/// Where the list's own rows dragged to `at` in it land, and where the
/// mark's line starts: a list's, or a tree's (`tree::Landing`).
fn landing(
    view: &w::ListView,
    d: &Data,
    dragged: &[RowKey],
    at: w::Point,
) -> Option<(Vec<RowKey>, RowDrop<RowKey>, f64)> {
    match &d.tree {
        Some(tree) => tree.target(view, d, dragged, at),
        None => drop_target(d, dragged, proposed(view, d, at, key_of)).map(|(rows, to)| (rows, to, 0.0)),
    }
}

/// Where the list's own rows dragged to `at` in it would land: the mark
/// shows it, and the list scrolls near its edges.
fn follow_drag(view: &w::ListView, data: &Rc<RefCell<Data>>, id: NodeId, at: w::Point) {
    let Some(dragged) = dragging(id) else { return };
    let Ok(list) = view.cast::<w::UIElement>() else { return };
    let (target, edge, drop_mark, tree) = {
        let d = data.borrow();
        let target = within(&list, at).then(|| landing(view, &d, &dragged, at)).flatten();
        (target, d.edge.clone(), d.mark.clone(), d.tree.clone())
    };
    if let Some(scroll) = view.cast().ok().and_then(|v| find_scroll_viewer(&v)) {
        edge.drag_at(&scroll, &list, at);
    }
    let under = container_under(view, at, key_of);
    if let Some(tree) = tree {
        tree.rest(target.as_ref().map(|(_, to, _)| to), under.as_ref().map(|(row, ..)| *row));
    }
    match target.and_then(|(_, to, x)| mark_for(view, under, &to, x)) {
        Some(shown) => drop_mark.show(&list, shown),
        None => _ = drop_mark.hide(),
    }
}

/// A drag of a list's or tree's own rows started, through `scroll`: XAML's
/// edge scrolling is off for it (`edge`), and the pointer is followed
/// (`track`).
fn start_following(data: &Rc<RefCell<Data>>, scroll: &w::IScrollViewer, follow: &track::Follow) {
    let (edge, track) = {
        let d = data.borrow();
        if d.moves.is_none() {
            return;
        }
        (d.edge.clone(), d.track.clone())
    };
    edge.hold(scroll);
    track.start(follow.clone());
}

/// A drag of the list's own rows dropped or ended.
fn end_drag(data: &Rc<RefCell<Data>>) {
    let (edge, drop_mark, track) = {
        let d = data.borrow();
        (d.edge.clone(), d.mark.clone(), d.track.clone())
    };
    track.stop();
    edge.release();
    _ = drop_mark.hide();
}

/// The rows of list `id` being dragged, if they are.
fn dragging(id: NodeId) -> Option<Vec<RowKey>> {
    DRAGGED.with(|d| d.borrow().clone()).filter(|(list, _)| *list == id).map(|(_, rows)| rows)
}

/// Whether `at` is inside `element`.
fn within(element: &w::UIElement, at: w::Point) -> bool {
    let Ok(fe) = element.cast::<w::IFrameworkElement>() else { return false };
    let (width, height) = (fe.ActualWidth().unwrap_or(0.0), fe.ActualHeight().unwrap_or(0.0));
    (0.0..width).contains(&f64::from(at.x)) && (0.0..height).contains(&f64::from(at.y))
}

/// Whether a drag over the list is its own rows', as `DragItemsStarting`
/// marked them.
fn own_drag(args: &w::DragEventArgs, id: NodeId) -> Option<Vec<RowKey>> {
    let marked = args.DataView().and_then(|v| v.Contains(ROW_FORMAT)).unwrap_or(false);
    let (list, rows) = DRAGGED.with(|d| d.borrow().clone())?;
    (marked && list == id).then_some(rows)
}

/// Fills a drag of `rows` out of list `id`'s (or tree's) item drag: a
/// marker for rows that move within it (`Prop::RowMoves`), kept here, and
/// the rows' files (`Prop::RowFiles`) as a copy. False when it carries
/// neither, and the drag is cancelled.
fn start_drag(d: &Data, id: NodeId, rows: Vec<RowKey>, package: &w::DataPackage) -> bool {
    let (paths, moves) = (files_of(d, &rows), d.moves.is_some());
    if paths.is_empty() && !moves {
        return false;
    }
    let mut operation = w::DataPackageOperation::None;
    if moves {
        // A tree takes its own rows as a copy (`Tree`'s `DragOver`); no
        // other app takes the marker.
        operation |= w::DataPackageOperation::Move | w::DataPackageOperation::Copy;
        DRAGGED.with(|d| *d.borrow_mut() = Some((id, rows)));
        // Asked for by no one: it only marks the drag as the list's.
        let marker = w::DataProviderHandler::new(|_| {});
        _ = package.SetDataProvider(ROW_FORMAT, &marker);
    }
    if paths.is_empty() {
        _ = package.SetRequestedOperation(operation);
        return true;
    }
    _ = package.SetRequestedOperation(operation | w::DataPackageOperation::Copy);
    let Ok(format) = w::StandardDataFormats::StorageItems() else { return true };
    let provider = w::DataProviderHandler::new(move |request| {
        if let Some(request) = request.as_ref() {
            provide_files(request, paths.clone());
        }
    });
    _ = package.SetDataProvider(&format.to_string(), &provider);
    true
}

fn files_of(d: &Data, rows: &[RowKey]) -> Vec<PathBuf> {
    rows.iter().filter_map(|row| d.file_of.get(row).cloned()).collect()
}

/// Gives the drop target the dragged files when it asks for them, as
/// storage items, which Explorer and other apps take: loading them is
/// asynchronous, so it happens on a thread of its own, and the request
/// waits (its deferral).
fn provide_files(request: &w::DataProviderRequest, paths: Vec<PathBuf>) {
    let (Ok(deferral), request) = (request.GetDeferral(), request.clone()) else { return };
    std::thread::spawn(move || {
        let com = unsafe { w::CoInitializeEx(std::ptr::null(), w::COINIT_MULTITHREADED as u32) }.is_ok();
        // Interfaces go in a vector as options (their default, null).
        let items: Vec<Option<w::IStorageItem>> = paths
            .iter()
            .filter_map(|path| {
                // The bindings take a path as `&str`: a name with an
                // unpaired surrogate (which NTFS allows) can't be given,
                // and a lossy one would name another file. It's left out.
                let name = path.to_str()?;
                if path.is_dir() {
                    w::StorageFolder::GetFolderFromPathAsync(name).and_then(|op| op.join()).ok()?.cast().ok()
                } else {
                    w::StorageFile::GetFileFromPathAsync(name).and_then(|op| op.join()).ok()?.cast().ok()
                }
            })
            .map(Some)
            .collect();
        let items: windows_collections::IVector<w::IStorageItem> = items.into();
        _ = items.cast::<IInspectable>().and_then(|items| request.SetData(&items));
        _ = deferral.Complete();
        if com {
            unsafe { w::CoUninitialize() };
        }
    });
}

fn identity(object: &impl Interface) -> usize {
    object.cast::<IUnknown>().map_or(0, |u| u.as_raw() as usize)
}

/// Reads the row of an item of a list view.
type ItemKey = fn(&IInspectable) -> Option<RowKey>;

fn key_of(item: &IInspectable) -> Option<RowKey> {
    item.cast::<w::IPropertyValue>().ok()?.GetString().ok()?.to_string().parse().ok().map(RowKey)
}

/// A container realised for a row (`key`, its item's), or put in the
/// recycle queue: the row's hosts go in its cell, or leave it.
fn container_changed(
    data: &Rc<RefCell<Data>>,
    events: &Events,
    id: NodeId,
    args: &w::IContainerContentChangingEventArgs,
    key: Option<RowKey>,
) {
    let (Ok(container), Some(key)) = (args.ItemContainer(), key) else { return };
    let recycled = args.InRecycleQueue().unwrap_or(false);
    let mut d = data.borrow_mut();
    let Some(cell) = container
        .cast::<w::IContentControl>()
        .and_then(|c| c.ContentTemplateRoot())
        .ok()
        .and_then(|root| root.cast::<w::Canvas>().ok())
    else {
        return;
    };
    // XAML may reuse a container without recycling it first: whatever row
    // it showed goes, either way.
    let container_key = identity(&container);
    let before = d.container_rows.remove(&container_key);
    if let Some(old) = before
        && (recycled || old != key)
    {
        release(&mut d, old, &cell);
    }
    // Shown again in the container that showed it (after a reset puts a
    // row back where it was): still bound once, or it would never be
    // reported hidden.
    let already = before == Some(key) && !recycled;
    if !recycled {
        let hosts: Vec<w::UIElement> = row_hosts(&d, key).cloned().collect();
        for host in hosts {
            if let Some(old) = d.cells.get(&key).filter(|c| **c != cell) {
                take_out(old, &host);
            }
            put_in(&cell, &host);
        }
        d.cells.insert(key, cell);
        place_row(&d, key);
        d.container_rows.insert(container_key, key);
        if !already {
            *d.bound.entry(key).or_default() += 1;
        }
    }
    queue_report(data, &mut d, events, id);
}

/// Removes an element from the panel it's in, if it's in `panel`.
fn take_out(panel: &w::Canvas, element: &w::UIElement) {
    let Ok(children) = panel.cast::<w::IPanel>().and_then(|p| p.Children()) else { return };
    let mut index = 0;
    if children.IndexOf(element, &mut index).unwrap_or(false) {
        _ = children.RemoveAt(index);
    }
}

fn put_in(panel: &w::Canvas, element: &w::UIElement) {
    if let Ok(children) = panel.cast::<w::IPanel>().and_then(|p| p.Children()) {
        let mut index = 0;
        if !children.IndexOf(element, &mut index).unwrap_or(false) {
            _ = children.Append(element);
        }
    }
}

fn set_height(cell: &w::Canvas, height: f64) {
    if let Ok(fe) = cell.cast::<w::IFrameworkElement>() {
        _ = fe.SetHeight(height);
    }
}

impl List {
    /// A list, or with `table` a table, whose columns come with
    /// `set_columns`.
    pub(crate) fn new(id: NodeId, events: Events, table: bool) -> R<List> {
        // XAML's own, not composed: a tree's is (`tree::rows`).
        let view = windows_core::factory::<w::ListView, windows_core::imp::IGenericFactory>()?.ActivateInstance()?;
        Self::with_view(view, id, events, table)
    }

    /// A list on a view of its own: a tree's, which makes its rows.
    fn with_view(view: w::ListView, id: NodeId, events: Events, table: bool) -> R<List> {
        let style: w::Style = w::XamlReader::Load(ITEM_STYLE)?.cast()?;
        view.cast::<w::IItemsControl>()?.SetItemContainerStyle(&style)?;
        let template: w::DataTemplate = w::XamlReader::Load(ITEM_TEMPLATE)?.cast()?;
        view.cast::<w::IItemsControl>()?.SetItemTemplate(&template)?;
        let data = Rc::new(RefCell::new(Data::default()));
        let mut revokers = Vec::new();

        revokers.push(view.cast::<w::IListViewBase>()?.ContainerContentChanging({
            let (data, events) = (data.clone(), events.clone());
            move |_, args| {
                if let Some(args) = args.as_ref().and_then(|a| a.cast::<w::IContainerContentChangingEventArgs>().ok()) {
                    let key = args.Item().ok().as_ref().and_then(key_of);
                    container_changed(&data, &events, id, &args, key);
                }
            }
        })?);

        revokers.push(view.cast::<w::ISelector>()?.SelectionChanged({
            let (data, events, view) = (data.clone(), events.clone(), view.clone());
            move |_, _| {
                if data.borrow().muted {
                    return;
                }
                let now = selected(&view, &data.borrow());
                let mut d = data.borrow_mut();
                if d.selection != now {
                    d.selection = now.clone();
                    drop(d);
                    events.emit(id, UiEvent::Changed(EventValue::Rows(now)));
                }
            }
        })?);

        // Double-click: the row under the pointer. Return: the selected
        // row, without Control or Alt, which leave it to a node's keys.
        revokers.push(view.cast::<w::IUIElement>()?.DoubleTapped({
            let (data, events, view) = (data.clone(), events.clone(), view.clone());
            move |_, args| {
                let source = args.as_ref().and_then(|a| a.cast::<w::IRoutedEventArgs>().ok()?.OriginalSource().ok());
                let key = source.and_then(|s| row_of_element(&view, &s));
                if let Some(key) = key.filter(|k| data.borrow().index.contains_key(k)) {
                    events.emit(id, UiEvent::RowActivated(key));
                }
            }
        })?);
        // Rows with files (`Prop::RowFiles`) drag them out, as a copy, and
        // rows that move within the list (`Prop::RowMoves`) carry a marker
        // for it; dragging is turned on once either is there.
        // Where its own rows dragged over it would land, followed as the
        // pointer moves (`track`): the mark, and the edge scrolling.
        let follow: track::Follow = Rc::new({
            let (data, view) = (data.clone(), view.clone());
            move |at| follow_drag(&view, &data, id, at)
        });
        revokers.push(view.cast::<w::IListViewBase>()?.DragItemsStarting({
            let (data, view) = (data.clone(), view.clone());
            move |_, args| {
                let Some(args) = args.as_ref() else { return };
                let rows: Vec<RowKey> = args
                    .Items()
                    .map(|items| (&items).into_iter().filter_map(|i| key_of(&i)).collect())
                    .unwrap_or_default();
                let Ok(package) = args.Data() else { return };
                if !start_drag(&data.borrow(), id, rows, &package) {
                    _ = args.SetCancel(true);
                    return;
                }
                if let Some(scroll) = view.cast().ok().and_then(|v| find_scroll_viewer(&v)) {
                    start_following(&data, &scroll, &follow);
                }
            }
        })?);
        // Its own rows dragged over it (`Prop::RowMoves`): they go where
        // `RowMoves::target` puts them. Always taken as a move: XAML raises
        // nothing where the pointer comes to rest, so a refusal would show
        // where it had been; the mark shows where they land, and a drop
        // where they land nowhere does nothing. Handled, XAML's own edge
        // scrolling is off too.
        revokers.push(view.cast::<w::IUIElement>()?.DragOver({
            let (data, view) = (data.clone(), view.clone());
            move |_, args| {
                let Some(args) = args.as_ref() else { return };
                if own_drag(args, id).is_none() {
                    return;
                }
                let Ok(list) = view.cast::<w::UIElement>() else { return };
                let Ok(at) = args.GetPosition(&list) else { return };
                _ = args.SetAcceptedOperation(w::DataPackageOperation::Move);
                _ = args.SetHandled(true);
                let track = data.borrow().track.clone();
                track.anchor(&list, at);
                follow_drag(&view, &data, id, at);
            }
        })?);
        revokers.push(view.cast::<w::IUIElement>()?.DragLeave({
            let (data, view) = (data.clone(), view.clone());
            move |_, args| {
                if let (Some(args), Ok(list)) = (args.as_ref(), view.cast::<w::UIElement>())
                    && mark::still_over(&list, args)
                {
                    return;
                }
                let d = data.borrow();
                d.edge.stop();
                _ = d.mark.hide();
            }
        })?);
        revokers.push(view.cast::<w::IListViewBase>()?.DragItemsCompleted({
            let data = data.clone();
            move |_, _| end_drag(&data)
        })?);
        revokers.push(view.cast::<w::IUIElement>()?.Drop({
            let (data, events, view) = (data.clone(), events.clone(), view.clone());
            move |_, args| {
                let Some(args) = args.as_ref() else { return };
                let Some(dragged) = own_drag(args, id) else { return };
                DRAGGED.with(|d| d.borrow_mut().take());
                end_drag(&data);
                let Some(at) = view.cast::<w::UIElement>().ok().and_then(|l| args.GetPosition(&l).ok()) else {
                    return;
                };
                let moved = landing(&view, &data.borrow(), &dragged, at).map(|(rows, to, _)| (rows, to));
                if let Some((rows, to)) = moved {
                    events.emit(id, UiEvent::RowsMoved { rows, to });
                }
                _ = args.SetHandled(true);
            }
        })?);
        revokers.push(view.cast::<w::IUIElement>()?.PreviewKeyDown({
            let (data, events, view) = (data.clone(), events.clone(), view.clone());
            move |_, args| {
                let Some(args) = args.as_ref().and_then(|a| a.cast::<w::IKeyRoutedEventArgs>().ok()) else { return };
                let held = |key: i32| unsafe { w::GetKeyState(key) } < 0;
                if args.Key().is_ok_and(|k| k == w::VirtualKey::Enter)
                    && !held(w::VK_CONTROL)
                    && !held(w::VK_MENU)
                    && let Some(key) = selected(&view, &data.borrow()).first()
                {
                    events.emit(id, UiEvent::RowActivated(*key));
                    _ = args.SetHandled(true);
                }
            }
        })?);

        let root = if table { Some(Self::table_parts(&view, &data)?) } else { None };
        Ok(List { view, root, id, events, data, offset: Rc::default(), revokers: RefCell::new(revokers) })
    }

    /// A table's `Grid`: its header, an empty canvas until the columns
    /// come, above the list view.
    fn table_parts(view: &w::ListView, data: &Rc<RefCell<Data>>) -> R<w::Grid> {
        let root: w::Grid = w::XamlReader::Load(TABLE_ROOT)?.cast()?;
        let canvas = w::Canvas::new()?;
        let children = root.cast::<w::IPanel>()?.Children()?;
        children.Append(&canvas.cast::<w::UIElement>()?)?;
        children.Append(&view.cast::<w::UIElement>()?)?;
        w::Grid::SetRow(&view.cast::<w::FrameworkElement>()?, 1)?;
        data.borrow_mut().header = Some(Header { canvas, columns: Vec::new(), revokers: Vec::new(), drag: None });
        Ok(root)
    }

    /// A table's columns: a header button each, which sorts by it if it's
    /// sortable, with a gripper at its trailing edge that resizes it.
    pub(crate) fn set_columns(&self, columns: &[ColumnData]) -> R<()> {
        let (id, events) = (self.id, self.events.clone());
        let canvas = {
            let mut d = self.data.borrow_mut();
            let Some(header) = d.header.as_mut() else { return Ok(()) };
            header.revokers.clear();
            header.columns.clear();
            header.drag = None;
            header.canvas.clone()
        };
        let children = canvas.cast::<w::IPanel>()?.Children()?;
        children.Clear()?;
        let mut parts = Vec::new();
        let mut revokers = Vec::new();
        for (column, data) in columns.iter().enumerate() {
            let button: w::Button = w::XamlReader::Load(&header_markup())?.cast()?;
            let content: w::Grid = button.cast::<w::IContentControl>()?.Content()?.cast()?;
            let inside = content.cast::<w::IPanel>()?.Children()?;
            inside.GetAt(0)?.cast::<w::ITextBlock>()?.SetText(&data.title)?;
            let icon: w::FontIcon = inside.GetAt(1)?.cast()?;
            w::AutomationProperties::SetName(&button.cast::<w::UIElement>()?, &data.title)?;
            revokers.push(button.cast::<w::IButtonBase>()?.Click({
                let (data, events) = (self.data.clone(), events.clone());
                move |_, _| {
                    press(&data, &events, id, column);
                }
            })?);
            let gripper: w::Border = w::XamlReader::Load(GRIPPER_MARKUP)?.cast()?;
            revokers.extend(self.resizes(&gripper, column)?);
            children.Append(&button.cast::<w::UIElement>()?)?;
            parts.push((button, icon, gripper));
        }
        // Over the buttons: a gripper straddles its column's edge, and the
        // next column's button took the half past it.
        for (_, _, gripper) in &parts {
            children.Append(&gripper.cast::<w::UIElement>()?)?;
        }
        {
            let mut d = self.data.borrow_mut();
            d.columns = columns.to_vec();
            d.resized = vec![None; columns.len()];
            d.sort = d.sort.filter(|s| columns.get(s.column).is_some_and(|c| c.sortable));
            let header = d.header.as_mut().expect("a table");
            header.columns = parts;
            header.revokers = revokers;
            // Which cells fill their rows may have changed.
            d.bare_heights.clear();
            for key in d.cells.keys().copied().collect::<Vec<_>>() {
                if let Some(bare) = d.bare_height(key) {
                    d.bare_heights.insert(key, bare);
                    self.events.emit(self.id, UiEvent::RowHeight(key, bare as f32));
                }
            }
        }
        relayout(&self.data, &self.events, self.id);
        Ok(())
    }

    /// Dragging a gripper resizes its column, as the Files app's do: the
    /// column keeps the width the user gave it from then on.
    fn resizes(&self, gripper: &w::Border, column: usize) -> R<Vec<EventRevoker>> {
        let element: w::IUIElement = gripper.cast()?;
        // The sizing cursor over it, as over the Files app's grippers and
        // Win32 list views' dividers. `ProtectedCursor` is meant for
        // subclasses, but the element takes it all the same.
        let cursor = w::InputSystemCursor::Create(w::InputSystemCursorShape::SizeWestEast)?;
        gripper.cast::<w::IUIElementProtected>()?.SetProtectedCursor(&cursor)?;
        let (id, events) = (self.id, self.events.clone());
        // Where the pointer is along the header, which doesn't move.
        let x = |data: &Rc<RefCell<Data>>, args: &windows_core::Ref<w::PointerRoutedEventArgs>| -> Option<f64> {
            let canvas: w::UIElement = data.borrow().header.as_ref()?.canvas.cast().ok()?;
            let args: w::IPointerRoutedEventArgs = args.as_ref()?.cast().ok()?;
            Some(args.GetCurrentPoint(&canvas).ok()?.cast::<w::IPointerPoint>().ok()?.Position().ok()?.x as f64)
        };
        let pressed = element.PointerPressed({
            let (data, element) = (self.data.clone(), element.clone());
            move |_, args| {
                let Some(start) = x(&data, &args) else { return };
                if let Some(pointer) =
                    args.as_ref().and_then(|a| a.cast::<w::IPointerRoutedEventArgs>().ok()?.Pointer().ok())
                {
                    _ = element.CapturePointer(&pointer);
                }
                let mut d = data.borrow_mut();
                let width = d.widths.get(column).copied().unwrap_or(COLUMN_WIDTH);
                if let Some(header) = d.header.as_mut() {
                    header.drag = Some((column, start, width));
                }
                if let Some(args) = args.as_ref().and_then(|a| a.cast::<w::IPointerRoutedEventArgs>().ok()) {
                    _ = args.SetHandled(true);
                }
            }
        })?;
        let moved = element.PointerMoved({
            let (data, events) = (self.data.clone(), events.clone());
            move |_, args| {
                let Some(now) = x(&data, &args) else { return };
                {
                    let mut d = data.borrow_mut();
                    let Some((column, start, width)) = d.header.as_ref().and_then(|h| h.drag) else { return };
                    let width = (width + now - start).max(COLUMN_MIN);
                    if let Some(resized) = d.resized.get_mut(column) {
                        *resized = Some(width);
                    }
                }
                relayout(&data, &events, id);
            }
        })?;
        // The drag ends with the button, or when the pointer's capture is
        // lost (Alt+Tab mid-drag, a cancelled touch): left running, hovering
        // the gripper went on resizing the column.
        let end = |data: Rc<RefCell<Data>>| {
            move |_: windows_core::Ref<IInspectable>, _: windows_core::Ref<w::PointerRoutedEventArgs>| {
                if let Some(header) = data.borrow_mut().header.as_mut() {
                    header.drag = None;
                }
            }
        };
        let released = element.PointerReleased(end(self.data.clone()))?;
        let lost = element.PointerCaptureLost(end(self.data.clone()))?;
        let cancelled = element.PointerCanceled(end(self.data.clone()))?;
        Ok(vec![pressed, moved, released, lost, cancelled])
    }

    pub(crate) fn columns(&self) -> Vec<ColumnData> {
        self.data.borrow().columns.clone()
    }

    /// Shows the sort in the header, without reporting it.
    pub(crate) fn set_sort(&self, sort: Option<ColumnSort>) {
        let mut d = self.data.borrow_mut();
        d.sort = sort;
        place_header(&d);
    }

    pub(crate) fn sort(&self) -> Option<ColumnSort> {
        self.data.borrow().sort
    }

    /// Presses a column's header, as a click does.
    pub(crate) fn press_header(&self, column: usize) -> bool {
        press(&self.data, &self.events, self.id, column)
    }

    pub(crate) fn is_table(&self) -> bool {
        self.data.borrow().is_table()
    }

    fn items(&self) -> R<w::ItemCollection> {
        self.view.cast::<w::IItemsControl>()?.Items()
    }

    /// The list view's own scroll viewer, from its template, once applied.
    pub(crate) fn scroll_viewer(&self) -> Option<w::IScrollViewer> {
        if let Some(scroll) = self.data.borrow().scroll.clone() {
            return Some(scroll);
        }
        let scroll = find_scroll_viewer(&self.view.cast().ok()?)?;
        // A table's columns can be wider than it: its rows scroll sideways,
        // and the header with them.
        let table = self.data.borrow().is_table();
        if table {
            _ = scroll.SetHorizontalScrollMode(w::ScrollMode::Enabled);
            _ = scroll.SetHorizontalScrollBarVisibility(w::ScrollBarVisibility::Auto);
        }
        let (events, last, id, data) = (self.events.clone(), self.offset.clone(), self.id, self.data.clone());
        if let Ok(revoker) = scroll.ViewChanged(move |sender, _| {
            if let Some(scroll) = sender.as_ref().and_then(|s| s.cast::<w::IScrollViewer>().ok()) {
                report_offset(&events, id, &last, &scroll, table);
                let mut d = data.borrow_mut();
                let extent = scroll.ScrollableHeight().unwrap_or(0.0);
                if at_end(&scroll) {
                    d.at_end = true;
                } else if extent == d.extent {
                    d.at_end = false;
                }
                d.extent = extent;
                drop(d);
                if table {
                    let mut d = data.borrow_mut();
                    d.sideways = scroll.HorizontalOffset().unwrap_or(0.0);
                    place_header(&d);
                }
            }
        }) {
            self.revokers.borrow_mut().push(revoker);
        }
        self.data.borrow_mut().scroll = Some(scroll.clone());
        Some(scroll)
    }

    /// New rows, as the fewest changes to the view's items: rows before and
    /// after the part that changed keep their containers. Selected rows
    /// that stayed stay selected; selected rows that went are reported.
    pub(crate) fn set_rows(&self, rows: Vec<RowKey>) -> R<()> {
        // Other rows: the end scrolled to was theirs.
        self.data.borrow_mut().at_end = false;
        let selected = self.data.borrow().selection.clone();
        let (prefix, removed, added) = {
            let d = self.data.borrow();
            let old = &d.rows;
            let prefix = old.iter().zip(&rows).take_while(|(a, b)| a == b).count();
            let suffix =
                old[prefix..].iter().rev().zip(rows[prefix..].iter().rev()).take_while(|(a, b)| a == b).count();
            (prefix, old.len() - prefix - suffix, rows[prefix..rows.len() - suffix].to_vec())
        };
        let new_items: Vec<IInspectable> = added.iter().map(|k| boxed(&k.0.to_string())).collect();
        // Most of a long list changed (a sort): replaced in one go. Item by
        // item, the view handles each change and each removal shifts the
        // rest, which took seconds for thousands of rows.
        let changed = removed + new_items.len();
        let replace_all = changed > REPLACE_ALL_FROM && changed > rows.len() / 2;
        let all = {
            let mut d = self.data.borrow_mut();
            d.items.splice(prefix..prefix + removed, new_items.iter().cloned());
            d.index = rows.iter().enumerate().map(|(i, r)| (*r, i)).collect();
            let index = std::mem::take(&mut d.index);
            d.heights.retain(|(k, _), _| index.contains_key(k));
            d.bare_heights.retain(|k, _| index.contains_key(k));
            d.slots.retain(|k, _| index.contains_key(k));
            d.index = index;
            d.rows = rows;
            replace_all.then(|| d.items.iter().cloned().map(Some).collect::<Vec<_>>())
        };
        let items = self.items()?;
        self.data.borrow_mut().muted = true;
        let spliced = (|| -> R<()> {
            if let Some(all) = &all {
                return items.ReplaceAll(all);
            }
            // From the end, so the rows still to go don't move.
            for i in (prefix..prefix + removed).rev() {
                items.RemoveAt(i as u32)?;
            }
            for (i, item) in new_items.iter().enumerate() {
                items.InsertAt((prefix + i) as u32, item)?;
            }
            Ok(())
        })();
        self.data.borrow_mut().muted = false;
        spliced?;
        let kept: Vec<RowKey> = {
            let d = self.data.borrow();
            selected.iter().copied().filter(|k| d.index.contains_key(k)).collect()
        };
        self.set_selected(&kept)?;
        if kept != selected {
            self.events.emit(self.id, UiEvent::Changed(EventValue::Rows(kept)));
        }
        Ok(())
    }

    /// Rows changed in one place: the view's items take just those rows,
    /// and only the rows after them move in the index. A splice that puts
    /// back a row it takes out moves it: that's `set_rows`' diff.
    pub(crate) fn splice_rows(&self, at: usize, remove: usize, insert: &[RowKey]) -> R<()> {
        let (end, moves) = {
            let rows = &self.data.borrow().rows;
            let end = (at + remove).min(rows.len());
            (end, mitsuami_core::command::splice_moves_rows(&rows[at..end], insert))
        };
        if moves {
            let mut rows = self.data.borrow().rows.clone();
            rows.splice(at..end, insert.iter().copied());
            return self.set_rows(rows);
        }
        // As in `set_rows`: the end scrolled to was other rows'.
        self.data.borrow_mut().at_end = false;
        let selected = self.data.borrow().selection.clone();
        let new_items: Vec<IInspectable> = insert.iter().map(|k| boxed(&k.0.to_string())).collect();
        // As in `set_rows`: most of a long list changed (rows given to an
        // empty one) goes in one go, not a change per row.
        let changed = (end - at) + new_items.len();
        let all = {
            let mut d = self.data.borrow_mut();
            let d = &mut *d;
            d.items.splice(at..end, new_items.iter().cloned());
            let gone: HashSet<RowKey> = d.rows.splice(at..end, insert.iter().copied()).collect();
            for key in &gone {
                d.index.remove(key);
                d.bare_heights.remove(key);
                d.slots.remove(key);
            }
            if !gone.is_empty() {
                d.heights.retain(|(k, _), _| !gone.contains(k));
            }
            let moved_to = if insert.len() == end - at { at + insert.len() } else { d.rows.len() };
            for (i, key) in d.rows[at..moved_to].iter().enumerate() {
                d.index.insert(*key, at + i);
            }
            let replace_all = changed > REPLACE_ALL_FROM && changed > d.rows.len() / 2;
            replace_all.then(|| d.items.iter().cloned().map(Some).collect::<Vec<_>>())
        };
        let items = self.items()?;
        self.data.borrow_mut().muted = true;
        let spliced = (|| -> R<()> {
            if let Some(all) = &all {
                return items.ReplaceAll(all);
            }
            // From the end, so the rows still to go don't move.
            for i in (at..end).rev() {
                items.RemoveAt(i as u32)?;
            }
            for (i, item) in new_items.iter().enumerate() {
                items.InsertAt((at + i) as u32, item)?;
            }
            Ok(())
        })();
        self.data.borrow_mut().muted = false;
        spliced?;
        let kept: Vec<RowKey> = {
            let d = self.data.borrow();
            selected.iter().copied().filter(|k| d.index.contains_key(k)).collect()
        };
        // Replacing every item (a Reset) clears the view's selection, so
        // it's shown again then, as `set_rows` does each time.
        if kept != selected || all.is_some() {
            self.set_selected(&kept)?;
        }
        if kept != selected {
            self.events.emit(self.id, UiEvent::Changed(EventValue::Rows(kept)));
        }
        Ok(())
    }

    /// XAML clears the selection when the mode changes, whichever way:
    /// report the rows it let go. Several rows are XAML's `Extended`, as
    /// File Explorer's: a click selects one row, and Ctrl- and Shift-clicks
    /// more. Its `Multiple` is a touch list's, a check box on every row
    /// that a click toggles.
    pub(crate) fn set_mode(&self, mode: SelectionMode) -> R<()> {
        self.data.borrow_mut().mode = mode;
        self.data.borrow_mut().muted = true;
        let set = self.view.cast::<w::IListViewBase>()?.SetSelectionMode(match mode {
            SelectionMode::None => w::ListViewSelectionMode::None,
            SelectionMode::Single => w::ListViewSelectionMode::Single,
            SelectionMode::Multiple => w::ListViewSelectionMode::Extended,
        });
        self.data.borrow_mut().muted = false;
        set?;
        let now = self.selected();
        let changed = {
            let mut d = self.data.borrow_mut();
            let changed = d.selection != now;
            d.selection = now.clone();
            changed
        };
        if changed {
            self.events.emit(self.id, UiEvent::Changed(EventValue::Rows(now)));
        }
        Ok(())
    }

    pub(crate) fn mode(&self) -> SelectionMode {
        self.data.borrow().mode
    }

    /// A framed list has a card's border; a framed table has it around its
    /// header and rows.
    pub(crate) fn set_style(&self, style: ListStyle) -> R<()> {
        match &self.root {
            Some(root) => {
                let markup = if style.framed() { FRAMED_TABLE_STYLE } else { PLAIN_TABLE_STYLE };
                let xaml: w::Style = w::XamlReader::Load(markup)?.cast()?;
                root.cast::<w::IFrameworkElement>()?.SetStyle(&xaml)?;
            }
            None => {
                let markup = if style.framed() { FRAMED_STYLE } else { PLAIN_STYLE };
                let xaml: w::Style = w::XamlReader::Load(markup)?.cast()?;
                self.view.cast::<w::IFrameworkElement>()?.SetStyle(&xaml)?;
            }
        }
        self.data.borrow_mut().style = Some(style);
        self.report_row_width();
        relayout(&self.data, &self.events, self.id);
        Ok(())
    }

    pub(crate) fn style(&self) -> Option<ListStyle> {
        self.data.borrow().style
    }

    /// The list's width: rows get it, less a frame's border.
    /// A table's columns follow its width.
    pub(crate) fn set_width(&self, width: f32) {
        self.data.borrow_mut().width = Some(width);
        self.report_row_width();
        relayout(&self.data, &self.events, self.id);
    }

    /// A table reports its columns' widths instead, and a tree its own.
    fn report_row_width(&self) {
        let mut d = self.data.borrow_mut();
        if d.width.is_none() || d.is_table() || d.is_tree() {
            return;
        }
        let row_width = d.available();
        if d.row_width.replace(row_width) != Some(row_width) {
            drop(d);
            self.events.emit(self.id, UiEvent::RowWidth(row_width));
        }
    }

    /// Selects rows without reporting it (`set_selected`).
    pub(crate) fn set_selected(&self, keys: &[RowKey]) -> R<()> {
        set_selected(&self.view, &self.data, keys)
    }

    pub(crate) fn selected(&self) -> Vec<RowKey> {
        selected(&self.view, &self.data.borrow())
    }

    /// Rows move within the list: it drags its rows, and takes their drops.
    pub(crate) fn set_moves(&self, moves: RowMoves) -> R<()> {
        self.data.borrow_mut().moves = Some(moves);
        self.view.cast::<w::IListViewBase>()?.SetCanDragItems(true)?;
        self.view.cast::<w::IUIElement>()?.SetAllowDrop(true)
    }

    /// What the app gave, which XAML can't give back.
    pub(crate) fn moves(&self) -> Option<RowMoves> {
        self.data.borrow().moves
    }

    /// A drag of `rows` dropped where the pointer proposed `to`, through
    /// the same targeting as a real drop: for tests, which can't start a
    /// drag.
    pub(crate) fn move_rows(&self, rows: &[RowKey], to: RowDrop<RowKey>) {
        let moved = drop_target(&self.data.borrow(), rows, to);
        if let Some((rows, to)) = moved {
            self.events.emit(self.id, UiEvent::RowsMoved { rows, to });
        }
    }

    pub(crate) fn set_row_files(&self, files: Vec<(RowKey, PathBuf)>) -> R<()> {
        let moves = self.data.borrow().moves.is_some();
        self.view.cast::<w::IListViewBase>()?.SetCanDragItems(moves || !files.is_empty())?;
        let mut data = self.data.borrow_mut();
        data.file_of = files.iter().cloned().collect();
        data.files = Some(files);
        Ok(())
    }

    pub(crate) fn row_files(&self) -> Option<Vec<(RowKey, PathBuf)>> {
        self.data.borrow().files.clone()
    }

    /// What dragging `row` carries: the rows XAML drags (the selection if
    /// the row is in it, else the row), as `DragItemsStarting` has them.
    pub(crate) fn dragged_files(&self, row: RowKey) -> Option<Vec<PathBuf>> {
        let selected = self.selected();
        let rows = if selected.contains(&row) { selected } else { vec![row] };
        let files = files_of(&self.data.borrow(), &rows);
        (!files.is_empty()).then_some(files)
    }

    /// Selects a row as the user would, reporting it.
    pub(crate) fn select(&self, key: RowKey) -> R<()> {
        self.set_selected(&[key])?;
        self.events.emit(self.id, UiEvent::Changed(EventValue::Rows(vec![key])));
        self.scroll_to_row(key)
    }

    /// Adds a row to the selection, as UI Automation's `AddToSelection`
    /// does, reporting it.
    pub(crate) fn add_to_selection(&self, key: RowKey) -> R<()> {
        let mut keys = self.selected();
        if !keys.contains(&key) {
            keys.push(key);
        }
        self.set_selected(&keys)?;
        self.events.emit(self.id, UiEvent::Changed(EventValue::Rows(self.selected())));
        self.scroll_to_row(key)
    }

    pub(crate) fn activate(&self, key: RowKey) {
        self.events.emit(self.id, UiEvent::RowActivated(key));
    }

    pub(crate) fn set_estimate(&self, height: f32) {
        self.data.borrow_mut().estimate = Some(height as f64);
    }

    pub(crate) fn estimate(&self) -> Option<f32> {
        self.data.borrow().estimate.map(|h| h as f32)
    }

    /// Hosts a mounted row, or a table's cell, in its row's cell if the
    /// row is realised.
    pub(crate) fn insert(&self, key: RowKey, column: usize, id: NodeId, host: w::UIElement) {
        let mut d = self.data.borrow_mut();
        d.hosts.insert((key, column), (id, host.clone()));
        d.host_columns = d.host_columns.max(column + 1);
        if let Some(cell) = d.cells.get(&key).cloned() {
            put_in(&cell, &host);
            place_row(&d, key);
        }
    }

    pub(crate) fn remove(&self, key: RowKey, column: usize) {
        let mut d = self.data.borrow_mut();
        if let Some((_, host)) = d.hosts.remove(&(key, column))
            && let Some(cell) = d.cells.get(&key).cloned()
        {
            take_out(&cell, &host);
            place_row(&d, key);
        }
    }

    /// A host's new height: its row follows (a table's is as high as its
    /// highest cell, which are centred in it), and without the app's
    /// estimate, the first row measured sets it.
    pub(crate) fn set_row_height(&self, key: RowKey, column: usize, height: f32) {
        let mut d = self.data.borrow_mut();
        let height = height as f64;
        d.heights.insert((key, column), height);
        if d.estimate.is_none() && d.learned.is_none() && height > 0.0 {
            d.learned = Some(height);
        }
        // The cells that fill the row follow the others.
        if let Some(bare) = d.bare_height(key)
            && d.bare_heights.insert(key, bare) != Some(bare)
        {
            self.events.emit(self.id, UiEvent::RowHeight(key, bare as f32));
        }
        place_row(&d, key);
    }

    pub(crate) fn scroll_to(&self, offset: Point) -> R<()> {
        let Some(scroll) = self.scroll_viewer() else { return Ok(()) };
        // To the end as the extent was when the scroll was asked for: laying
        // out realises rows there and moves it.
        let to_end = offset.y > 0.0 && offset.y as f64 >= scroll.ScrollableHeight()? - 0.5;
        let element: w::IUIElement = scroll.cast()?;
        element.UpdateLayout()?;
        let x = self.is_table().then_some(offset.x as f64);
        scroll.ChangeViewWithOptionalAnimation(x, Some(offset.y as f64), None, true)?;
        element.UpdateLayout()?;
        self.data.borrow_mut().at_end = to_end;
        self.keep_at_end(&scroll);
        report_offset(&self.events, self.id, &self.offset, &scroll, self.is_table());
        Ok(())
    }

    pub(crate) fn scroll_to_row(&self, key: RowKey) -> R<()> {
        let item = {
            let d = self.data.borrow();
            d.index.get(&key).map(|i| d.items[*i].clone())
        };
        if let Some(item) = item {
            self.view.cast::<w::IListViewBase>()?.ScrollIntoView(&item)?;
            self.view.cast::<w::IUIElement>()?.UpdateLayout()?;
            if let Some(scroll) = self.scroll_viewer() {
                report_offset(&self.events, self.id, &self.offset, &scroll, self.is_table());
            }
        }
        Ok(())
    }

    /// Lays the view out now, realising the containers of the rows in view,
    /// and reports the rows realised. XAML would at its next layout pass.
    pub(crate) fn layout(&self) {
        _ = self.view.cast::<w::IUIElement>().and_then(|e| e.UpdateLayout());
        self.measure_inset();
        measure_rows(&self.data, &self.events, self.id);
        if let Some(scroll) = self.scroll_viewer() {
            self.keep_at_end(&scroll);
            report_offset(&self.events, self.id, &self.offset, &scroll, self.is_table());
        }
        report(&self.data, &self.events, self.id);
    }

    /// XAML's extent counts rows it hasn't realised as high as those it
    /// has, so a scroll to the end stops where the estimate ended, and the
    /// rows realised there, measured, leave the last one past the bottom.
    /// The list follows the end until it's scrolled elsewhere or its rows
    /// change, as Qt's `positionViewAtEnd()` does.
    fn keep_at_end(&self, scroll: &w::IScrollViewer) {
        if !self.data.borrow().at_end || at_end(scroll) {
            return;
        }
        let end = scroll.ScrollableHeight().unwrap_or(0.0);
        _ = scroll.ChangeViewWithOptionalAnimation(None, Some(end), None, true);
        _ = self.view.cast::<w::IUIElement>().and_then(|e| e.UpdateLayout());
        measure_rows(&self.data, &self.events, self.id);
        self.data.borrow_mut().at_end = true;
    }

    /// How high the list is with all its rows.
    pub(crate) fn natural_height(&self) -> f32 {
        self.data.borrow().natural_height() as f32
    }

    /// Finds where rows' content starts in their containers, from a row
    /// realised: XAML's `ListViewItem` puts a check box before it with
    /// multiple selection. The header and columns (a list's rows' width)
    /// follow it. Where layout put it, not where it's drawn: a container
    /// realised with the check boxes showing slides its content in from
    /// the left, and the header followed it there and stayed.
    fn measure_inset(&self) {
        let inset = {
            let d = self.data.borrow();
            if d.is_tree() {
                return;
            }
            let Some((key, cell)) = d.cells.iter().next() else { return };
            let Some(item) = d.index.get(key).and_then(|i| d.items.get(*i)) else { return };
            let measured = (|| -> R<Option<f32>> {
                let container: w::UIElement =
                    self.view.cast::<w::IItemContainerMapping>()?.ContainerFromItem(item)?.cast()?;
                // Each element's slot in its parent, up to the container.
                // One not laid out yet has an empty slot: not measured.
                let (mut element, mut x): (w::DependencyObject, f32) = (cell.cast()?, 0.0);
                loop {
                    let slot = w::LayoutInformation::GetLayoutSlot(&element.cast::<w::FrameworkElement>()?)?;
                    if slot.width <= 0.0 {
                        return Ok(None);
                    }
                    x += slot.x;
                    let parent = w::VisualTreeHelper::GetParent(&element)?;
                    if parent.cast::<w::UIElement>()? == container {
                        return Ok(Some(x));
                    }
                    element = parent;
                }
            })();
            let Ok(Some(inset)) = measured else { return };
            f64::from(inset.max(0.0).round())
        };
        if std::mem::replace(&mut self.data.borrow_mut().inset, inset) != inset {
            self.report_row_width();
            relayout(&self.data, &self.events, self.id);
        }
    }

    pub(crate) fn scroll_offset(&self) -> Point {
        let Some(scroll) = self.scroll_viewer() else { return Point::ZERO };
        offset_of(&scroll, self.is_table())
    }

    /// Where the view put a row: its host's position in the scroll
    /// viewer's content, at the host's size. Measured from the content,
    /// not the view: XAML applies a scroll at its next layout, so right
    /// after one the view's transform and the offset disagree.
    pub(crate) fn row_rect(&self, host: &w::UIElement, size: Rect) -> Rect {
        let placed = self.placed(host);
        match placed {
            Some(y) => Rect::new(0.0, y.1, size.width(), size.height()),
            None => size,
        }
    }

    /// Where the table put a cell's host: its place in the scroll viewer's
    /// content, below the header, at the host's size.
    pub(crate) fn cell_rect(&self, host: &w::UIElement, size: Rect) -> Rect {
        match self.placed(host) {
            Some((x, y)) => Rect::new(x, y + HEADER_HEIGHT as f32, size.width(), size.height()),
            None => size,
        }
    }

    /// A host's position in the scroll viewer's content.
    fn placed(&self, host: &w::UIElement) -> Option<(f32, f32)> {
        let content = self.scroll_viewer()?.cast::<w::IContentControl>().ok()?.Content().ok()?;
        let content: w::UIElement = content.cast().ok()?;
        let point = host.cast::<w::IUIElement>().ok()?.TransformToVisual(&content).ok()?;
        let point = point.cast::<w::IGeneralTransform>().ok()?.TransformPoint(w::Point { x: 0.0, y: 0.0 }).ok()?;
        Some((point.x, point.y))
    }

    pub(crate) fn rows(&self) -> Vec<RowKey> {
        let count = self.items().and_then(|i| i.Size()).unwrap_or(0) as usize;
        let d = self.data.borrow();
        d.items.iter().take(count).filter_map(key_of).collect()
    }

    /// The hosted rows (a table's cells), in row order, then column order.
    pub(crate) fn children(&self) -> Vec<NodeId> {
        let d = self.data.borrow();
        let mut hosts: Vec<((usize, usize), NodeId)> =
            d.hosts.iter().filter_map(|((key, column), (id, _))| Some(((*d.index.get(key)?, *column), *id))).collect();
        hosts.sort();
        hosts.into_iter().map(|(_, id)| id).collect()
    }

    /// Whether the list view uses a key itself, ahead of a node's keys: it
    /// moves focus and the selection with the arrows, Home, End and the
    /// page keys (with Shift and Control too), selects with Space, and
    /// selects every row with Control+A. Return activates the selected
    /// row (our handler).
    pub(crate) fn uses(&self, shortcut: mitsuami_core::services::Shortcut) -> bool {
        use mitsuami_core::Key;
        let selects = self.mode() != SelectionMode::None;
        !shortcut.alt
            && match shortcut.key {
                Key::Up | Key::Down | Key::Home | Key::End | Key::PageUp | Key::PageDown => true,
                Key::Char(' ') => selects,
                Key::Char('a') => shortcut.primary && self.mode() == SelectionMode::Multiple,
                Key::Enter => !shortcut.primary && !self.selected().is_empty(),
                _ => false,
            }
    }

    /// Keyboard navigation: what the list view does with arrows, Home and
    /// End (move the selection and show it), Space (select) and Return
    /// (activate).
    pub(crate) fn key(&self, key: mitsuami_core::Key) -> R<bool> {
        use mitsuami_core::Key;
        let rows = self.data.borrow().rows.clone();
        let selected = self.selected();
        let current = selected.first().and_then(|k| rows.iter().position(|r| r == k));
        if key == Key::Enter {
            if let Some(row) = selected.first() {
                self.activate(*row);
            }
            return Ok(true);
        }
        // Space selects the focused row, which is where the selection
        // starts (or the first row) here; a multiple selection toggles it.
        if key == Key::Char(' ') {
            let Some(row) = selected.first().or(rows.first()).copied() else { return Ok(true) };
            let now = match self.mode() {
                SelectionMode::Multiple if selected.contains(&row) => {
                    selected.iter().copied().filter(|k| *k != row).collect()
                }
                SelectionMode::Multiple => [selected.clone(), vec![row]].concat(),
                _ => vec![row],
            };
            self.set_selected(&now)?;
            let now = self.selected();
            if now != selected {
                self.events.emit(self.id, UiEvent::Changed(EventValue::Rows(now)));
            }
            return Ok(true);
        }
        let last = rows.len().checked_sub(1);
        let next = match (key, current) {
            (Key::Home, _) | (Key::Down, None) => rows.first().map(|_| 0),
            (Key::End, _) | (Key::Up, None) => last,
            (Key::Up, Some(i)) => Some(i.saturating_sub(1)),
            (Key::Down, Some(i)) => Some((i + 1).min(last.unwrap_or(0))),
            _ => return Ok(false),
        };
        if let Some(row) = next.map(|i| rows[i]) {
            self.select(row)?;
        }
        Ok(true)
    }
}

/// A table's header holds its buttons' and grippers' handlers, which hold
/// the data the header is in (and a gripper's, the gripper): a cycle that
/// kept every destroyed table's rows, cells and header alive. It goes
/// with the list, outside the borrow, as revoking drops the handlers. A
/// drag of its rows ends with it too: its tracker's `follow` holds the
/// data, and with the handlers gone nothing else would stop its timer.
impl Drop for List {
    fn drop(&mut self) {
        end_drag(&self.data);
        let header = self.data.borrow_mut().header.take();
        drop(header);
    }
}

/// How far a list is scrolled: down, and a table's also sideways.
fn offset_of(scroll: &w::IScrollViewer, sideways: bool) -> Point {
    let x = if sideways { scroll.HorizontalOffset().unwrap_or(0.0) as f32 } else { 0.0 };
    Point::new(x, scroll.VerticalOffset().unwrap_or(0.0) as f32)
}

/// Reports a scroll offset once per change: XAML's `ViewChanged` arrives
/// after the change we made and reported.
fn report_offset(events: &Events, id: NodeId, last: &Cell<Point>, scroll: &w::IScrollViewer, sideways: bool) {
    let offset = offset_of(scroll, sideways);
    if last.replace(offset) != offset {
        events.emit(id, UiEvent::Scrolled(offset));
    }
}

/// Selects rows without reporting it: the selection it expects is set
/// first, so the view's `SelectionChanged` finds it reported.
fn set_selected(view: &w::ListView, data: &RefCell<Data>, keys: &[RowKey]) -> R<()> {
    let (indexes, items, mode) = {
        let mut d = data.borrow_mut();
        d.selection = keys.to_vec();
        let indexes: Vec<usize> = keys.iter().filter_map(|k| d.index.get(k).copied()).collect();
        // Already shown (every change of rows sets it again): a multiple
        // selection would be cleared and made again, row by row.
        let mut wanted = indexes.clone();
        wanted.sort_unstable();
        let wanted: Vec<RowKey> = wanted.iter().map(|i| d.rows[*i]).collect();
        if selected(view, &d) == wanted {
            return Ok(());
        }
        let items: Vec<IInspectable> = indexes.iter().map(|i| d.items[*i].clone()).collect();
        (indexes, items, d.mode)
    };
    data.borrow_mut().muted = true;
    let result = (|| -> R<()> {
        match mode {
            SelectionMode::None => Ok(()),
            SelectionMode::Single => {
                view.cast::<w::ISelector>()?.SetSelectedIndex(indexes.first().map_or(-1, |i| *i as i32))
            }
            SelectionMode::Multiple => {
                let selected = view.cast::<w::IListViewBase>()?.SelectedItems()?;
                selected.Clear()?;
                for item in &items {
                    selected.Append(item)?;
                }
                Ok(())
            }
        }
    })();
    data.borrow_mut().muted = false;
    result
}

fn selected(view: &w::ListView, d: &Data) -> Vec<RowKey> {
    match d.mode {
        SelectionMode::None => Vec::new(),
        SelectionMode::Single => {
            let index = view.cast::<w::ISelector>().and_then(|s| s.SelectedIndex()).unwrap_or(-1);
            usize::try_from(index).ok().and_then(|i| d.rows.get(i).copied()).into_iter().collect()
        }
        SelectionMode::Multiple => {
            let Ok(items) = view.cast::<w::IListViewBase>().and_then(|l| l.SelectedItems()) else { return Vec::new() };
            let mut keys: Vec<(usize, RowKey)> = (0..items.Size().unwrap_or(0))
                .filter_map(|i| key_of(&items.GetAt(i).ok()?))
                .filter_map(|k| Some((*d.index.get(&k)?, k)))
                .collect();
            keys.sort();
            keys.into_iter().map(|(_, k)| k).collect()
        }
    }
}

/// The row an element is in: up the visual tree to its container.
fn row_of_element(view: &w::ListView, element: &IInspectable) -> Option<RowKey> {
    container_of(view, element).map(|(_, row)| row)
}

/// The item container an element is in, up the visual tree, and its row.
fn container_of(view: &w::ListView, element: &IInspectable) -> Option<(w::DependencyObject, RowKey)> {
    let mut current: w::DependencyObject = element.cast().ok()?;
    loop {
        if current.cast::<w::SelectorItem>().is_ok() {
            let item = view.cast::<w::IItemContainerMapping>().ok()?.ItemFromContainer(&current).ok()?;
            return Some((current, key_of(&item)?));
        }
        current = w::VisualTreeHelper::GetParent(&current).ok()?;
    }
}

pub(crate) fn find_scroll_viewer(root: &w::DependencyObject) -> Option<w::IScrollViewer> {
    let mut queue = std::collections::VecDeque::from([root.clone()]);
    while let Some(node) = queue.pop_front() {
        if let Ok(scroll) = node.cast::<w::IScrollViewer>() {
            return Some(scroll);
        }
        for i in 0..w::VisualTreeHelper::GetChildrenCount(&node).unwrap_or(0) {
            if let Ok(child) = w::VisualTreeHelper::GetChild(&node, i) {
                queue.push_back(child);
            }
        }
    }
    None
}

/// A row's mounted hosts (a table's cells), looked up by column: scanning
/// every host for each container realised was slow in long lists.
fn row_hosts(d: &Data, key: RowKey) -> impl Iterator<Item = &w::UIElement> {
    (0..d.host_columns).filter_map(move |column| d.hosts.get(&(key, column)).map(|(_, host)| host))
}

/// A container lets go of a row: its host leaves the cell.
fn release(d: &mut Data, key: RowKey, cell: &w::Canvas) {
    for host in row_hosts(d, key) {
        take_out(cell, host);
    }
    if d.cells.get(&key) == Some(cell) {
        d.cells.remove(&key);
    }
    if let Some(count) = d.bound.get_mut(&key) {
        *count -= 1;
        if *count == 0 {
            d.bound.remove(&key);
        }
    }
}

/// Measures the realised rows' containers as XAML laid them out, margins
/// in: `ListViewItem`s add nothing to their cells (`ITEM_STYLE`), but a
/// tree's `TreeViewItem`s have margins and a least height of their own.
/// Reports `Remeasure` when the list's natural height changes.
fn measure_rows(data: &Rc<RefCell<Data>>, events: &Events, id: NodeId) {
    let mut d = data.borrow_mut();
    let cells: Vec<(RowKey, w::Canvas)> = d.cells.iter().map(|(k, c)| (*k, c.clone())).collect();
    for (key, cell) in cells {
        let Some(container) = container_of_cell(&cell).and_then(|c| c.cast::<w::FrameworkElement>().ok()) else {
            continue;
        };
        let Ok(slot) = w::LayoutInformation::GetLayoutSlot(&container) else { continue };
        // Not laid out yet.
        if slot.height <= 0.0 {
            continue;
        }
        let slot = f64::from(slot.height);
        d.extra = (slot - d.height(key)).max(0.0);
        d.slots.insert(key, slot);
    }
    let natural = d.natural_height();
    if std::mem::replace(&mut d.natural, natural) != natural {
        drop(d);
        events.emit(id, UiEvent::Remeasure);
    }
}

/// Reports the rows realised and let go since the last report.
fn report(data: &Rc<RefCell<Data>>, events: &Events, id: NodeId) {
    let mut d = data.borrow_mut();
    d.report_queued = false;
    let now: HashSet<RowKey> = d.bound.keys().copied().collect();
    let mut hidden: Vec<RowKey> = d.shown.difference(&now).copied().collect();
    let mut shown: Vec<RowKey> = now.difference(&d.shown).copied().collect();
    hidden.sort_by_key(|k| d.index.get(k).copied());
    shown.sort_by_key(|k| d.index.get(k).copied());
    d.shown = now;
    // Shown again, a row's height is reported again.
    for row in &hidden {
        d.bare_heights.remove(row);
    }
    drop(d);
    name_rows(data);
    for row in hidden {
        events.emit(id, UiEvent::RowHidden(row));
    }
    for row in shown {
        events.emit(id, UiEvent::RowShown(row));
    }
}

/// Names each realised row's container by the text in it, as the core's
/// tree names rows and as screen readers read native rows: XAML names a
/// container by its item, which is the row's key, so UI Automation read
/// SourceGit's branches and the examples' rows as "1", "2", "3".
fn name_rows(data: &Rc<RefCell<Data>>) {
    let cells: Vec<w::Canvas> = data.borrow().cells.values().cloned().collect();
    for cell in cells {
        let Some(container) = container_of_cell(&cell) else { continue };
        let name = text_in(&cell);
        let key = identity(&container);
        if data.borrow().names.get(&key) == Some(&name) {
            continue;
        }
        if w::AutomationProperties::SetName(&container, &name).is_ok() {
            data.borrow_mut().names.insert(key, name);
        }
    }
}

/// The container a row's cell is in: up the visual tree to its item.
fn container_of_cell(cell: &w::Canvas) -> Option<w::UIElement> {
    let mut at: w::DependencyObject = cell.cast().ok()?;
    loop {
        at = w::VisualTreeHelper::GetParent(&at).ok()?;
        if at.cast::<w::SelectorItem>().is_ok() {
            return at.cast().ok();
        }
    }
}

/// The text a row shows, its labels' in order, as assistive technology
/// reads them: a label's own accessible name where it has one (a label
/// cut off at its start or middle is named by its whole text), and
/// nothing of what's hidden from it.
fn text_in(cell: &w::Canvas) -> String {
    let mut parts = Vec::new();
    let mut stack: Vec<w::DependencyObject> = cell.cast().into_iter().collect();
    while let Some(node) = stack.pop() {
        let hidden = node.cast::<w::UIElement>().ok().is_some_and(|e| {
            w::AutomationProperties::GetAccessibilityView(&e).is_ok_and(|v| v == w::AccessibilityView::Raw)
        });
        if hidden {
            continue;
        }
        if let Ok(block) = node.cast::<w::ITextBlock>() {
            let named = node.cast::<w::UIElement>().ok().and_then(|e| w::AutomationProperties::GetName(&e).ok());
            let text = named.filter(|n| !n.is_empty()).or_else(|| block.Text().ok().map(|t| t.to_string()));
            parts.extend(text.filter(|t| !t.is_empty()));
            continue;
        }
        let count = w::VisualTreeHelper::GetChildrenCount(&node).unwrap_or(0);
        // Last first, so the first child comes off the stack first.
        for i in (0..count).rev() {
            if let Ok(child) = w::VisualTreeHelper::GetChild(&node, i) {
                stack.push(child);
            }
        }
    }
    parts.join(" ")
}

/// Reports once the dispatcher is free: a row whose container is recycled
/// and realised again in one layout pass is kept.
fn queue_report(data: &Rc<RefCell<Data>>, d: &mut Data, events: &Events, id: NodeId) {
    if d.report_queued {
        return;
    }
    d.report_queued = true;
    let Ok(queue) = w::DispatcherQueue::GetForCurrentThread() else { return };
    let (data, events) = (data.clone(), events.clone());
    let ticket = later::park_until(&queue, Box::new(move || report(&data, &events, id)) as Box<dyn FnOnce()>);
    later::on_ui_take(&queue, ticket, |report: Box<dyn FnOnce()>| report());
}
