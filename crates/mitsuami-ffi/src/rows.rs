//! What lists, tables and trees share: rows keyed by the app's `uint64_t`
//! keys, built by a callback as the platform shows them, the selection,
//! scrolling to a row, the files rows drag out, and the events they send.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;

use mitsuami::core::{ListHandle, RowDrop, RowMoves, RowStore, View, WidgetKind};
use mitsuami::reactive::{Owner, Signal, signal, watch};

use super::*;

/// A row's key: the app's, unique among a list's, table's or tree's rows.
pub type MimiRowKey = u64;

/// Where rows dragged within a list or tree were dropped.
pub type MimiRowDrop = i32;
/// Onto `targetRow`.
pub const MIMI_ROW_DROP_ONTO_ROW: MimiRowDrop = 0;
/// Between rows, before `targetRow`.
pub const MIMI_ROW_DROP_BEFORE_ROW: MimiRowDrop = 1;
/// After the last row; `targetRow` is 0.
pub const MIMI_ROW_DROP_AT_END: MimiRowDrop = 2;

/// The user changed which rows are selected: all of them, in the order of
/// the rows. The keys live until the callback returns. Not sent for the
/// app's own `mimiSetRowSelection`, nor for selected rows its changes of
/// rows take out.
#[repr(C)]
pub struct MimiEventDataRowSelectionChanged {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub rowCount: u32,
    /// @len rowCount
    pub rows: *const MimiRowKey,
}

/// The user activated a row: a double-click, or Return.
#[repr(C)]
pub struct MimiEventDataRowActivated {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub row: MimiRowKey,
}

/// The user dragged rows within a list or tree that lets them, and dropped
/// them: the rows (the selection, when a selected row was dragged), in the
/// order they're shown, and where. Nothing moved: the app moves its rows,
/// or leaves them. The keys live until the callback returns.
#[repr(C)]
pub struct MimiEventDataRowsMoved {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub rowCount: u32,
    /// @len rowCount
    pub rows: *const MimiRowKey,
    pub drop: MimiRowDrop,
    pub targetRow: MimiRowKey,
}

/// Where a list's or tree's rows can be dragged to, within it.
pub type MimiRowMoveFlags = MimiFlags64;
/// Onto another row (into a folder, say).
pub const MIMI_ROW_MOVE_ONTO_ROWS_BIT: MimiRowMoveFlags = 0x1;
/// Between rows (to reorder them).
pub const MIMI_ROW_MOVE_BETWEEN_ROWS_BIT: MimiRowMoveFlags = 0x2;

/// What a list, table or tree keeps for the API: cheap to clone, as each
/// call takes a copy and doesn't hold the map.
#[derive(Clone)]
pub(crate) struct Rows {
    pub selected: Signal<Vec<u64>>,
    /// The selection as the app last set it, so it isn't reported back.
    pub set: Rc<RefCell<Vec<u64>>>,
    pub handle: ListHandle<u64>,
    pub files: Signal<HashMap<u64, PathBuf>>,
    /// A list's or table's keys, which change a few at a time
    /// (`mimiInsertRows`, `mimiRemoveRows`); a tree's rows are its own.
    pub keys: Option<RowStore<u64>>,
    /// The same keys as a set, so a few rows going in or out are checked
    /// without a pass over all of them.
    pub members: Rc<RefCell<HashSet<u64>>>,
    pub table: Option<tables::TableState>,
    pub tree: Option<trees::TreeState>,
}

/// The parts every kind of rows has: the selection, as the app set it, the
/// handle that scrolls, and the rows' files.
pub(crate) type Parts = (Signal<Vec<u64>>, Rc<RefCell<Vec<u64>>>, ListHandle<u64>, Signal<HashMap<u64, PathBuf>>);

/// [`Parts`], made in the node's owner.
pub(crate) fn parts() -> Parts {
    (signal(Vec::new()), Rc::new(RefCell::new(Vec::new())), ListHandle::new(), signal(HashMap::new()))
}

thread_local! {
    /// The app is changing rows ([`app_change`]).
    static APP_CHANGE: Cell<bool> = const { Cell::new(false) };
}

