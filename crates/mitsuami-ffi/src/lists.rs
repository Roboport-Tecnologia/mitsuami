//! Lists: the platform's own list control, whose rows the app builds as
//! the platform shows them.

use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;

use mitsuami::core::{List, RowStore, View, WidgetKind};
use mitsuami::reactive::Owner;

use super::*;

/// Builds a row's content as the platform shows it: make nodes in `row`
/// (as `parent`), which is the list's own container for it, and set their
/// properties. Calls that change rows, destroy nodes, turn the loop or
/// end the instance fail with `MIMI_ERROR_CALL_ORDER_INVALID`, and so does
/// putting the list, or what holds it, in the row. `row` stays the list's:
/// it can't be destroyed or moved. It has no parent yet: the list places
/// it once the callback returns, so `mimiGetParent` gives
/// `MIMI_NULL_HANDLE` for it here; `list` is its list. When the platform
/// lets the row go, it and everything in it are destroyed, each node
/// sending `NODE_DESTROYED`. `userData` is the list's.
pub type PFN_mimiBuildRowCallback =
    Option<unsafe extern "C" fn(list: MimiNode, row: MimiNode, key: MimiRowKey, userData: *mut c_void)>;

/// What `mimiCreateList` makes. Chain a `MimiLayoutInfo` on `next` to lay it
/// out from the start.
#[repr(C)]
pub struct MimiListCreateInfo {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// The node it's appended to as it's made; `MIMI_NULL_HANDLE`: in no
    /// tree yet.
    ///
    /// @optional
    pub parent: MimiNode,
    /// Given back in its events and to `pfnBuildRow`.
    pub userData: *mut c_void,
    /// Where the user can drag rows within it; 0: rows don't move.
    pub moveFlags: MimiRowMoveFlags,
    /// `MIMI_ROWS_CREATE_*` bits.
    pub flags: MimiRowsCreateFlags,
    /// How high its rows are, about, in points, for the platform to size
    /// its scroll bar and scroll far without building the rows between
    /// (a history of thousands); 0: the platform's guess.
    pub estimatedRowHeight: f32,
    /// Required.
    pub pfnBuildRow: PFN_mimiBuildRowCallback,
}

in_structure!(MimiListCreateInfo = MIMI_TYPE_LIST_CREATE_INFO);

