//! Lists.

use super::*;

/// A string a caller gives: UTF-8, a pointer and a length.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MitsuamiStr {
    pub ptr: *const u8,
    pub len: usize,
}

/// What a list's or tree's `moved` gets.
pub(crate) type Moved = extern "C" fn(*mut c_void, u32, *const MitsuamiStr, usize, u32, *const u8, usize);

/// Tells the caller rows were dragged and dropped: their keys, and where
/// (0 onto `key`, 1 before it, 2 at the end).
pub(crate) fn report_moved(moved: &Moved, user: *mut c_void, id: u32, keys: &[String], to: &RowDrop<String>) {
    let strs: Vec<MitsuamiStr> = keys.iter().map(|k| MitsuamiStr { ptr: k.as_ptr(), len: k.len() }).collect();
    let (kind, key) = match to {
        RowDrop::On(key) => (0, key.as_str()),
        RowDrop::Before(key) => (1, key.as_str()),
        RowDrop::End => (2, ""),
    };
    moved(user, id, strs.as_ptr(), strs.len(), kind, key.as_ptr(), key.len());
}

/// What a list asks of its caller. The list's id comes with each call.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MitsuamiListCallbacks {
    /// Builds the row for a key when the platform shows it: a node in no
    /// tree yet (0 for an empty row).
    pub build_row: extern "C" fn(*mut c_void, u32, *const u8, usize) -> u32,
    /// The platform let a row go: its node is destroyed.
    pub release_row: extern "C" fn(*mut c_void, u32, u32),
    /// The user changed the selection; `mitsuami_list_selected` has it.
    pub selection_changed: extern "C" fn(*mut c_void, u32),
    /// The user activated a row (double-click, Return): its key.
    pub activated: extern "C" fn(*mut c_void, u32, *const u8, usize),
    pub user: *mut c_void,
    /// Where rows dragged within the list can be dropped: 1 onto rows, 2
    /// between rows, both or-ed; 0, rows don't move.
    pub moves: u32,
    /// Rows were dragged and dropped (`moves`): their keys, in the list's
    /// order, and where: `to` is 0 onto the row `to_key`, 1 before it, 2
    /// at the end.
    pub moved: extern "C" fn(*mut c_void, u32, *const MitsuamiStr, usize, u32, *const u8, usize),
    /// Nonzero: rows don't animate in where the platform animates them
    /// (WinUI's list view slides and fades them in, again when they all
    /// change), for lists whose rows move or change wholesale. 0 keeps the
    /// platform's.
    pub still: u32,
}

pub(crate) struct ListState {
    pub(crate) keys: Signal<Vec<String>>,
    pub(crate) selected: Signal<Vec<String>>,
    /// The selection as the caller last set it, so setting it isn't
    /// reported back as the user's.
    pub(crate) set: Rc<RefCell<Vec<String>>>,
    pub(crate) sort: Option<TableSort>,
    /// Scrolls it to a row.
    pub(crate) handle: ListHandle<String>,
    /// What dragging a row carries out, by its key (lists and tables).
    pub(crate) files: Option<Signal<HashMap<String, std::path::PathBuf>>>,
}

/// A table's sort, by column index, and as the caller last set it, so
/// setting it isn't reported back as the user's.
pub(crate) type TableSort = (Signal<Sort<usize>>, Rc<Cell<Sort<usize>>>);

pub(crate) fn list<T>(id: u32, f: impl FnOnce(&ListState) -> T) -> Result<T, String> {
    LISTS.with(|l| l.borrow().get(&id).map(f)).ok_or_else(|| format!("node {id} isn't a list"))
}

/// # Safety
/// `strings` points to `count` strings, each as [`string`] says.
pub(crate) unsafe fn strings(strings: *const MitsuamiStr, count: usize) -> Result<Vec<String>, String> {
    if count == 0 {
        return Ok(Vec::new());
    }
    let strings = unsafe { std::slice::from_raw_parts(strings, count) };
    strings.iter().map(|s| unsafe { string(s.ptr, s.len) }).collect()
}

/// A node the caller made, as a row's content.
pub(crate) struct Adopt(pub(crate) u32);

impl View for Adopt {
    fn build(self, ui: &Ui) -> NodeId {
        if self.0 == 0 { ui.create(WidgetKind::Container, Vec::new()) } else { node(self.0) }
    }
}

