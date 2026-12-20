//! Tables: the platform's own table control, with columns, whose cells the
//! app builds as the platform shows their rows.

use std::cell::Cell;
use std::rc::Rc;

use mitsuami::core::{RowStore, Sort, SortOrder, Table, TableColumn, View, WidgetKind};
use mitsuami::reactive::{Owner, Signal, signal, watch};

use super::*;

/// Which way a table is sorted.
pub type MimiSortOrder = i32;
pub const MIMI_SORT_ORDER_ASCENDING: MimiSortOrder = 0;
pub const MIMI_SORT_ORDER_DESCENDING: MimiSortOrder = 1;
/// Unsorted, as a table starts: `mimiSetTableSort`'s column is passed over.
pub const MIMI_SORT_ORDER_NONE: MimiSortOrder = 2;

/// What a table's column does.
pub type MimiTableColumnFlags = MimiFlags64;
/// It takes the room the table has past its columns' widths, shared with
/// the other columns that do: a file's name, say.
pub const MIMI_TABLE_COLUMN_EXPAND_BIT: MimiTableColumnFlags = 0x1;
/// Its cells fill their row, without the platform's padding: as wide as
/// the column and as high as the row (a commit graph whose lines join from
/// row to row).
pub const MIMI_TABLE_COLUMN_FILLS_ROW_BIT: MimiTableColumnFlags = 0x2;
/// Pressing its header sorts the table by it:
/// `MIMI_TYPE_EVENT_DATA_TABLE_SORT_CHANGED`.
pub const MIMI_TABLE_COLUMN_SORTABLE_BIT: MimiTableColumnFlags = 0x4;

/// One of a table's columns.
#[repr(C)]
pub struct MimiTableColumn {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// Its header's title; `mimiSetTableColumnTitle` changes it.
    pub title: *const c_char,
    /// How wide it starts, in points; 0: as wide as the platform makes a
    /// column. The user can resize it, as the platform lets them.
    pub width: f32,
    pub flags: MimiTableColumnFlags,
}

/// Builds a cell's content as the platform shows its row, as
/// `PFN_mimiBuildRowCallback` builds a list's row: `cell` is the table's
/// own container for it, and `column` its column's index. `userData` is
/// the table's.
pub type PFN_mimiBuildCellCallback =
    Option<unsafe extern "C" fn(table: MimiNode, cell: MimiNode, key: MimiRowKey, column: u32, userData: *mut c_void)>;

/// What `mimiCreateTable` makes. Chain a `MimiLayoutInfo` on `next` to lay
/// it out from the start.
#[repr(C)]
pub struct MimiTableCreateInfo {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// @optional
    pub parent: MimiNode,
    /// Given back in its events and to `pfnBuildCell`.
    pub userData: *mut c_void,
    /// `MIMI_ROWS_CREATE_*` bits.
    pub flags: MimiRowsCreateFlags,
    /// How high its rows are, about, in points, for the platform to size
    /// its scroll bar and scroll far without building the rows between
    /// (a history of thousands); 0: the platform's guess.
    pub estimatedRowHeight: f32,
    /// Its columns, in order: one or more.
    pub columnCount: u32,
    /// @len columnCount
    pub columns: *const MimiTableColumn,
    /// Required.
    pub pfnBuildCell: PFN_mimiBuildCellCallback,
}

/// The user sorted a table by one of its sortable columns, or the other
/// way round: the app sorts its rows (`mimiSetRows`) to match. Not sent for
/// the app's own `mimiSetTableSort`.
#[repr(C)]
pub struct MimiEventDataTableSortChanged {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub column: u32,
    pub order: MimiSortOrder,
}

in_structure!(MimiTableColumn = MIMI_TYPE_TABLE_COLUMN, MimiTableCreateInfo = MIMI_TYPE_TABLE_CREATE_INFO);

/// The column a sort names when it names none: the table shows no sort.
const UNSORTED: u32 = u32::MAX;

/// What a table keeps beyond its rows.
#[derive(Clone)]
pub(crate) struct TableState {
    pub sort: Signal<Sort<u32>>,
    /// The sort as the app last set it, so it isn't reported back.
    pub set: Rc<Cell<Sort<u32>>>,
    pub titles: Rc<Vec<Signal<String>>>,
    pub sortable: Rc<Vec<bool>>,
}

