//! The data flowing between the core and a backend.

use crate::a11y::A11yProps;
use crate::any_value::AnyValue;
use crate::geometry::{Insets, Point, Rect, Size};
use crate::input::SurfaceInput;
use crate::services::Shortcut;
use crate::surface::{SurfaceHandle, SurfaceSize};
use crate::widget::{ColumnSort, NodeId, Prop, RowKey, TreeIndent, WidgetKind};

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

#[derive(Clone, Debug, PartialEq)]
pub enum EventValue {
    Text(String),
    Bool(bool),
    /// A `Slider`'s or `NumberInput`'s new value.
    Number(f64),
    /// A `ColorWell`'s new colour, an opaque [`Color::Rgba`].
    Color(crate::draw::Color),
    /// A `List`'s or `Table`'s selected rows.
    Rows(Vec<RowKey>),
    /// The column a `Table` is sorted by now, and which way.
    Sort(ColumnSort),
    /// The option chosen in a `Select` or `RadioGroup`, the item or tab
    /// chosen in a `Sidebar`, `Tabs` or `DocumentTabs`.
    Index(usize),
}

/// Something that happened in the native UI.
#[derive(Clone, Debug, PartialEq)]
pub enum UiEvent {
    Click,
    /// The user changed a control's value. The native widget already shows it.
    Changed(EventValue),
    Submit,
    /// A `SearchInput` asks for a search for its text, when the platform
    /// does: as the user types (after a pause, where the platform waits for
    /// one), on Return, and when the field is cleared. Not for text the
    /// core set.
    Search(String),
    /// The user picked a `SearchInput`'s suggestion (a click, or Return on
    /// the one the arrows reached): its index in `Suggestions`. The field's
    /// text is the app's to set.
    SuggestionChosen(usize),
    FocusIn,
    FocusOut,
    WindowResized(Size),
    WindowCloseRequested,
    /// A window became the active one, the one taking keys, or stopped being it. It keeps its
    /// focused control through this, so no `FocusOut` comes. The core passes it on to the
    /// `GpuSurface`s in the window, which paint their own carets.
    WindowActiveChanged(bool),
    /// The user put a window in full screen, or took it out (the title
    /// bar's button, the window manager's key), or the platform did. Not
    /// reported for the app's own `FullScreen`. The core absorbs it as
    /// `FullScreen`.
    FullScreenChanged(bool),
    /// The user maximized a window or restored it (the title bar's button,
    /// a double-click on it, the window manager's key), or the platform
    /// did. Not reported for the app's own `Maximized`. The core absorbs
    /// it as `Maximized`.
    MaximizedChanged(bool),
    /// A window's restored frame (`Prop::Frame`): once as it shows, then as
    /// the user moves or resizes it while it's neither maximized nor in full
    /// screen. Not reported for the app's own `Frame`. The core absorbs it
    /// as `Frame`.
    FrameChanged(crate::WindowFrame),
    /// The user showed or hid a `Sidebar` (the platform's own toggle, its
    /// divider dragged away), or the platform did. Not reported for the
    /// app's own `SidebarShown`. The core absorbs it as `SidebarShown`.
    SidebarShownChanged(bool),
    /// The user dismissed a `Popover` (a click outside, Escape), or the
    /// platform did. Not reported for the app's own `PopoverShown`. The
    /// core absorbs it as `PopoverShown`.
    PopoverShownChanged(bool),
    /// A `Sidebar`'s item was activated, as a list's row is (double-clicked,
    /// or Enter pressed on it), where the platform's sidebar has that: its
    /// index across the sections.
    SidebarItemActivated(usize),
    /// The user asked to close one of `DocumentTabs`' tabs (its close
    /// button, a middle click, the platform's own close): its index. The
    /// tab stays until the app takes it away.
    TabCloseRequested(usize),
    /// The user moved one of `DocumentTabs`' tabs from `from` to `to`
    /// (dragged it, or moved it from the keyboard). The platform already
    /// shows it there; the core absorbs it into `TabTitles` and
    /// `SelectedIndex`.
    TabMoved {
        from: usize,
        to: usize,
    },
    /// The user asked `DocumentTabs` for a new tab (the platform's new-tab
    /// button).
    NewTabRequested,
    /// Platform metrics changed (text size, color scheme, …).
    MetricsChanged,
    /// A `ScrollView`'s or `List`'s scroll offset changed (by the user or
    /// by `ScrollTo`).
    Scrolled(Point),
    /// A `List` or `Table` realised a row: it's in view, or about to be.
    /// The core mounts the row and sends its host (a table's: its cells').
    RowShown(RowKey),
    /// A `List` or `Table` let go of a row it had shown. The core disposes it.
    RowHidden(RowKey),
    /// A `List`'s or `Table`'s row was activated: double-clicked, or Enter
    /// pressed on it.
    RowActivated(RowKey),
    /// The width a `List` gives its rows, when it isn't the list's own
    /// width (scroll bars that take room from the rows, list insets). Rows
    /// are laid out at that width.
    RowWidth(f32),
    /// Where a `ScrollView`'s viewport is in its frame, when its scroll
    /// bars or frame take room from its content (classic scroll bars, not
    /// overlay ones). Its content is laid out in what's left.
    ViewportInsets(Insets),
    /// The widths a `Table`'s columns give their cells, in column order:
    /// once they're known, and whenever they change (the user resized a
    /// column, the table was resized). Cells are laid out at them.
    ColumnWidths(Vec<f32>),
    /// How high a `Table`'s row is without its cells that fill their row
    /// (`ColumnData::fills_row`): as its other cells make it, and at least
    /// the platform's row height. Sent for tables with such a column, once
    /// known and whenever it changes; those cells are laid out at least
    /// this high, so they fill the row the platform makes.
    RowHeight(RowKey, f32),
    /// The user opened (`true`) or closed a `Tree`'s row: its disclosure,
    /// the platform's keys, assistive technology. The core takes it into
    /// the open set and sends the rows again. A platform that opens
    /// several rows at once reports each.
    RowExpanded(RowKey, bool),
    /// How far a `Tree` indents its rows' content: once known, and
    /// whenever it changes. Rows are laid out at the rows' width less it.
    TreeIndent(TreeIndent),
    /// A pointer event on a drawn custom widget, in its coordinates.
    Pointer(PointerEvent),
    /// A widget's natural size changed on its own (an image finished
    /// loading); the core measures it again.
    Remeasure,
    /// An event of a custom widget or native view, of its own type.
    Custom(AnyValue),
    /// The item of the node's context menu with this id was chosen.
    ContextMenuItem(u32),
    /// The item with this id was chosen in the menu of one of a sidebar's
    /// items (`SidebarItemData::menu`): apart from the sidebar's own
    /// context menu, whose ids are another set.
    SidebarItemMenuItem(u32),
    /// The pointer came over a node that reports it (`Prop::Hover`), or
    /// over anything inside it (`true`), or left it (`false`).
    Hover(bool),
    /// A node that reports it (`Prop::DoubleClick`) was double-clicked.
    DoubleClick,
    /// The item of a `MenuButton`'s or `SplitButton`'s menu with this id
    /// was chosen.
    MenuItem(u32),
    /// A key the node takes (`Prop::Keys`) was pressed while it, or a
    /// control inside it that doesn't use the key, had keyboard focus.
    Key(Shortcut),
    /// Files a node takes (`Prop::FileDrop`) are being dragged over it
    /// (`true`), or no longer are: they left, or were dropped.
    DropHover(bool),
    /// Files and folders were dropped on a node: the ones it takes, in
    /// the order the platform gave them.
    FilesDropped(Vec<std::path::PathBuf>),
    /// Rows dragged within a list were dropped (`Prop::RowMoves`): the
    /// rows, in the list's order, and where, as `RowMoves::target` put it.
    /// The list shows nothing moved: the app moves its data.
    RowsMoved {
        rows: Vec<crate::RowKey>,
        to: crate::RowDrop<crate::RowKey>,
    },
    /// A `GpuSurface`'s native surface exists: the app can make its GPU
    /// surface on it. Reported once, before any `SurfaceResized`; its size
    /// may still be empty.
    SurfaceReady(SurfaceHandle),
    /// A `GpuSurface`'s size in pixels, or its scale, changed.
    SurfaceResized(SurfaceSize),
    /// Keys or the pointer on a `GpuSurface` that takes input.
    SurfaceInput(SurfaceInput),
    /// The platform ended a `GpuSurface`'s pointer lock, or couldn't make
    /// it: its window stopped being the active one. The core absorbs it
    /// as `PointerLock(false)`.
    PointerLockEnded,
    /// The platform ended a `GpuSurface`'s keyboard grab, or couldn't make
    /// it: the surface lost focus, or its window stopped being the active
    /// one. The core absorbs it as `KeyboardGrab(false)`.
    KeyboardGrabEnded,
}

