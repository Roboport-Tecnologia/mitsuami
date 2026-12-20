//! Trees: the platform's own tree control, rows that nest, built by the app
//! as the platform shows them.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use mitsuami::core::{Tree, View, WidgetKind};
use mitsuami::reactive::{Owner, Signal, signal, watch};

use super::*;

/// What a tree's row does.
pub type MimiTreeItemFlags = MimiFlags64;
/// It opens (a folder, empty or with children not read yet), with the
/// platform's disclosure; without, it never does (a file).
pub const MIMI_TREE_ITEM_OPENS_BIT: MimiTreeItemFlags = 0x1;

/// One of a tree's rows, among its parent's.
#[repr(C)]
pub struct MimiTreeItem {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// Its key, unique in the tree.
    pub key: MimiRowKey,
    pub flags: MimiTreeItemFlags,
}

/// What `mimiCreateTree` makes. Chain a `MimiLayoutInfo` on `next` to lay it
/// out from the start.
#[repr(C)]
pub struct MimiTreeCreateInfo {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// @optional
    pub parent: MimiNode,
    /// Given back in its events and to `pfnBuildRow`.
    pub userData: *mut c_void,
    /// Where the user can drag rows within it: onto a row (into a folder),
    /// between rows (among a folder's rows); 0: rows don't move.
    pub moveFlags: MimiRowMoveFlags,
    /// `MIMI_ROWS_CREATE_*` bits.
    pub flags: MimiRowsCreateFlags,
    /// How high its rows are, about, in points, for the platform to size
    /// its scroll bar and scroll far without building the rows between
    /// (a history of thousands); 0: the platform's guess.
    pub estimatedRowHeight: f32,
    /// Required. The row's own container is what the platform indents.
    pub pfnBuildRow: PFN_mimiBuildRowCallback,
}

/// The user opened or closed a row (its disclosure, the platform's keys,
/// assistive technology): read its children then, if they aren't yet. Not
/// sent for the app's own `mimiSetTreeExpanded`.
#[repr(C)]
pub struct MimiEventDataTreeRowExpandedChanged {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub row: MimiRowKey,
    pub expanded: MimiBool32,
}

in_structure!(MimiTreeItem = MIMI_TYPE_TREE_ITEM, MimiTreeCreateInfo = MIMI_TYPE_TREE_CREATE_INFO);

/// A tree's rows: each parent's children (`None`, the roots), and the rows
/// that open.
#[derive(Clone, Default, PartialEq)]
pub(crate) struct TreeData {
    pub children: HashMap<Option<u64>, Vec<u64>>,
    /// Where each row is: its parent.
    pub parent: HashMap<u64, Option<u64>>,
    pub opens: HashSet<u64>,
}

impl TreeData {
    fn children_of(&self, row: u64) -> Option<Vec<u64>> {
        self.opens.contains(&row).then(|| self.children.get(&Some(row)).cloned().unwrap_or_default())
    }

    /// Whether `items` are `parent`'s children already, as they open:
    /// setting them would change nothing.
    fn has(&self, parent: Option<u64>, items: &[(u64, bool)]) -> bool {
        let Some(children) = self.children.get(&parent) else { return items.is_empty() };
        children.len() == items.len()
            && children.iter().zip(items).all(|(key, (new, opens))| key == new && self.opens.contains(key) == *opens)
    }

    /// Makes `items` the children of `parent`: a key that was another
    /// parent's moves here. Rows no longer anyone's child are forgotten,
    /// with everything under them, as is what was under a row that no
    /// longer opens. Returns the rows forgotten.
    fn set(&mut self, parent: Option<u64>, items: &[(u64, bool)]) -> Vec<u64> {
        let new: Vec<u64> = items.iter().map(|(key, _)| *key).collect();
        let keys: HashSet<u64> = new.iter().copied().collect();
        // The other parents rows move from: each loses them in one pass.
        let mut moved_from: HashSet<Option<u64>> = HashSet::new();
        let mut closed = Vec::new();
        for (key, opens) in items {
            if let Some(old) = self.parent.insert(*key, parent)
                && old != parent
            {
                moved_from.insert(old);
            }
            if *opens {
                self.opens.insert(*key);
            } else if self.opens.remove(key) {
                closed.push(*key);
            }
        }
        for old in moved_from {
            if let Some(siblings) = self.children.get_mut(&old) {
                siblings.retain(|k| !keys.contains(k));
            }
        }
        let old = self.children.insert(parent, new).unwrap_or_default();
        let mut gone: Vec<u64> =
            old.into_iter().filter(|k| !keys.contains(k) && self.parent.get(k) == Some(&parent)).collect();
        // A row that no longer opens has no children: theirs go, but for
        // those that moved among `items`.
        for key in closed {
            let children = self.children.remove(&Some(key)).unwrap_or_default();
            gone.extend(children.into_iter().filter(|k| self.parent.get(k) == Some(&Some(key))));
        }
        let mut forgotten = Vec::new();
        while let Some(key) = gone.pop() {
            self.parent.remove(&key);
            self.opens.remove(&key);
            forgotten.push(key);
            gone.extend(self.children.remove(&Some(key)).unwrap_or_default());
        }
        forgotten
    }