/// Runs the app's change of rows (setting, inserting, removing them, a
/// tree's children) as one: the list takes every splice in one turn, so a
/// removal's indices are all used before an event can reach the app, and
/// the rows the change takes out of the selection aren't reported as the
/// user's choice.
pub(crate) fn app_change<R>(f: impl FnOnce() -> R) -> R {
    // Put back in a drop: a panic `api` catches mustn't leave every later
    // change of the user's taken for the app's.
    struct Outer(bool);
    impl Drop for Outer {
        fn drop(&mut self) {
            APP_CHANGE.set(self.0);
        }
    }
    let _outer = Outer(APP_CHANGE.replace(true));
    mitsuami::reactive::batch(f)
}

/// Sends `ROW_SELECTION_CHANGED` when the user changes `selected`, not
/// when the app does: by `mimiSetRowSelection`, or by its change of rows
/// taking selected ones out (told apart by what's left: only rows that
/// left the list are gone).
pub(crate) fn report_selection(id: Rc<Cell<u64>>, selected: Signal<Vec<u64>>, set: Rc<RefCell<Vec<u64>>>) {
    watch(
        move || selected.get(),
        // What the app set comes back once; from then on the user can pick
        // it again.
        move |now, _| {
            let before = set.replace(now.clone());
            // Only rows that left the list dropped: the app's change of
            // rows took them out, which no user can, whenever the list
            // takes it (in an event handler, after `app_change` returns).
            let pruned = || {
                let list = MimiNode(id.get());
                let kept: Option<Vec<u64>> = with_rows(list, "node", |_, _, state| {
                    Ok(before
                        .iter()
                        .copied()
                        .filter(|k| match &state.tree {
                            Some(tree) => tree.data.with_untracked(|d| d.parent.contains_key(k)),
                            None => state.members.borrow().contains(k),
                        })
                        .collect())
                })
                .ok();
                kept.as_ref() == Some(now)
            };
            if before != *now && !APP_CHANGE.get() && !pruned() {
                let node = NodeId::from_raw(id.get());
                events::emit(&MimiEventDataRowSelectionChanged {
                    r#type: MIMI_TYPE_EVENT_DATA_ROW_SELECTION_CHANGED,
                    next: std::ptr::null(),
                    node: node.into(),
                    nodeUserData: user_data(node),
                    rowCount: now.len() as u32,
                    rows: now.as_ptr(),
                });
            }
        },
    );
}

pub(crate) fn report_activated(id: u64, row: u64) {
    let node = NodeId::from_raw(id);
    events::emit(&MimiEventDataRowActivated {
        r#type: MIMI_TYPE_EVENT_DATA_ROW_ACTIVATED,
        next: std::ptr::null(),
        node: node.into(),
        nodeUserData: user_data(node),
        row,
    });
}

pub(crate) fn report_moved(id: u64, rows: Vec<u64>, to: RowDrop<u64>) {
    let node = NodeId::from_raw(id);
    let (drop, targetRow) = match to {
        RowDrop::On(row) => (MIMI_ROW_DROP_ONTO_ROW, row),
        RowDrop::Before(row) => (MIMI_ROW_DROP_BEFORE_ROW, row),
        RowDrop::End => (MIMI_ROW_DROP_AT_END, 0),
    };
    events::emit(&MimiEventDataRowsMoved {
        r#type: MIMI_TYPE_EVENT_DATA_ROWS_MOVED,
        next: std::ptr::null(),
        node: node.into(),
        nodeUserData: user_data(node),
        rowCount: rows.len() as u32,
        rows: rows.as_ptr(),
        drop,
        targetRow,
    });
}

/// How a list, table or tree is made beyond its rows: the bits of its
/// create info's `flags`.
pub type MimiRowsCreateFlags = MimiFlags64;
/// Rows that come, go or move just take their places, with no animation:
/// for rows set again whole (a refresh), which the platform would animate
/// each time. Only WinUI's lists animate rows (sliding and fading in); the
/// other platforms' show them so already. On WinUI it's a tweak of the
/// list's (`mitsuami::winui::without_item_animations`), which a tweak the
/// app sets on it (`mimiSetWinUiTweakROP`) replaces.
pub const MIMI_ROWS_CREATE_NO_ROW_ANIMATIONS_BIT: MimiRowsCreateFlags = 0x1;