/// Makes a list: the platform's own list control, which scrolls,
/// recycles and draws its rows, and has the app build each (with
/// `pfnBuildRow`) only as it shows it. Its rows are `mimiSetRows`' keys;
/// it selects one row at a time unless `MIMI_ENUM_PROPERTY_SELECTION_MODE`
/// says otherwise.
///
/// # Safety
/// `createInfo` points to a valid `MimiListCreateInfo` and its chain;
/// `list` is valid for a write.
///
/// @errors node
/// @param list kind=MIMI_NODE_KIND_LIST
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiCreateList(
    instance: MimiInstance,
    createInfo: *const MimiListCreateInfo,
    list: *mut MimiNode,
) -> MimiResult {
    api("mimiCreateList", &[("instance", instance.0)], || {
        crate::not_ending()?;
        let out = unsafe { out_ref(list, "list")? };
        let (info, chain) = unsafe { input(createInfo, "createInfo", &[MIMI_TYPE_LAYOUT_INFO])? };
        let ui = nodes::instance_ui(instance)?;
        rows::not_building()?;
        let build = info
            .pfnBuildRow
            .ok_or_else(|| Error::of("createInfo.pfnBuildRow", "null", "createInfo.pfnBuildRow is NULL"))?;
        let moves = rows::moves(info.moveFlags, "createInfo.moveFlags")?;
        let options = rows::RowOptions::read(info.flags, info.estimatedRowHeight)?;
        let layout = match chain.first() {
            Some((_, ptr)) => Some(unsafe { layout::read(ptr.cast(), "the chained MimiLayoutInfo")? }),
            None => None,
        };
        let parent = nodes::new_parent(&ui, info.parent, WidgetKind::List)?;
        let me = Rc::new(Cell::new(0u64));
        let owner = Owner::new_root();
        let (state, id) = owner.with(|| {
            let (selected, set, handle, files) = rows::parts();
            let keys = RowStore::new();
            let of_row = me.clone();
            let mut built = List::from_store(
                keys.clone(),
                |key: &u64| *key,
                move |key: u64| {
                    let list = MimiNode(of_row.get());
                    rows::Built(list, move |row| {
                        // The node's userData now, as mimiSetNodeUserData may
                        // have replaced what it was made with.
                        if crate::is_live(instance.0) {
                            unsafe { build(list, row, key, crate::user_data(list.id())) }
                        }
                    })
                },
            )
            .selected(selected)
            .handle(handle.clone())
            .drag_files(move |key: &u64| files.with(|f| f.get(key).cloned()));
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
            let activated = me.clone();
            built = built.on_activate(move |row| rows::report_activated(activated.get(), row));
            if let Some(moves) = moves {
                let moved = me.clone();
                built = built.on_move(moves, move |rows, to| rows::report_moved(moved.get(), rows, to));
            }
            rows::report_selection(me.clone(), selected, set.clone());
            let id = built.build(&ui);
            (
                rows::Rows {
                    selected,
                    set,
                    handle,
                    files,
                    keys: Some(keys),
                    members: Default::default(),
                    table: None,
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
        kinds::made("mimiCreateList", "list", &ui, id, MIMI_NODE_KIND_LIST);
        *out = id.into();
        Ok(())
    })
}

/// A list's or table's rows, by key, in order: the platform builds those it
/// shows. Keys are unique; a row whose key stays keeps its nodes.
///
/// # Safety
/// `rows` points to `rowCount` keys.
///
/// @errors node
/// @param rows len=rowCount
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiSetRows(node: MimiNode, rowCount: u32, rows: *const MimiRowKey) -> MimiResult {
    api("mimiSetRows", &[("node", node.0)], || {
        kinds::node("mimiSetRows", "node", node)?;
        rows::not_building()?;
        let new = unsafe { rows::unique_keys(rows, rowCount, "rows")? };
        rows::with_rows(node, "node", |_, _, state| {
            let keys = list_keys(state)?;
            *state.members.borrow_mut() = new.iter().copied().collect();
            rows::app_change(|| keys.set(new));
            Ok(())
        })
    })
}

/// A list's or table's keys: an error for a tree.
fn list_keys(state: &rows::Rows) -> Result<RowStore<u64>> {
    state
        .keys
        .clone()
        .ok_or_else(|| Error::of("node", "kind", "a tree's rows are mimiSetTreeRoots' and mimiSetTreeChildren'"))
}

/// Inserts rows in a list or table before the row at `index` (its row
/// count: after the last), in order, as `mimiSetRows` with them added
/// would: for a few rows among many, as a log or a chat adds them, only
/// they cross. Their keys are new to it and unique.
///
/// # Safety
/// `rows` points to `rowCount` keys.
///
/// @errors node
/// @param rows len=rowCount
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiInsertRows(
    node: MimiNode,
    index: u32,
    rowCount: u32,
    rows: *const MimiRowKey,
) -> MimiResult {
    api("mimiInsertRows", &[("node", node.0)], || {
        kinds::node("mimiInsertRows", "node", node)?;
        rows::not_building()?;
        let new = unsafe { rows::unique_keys(rows, rowCount, "rows")? };
        rows::with_rows(node, "node", |_, _, state| {
            let keys = list_keys(state)?;
            let count = keys.with_untracked(<[u64]>::len);
            let at = index as usize;
            if at > count {
                return Err(Error::of("index", "range", format!("index is {index}, past the {count} rows")));
            }
            let mut members = state.members.borrow_mut();
            if let Some(there) = new.iter().find(|k| members.contains(k)) {
                return Err(Error::of(
                    "rows",
                    "unique",
                    format!("row {there} is in the list already: keys are unique"),
                ));
            }
            members.extend(new.iter().copied());
            drop(members);
            rows::app_change(|| keys.splice(at..at, new));
            Ok(())
        })
    })
}

/// Removes the rows with these keys from a list or table, with their
/// nodes, as `mimiSetRows` without them would. Each key is one of its rows.
///
/// # Safety
/// `rows` points to `rowCount` keys.
///
/// @errors node
/// @param rows len=rowCount
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiRemoveRows(node: MimiNode, rowCount: u32, rows: *const MimiRowKey) -> MimiResult {
    api("mimiRemoveRows", &[("node", node.0)], || {
        kinds::node("mimiRemoveRows", "node", node)?;
        rows::not_building()?;
        let gone = unsafe { rows::unique_keys(rows, rowCount, "rows")? };
        rows::with_rows(node, "node", |_, _, state| {
            let keys = list_keys(state)?;
            let mut members = state.members.borrow_mut();
            if let Some(absent) = gone.iter().find(|k| !members.contains(k)) {
                return Err(Error::of("rows", "absent", format!("row {absent} isn't one of the list's")));
            }
            for key in &gone {
                members.remove(key);
            }
            drop(members);
            // Where they are: a scan of the keys, not hashing them. Then each
            // run of them goes as one splice, the last first, so the runs
            // before keep their places.
            let mut at: Vec<usize> = keys.with_untracked(|keys| match gone.len() {
                n if n <= 8 => gone.iter().filter_map(|k| keys.iter().position(|x| x == k)).collect(),
                _ => {
                    let gone: HashSet<u64> = gone.iter().copied().collect();
                    keys.iter().enumerate().filter(|(_, k)| gone.contains(k)).map(|(i, _)| i).collect()
                }
            });
            at.sort_unstable();
            // Scattered through the list, each run's splice would move the
            // rest of it, here and natively: the rows kept are set at once
            // instead, as mimiSetRows does, the rows staying keeping their
            // nodes.
            let runs = 1 + at.windows(2).filter(|pair| pair[1] != pair[0] + 1).count();
            if runs > 8 {
                let mut gone = at.into_iter().peekable();
                let kept: Vec<u64> = keys.with_untracked(|keys| {
                    keys.iter().enumerate().filter(|(i, _)| gone.next_if_eq(i).is_none()).map(|(_, k)| *k).collect()
                });
                rows::app_change(|| keys.set(kept));
                return Ok(());
            }
            rows::app_change(|| {
                while let Some(&last) = at.last() {
                    let mut first = last;
                    while at.len() > 1 && at[at.len() - 2] + 1 == first {
                        at.pop();
                        first -= 1;
                    }
                    at.pop();
                    keys.splice(first..=last, []);
                }
            });
            Ok(())
        })
    })
}