/// Makes a table: the platform's own table control, with a header over its
/// columns, which has the app build a row's cells (with `pfnBuildCell`)
/// only as it shows the row. Its rows are `mimiSetRows`' keys; it selects
/// one row at a time unless `MIMI_ENUM_PROPERTY_SELECTION_MODE` says
/// otherwise. It starts unsorted.
///
/// # Safety
/// `createInfo` points to a valid `MimiTableCreateInfo`, its columns and
/// its chain; `table` is valid for a write.
///
/// @errors node
/// @param table kind=MIMI_NODE_KIND_TABLE
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiCreateTable(
    instance: MimiInstance,
    createInfo: *const MimiTableCreateInfo,
    table: *mut MimiNode,
) -> MimiResult {
    api("mimiCreateTable", &[("instance", instance.0)], || {
        crate::not_ending()?;
        let out = unsafe { out_ref(table, "table")? };
        let (info, chain) = unsafe { input(createInfo, "createInfo", &[MIMI_TYPE_LAYOUT_INFO])? };
        let ui = nodes::instance_ui(instance)?;
        rows::not_building()?;
        let build = info
            .pfnBuildCell
            .ok_or_else(|| Error::of("createInfo.pfnBuildCell", "null", "createInfo.pfnBuildCell is NULL"))?;
        let given = unsafe { array(info.columns, info.columnCount, "createInfo.columns")? };
        if given.is_empty() {
            return Err(Error::of("createInfo.columns", "empty", "a table has one column or more"));
        }
        let known = MIMI_TABLE_COLUMN_EXPAND_BIT | MIMI_TABLE_COLUMN_FILLS_ROW_BIT | MIMI_TABLE_COLUMN_SORTABLE_BIT;
        let mut columns = Vec::with_capacity(given.len());
        for (i, column) in given.iter().enumerate() {
            let what = format!("createInfo.columns[{i}]");
            unsafe { input(column, &what, &[])? };
            if column.flags & !known != 0 {
                return Err(Error::of(
                    &format!("{what}.flags"),
                    "bits",
                    format!("{what}.flags has unknown bits {:#x}", column.flags & !known),
                ));
            }
            if !(column.width.is_finite() && column.width >= 0.0) {
                return Err(Error::of(
                    &format!("{what}.width"),
                    "range",
                    format!("{what}.width is {}: 0 or more", column.width),
                ));
            }
            let title = unsafe { text(column.title, &format!("{what}.title"))? };
            columns.push((title, column.width, column.flags));
        }
        let layout = match chain.first() {
            Some((_, ptr)) => Some(unsafe { layout::read(ptr.cast(), "the chained MimiLayoutInfo")? }),
            None => None,
        };
        let options = rows::RowOptions::read(info.flags, info.estimatedRowHeight)?;
        let parent = nodes::new_parent(&ui, info.parent, WidgetKind::Table)?;
        let me = Rc::new(Cell::new(0u64));
        let owner = Owner::new_root();
        let (state, id) = owner.with(|| {
            let (selected, set, handle, files) = rows::parts();
            let keys = RowStore::new();
            let unsorted = Sort::ascending(UNSORTED);
            let sort = signal(unsorted);
            let titles: Vec<Signal<String>> = columns.iter().map(|(title, ..)| signal(title.clone())).collect();
            let mut built = Table::from_store(keys.clone(), |key: &u64| *key);
            for (index, ((_, width, flags), title)) in columns.iter().zip(&titles).enumerate() {
                let of_cell = me.clone();
                let column_index = index as u32;
                let mut column = TableColumn::new(*title, move |key: u64| {
                    let table = MimiNode(of_cell.get());
                    rows::Built(table, move |cell| {
                        // The node's userData now, as mimiSetNodeUserData may
                        // have replaced what it was made with.
                        if crate::is_live(instance.0) {
                            unsafe { build(table, cell, key, column_index, crate::user_data(table.id())) }
                        }
                    })
                });
                if *width > 0.0 {
                    column = column.width(*width);
                }
                if flags & MIMI_TABLE_COLUMN_EXPAND_BIT != 0 {
                    column = column.expand();
                }
                if flags & MIMI_TABLE_COLUMN_FILLS_ROW_BIT != 0 {
                    column = column.fills_row();
                }
                if flags & MIMI_TABLE_COLUMN_SORTABLE_BIT != 0 {
                    column = column.sort_key(column_index);
                }
                built = built.column(column);
            }
            let activated = me.clone();
            built = built
                .sort(sort)
                .selected(selected)
                .handle(handle.clone())
                .drag_files(move |key: &u64| files.with(|f| f.get(key).cloned()))
                .on_activate(move |row| rows::report_activated(activated.get(), row));
            if let Some(height) = options.estimate {
                built = built.estimated_row_height(height);
            }
            // WinUI's: the other platforms animate nothing to stop.
            if options.still {
                built = built.native(mitsuami::platform! {
                    winui => mitsuami::winui::without_item_animations(),
                    _ => mitsuami::core::Tweak::none(),
                });
            }
            rows::report_selection(me.clone(), selected, set.clone());
            let sort_set = Rc::new(Cell::new(unsorted));
            report_sort(me.clone(), sort, sort_set.clone());
            let id = built.build(&ui);
            let sortable = columns.iter().map(|(_, _, f)| f & MIMI_TABLE_COLUMN_SORTABLE_BIT != 0).collect();
            let table = TableState { sort, set: sort_set, titles: Rc::new(titles), sortable: Rc::new(sortable) };
            (
                rows::Rows {
                    selected,
                    set,
                    handle,
                    files,
                    keys: Some(keys),
                    members: Default::default(),
                    table: Some(table),
                    tree: None,
                },
                id,
            )
        });
        me.set(id.raw());
        if let Some(layout) = layout {
            layout.apply(&ui, id);
        }
        events::watch(&ui, id, info.userData);
        rows::keep(id, owner, state);
        if let Some(parent) = parent {
            nodes::place(&ui, parent, id, None);
        }
        kinds::made("mimiCreateTable", "table", &ui, id, MIMI_NODE_KIND_TABLE);
        *out = id.into();
        Ok(())
    })
}