/// What a list's, table's or tree's create info says of its rows beyond
/// them: whether they animate, and their estimated height (0: the
/// platform's guess).
pub(crate) struct RowOptions {
    // Only WinUI's lists animate rows.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub still: bool,
    pub estimate: Option<f32>,
}

impl RowOptions {
    pub(crate) fn read(flags: MimiRowsCreateFlags, estimate: f32) -> Result<RowOptions> {
        let known = MIMI_ROWS_CREATE_NO_ROW_ANIMATIONS_BIT;
        if flags & !known != 0 {
            return Err(Error::of(
                "createInfo.flags",
                "bits",
                format!("createInfo.flags has unknown bits {:#x}", flags & !known),
            ));
        }
        finite("createInfo.estimatedRowHeight", &[f64::from(estimate)])?;
        if estimate < 0.0 {
            return Err(Error::of(
                "createInfo.estimatedRowHeight",
                "negative",
                "createInfo.estimatedRowHeight is negative: points, or 0 for the platform's",
            ));
        }
        Ok(RowOptions { still: flags & known != 0, estimate: (estimate > 0.0).then_some(estimate) })
    }
}

/// The moves `flags` allow, or none.
pub(crate) fn moves(flags: MimiRowMoveFlags, what: &str) -> Result<Option<RowMoves>> {
    let known = MIMI_ROW_MOVE_ONTO_ROWS_BIT | MIMI_ROW_MOVE_BETWEEN_ROWS_BIT;
    if flags & !known != 0 {
        return Err(Error::of(what, "bits", format!("{what} has unknown bits {:#x}", flags & !known)));
    }
    Ok((flags != 0).then_some(RowMoves {
        onto_rows: flags & MIMI_ROW_MOVE_ONTO_ROWS_BIT != 0,
        between_rows: flags & MIMI_ROW_MOVE_BETWEEN_ROWS_BIT != 0,
    }))
}

thread_local! {
    /// The lists, tables and trees whose rows' or cells' build callbacks
    /// are running, innermost last.
    static BUILDING: RefCell<Vec<NodeId>> = const { RefCell::new(Vec::new()) };
    /// The containers made for rows and cells, which their list keeps.
    static HOSTS: RefCell<HashSet<u64>> = RefCell::new(HashSet::new());
}

/// An error while a build callback runs: destroying nodes or changing
/// rows then would pull the row being built out from under the platform.
pub(crate) fn not_building() -> Result<()> {
    if BUILDING.with(|b| !b.borrow().is_empty()) {
        return Err(Error::new(
            MIMI_ERROR_CALL_ORDER_INVALID,
            "building",
            "called from a row's or cell's build callback, which may only make nodes in it and set their properties",
        ));
    }
    Ok(())
}

/// An error unless `child`, a node the app moves, may move: a row's or
/// cell's own container stays where its list put it, and while a row is
/// built, which isn't in its list yet, the list and what holds it can't go
/// in it (they'd be inside themselves once it is).
pub(crate) fn check_move(ui: &Ui, child: NodeId) -> Result<()> {
    if library_owned(ui, child) {
        return Err(Error::of(
            "child",
            "row-container",
            format!("node {} is a row's or cell's own container, which its list keeps", child.raw()),
        ));
    }
    let building = BUILDING.with(|b| b.borrow().clone());
    for list in building {
        let mut up = Some(list);
        while let Some(at) = up {
            if at == child {
                return Err(Error::invalid(
                    "inside-itself",
                    format!("node {} holds the list whose row is being built: it would go inside itself", child.raw()),
                ));
            }
            up = ui.parent(at);
        }
    }
    Ok(())
}

/// Whether `id` is a container made for a row or a cell.
pub(crate) fn is_host(id: NodeId) -> bool {
    HOSTS.with(|h| h.borrow().contains(&id.raw()))
}

/// Whether `id` is a row's or cell's: the container the app built in, or
/// the one the list holds it in (a list's, table's or tree's child). The
/// list destroys them as it lets the row go; the app can't move, detach
/// or destroy them.
pub(crate) fn library_owned(ui: &Ui, id: NodeId) -> bool {
    is_host(id)
        || matches!(
            ui.parent(id).and_then(|p| ui.kind(p)),
            Some(WidgetKind::List | WidgetKind::Table | WidgetKind::Tree)
        )
}