impl UiEvent {
    /// Whether a widget of `kind` sends this event by itself: the
    /// protocol's table, beside [`Prop::applies_to`]. Events a prop turns
    /// on for any node that takes it ([`UiEvent::turned_on_by`]) aren't
    /// in it; the backends' own signals to the core (`Remeasure`,
    /// `MetricsChanged`, `RowWidth`, `ViewportInsets`) come from any kind.
    /// The headless backend sends nothing else, so the tests check it.
    ///
    /// A new event must say who sends it: the match has no catch-all.
    pub fn sent_by(&self, kind: WidgetKind) -> bool {
        use WidgetKind as K;
        let fields = matches!(kind, K::TextInput | K::PasswordInput | K::SearchInput | K::TextArea);
        let lists = matches!(kind, K::List | K::Table | K::Tree);
        match self {
            UiEvent::Click => matches!(kind, K::Button | K::SplitButton | K::ToggleButton),
            UiEvent::Changed(value) => match value {
                EventValue::Text(_) => fields,
                EventValue::Bool(_) => matches!(kind, K::Checkbox | K::Switch | K::ToggleButton),
                EventValue::Number(_) => matches!(kind, K::Slider | K::NumberInput | K::Split),
                EventValue::Color(_) => kind == K::ColorWell,
                EventValue::Rows(_) => lists,
                EventValue::Sort(_) => kind == K::Table,
                EventValue::Index(_) => {
                    matches!(kind, K::Select | K::RadioGroup | K::Tabs | K::DocumentTabs | K::Sidebar)
                }
            },
            UiEvent::Submit => matches!(kind, K::TextInput | K::PasswordInput | K::SearchInput),
            UiEvent::Search(_) | UiEvent::SuggestionChosen(_) => kind == K::SearchInput,
            // Whatever takes the keyboard focus: the platform says which.
            UiEvent::FocusIn | UiEvent::FocusOut => !matches!(kind, K::Window | K::Fragment),
            UiEvent::WindowResized(_)
            | UiEvent::WindowCloseRequested
            | UiEvent::WindowActiveChanged(_)
            | UiEvent::FullScreenChanged(_)
            | UiEvent::MaximizedChanged(_)
            | UiEvent::FrameChanged(_) => kind == K::Window,
            UiEvent::SidebarShownChanged(_) | UiEvent::SidebarItemActivated(_) => kind == K::Sidebar,
            UiEvent::PopoverShownChanged(_) => kind == K::Popover,
            UiEvent::TabCloseRequested(_) | UiEvent::TabMoved { .. } | UiEvent::NewTabRequested => {
                kind == K::DocumentTabs
            }
            UiEvent::Scrolled(_) => kind == K::ScrollView || lists,
            UiEvent::RowShown(_) | UiEvent::RowHidden(_) | UiEvent::RowActivated(_) | UiEvent::RowHeight(_, _) => lists,
            UiEvent::ColumnWidths(_) => kind == K::Table,
            UiEvent::RowExpanded(_, _) | UiEvent::TreeIndent(_) => kind == K::Tree,
            UiEvent::RowsMoved { .. } => matches!(kind, K::List | K::Tree),
            UiEvent::Pointer(_) | UiEvent::Custom(_) => matches!(kind, K::Custom(_)),
            UiEvent::MenuItem(_) => matches!(kind, K::MenuButton | K::SplitButton),
            UiEvent::SurfaceReady(_)
            | UiEvent::SurfaceResized(_)
            | UiEvent::SurfaceInput(_)
            | UiEvent::PointerLockEnded
            | UiEvent::KeyboardGrabEnded => kind == K::GpuSurface,
            // A sidebar's items have their own menus, in its sections.
            UiEvent::SidebarItemMenuItem(_) => kind == K::Sidebar,
            // Turned on by a prop, on whatever takes it.
            UiEvent::ContextMenuItem(_)
            | UiEvent::Hover(_)
            | UiEvent::DoubleClick
            | UiEvent::Key(_)
            | UiEvent::DropHover(_)
            | UiEvent::FilesDropped(_) => false,
            UiEvent::MetricsChanged | UiEvent::Remeasure | UiEvent::RowWidth(_) | UiEvent::ViewportInsets(_) => true,
        }
    }

    /// Whether `prop`, set on a node, makes it send this event: a
    /// container's clicks (`Prop::Click`), the keys it takes, a context
    /// menu's items, files dropped.
    pub fn turned_on_by(&self, prop: &Prop) -> bool {
        match (self, prop) {
            (UiEvent::Click, Prop::Click(on))
            | (UiEvent::DoubleClick, Prop::DoubleClick(on))
            | (UiEvent::Hover(_), Prop::Hover(on)) => *on,
            (UiEvent::Key(_), Prop::Keys(keys)) => !keys.is_empty(),
            (UiEvent::ContextMenuItem(_), Prop::ContextMenu(items)) => !items.is_empty(),
            (UiEvent::ContextMenuItem(_), Prop::ContextMenuOnOpen(on_open)) => on_open.is_some(),
            (UiEvent::DropHover(_) | UiEvent::FilesDropped(_), Prop::FileDrop(drop)) => drop.is_some(),
            _ => false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerKind {
    Down,
    Up,
}

/// A primary-button pointer event. Position in the node's coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointerEvent {
    pub kind: PointerKind,
    pub position: Point,
}