/// Makes a list: the platform's own list control, which builds rows (with
/// `build_row`) only as it shows them. Rows are keyed by strings, unique
/// in the list. It selects one row at a time until its `SelectionMode`
/// says otherwise.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_create_list(callbacks: MitsuamiListCallbacks) -> u32 {
    guard(|| {
        let ui = ui()?;
        let cb = Rc::new(callbacks);
        let id = Rc::new(Cell::new(0));
        let owner = Owner::new_root();
        let set = Rc::new(RefCell::new(Vec::new()));
        let handle = ListHandle::new();
        let (keys, selected, files, list) = owner.with(|| {
            let (keys, selected) = (signal(Vec::<String>::new()), signal(Vec::<String>::new()));
            let files = signal(HashMap::<String, std::path::PathBuf>::new());
            let (row_cb, row_id) = (cb.clone(), id.clone());
            let (activate_cb, activate_id) = (cb.clone(), id.clone());
            let list = List::new(
                keys,
                |key: &String| key.clone(),
                move |key: String| {
                    let (cb, list) = (row_cb.clone(), row_id.get());
                    let row = (cb.build_row)(cb.user, list, key.as_ptr(), key.len());
                    if row != 0 {
                        on_cleanup(move || (cb.release_row)(cb.user, list, row));
                    }
                    Adopt(row)
                },
            )
            .selected(selected)
            .handle(handle.clone())
            .drag_files(move |key: &String| files.with(|f| f.get(key).cloned()))
            .on_activate(move |key: String| {
                (activate_cb.activated)(activate_cb.user, activate_id.get(), key.as_ptr(), key.len())
            });
            let list = match cb.still {
                0 => list,
                _ => list.native(mitsuami::platform! {
                    windows => mitsuami::winui::without_item_animations(),
                    _ => mitsuami::core::Tweak::none(),
                }),
            };
            let list = match cb.moves {
                0 => list,
                moves => {
                    let moves = RowMoves { onto_rows: moves & 1 != 0, between_rows: moves & 2 != 0 };
                    let (moved_cb, moved_id) = (cb.clone(), id.clone());
                    list.on_move(moves, move |keys: Vec<String>, to: RowDrop<String>| {
                        report_moved(&moved_cb.moved, moved_cb.user, moved_id.get(), &keys, &to)
                    })
                }
            };
            let (changed_cb, changed_id, set) = (cb.clone(), id.clone(), set.clone());
            watch(
                move || selected.get(),
                // What the caller set comes back once; from then on, the
                // user can pick it again.
                move |now, _| {
                    if set.replace(now.clone()) != *now {
                        (changed_cb.selection_changed)(changed_cb.user, changed_id.get());
                    }
                },
            );
            (keys, selected, files, list.build(&ui))
        });
        id.set(list.raw32());
        LISTS.with(|l| {
            l.borrow_mut()
                .insert(list.raw32(), ListState { keys, selected, set, sort: None, handle, files: Some(files) })
        });
        free_with_node(&ui, list, owner);
        Ok(list.raw32())
    })
    .unwrap_or(0)
}

/// The list's rows, by key, in order.
///
/// # Safety
/// `keys` points to `count` strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_list_set_keys(id: u32, keys: *const MitsuamiStr, count: usize) -> bool {
    guard(|| {
        let new = unsafe { strings(keys, count)? };
        list(id, |l| l.keys)?.set(new);
        Ok(())
    })
    .is_some()
}

/// What dragging a list's or table's rows carries out of the app: the file
/// or folder at `paths[i]` for the row `keys[i]`. Dragging a row gives a
/// copy of its file to the file manager or another app, and dragging a
/// selected row carries every selected row's, as the platform drags a
/// selection. Rows without a file don't drag. Set again to change them.
///
/// # Safety
/// `keys` and `paths` each point to `count` strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_list_set_row_files(
    id: u32,
    keys: *const MitsuamiStr,
    paths: *const MitsuamiStr,
    count: usize,
) -> bool {
    guard(|| {
        let (keys, paths) = unsafe { (strings(keys, count)?, strings(paths, count)?) };
        let (files, rows) = list(id, |l| (l.files, l.keys))?;
        let files = files.ok_or_else(|| format!("node {id}'s rows don't drag out"))?;
        files.set(keys.into_iter().zip(paths.into_iter().map(Into::into)).collect());
        // The rows are what sends their files: built again, they send these.
        rows.update(|_| {});
        Ok(())
    })
    .is_some()
}

/// Selects the rows with these keys.
///
/// # Safety
/// `keys` points to `count` strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_list_set_selected(id: u32, keys: *const MitsuamiStr, count: usize) -> bool {
    guard(|| {
        let new = unsafe { strings(keys, count)? };
        let (selected, set) = list(id, |l| (l.selected, l.set.clone()))?;
        *set.borrow_mut() = new.clone();
        selected.set(new);
        Ok(())
    })
    .is_some()
}

/// Scrolls a list or table just enough to show the row with this key,
/// shown yet or not; a key it doesn't have yet is scrolled to once it has.
///
/// # Safety
/// The key is as [`string`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_list_scroll_to(id: u32, key: MitsuamiStr) -> bool {
    guard(|| {
        let key = unsafe { string(key.ptr, key.len)? };
        list(id, |l| l.handle.clone())?.scroll_to(&key);
        Ok(())
    })
    .is_some()
}

/// How many rows are selected; `mitsuami_list_selected_key` gives each.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_list_selected_count(id: u32) -> usize {
    guard(|| list(id, |l| l.selected.with(|s| s.len()))).unwrap_or(0)
}

/// The key of the `index`th selected row: its length, with `*ptr` set to
/// its bytes, valid until the selection changes.
///
/// # Safety
/// `ptr` is valid for a write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_list_selected_key(id: u32, index: usize, ptr: *mut *const u8) -> usize {
    guard(|| {
        list(id, |l| {
            l.selected.with(|s| {
                let key = s.get(index).map(|k| (k.as_ptr(), k.len())).unwrap_or((std::ptr::null(), 0));
                unsafe { *ptr = key.0 };
                key.1
            })
        })
    })
    .unwrap_or(0)
}