/// A row or cell the app builds: a container in the platform's row of the
/// list, table or tree (the first field), given to `build` to fill. The
/// platform letting the row go destroys it, and the app hears
/// `NODE_DESTROYED` for each node in it.
pub(crate) struct Built<F: FnOnce(MimiNode) + 'static>(pub MimiNode, pub F);

impl<F: FnOnce(MimiNode) + 'static> View for Built<F> {
    fn build(self, ui: &Ui) -> NodeId {
        let row = ui.create(WidgetKind::Container, Vec::new());
        events::watch(ui, row, std::ptr::null_mut());
        HOSTS.with(|h| h.borrow_mut().insert(row.raw()));
        BUILDING.with(|b| b.borrow_mut().push(NodeId::from_raw(self.0.0)));
        struct Done;
        impl Drop for Done {
            fn drop(&mut self) {
                BUILDING.with(|b| b.borrow_mut().pop());
            }
        }
        let _done = Done;
        (self.1)(row.into());
        row
    }
}

/// The rows state of `node`: an error unless it's a list, table or tree
/// made through the API.
pub(crate) fn with_rows<T>(node: MimiNode, what: &str, f: impl FnOnce(&Ui, NodeId, &Rows) -> Result<T>) -> Result<T> {
    let (ui, id) = crate::node(node)?;
    // A copy: the map isn't borrowed while `f` runs, as it may set signals
    // whose effects reach it.
    let rows = ROWS.with(|r| r.borrow().get(&id.raw()).map(|(_, rows)| rows.clone()));
    let Some(rows) = rows else {
        return Err(Error::of(what, "kind", format!("node {} isn't a list, table or tree", node.0)));
    };
    f(&ui, id, &rows)
}

thread_local! {
    /// Each list's, table's and tree's state, with the owner its reactive
    /// parts live in, disposed with the node.
    static ROWS: RefCell<HashMap<u64, (Owner, Rows)>> = RefCell::new(HashMap::new());
}

/// Keeps a list's, table's or tree's state until its node goes.
pub(crate) fn keep(id: NodeId, owner: Owner, rows: Rows) {
    ROWS.with(|r| r.borrow_mut().insert(id.raw(), (owner, rows)));
}

/// Lets go of a node's rows state, if it had one: it's gone.
pub(crate) fn forget(id: u64) {
    HOSTS.with(|h| h.borrow_mut().remove(&id));
    let rows = ROWS.with(|r| r.borrow_mut().remove(&id));
    if let Some((owner, _)) = rows {
        owner.dispose();
    }
}

/// Every list's, table's and tree's state goes: the instance has.
pub(crate) fn forget_all() {
    HOSTS.with(|h| h.borrow_mut().clear());
    let all: Vec<(Owner, Rows)> = ROWS.with(|r| r.borrow_mut().drain().map(|(_, v)| v).collect());
    for (owner, _) in all {
        owner.dispose();
    }
}

/// The keys an app passed, checked to be unique.
///
/// # Safety
/// `keys` points to `count` keys.
pub(crate) unsafe fn unique_keys(keys: *const MimiRowKey, count: u32, what: &str) -> Result<Vec<u64>> {
    let keys = unsafe { array(keys, count, what)? }.to_vec();
    let mut seen = std::collections::HashSet::with_capacity(keys.len());
    if let Some(twice) = keys.iter().find(|k| !seen.insert(**k)) {
        return Err(Error::of(what, "unique", format!("{what} has row {twice} twice: keys are unique")));
    }
    Ok(keys)
}

/// Selects the rows with these keys in a list, table or tree; none: no row
/// is selected. Keys it doesn't have are kept until its rows next change,
/// and selected if they come with that change. Not reported back as
/// `ROW_SELECTION_CHANGED`, nor are selected rows the app's changes of
/// rows take out.
///
/// # Safety
/// `rows` points to `rowCount` keys.
///
/// @errors node
/// @param rows len=rowCount
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiSetRowSelection(node: MimiNode, rowCount: u32, rows: *const MimiRowKey) -> MimiResult {
    api("mimiSetRowSelection", &[("node", node.0)], || {
        kinds::node("mimiSetRowSelection", "node", node)?;
        not_building()?;
        let new = unsafe { unique_keys(rows, rowCount, "rows")? };
        with_rows(node, "node", |_, _, state| {
            *state.set.borrow_mut() = new.clone();
            state.selected.set(new);
            Ok(())
        })
    })
}

