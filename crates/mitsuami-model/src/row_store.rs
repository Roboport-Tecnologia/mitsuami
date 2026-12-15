//! `RowStore`: a list's or table's rows that change a few at a time.

use std::cell::RefCell;
use std::ops::{Bound, RangeBounds};
use std::rc::{Rc, Weak};

use mitsuami_reactive::{Signal, signal};

/// The rows of a [`List`](crate::List) or [`Table`](crate::Table) that
/// change a few at a time among many: a log, a chat, a feed. Each change
/// reaches the list, and the platform's list, as what changed (rows
/// inserted or removed in one place), where a `Vec` signal makes the list
/// read every item again and the platform diff the whole order: adding a
/// row to ten thousand costs that one row, not ten thousand.
///
/// ```ignore
/// let lines = RowStore::new();
/// List::from_store(lines.clone(), |l: &Line| l.id, |l| Text::new(l.text));
/// lines.push(Line { id: 7, text: "connected".into() });
/// ```
///
/// Keys are unique, as in any list. An item replaced by one with the same
/// key keeps its row (and the row's state), as in a list of a `Vec`; the
/// row isn't built again. A clone is the same store.
pub struct RowStore<T: 'static> {
    shared: Rc<RefCell<Shared<T>>>,
    /// Bumped on each change, so the lists reading the store run again.
    version: Signal<u64>,
}

struct Shared<T> {
    items: Vec<T>,
    /// What each list reading the store hasn't taken yet.
    readers: Vec<Weak<RefCell<Vec<Splice<T>>>>>,
}

/// A change to a store's items: the `remove` items from `at` went, and
/// `insert` took their place.
pub(crate) struct Splice<T> {
    pub at: usize,
    pub remove: usize,
    pub insert: Vec<T>,
}

/// The changes a list hasn't taken yet.
pub(crate) type Reader<T> = Rc<RefCell<Vec<Splice<T>>>>;

impl<T: Clone + 'static> RowStore<T> {
    /// An empty store, in the current scope.
    pub fn new() -> RowStore<T> {
        RowStore::from(Vec::new())
    }

    /// How many rows it has. Tracked: an effect reading it runs again when
    /// it changes.
    pub fn len(&self) -> usize {
        self.with(<[T]>::len)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The item at `index`, if there's one. Tracked.
    pub fn get(&self, index: usize) -> Option<T> {
        self.with(|items| items.get(index).cloned())
    }

    /// Calls `f` with the items, in order. Tracked.
    ///
    /// # Panics
    /// If `f` changes the store: change it once `f` returns.
    pub fn with<R>(&self, f: impl FnOnce(&[T]) -> R) -> R {
        self.version.get();
        self.with_untracked(f)
    }

    /// [`with`](Self::with), untracked.
    ///
    /// # Panics
    /// If `f` changes the store.
    pub fn with_untracked<R>(&self, f: impl FnOnce(&[T]) -> R) -> R {
        f(&self.shared.borrow().items)
    }

    /// Adds a row last.
    pub fn push(&self, item: T) {
        let end = self.shared.borrow().items.len();
        self.splice(end..end, [item]);
    }

    /// Adds rows last, in order.
    pub fn extend(&self, items: impl IntoIterator<Item = T>) {
        let end = self.shared.borrow().items.len();
        self.splice(end..end, items);
    }

    /// Inserts a row before the one at `index` (the row count: last).
    ///
    /// # Panics
    /// If `index` is past the last row, as `Vec::insert`.
    pub fn insert(&self, index: usize, item: T) {
        self.splice(index..index, [item]);
    }

    /// Removes the row at `index` and returns its item.
    ///
    /// # Panics
    /// If there's no row at `index`, as `Vec::remove`.
    pub fn remove(&self, index: usize) -> T {
        let item = self.shared.borrow().items[index].clone();
        self.splice(index..=index, []);
        item
    }

    /// Replaces the row at `index`: the same key keeps its row.
    ///
    /// # Panics
    /// If there's no row at `index`.
    pub fn replace(&self, index: usize, item: T) {
        self.splice(index..=index, [item]);
    }

    /// Removes the rows in `range` and puts `items` in their place, as
    /// `Vec::splice` (which every change is).
    ///
    /// # Panics
    /// If `range` is out of the rows, as `Vec::splice`; inside
    /// [`with`](Self::with); or once the scope the store was made in is
    /// disposed.
    pub fn splice(&self, range: impl RangeBounds<usize>, items: impl IntoIterator<Item = T>) {
        let insert: Vec<T> = items.into_iter().collect();
        // Before any change: a store half changed would show the lists
        // rows they never hear of.
        assert!(self.version.is_alive(), "RowStore::splice: the scope the store was made in was disposed");
        {
            let mut shared = self.shared_mut();
            let len = shared.items.len();
            let at = match range.start_bound() {
                Bound::Included(&i) => i,
                Bound::Excluded(&i) => i + 1,
                Bound::Unbounded => 0,
            };
            let end = match range.end_bound() {
                Bound::Included(&i) => i + 1,
                Bound::Excluded(&i) => i,
                Bound::Unbounded => len,
            };
            assert!(at <= end && end <= len, "RowStore::splice: {at}..{end} is out of its {len} rows");
            if at == end && insert.is_empty() {
                return;
            }
            shared.items.splice(at..end, insert.iter().cloned());
            shared.readers.retain(|reader| match reader.upgrade() {
                Some(reader) => {
                    reader.borrow_mut().push(Splice { at, remove: end - at, insert: insert.clone() });
                    true
                }
                None => false,
            });
        }
        self.version.update(|v| *v += 1);
    }

    /// Replaces every row: those whose keys stay keep their rows.
    pub fn set(&self, items: impl IntoIterator<Item = T>) {
        self.splice(.., items);
    }

    /// Removes every row.
    pub fn clear(&self) {
        self.splice(.., []);
    }

    /// The items now, and a reader of the changes from now on: for a list.
    pub(crate) fn read(&self) -> (Vec<T>, Reader<T>) {
        let reader: Reader<T> = Rc::new(RefCell::new(Vec::new()));
        let mut shared = self.shared_mut();
        shared.readers.push(Rc::downgrade(&reader));
        (shared.items.clone(), reader)
    }

    /// Tracks the store: an effect calling it runs again on each change.
    pub(crate) fn track(&self) {
        self.version.get();
    }

    fn shared_mut(&self) -> std::cell::RefMut<'_, Shared<T>> {
        self.shared.try_borrow_mut().unwrap_or_else(|_| {
            panic!("RowStore changed while it's read (inside `with`): change it once `with` returns")
        })
    }
}

impl<T: Clone + 'static> Default for RowStore<T> {
    fn default() -> Self {
        RowStore::new()
    }
}

impl<T: Clone + 'static> From<Vec<T>> for RowStore<T> {
    /// A store of these items, in the current scope.
    fn from(items: Vec<T>) -> Self {
        RowStore { shared: Rc::new(RefCell::new(Shared { items, readers: Vec::new() })), version: signal(0) }
    }
}

impl<T: 'static> Clone for RowStore<T> {
    fn clone(&self) -> Self {
        RowStore { shared: self.shared.clone(), version: self.version }
    }
}