    /// Whether `row` is `ancestor` or under it.
    fn is_under(&self, mut row: u64, ancestor: u64) -> bool {
        loop {
            if row == ancestor {
                return true;
            }
            match self.parent.get(&row) {
                Some(Some(up)) => row = *up,
                _ => return false,
            }
        }
    }
}

/// What a tree keeps beyond its rows' selection and files.
#[derive(Clone)]
pub(crate) struct TreeState {
    pub data: Signal<TreeData>,
    pub loading: Signal<HashSet<u64>>,
    pub expanded: Signal<Vec<u64>>,
    /// The open rows as the app last set them, so they aren't reported back.
    pub set: Rc<RefCell<Vec<u64>>>,
}

/// Makes a tree: the platform's own tree control, which draws disclosures,
/// indents the levels, and has the app build each row (with
/// `pfnBuildRow`) only as it shows it. Its rows are `mimiSetTreeRoots`' and
/// `mimiSetTreeChildren`'s; every row starts closed.
///
/// # Safety
/// `createInfo` points to a valid `MimiTreeCreateInfo` and its chain;
/// `tree` is valid for a write.
///
/// @errors node
/// @param tree kind=MIMI_NODE_KIND_TREE
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiCreateTree(
    instance: MimiInstance,
    createInfo: *const MimiTreeCreateInfo,
    tree: *mut MimiNode,
) -> MimiResult {
    api("mimiCreateTree", &[("instance", instance.0)], || {
        crate::not_ending()?;
        let out = unsafe { out_ref(tree, "tree")? };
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
        let parent = nodes::new_parent(&ui, info.parent, WidgetKind::Tree)?;
        let me = Rc::new(Cell::new(0u64));
        let owner = Owner::new_root();
        let (state, id) = owner.with(|| {
            let (selected, set, handle, files) = rows::parts();
            let data = signal(TreeData::default());
            let loading = signal(HashSet::<u64>::new());
            let expanded = signal(Vec::<u64>::new());
            let of_row = me.clone();
            let mut built = Tree::new(
                move || data.with(|d| d.children.get(&None).cloned().unwrap_or_default()),
                |key: &u64| *key,
                move |key: &u64| data.with(|d| d.children_of(*key)),
                move |key: u64| {
                    let tree = MimiNode(of_row.get());
                    rows::Built(tree, move |row| {
                        // The node's userData now, as mimiSetNodeUserData may
                        // have replaced what it was made with.
                        if crate::is_live(instance.0) {
                            unsafe { build(tree, row, key, crate::user_data(tree.id())) }
                        }
                    })
                },
            )
            .loading(move |key: &u64| loading.with(|l| l.contains(key)))
            .expanded(expanded)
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
            let open_set = Rc::new(RefCell::new(Vec::new()));
            report_expanded(me.clone(), expanded, open_set.clone());
            let id = built.build(&ui);
            let tree = TreeState { data, loading, expanded, set: open_set };
            (
                rows::Rows {
                    selected,
                    set,
                    handle,
                    files,
                    keys: None,
                    members: Default::default(),
                    table: None,
                    tree: Some(tree),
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
        kinds::made("mimiCreateTree", "tree", &ui, id, MIMI_NODE_KIND_TREE);
        *out = id.into();
        Ok(())
    })
}

/// Sends `TREE_ROW_EXPANDED_CHANGED` for each row the user opens or
/// closes, not those the app does.
fn report_expanded(id: Rc<Cell<u64>>, expanded: Signal<Vec<u64>>, set: Rc<RefCell<Vec<u64>>>) {
    watch(
        move || expanded.get(),
        // What the app set comes back once, the same as what's known.
        move |now, _| {
            let was: HashSet<u64> = set.replace(now.clone()).into_iter().collect();
            let node = NodeId::from_raw(id.get());
            let is: HashSet<u64> = now.iter().copied().collect();
            let mut changes: Vec<(u64, bool)> = now.iter().filter(|k| !was.contains(k)).map(|k| (*k, true)).collect();
            changes.extend(was.iter().filter(|k| !is.contains(k)).map(|k| (*k, false)));
            for (row, open) in changes {
                events::emit(&MimiEventDataTreeRowExpandedChanged {
                    r#type: MIMI_TYPE_EVENT_DATA_TREE_ROW_EXPANDED_CHANGED,
                    next: std::ptr::null(),
                    node: node.into(),
                    nodeUserData: user_data(node),
                    row,
                    expanded: events::flag(open),
                });
            }
        },
    );
}

/// The tree state of `node`, if it's a tree made through the API.
fn with_tree<T>(node: MimiNode, f: impl FnOnce(&TreeState) -> Result<T>) -> Result<T> {
    rows::with_rows(node, "tree", |_, _, state| {
        let tree =
            state.tree.as_ref().ok_or_else(|| Error::of("tree", "kind", format!("node {} isn't a tree", node.0)))?;
        f(tree)
    })
}

/// The items an app passed: typed, flags known, keys unique.
///
/// # Safety
/// `items` points to `count` items.
unsafe fn items(items: *const MimiTreeItem, count: u32) -> Result<Vec<(u64, bool)>> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for (i, item) in unsafe { array(items, count, "items")? }.iter().enumerate() {
        let what = format!("items[{i}]");
        unsafe { input(item, &what, &[])? };
        if item.flags & !MIMI_TREE_ITEM_OPENS_BIT != 0 {
            return Err(Error::of(
                "items.flags",
                "bits",
                format!("{what}.flags has unknown bits {:#x}", item.flags & !MIMI_TREE_ITEM_OPENS_BIT),
            ));
        }
        if !seen.insert(item.key) {
            return Err(Error::of("items", "unique", format!("items has row {} twice: keys are unique", item.key)));
        }
        out.push((item.key, item.flags & MIMI_TREE_ITEM_OPENS_BIT != 0));
    }
    Ok(out)
}

/// Sets `parent`'s children (`None`: the roots), checked against cycles.
fn set_children(tree: MimiNode, parent: Option<u64>, items: Vec<(u64, bool)>) -> Result<()> {
    rows::not_building()?;
    with_tree(tree, |state| {
        // Checked, then changed in place: copying every row to change one
        // parent's would make a big tree slow to fill as it opens.
        let same =
            state.data.with_untracked(|data| check_children(data, parent, &items).map(|_| data.has(parent, &items)))?;
        // The same rows again (an app that sets them whenever it reads
        // them) would have the core lay out every open row again for none.
        // Any change still does: the core flattens the open rows whole.
        if same {
            return Ok(());
        }
        let mut forgotten = Vec::new();
        rows::app_change(|| state.data.update(|data| forgotten = data.set(parent, &items)));
        // A row gone isn't open: kept, it would come back from
        // mimiGetTreeExpanded, and open again if a row came back with its key.
        if !forgotten.is_empty() {
            let forgotten: HashSet<u64> = forgotten.into_iter().collect();
            let open = state.expanded.get_untracked();
            if open.iter().any(|k| forgotten.contains(k)) {
                let open: Vec<u64> = open.into_iter().filter(|k| !forgotten.contains(k)).collect();
                // As the app's: not reported back.
                *state.set.borrow_mut() = open.clone();
                state.expanded.set(open);
            }
        }
        Ok(())
    })
}

/// An error unless `items` can be `parent`'s children in `data`.
fn check_children(data: &TreeData, parent: Option<u64>, items: &[(u64, bool)]) -> Result<()> {
    if let Some(parent) = parent {
        if !data.parent.contains_key(&parent) {
            return Err(Error::of("parent", "unknown", format!("row {parent} isn't one of the tree's")));
        }
        if !data.opens.contains(&parent) {
            return Err(Error::of(
                "parent",
                "opens",
                format!("row {parent} doesn't open: give it MIMI_TREE_ITEM_OPENS_BIT"),
            ));
        }
        if let Some((key, _)) = items.iter().find(|(key, _)| data.is_under(parent, *key)) {
            return Err(Error::of("items", "cycle", format!("row {key} would go inside itself, under row {parent}")));
        }
    }
    Ok(())
}

/// Sets a tree's top rows, in order. A key that was under another row
/// moves to the top; rows no longer in the tree go, with what was under
/// them.
///
/// # Safety
/// `items` points to `itemCount` items.
///
/// @errors node
/// @param items len=itemCount
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiSetTreeRoots(tree: MimiNode, itemCount: u32, items: *const MimiTreeItem) -> MimiResult {
    api("mimiSetTreeRoots", &[("tree", tree.0)], || {
        kinds::node("mimiSetTreeRoots", "tree", tree)?;
        let items = unsafe { self::items(items, itemCount)? };
        set_children(tree, None, items)
    })
}

/// Sets the children of one of a tree's rows that opens, in order: when
/// the user first opens it (`TREE_ROW_EXPANDED_CHANGED`), or before. A key
/// that was under another row moves here; rows no longer in the tree go,
/// with what was under them.
///
/// # Safety
/// `items` points to `itemCount` items.
///
/// @errors node
/// @param items len=itemCount
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiSetTreeChildren(
    tree: MimiNode,
    parent: MimiRowKey,
    itemCount: u32,
    items: *const MimiTreeItem,
) -> MimiResult {
    api("mimiSetTreeChildren", &[("tree", tree.0)], || {
        kinds::node("mimiSetTreeChildren", "tree", tree)?;
        let items = unsafe { self::items(items, itemCount)? };
        set_children(tree, Some(parent), items)
    })
}

/// Says a row's children are being read (a folder on a network share):
/// once it has for half a second, the platform's spinner shows where the
/// row's disclosure is, so a folder read quicker opens without one
/// flashing. Set it back when `mimiSetTreeChildren` has them.
///
/// @errors node
#[unsafe(no_mangle)]
pub extern "C" fn mimiSetTreeRowLoading(tree: MimiNode, row: MimiRowKey, loading: MimiBool32) -> MimiResult {
    api("mimiSetTreeRowLoading", &[("tree", tree.0)], || {
        kinds::node("mimiSetTreeRowLoading", "tree", tree)?;
        rows::not_building()?;
        with_tree(tree, |state| {
            state.loading.update(|set| {
                if boolean(loading) {
                    set.insert(row);
                } else {
                    set.remove(&row);
                }
            });
            Ok(())
        })
    })
}

/// The rows open now, by the user or by `mimiSetTreeExpanded`, by the
/// two-call idiom: a row in a closed one keeps its place among them, as
/// `mimiSetTreeExpanded` keeps it.
///
/// # Safety
/// `rowCountOutput` is valid for a write; `rows` holds `rowCapacityInput`
/// keys.
///
/// @gets mimiSetTreeExpanded
/// @errors node SIZE_INSUFFICIENT
/// @param rows optional len=rowCapacityInput
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetTreeExpanded(
    tree: MimiNode,
    rowCapacityInput: u32,
    rowCountOutput: *mut u32,
    rows: *mut MimiRowKey,
) -> MimiResult {
    api("mimiGetTreeExpanded", &[("tree", tree.0)], || {
        kinds::node("mimiGetTreeExpanded", "tree", tree)?;
        with_tree(tree, |state| {
            // Only the tree's rows: a key set before its row came isn't one.
            let open: Vec<u64> = state.data.with_untracked(|data| {
                state.expanded.get_untracked().into_iter().filter(|k| data.parent.contains_key(k)).collect()
            });
            unsafe { write_array(&open, rowCapacityInput, rowCountOutput, rows) }
        })
    })
}

/// Opens these rows, closing the others. A key stays while its row is in a
/// closed one, so opening that shows it open again. Not reported back as
/// `TREE_ROW_EXPANDED_CHANGED`.
///
/// # Safety
/// `rows` points to `rowCount` keys.
///
/// @errors node
/// @param rows len=rowCount
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiSetTreeExpanded(tree: MimiNode, rowCount: u32, rows: *const MimiRowKey) -> MimiResult {
    api("mimiSetTreeExpanded", &[("tree", tree.0)], || {
        kinds::node("mimiSetTreeExpanded", "tree", tree)?;
        rows::not_building()?;
        let new = unsafe { rows::unique_keys(rows, rowCount, "rows")? };
        with_tree(tree, |state| {
            *state.set.borrow_mut() = new.clone();
            state.expanded.set(new);
            Ok(())
        })
    })
}