/// The rows of a list, table or tree selected now, by the user or by
/// `mimiSetRowSelection`, by the two-call idiom: those the app selected
/// before their rows came aren't, until they come.
///
/// # Safety
/// `rowCountOutput` is valid for a write; `rows` holds `rowCapacityInput`
/// keys.
///
/// @gets mimiSetRowSelection
/// @errors node SIZE_INSUFFICIENT
/// @param rows optional len=rowCapacityInput
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetRowSelection(
    node: MimiNode,
    rowCapacityInput: u32,
    rowCountOutput: *mut u32,
    rows: *mut MimiRowKey,
) -> MimiResult {
    api("mimiGetRowSelection", &[("node", node.0)], || {
        kinds::node("mimiGetRowSelection", "node", node)?;
        with_rows(node, "node", |_, _, state| {
            let selected = state.selected.get_untracked();
            let shown: Vec<u64> = match &state.tree {
                Some(tree) => {
                    tree.data.with_untracked(|d| selected.into_iter().filter(|k| d.parent.contains_key(k)).collect())
                }
                None => {
                    let members = state.members.borrow();
                    selected.into_iter().filter(|k| members.contains(k)).collect()
                }
            };
            unsafe { write_array(&shown, rowCapacityInput, rowCountOutput, rows) }
        })
    })
}

/// Scrolls a list, table or tree just enough to show the row with this
/// key, shown yet or not; a key it doesn't have yet is scrolled to once it
/// has. A tree's row inside a closed one isn't shown: open its parents.
///
/// @errors node
#[unsafe(no_mangle)]
pub extern "C" fn mimiScrollToRow(node: MimiNode, row: MimiRowKey) -> MimiResult {
    api("mimiScrollToRow", &[("node", node.0)], || {
        kinds::node("mimiScrollToRow", "node", node)?;
        not_building()?;
        with_rows(node, "node", |_, _, state| {
            state.handle.scroll_to(&row);
            Ok(())
        })
    })
}

/// What dragging rows of a list, table or tree carries out of the app: the
/// file or folder `paths[i]` for the row `rows[i]`. A row dragged gives a
/// copy of its file to the file manager or another app, and a selected one
/// carries every selected row's, as the platform drags a selection. Rows
/// without a file don't drag out. Set again to change them; none: no row
/// drags out. Paths are in the platform's own encoding: on Unix their
/// bytes, on Windows WTF-8.
///
/// # Safety
/// `rows` and `paths` each point to `rowCount` items.
///
/// @errors node
/// @param rows len=rowCount
/// @param paths len=rowCount path
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiSetRowFiles(
    node: MimiNode,
    rowCount: u32,
    rows: *const MimiRowKey,
    paths: *const *const c_char,
) -> MimiResult {
    api("mimiSetRowFiles", &[("node", node.0)], || {
        kinds::node("mimiSetRowFiles", "node", node)?;
        not_building()?;
        let keys = unsafe { unique_keys(rows, rowCount, "rows")? };
        let mut files = HashMap::with_capacity(keys.len());
        for (i, (key, path)) in keys.into_iter().zip(unsafe { array(paths, rowCount, "paths")? }).enumerate() {
            let path = unsafe { paths::path(*path, &format!("paths[{i}]"))? };
            if path.as_os_str().is_empty() {
                return Err(Error::of("paths", "empty", format!("paths[{i}] is empty")));
            }
            files.insert(key, path);
        }
        with_rows(node, "node", |_, _, state| {
            state.files.set(files);
            // The rows send their files: built again, they send these.
            if let Some(keys) = &state.keys {
                keys.set(keys.with_untracked(<[u64]>::to_vec));
            }
            if let Some(tree) = &state.tree {
                tree.data.update(|_| {});
            }
            Ok(())
        })
    })
}