/// Sends `TABLE_SORT_CHANGED` when the user sorts, not when the app does.
fn report_sort(id: Rc<Cell<u64>>, sort: Signal<Sort<u32>>, set: Rc<Cell<Sort<u32>>>) {
    watch(
        move || sort.get(),
        move |now, _| {
            if set.replace(*now) != *now {
                let node = NodeId::from_raw(id.get());
                events::emit(&MimiEventDataTableSortChanged {
                    r#type: MIMI_TYPE_EVENT_DATA_TABLE_SORT_CHANGED,
                    next: std::ptr::null(),
                    node: node.into(),
                    nodeUserData: user_data(node),
                    column: now.by,
                    order: match now.order {
                        SortOrder::Ascending => MIMI_SORT_ORDER_ASCENDING,
                        SortOrder::Descending => MIMI_SORT_ORDER_DESCENDING,
                    },
                });
            }
        },
    );
}

/// The table state of `node`, if it's a table made through the API.
fn with_table<T>(node: MimiNode, f: impl FnOnce(&TableState) -> Result<T>) -> Result<T> {
    rows::with_rows(node, "table", |_, _, state| {
        let table =
            state.table.as_ref().ok_or_else(|| Error::of("table", "kind", format!("node {} isn't a table", node.0)))?;
        f(table)
    })
}

/// Shows a table sorted by one of its sortable columns, which way, without
/// sorting anything: the rows are the app's to order (`mimiSetRows`). Not
/// reported back as `TABLE_SORT_CHANGED`.
///
/// @errors node
#[unsafe(no_mangle)]
pub extern "C" fn mimiSetTableSort(table: MimiNode, column: u32, order: MimiSortOrder) -> MimiResult {
    api("mimiSetTableSort", &[("table", table.0)], || {
        kinds::node("mimiSetTableSort", "table", table)?;
        rows::not_building()?;
        if order == MIMI_SORT_ORDER_NONE {
            return with_table(table, |state| {
                let unsorted = Sort::ascending(UNSORTED);
                state.set.set(unsorted);
                state.sort.set(unsorted);
                Ok(())
            });
        }
        let order = match order {
            MIMI_SORT_ORDER_ASCENDING => SortOrder::Ascending,
            MIMI_SORT_ORDER_DESCENDING => SortOrder::Descending,
            other => return Err(Error::of("order", "enum", format!("order is {other}, which isn't a MimiSortOrder"))),
        };
        with_table(table, |state| {
            if !state.sortable.get(column as usize).copied().unwrap_or(false) {
                return Err(Error::of("column", "sortable", format!("column {column} isn't one of the sortable ones")));
            }
            let sort = Sort { by: column, order };
            state.set.set(sort);
            state.sort.set(sort);
            Ok(())
        })
    })
}

/// How a table is sorted now: as `mimiSetTableSort` set it, or as the
/// user chose by its header (`TABLE_SORT_CHANGED`). `*sorted` is false
/// while it's unsorted, as it starts, and then `*column` and `*order` say
/// nothing.
///
/// # Safety
/// `sorted`, `column` and `order` are valid for writes.
///
/// @gets mimiSetTableSort
/// @errors node
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetTableSort(
    table: MimiNode,
    sorted: *mut MimiBool32,
    column: *mut u32,
    order: *mut MimiSortOrder,
) -> MimiResult {
    api("mimiGetTableSort", &[("table", table.0)], || {
        kinds::node("mimiGetTableSort", "table", table)?;
        let sorted = unsafe { out_ref(sorted, "sorted")? };
        let column = unsafe { out_ref(column, "column")? };
        let order = unsafe { out_ref(order, "order")? };
        let sort = with_table(table, |state| Ok(state.sort.get_untracked()))?;
        *sorted = events::flag(sort.by != UNSORTED);
        *column = if sort.by == UNSORTED { 0 } else { sort.by };
        *order = match sort.order {
            SortOrder::Ascending => MIMI_SORT_ORDER_ASCENDING,
            SortOrder::Descending => MIMI_SORT_ORDER_DESCENDING,
        };
        Ok(())
    })
}

/// Changes a column's title: a new language, say.
///
/// # Safety
/// `title` is a NUL-terminated string.
///
/// @errors node
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiSetTableColumnTitle(table: MimiNode, column: u32, title: *const c_char) -> MimiResult {
    api("mimiSetTableColumnTitle", &[("table", table.0)], || {
        kinds::node("mimiSetTableColumnTitle", "table", table)?;
        let title = unsafe { text(title, "title")? };
        with_table(table, |state| {
            let signal = state
                .titles
                .get(column as usize)
                .ok_or_else(|| Error::of("column", "range", format!("column {column} is past the table's columns")))?;
            signal.set(title);
            Ok(())
        })
    })
}
