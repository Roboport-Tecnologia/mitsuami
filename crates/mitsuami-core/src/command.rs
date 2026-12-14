//! The data flowing between the core and a backend.

use crate::a11y::A11yProps;
use crate::geometry::{Point, Rect, Size};
use crate::widget::{NodeId, Prop, RowKey, WidgetKind};

/// A change the backend must apply to the native widget tree.
///
/// Commands arrive in batches. Within a batch, order matters: a node is
/// always created before it is inserted, and a subtree root is removed before
/// it is destroyed.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// Native views start with a zero frame; the core only sends frames
    /// that differ from the last one it sent.
    Create {
        id: NodeId,
        kind: WidgetKind,
        props: Vec<Prop>,
    },
    SetProp {
        id: NodeId,
        prop: Prop,
    },
    Insert {
        parent: NodeId,
        child: NodeId,
        index: usize,
    },
    Remove {
        parent: NodeId,
        child: NodeId,
    },
    /// Frees a node. Sent for every native node of a destroyed subtree,
    /// children first. The subtree's root has already been removed from its
    /// parent; nodes inside it may still be attached to each other.
    Destroy {
        id: NodeId,
    },
    /// Parent-relative, logical units. Never sent for windows.
    SetFrame {
        id: NodeId,
        frame: Rect,
    },
    SetA11y {
        id: NodeId,
        a11y: A11yProps,
    },
    /// Window content size requested by the app. The platform may refuse it
    /// (a window in full screen keeps the screen's), or give it no smaller
    /// than the window's `MinSize`; it reports the size it gives as
    /// `WindowResized`.
    SetWindowSize {
        id: NodeId,
        size: Size,
    },
    /// The keyboard (Tab) order of a window's focusable controls. Sent when
    /// it changes. Backends chain focus in this order; which controls can
    /// actually take focus stays a platform decision (e.g. macOS keyboard
    /// navigation settings).
    SetFocusOrder {
        window: NodeId,
        order: Vec<NodeId>,
    },
    /// Scrolls a `ScrollView` or `List` so `offset` (content coordinates) is at its
    /// top-left. Already clamped by the core. Like user scrolling, it makes
    /// the backend report `Scrolled`.
    ScrollTo {
        id: NodeId,
        offset: Point,
    },
    Focus {
        id: NodeId,
    },
    /// Brings a window forward as the platform's apps do when asked to
    /// show one that's open already: the app activated, the window
    /// restored if minimized, raised and made the one taking keys. Before
    /// any `Focus` in the batch. A window not shown yet (created in this
    /// batch) comes forward when it is.
    Present {
        window: NodeId,
    },
    /// Centres a window on its screen's work area now, as `Placement::Centred`
    /// does when it opens; a window not shown yet is centred as it shows.
    /// Where the platform places windows itself (Wayland, GTK), it stays.
    CentreWindow {
        window: NodeId,
    },
    /// Selects these characters of a text field's or text area's text,
    /// counted in Unicode scalar values, within it and on grapheme
    /// boundaries (the app counts graphemes). A `Focus` for the
    /// field comes first in the batch: a selection is the focused field's.
    SelectText {
        id: NodeId,
        range: std::ops::Range<usize>,
    },
    /// Scrolls a `List` or `Table` just enough to show a row, as the platform's own
    /// "scroll to row" does. The platform then reports `Scrolled`, and the
    /// rows it shows.
    ScrollToRow {
        id: NodeId,
        row: RowKey,
    },
    /// A `List`'s or `Table`'s rows change in one place: the `remove` rows
    /// from `at` go, and `insert` take their place, as its `Prop::Rows`
    /// would be after it (which the core keeps so). For rows that change a
    /// few at a time among many (a log, a chat): the platform's list
    /// takes the splice as it is (GTK's store, AppKit's table, XAML's and
    /// Qt's models), rather than a whole new order to diff. `insert` holds
    /// no row the list has outside the rows removed; one it removes and
    /// inserts again moved.
    SpliceRows {
        id: NodeId,
        at: usize,
        remove: usize,
        insert: Vec<RowKey>,
    },
}

/// Whether a [`Command::SpliceRows`] puts back a row it takes out of
/// `removed` (the rows it replaces): a move, which a backend shows as its
/// list shows moves (by its whole-order diff) rather than as a row gone and
/// a new one.
pub fn splice_moves_rows(removed: &[RowKey], insert: &[RowKey]) -> bool {
    match (removed.len(), insert.len()) {
        (0, _) | (_, 0) => false,
        (r, i) if r * i <= 256 => insert.iter().any(|k| removed.contains(k)),
        _ => {
            let removed: std::collections::HashSet<&RowKey> = removed.iter().collect();
            insert.iter().any(|k| removed.contains(k))
        }
    }
}

pub use mitsuami_model::command::*;
