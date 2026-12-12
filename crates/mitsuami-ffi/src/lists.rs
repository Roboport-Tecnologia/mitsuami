//! Lists: the platform's own list control, whose rows the app builds as
//! the platform shows them.

use std::cell::Cell;
use std::rc::Rc;

use mitsuami::core::{List, View, WidgetKind};
use mitsuami::reactive::{Owner, signal};

use super::*;

/// Builds a row's content as the platform shows it: make nodes in `row`
/// (as `parent`), which is the list's own container for it, and set their
/// properties. Calls that change rows, destroy nodes, turn the loop or
/// end the instance fail with `MIMI_ERROR_CALL_ORDER_INVALID`, and so does
/// putting the list, or what holds it, in the row. `row` stays the list's:
/// it can't be destroyed or moved. When the platform lets the row go, it
/// and everything in it are destroyed, each node sending `NODE_DESTROYED`.
/// `userData` is the list's.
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
        let out = unsafe { out_ref(list, "list")? };
        let (info, chain) = unsafe { input(createInfo, "createInfo", &[MIMI_TYPE_LAYOUT_INFO])? };
        let ui = nodes::instance_ui(instance)?;
        rows::not_building()?;
        let build = info
            .pfnBuildRow
            .ok_or_else(|| Error::of("createInfo.pfnBuildRow", "null", "createInfo.pfnBuildRow is NULL"))?;
        let moves = rows::moves(info.moveFlags, "createInfo.moveFlags")?;
        let layout = match chain.first() {
            Some((_, ptr)) => Some(unsafe { layout::read(ptr.cast(), "the chained MimiLayoutInfo")? }),
            None => None,
        };
        let parent = nodes::new_parent(&ui, info.parent, WidgetKind::List)?;
        let user = info.userData as usize;
        let me = Rc::new(Cell::new(0u64));
        let owner = Owner::new_root();
        let (state, id) = owner.with(|| {
            let (selected, set, handle, files) = rows::parts();
            let keys = signal(Vec::<u64>::new());
            let of_row = me.clone();
            let mut built = List::new(
                keys,
                |key: &u64| *key,
                move |key: u64| {
                    let list = MimiNode(of_row.get());
                    rows::Built(list, move |row| {
                        if crate::is_live(instance.0) {
                            unsafe { build(list, row, key, user as *mut c_void) }
                        }
                    })
                },
            )
            .selected(selected)
            .handle(handle.clone())
            .drag_files(move |key: &u64| files.with(|f| f.get(key).cloned()));
            let activated = me.clone();
            built = built.on_activate(move |row| rows::report_activated(activated.get(), row));
            if let Some(moves) = moves {
                let moved = me.clone();
                built = built.on_move(moves, move |rows, to| rows::report_moved(moved.get(), rows, to));
            }
            rows::report_selection(me.clone(), selected, set.clone());
            let id = built.build(&ui);
            (rows::Rows { selected, set, handle, files, keys: Some(keys), table: None, tree: None }, id)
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
            let keys = state.keys.ok_or_else(|| Error::of("node", "kind", "a tree's rows are mimiSetTreeRows'"))?;
            keys.set(new);
            Ok(())
        })
    })
}
