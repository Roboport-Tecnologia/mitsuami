//! The [`Backend`] implementation.

mod apply;
mod controls;
mod create;
mod fields;
mod focus;
mod handle;
mod input;
mod keys;
mod measure;
mod menus;
mod native_state;
pub(crate) mod new_window;
mod perform;
mod props;
pub(crate) mod reveal;
mod scroll;
mod selection;
mod styles;
mod truncate;
mod windows;

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use mitsuami_core::Color;
use mitsuami_core::a11y::{A11yAction, ActionError};
use mitsuami_core::backend::{
    Appearance, Backend, CaptureError, EventSink, Image, MeasureRequest, NativeState, PlatformMetrics, SyntheticInput,
};
use mitsuami_core::services::{MenuBarData, MenuCheck, MenuEntry, MenuOnOpen, Reply};
use mitsuami_core::units::SpacingScale;
use mitsuami_core::{
    AnyValue, AppInfo, ButtonRole, ButtonStyle, Command, CustomProps, HorizontalAlign, ImageFit, ImageSource, Insets,
    LayoutDirection, Modality, NodeId, Opaque, Orientation, Point, RowKey, Size, TabsStyle, TextStyle, Truncation,
    UiEvent, WidgetKind,
};
use windows_core::{EventRevoker, HSTRING, IInspectable, IUnknown, Interface};

use crate::bindings as w;
use crate::custom::{DrawnView, ErasedRender, Measure};
use crate::runtime;
use crate::surface::SurfaceHost;
use fields::inner_text_box;
pub(crate) use measure::measure_element;
pub(crate) use new_window::packaged;
use new_window::{set_icon, window_icon};
use styles::font_sizes;
pub(crate) use styles::{set_label_style, style};

/// Fluent's spacing ramp: 4, 8, 12, 16, 24 epx. The spacing tokens, and
/// the space the backend puts in its own chrome.
/// A `TreeView` indents each level by 16.
pub(crate) const SPACING: SpacingScale = SpacingScale { xs: 4.0, sm: 8.0, md: 12.0, lg: 16.0, xl: 24.0, indent: 16.0 };

/// How the backend behaves; apps and tests want different things.
#[derive(Clone, Debug)]
pub struct BackendOptions {
    /// Make windows visible once their first layout is applied. Tests keep
    /// them invisible: layout, events and capture all work without it.
    pub show_windows: bool,
    /// Keep a log of applied commands (for tests).
    pub record_commands: bool,
    /// Force this theme, so captures are comparable across machines.
    pub appearance: Option<Appearance>,
    /// Keep clipboard text in memory instead of the system clipboard (tests).
    pub private_clipboard: bool,
    /// Take this as the user's language, and write numbers and dates as
    /// its region does, in UTC, whatever the system's settings (tests).
    pub locale: Option<String>,
    /// Where windows put their toolbar.
    pub toolbar: ToolbarPlace,
    /// Where windows put their menu bar.
    pub menu_bar: MenuBarPlace,
    /// Where windows open.
    pub placement: WindowPlacement,
    /// Whether a menu bar in the title bar can be shown in full screen.
    pub full_screen_menu_bar: FullScreenMenuBar,
}

impl Default for BackendOptions {
    fn default() -> Self {
        BackendOptions {
            show_windows: true,
            record_commands: false,
            appearance: None,
            private_clipboard: false,
            locale: None,
            toolbar: ToolbarPlace::default(),
            menu_bar: MenuBarPlace::default(),
            placement: WindowPlacement::default(),
            full_screen_menu_bar: FullScreenMenuBar::default(),
        }
    }
}

/// Where a window's toolbar goes: on its own row under the title bar, after
/// the menu bar (the default), or in the title bar, in the room between the
/// title and the caption buttons, as in File Explorer and the Microsoft
/// Store. An app picks it for all its windows with
/// [`set_toolbar_place`](crate::set_toolbar_place) before [`run`](crate::run).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToolbarPlace {
    #[default]
    BelowTitleBar,
    InTitleBar(ToolbarAlign),
}

/// Where a window's menu bar goes: on its own row under the title bar (the
/// default), or in the title bar, so the content gets the row: after the
/// title, as in Paint and Visual Studio, or at its start, before the icon
/// and the title (the `TitleBar`'s `LeftHeader`). Or no bar at all: a
/// button at the title bar's start opens the menus, as Visual Studio's
/// compact menu does, and the title bar keeps room for document tabs. An
/// app picks it for all its windows with
/// [`set_menu_bar_place`](crate::set_menu_bar_place) before
/// [`run`](crate::run).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MenuBarPlace {
    #[default]
    BelowTitleBar,
    InTitleBar,
    InTitleBarStart,
    ButtonInTitleBar,
}

impl MenuBarPlace {
    /// A bar in the title bar, either side of the title.
    pub(super) fn in_title_bar(self) -> bool {
        matches!(self, MenuBarPlace::InTitleBar | MenuBarPlace::InTitleBarStart)
    }
}

/// Where a window opens: where Windows puts a new window (the default),
/// or centred on its display's work area, as AppKit's backend opens
/// windows. Windows cascades new windows, each further down and right
/// than the last, across launches; either way a window that would run
/// past the work area is moved back inside it. An app picks it for all
/// its windows with [`set_window_placement`](crate::set_window_placement)
/// before [`run`](crate::run). Dialogs are centred on their owner either
/// way.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WindowPlacement {
    #[default]
    System,
    Centred,
}

/// A menu bar in the title bar in full screen, where the title bar is
/// hidden: hidden with it (the default), or shown over the content while
/// the pointer is at the top edge of the screen, as macOS shows its menu
/// bar in full screen and Edge its toolbar, until the pointer moves back
/// down with no menu open. Only a pointer the window doesn't capture gets
/// there (a locked pointer stays in the window). An app picks it with
/// [`set_full_screen_menu_bar`](crate::set_full_screen_menu_bar) before
/// [`run`](crate::run).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FullScreenMenuBar {
    #[default]
    Hidden,
    AtTopEdge,
}

/// Where a toolbar in the title bar sits in its room: after the title, in
/// the middle, or at the end, beside the caption buttons. Start and end
/// follow the window's direction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToolbarAlign {
    Start,
    Center,
    #[default]
    End,
}

/// Document tabs in a window's title bar.
pub(crate) struct TitleTabs {
    id: NodeId,
    view: w::TabView,
    /// Gives the view to the title bar again as it grows.
    _regrow: EventRevoker,
    /// Paints the band when the view's background changes.
    background: i64,
    /// The chosen tab's fill on Mica Alt, in the view's resources.
    on_mica: w::ResourceDictionary,
    /// Keeps the title bar's content at full opacity while the window is
    /// inactive.
    _undim: EventRevoker,
}

/// The parts of a window: XAML's `Window`, a root grid with a row for the
/// menu bar and toolbar and the content host (a `Canvas`) below it.
pub(crate) struct WindowParts {
    pub(crate) window: w::Window,
    root: w::Grid,
    /// The menu bar and toolbar's row: the menu bar leading, the toolbar in
    /// the room left.
    bars: w::Grid,
    host: w::Canvas,
    /// An empty text box, collapsed, that text areas measure their lines
    /// by: XAML measures text boxes only in a live tree.
    text_probe: w::TextBox,
    /// A collapsed border in Mica's solid colour (`window_fill`).
    fill_probe: w::Border,
    /// Mica, or Mica Alt while document tabs are in the title bar.
    backdrop: w::MicaBackdrop,
    title_bar: w::TitleBar,
    app_window: w::AppWindow,
    pub(crate) hwnd: w::HWND,
    pub(crate) id: w::WindowId,
    menu_bar: Option<w::MenuBar>,
    /// The button that opens the menus instead (`ButtonInTitleBar`), its
    /// menu, and what stretches it to the title bar's height once it's
    /// loaded.
    menu_button: Option<(w::Button, w::MenuFlyout, EventRevoker)>,
    menu_revokers: Vec<EventRevoker>,
    /// The menus the bar shows (the app's and the window's own), to tell
    /// what changed.
    menu_shown: MenuBarData,
    /// The bar's items by id, and the check mark each should show.
    menu_items: MenuItems,
    /// A menu of the bar closed: the bar is built again once none is open
    /// (`rebuild_closed_menu`).
    menu_stale: Rc<Cell<bool>>,
    /// The content size the app asked for, re-applied when the menu bar
    /// changes height.
    requested: Option<Size>,
    /// The window's node and how to report its events.
    pub(crate) node: NodeId,
    emitter: Events,
    /// The content size, as last reported.
    size: Rc<Cell<Option<Size>>>,
    /// Its restored frame, as last reported or as the app set it.
    frames: Rc<windows::FrameReport>,
    /// The app's `Frame` placed it: shown, it's only kept on its work
    /// area, whatever `placement` says.
    framed: bool,
    /// The app's `Placement`, if it chose, for its native state.
    placement_prop: Option<mitsuami_core::Placement>,
    /// A content size `resize_client` aimed for, and the size before it,
    /// until XAML lays the content out at the window's new size.
    aimed: Rc<Cell<Option<(Size, Size)>>>,
    /// The resize border inside the client area, in pixels, as last
    /// measured (see `client_insets`).
    insets: Cell<(i32, i32)>,
    /// The node that has keyboard focus, as last reported.
    focus: Rc<Cell<Option<NodeId>>>,
    /// The Tab order sent by the core.
    tab_order: Rc<RefCell<Vec<NodeId>>>,
    /// Focus asked for before the control could take it, and the text to
    /// select in it (`focus_wanted`).
    wanted_focus: RefCell<Option<(NodeId, Option<std::ops::Range<usize>>)>>,
    /// Modal, and the window it belongs to: acted on when it's shown.
    modal: Option<(Option<NodeId>, Modality)>,
    /// The windows it disabled while it's open (application-modal), to
    /// enable again when it closes.
    disabled: Vec<w::HWND>,
    /// Dialogs (modal windows): the Escape accelerator's handler.
    escape: Option<EventRevoker>,
    /// The toolbar, made when its first item arrives: a `CommandBar` in the
    /// bars, whose primary commands hold the items' hosts, in order.
    toolbar: Option<w::CommandBar>,
    toolbar_items: Vec<(NodeId, w::AppBarElementContainer)>,
    /// Items added in this batch, laid out after it (`lay_out_new_items`).
    new_items: Vec<w::AppBarElementContainer>,
    /// Where the toolbar goes when it's made (`BackendOptions::toolbar`).
    toolbar_place: ToolbarPlace,
    /// Where the menu bar goes (`BackendOptions::menu_bar`).
    menu_bar_place: MenuBarPlace,
    /// Where it opens (`BackendOptions::placement`).
    placement: WindowPlacement,
    /// Its menu bar in full screen (`BackendOptions::full_screen_menu_bar`),
    /// and the popup that shows it at the top edge, made the first time,
    /// while the menu bar is in it.
    full_screen_menu_bar: FullScreenMenuBar,
    reveal: Option<w::Popup>,
    revealed: bool,
    /// The title bar's content while the menu bar is in the title bar: the
    /// menu bar, then a toolbar placed there too, in the room it leaves.
    title_content: Option<w::Grid>,
    /// Document tabs that are the window's, in the title bar's content
    /// (`put_tabs_in_title_bar`), and the band behind the title bar while
    /// they are, which holds the tab view's background if it has one.
    title_tabs: Option<TitleTabs>,
    tabs_band: w::Border,
    /// Its sidebar's node and navigation view, while it has one: the
    /// view's content is the host.
    sidebar: Option<(NodeId, w::NavigationView)>,
    /// The handlers that move its menu button to the title bar, and what
    /// places it, which the sidebar holds weakly.
    sidebar_revokers: Vec<EventRevoker>,
    sidebar_place: Option<crate::sidebar::Place>,
    /// Full screen as the app wants it, and the user (who changes it
    /// too): what the presenter is compared with when it changes.
    full_screen: Rc<Cell<bool>>,
    /// Maximized as the app wants it, and the user: what the presenter's
    /// state is compared with when the window's size changes.
    maximized: Rc<Cell<bool>>,
    /// The user can resize it: the presenter's, kept for full screen.
    resizable: bool,
    /// Made visible: full screen and maximizing wait for it, as a hidden
    /// window would fill the screen unseen, or be shown by `Maximize`.
    /// Shared with the window's `Changed` handler, for which sizing before
    /// then isn't the user maximizing or restoring it.
    shown: Rc<Cell<bool>>,
    /// A window to open maximized, sized as maximized before its first show
    /// (`windows::presize_maximized`): its placement before, whose restored
    /// rect it goes back to, until it's shown.
    presized: Option<w::WINDOWPLACEMENT>,
    /// The window's own presenter while it's in full screen, to go back
    /// to with its settings (modal, minimum size).
    overlapped: Option<w::AppWindowPresenter>,
    /// The content's minimum size, as the core set it.
    min_size: Option<Size>,
    /// The content sets the height, not the user.
    height_locked: bool,
    /// It moved to another display: its minimum is capped by the
    /// display's work area, so it's applied again.
    moved: Rc<Cell<bool>>,
}

enum Widget {
    Window(Box<WindowParts>),
    Host(w::Canvas),
    Label(w::TextBlock),
    Field(w::TextBox),
    /// A multi-line text box, and how many lines it's tall: XAML has no
    /// number of lines.
    TextArea {
        field: w::TextBox,
        lines: u32,
        /// Keeps its end in view as its text is set (`Prop::FollowsEnd`):
        /// a text box has no such setting. Shared with its `Loaded`
        /// handler, which takes it to its end once there's a scroll viewer.
        follows_end: Rc<Cell<bool>>,
    },
    Password(w::PasswordBox),
    /// Windows' search box: an auto-suggest box with the find icon.
    Search(w::AutoSuggestBox),
    Button(w::Button),
    /// A toggle button: a button's content, a checkbox's `IsChecked`.
    Toggle(w::ToggleButton),
    /// A button whose `Flyout` is its menu, which it opens on a click.
    MenuButton(w::DropDownButton),
    /// A button with its own click, and its menu as the `Flyout` its
    /// arrow opens.
    SplitButton(w::SplitButton),
    Checkbox(w::CheckBox),
    Switch(w::ToggleSwitch),
    Select(w::ComboBox),
    RadioGroup(w::RadioButtons),
    /// A slider, and the step it was given (XAML reads back its own
    /// default without one).
    Slider {
        slider: w::Slider,
        step: Option<f64>,
    },
    /// A number box, and the step it was given (XAML reads back its own
    /// default without one).
    Number {
        number: w::NumberBox,
        step: Option<f64>,
    },
    /// A drop-down button (the node's element) showing a swatch, whose
    /// flyout is a colour picker, as the WinUI Gallery pairs them, and the
    /// colour it shows, set by the core or reported to it: the picker's
    /// changes that match it are programmatic.
    ColorWell {
        swatch: w::Border,
        picker: w::ColorPicker,
        shown: Rc<Cell<Option<Color>>>,
    },
    Progress(w::ProgressBar),
    Spinner(w::ProgressRing),
    /// XAML has no separator control: a `Border` in the divider brush.
    Separator(w::Border),
    /// An image view, and what it was given: XAML can't give back a
    /// source's path or pixels, or say whether a fit was chosen.
    Image {
        image: w::Image,
        source: Option<ImageSource>,
        fit: Option<ImageFit>,
        /// Files: the bitmap XAML decodes in the background, and whether
        /// decoding failed, or is done.
        bitmap: Option<w::BitmapImage>,
        failed: Rc<Cell<bool>>,
        opened: Rc<Cell<bool>>,
    },
    /// A glyph of Segoe Fluent Icons (the theme's symbol font).
    Icon(w::FontIcon),
    /// The app's own icon, a `PathIcon`. Which of the two an icon is is
    /// decided as it's made, from its first props: an element can't change
    /// type, so an icon made named shows only names. Its side, which its
    /// `Width` can't keep: the frame and measuring use it.
    VectorIcon {
        path: w::PathIcon,
        side: Cell<f32>,
    },
    /// A file's icon in an `Image`, what the app gave (the image has only
    /// pixels), and its loads: the latest one asked for, and the latest
    /// one shown. `latest` is `asked` for the loading thread, which skips
    /// loads asked for since.
    FileIcon {
        image: w::Image,
        file: Option<std::path::PathBuf>,
        thumbnail: Option<bool>,
        lookup: Option<mitsuami_core::FileLookup>,
        size: Option<f32>,
        asked: Rc<Cell<u64>>,
        shown: Rc<Cell<u64>>,
        latest: std::sync::Arc<std::sync::atomic::AtomicU64>,
    },
    GpuSurface(SurfaceHost),
    Scroll(w::ScrollViewer),
    List(crate::list::List),
    Tree(crate::list::Tree),
    Sidebar(crate::sidebar::Sidebar),
    Tabs(crate::tabs::Tabs),
    DocumentTabs(crate::document_tabs::DocumentTabs),
    Group(crate::group::Group),
    /// WinUI has no splitter: a canvas with a grip, as File Explorer's.
    Split(crate::split::Split),
    /// A flyout shown at its parent; the node's element is its content.
    Popover(crate::popover::Popover),
    /// A custom widget with a native render, and the props it shows.
    Custom {
        render: Rc<dyn ErasedRender>,
        props: CustomProps,
    },
    /// A drawn custom widget.
    Drawn {
        view: DrawnView,
        props: CustomProps,
    },
    /// A native view from app code, and the last `Prop::Native` it got.
    Native {
        measure: Option<Measure>,
        last: Opaque,
    },
}

impl Node {
    /// What takes focus, UI Automation and a render's calls.
    fn control(&self) -> &w::UIElement {
        self.inner.as_ref().unwrap_or(&self.element)
    }

    /// What takes keyboard focus: a sidebar's or tab view's selected item
    /// (or first), as Tab reaches a navigation view or selector bar.
    fn focus_target(&self) -> Option<w::IUIElement> {
        match &self.widget {
            Widget::Sidebar(sidebar) => crate::sidebar::Sidebar::focus_target(&sidebar.view),
            Widget::Tabs(tabs) => crate::tabs::Tabs::focus_target(&tabs.bar),
            Widget::DocumentTabs(tabs) => tabs.focus_target(),
            // Its chosen button, or the first, as Tab reaches the group.
            Widget::RadioGroup(group) => group.ContainerFromIndex(group.SelectedIndex().ok()?.max(0)).ok()?.cast().ok(),
            // The text box in its template.
            Widget::Search(_) => inner_text_box(&self.element).and_then(|f| f.cast().ok()),
            _ => self.control().cast().ok(),
        }
    }
}

struct Node {
    kind: WidgetKind,
    widget: Widget,
    /// What the parent holds and our frames size: the control itself, a
    /// window's host, or the `Border` around a native render or view.
    element: w::UIElement,
    /// Inside that `Border`: the render's or view's own control. Many XAML
    /// controls size themselves (`RatingControl` sets its own `Width`), so
    /// they don't get our frame directly. A table's list view, inside
    /// the grid with its header.
    inner: Option<w::UIElement>,
    parent: Option<NodeId>,
    /// Row hosts: which row of their list they show; cell hosts, which
    /// row of their table.
    row: Option<RowKey>,
    /// Cell hosts: which column of their table's row they show.
    column: Option<usize>,
    revokers: Vec<EventRevoker>,
    /// The value the native widget is known to show, set by the core or
    /// reported to it. Change events that match it are programmatic.
    shown_text: Rc<RefCell<String>>,
    shown_checked: Rc<Cell<bool>>,
    /// Checkboxes: whether they show the mixed state (`IsChecked` null).
    /// Leaving it is a change, whatever the value lands on.
    shown_mixed: Rc<Cell<bool>>,
    /// Selects and radio groups: the chosen index, or -1.
    shown_index: Rc<Cell<i32>>,
    /// Sliders and number boxes: the value.
    shown_number: Rc<Cell<f64>>,
    /// ScrollViews: the offset last reported, and Shift+wheel on their
    /// content.
    offset: Rc<Cell<Point>>,
    shift_wheel: Option<EventRevoker>,
    /// A ScrollView's content: hit-testable everywhere, for the wheel.
    scroll_content: bool,
    /// Props XAML can't report back faithfully.
    text_style: Option<TextStyle>,
    /// Labels: their colour, a theme brush in their style.
    text_color: Option<Color>,
    role: Option<ButtonRole>,
    button_style: Option<ButtonStyle>,
    /// Tabs: the style the app chose, which this platform doesn't have.
    tabs_style: Option<TabsStyle>,
    /// Sliders: whether the app gave an `Orientation`. Separators: which
    /// way they run, which a `Border` doesn't know.
    orientation: Option<Orientation>,
    /// Checkboxes: whether the app gave `Mixed`.
    mixed: Option<bool>,
    /// The app's raw settings, run after every other prop.
    tweak: Option<Opaque>,
    /// Switches, selects, sliders and progress bars: their label, which is
    /// only their accessible name.
    a11y_label: Option<String>,
    /// The app's accessible description, which UIA's help text shows in
    /// place of the tooltip.
    description: Option<String>,
    tooltip: String,
    /// Text fields: the error the app gave. XAML draws no error state
    /// (WinUI 3 dropped input validation): UIA reads the field as invalid
    /// for its form, with the message as its help text.
    error: Option<Option<String>>,
    /// Buttons: their caption, icon (empty: none) and whether the icon
    /// shows alone, which their content is made of.
    caption: String,
    icon: String,
    /// Buttons and icons: the app's own icon, if the app set one (`None`
    /// inside: unset), which XAML can't give back as sent.
    vector_icon: Option<Option<mitsuami_core::VectorIcon>>,
    icon_only: Option<bool>,
    /// Icons: whether the app gave a size (XAML reads back its default).
    icon_size: bool,
    /// Set once the core gave a context menu.
    context_menu: Option<ContextMenu>,
    /// Menu buttons: their menu, set once the core gave one.
    button_menu: Option<ContextMenu>,
    /// Search fields: the suggestions their list shows, set once the core
    /// gave some (XAML's items are views, not the data).
    suggestions: Option<Vec<mitsuami_core::Suggestion>>,
    /// Search fields: the app's `SearchOnReturn`, if it gave one. On, only
    /// `QuerySubmitted` and an emptied field search.
    search_on_return: Rc<Cell<Option<bool>>>,
    /// Search fields: the user typed since they last picked a suggestion,
    /// so new suggestions open the list. The app's text after a pick has
    /// suggestions too, which don't.
    suggesting: Rc<Cell<bool>>,
    /// Hosts and groups: the files they take and the drag over them, while
    /// they take some, and whether the core ever sent `FileDrop`.
    file_drop: Option<crate::drop::DropTarget>,
    file_drop_sent: bool,
    /// What reports hover, once the core asked for it.
    hover: Option<crate::hover::HoverTracker>,
    /// What reports double clicks, once the core asked for it.
    double_click: Option<crate::double_click::Clicker>,
    click: Option<crate::double_click::Clicker>,
    /// Hosts: whether the app made it its window's header, and its edge,
    /// which this platform leaves at the content's top, with no edge.
    header: Option<bool>,
    header_edge: Option<mitsuami_core::HeaderEdge>,
    /// Hosts: whether the app made it a sidebar pane.
    sidebar_pane: Option<bool>,
    /// Hosts: whether the app set `ClickThrough`, which the canvas holds
    /// as `IsHitTestVisible`.
    click_through: bool,
    /// Headers and sidebar panes: on Mica Alt's commanding layer, as the
    /// chosen tab is, while their window's tabs are in its title bar
    /// (`place_commanding_layer`).
    on_commanding_layer: bool,
    /// Containers, groups, lists and tables: the keys they take, once the
    /// core sent some.
    keys: Option<keys::Keys>,
    /// The direction the core gave, for what stays left to right because
    /// XAML would mirror what it holds, whose frames are mirrored already.
    direction: Option<LayoutDirection>,
    /// Labels: where the core aligned the text.
    align: Option<HorizontalAlign>,
    /// Labels: where the app cut them off, which XAML can't (its trimming
    /// is always at the end).
    truncation: Option<Truncation>,
    /// Labels: the text the app gave, which they show cut off at its
    /// start or middle (`truncate`).
    label: truncate::LabelText,
    /// Password boxes: all their text is selected (`SelectText`), which
    /// XAML can't tell, so typing replaces it.
    password_all: Cell<bool>,
    /// Clear, not hit-testable and out of UI Automation's view for a frame
    /// with no room (`SetFrame`), and back once it has some.
    no_room: bool,
    /// Whether the app hid it from assistive technology (`SetA11y`).
    a11y_hidden: bool,
}

type Callback = Rc<dyn Fn()>;

type MenuItems = Rc<RefCell<HashMap<u32, (w::MenuFlyoutItemBase, MenuCheck)>>>;

/// A node's context menu, or a menu button's menu: what the core sent, and
/// the `MenuFlyout` showing it as the control's `ContextFlyout` or the
/// button's `Flyout` (none while it's empty).
pub(crate) struct ContextMenu {
    /// Shared with a menu built as it opens, whose `Opening` refills it.
    sent: Rc<RefCell<Vec<MenuEntry>>>,
    flyout: Option<w::MenuFlyout>,
    items: MenuItems,
    revokers: Rc<RefCell<Vec<EventRevoker>>>,
    /// Reports an item chosen.
    activate: Rc<dyn Fn(u32)>,
    /// The control's own flyout (a text box's Cut, Copy and Paste), back
    /// while the app's menu is empty.
    own: Option<w::FlyoutBase>,
    /// Built as it opens (`ContextMenuOnOpen`): the app's function, and
    /// the flyout's `Opening` handler, which asks it. The flyout then
    /// stays, refilled in place.
    on_open: Option<(Rc<RefCell<MenuOnOpen>>, EventRevoker)>,
}

/// The app's menus, each window's own, and how to report a choice.
#[derive(Default)]
struct Menus {
    app: MenuBarData,
    windows: HashMap<NodeId, MenuBarData>,
    activate: Option<Rc<dyn Fn(u32)>>,
}

/// Native elements (by COM identity) → nodes, and back, shared with focus
/// handlers. Windows aren't in it: focus on their own parts is no node's.
#[derive(Default)]
struct Elements {
    ids: HashMap<usize, NodeId>,
    /// Tab looks elements up here: walking the window's tree for each
    /// candidate made every Tab press cost the whole tree.
    of: HashMap<NodeId, w::UIElement>,
}

impl Elements {
    fn insert(&mut self, id: NodeId, element: &w::UIElement) {
        self.ids.insert(key(element), id);
        self.of.insert(id, element.clone());
    }

    /// Another element of the node's that focus may be in, outside its
    /// element: document tabs' tab view, which goes into the title bar.
    fn also(&mut self, id: NodeId, element: &w::UIElement) {
        self.ids.insert(key(element), id);
    }

    fn remove(&mut self, id: NodeId, element: &w::UIElement) {
        self.ids.remove(&key(element));
        self.of.remove(&id);
    }

    fn forget_also(&mut self, element: &w::UIElement) {
        self.ids.remove(&key(element));
    }

    /// The node of the element with COM identity `key`.
    fn id(&self, key: usize) -> Option<NodeId> {
        self.ids.get(&key).copied()
    }

    fn element(&self, id: NodeId) -> Option<&w::UIElement> {
        self.of.get(&id)
    }
}

type ElementMap = Rc<RefCell<Elements>>;

/// Emits events and schedules a tick so they get handled soon, even from
/// modal loops (live resizing).
#[derive(Clone)]
pub(crate) struct Events {
    sink: EventSink,
    wake: Rc<RefCell<Option<Callback>>>,
    /// Set while the backend applies a custom widget's or native view's
    /// props: what their controls report then is programmatic.
    muted: Rc<Cell<bool>>,
}

impl Events {
    pub(crate) fn emit(&self, id: NodeId, event: UiEvent) {
        self.sink.emit(id, event);
        let wake = self.wake.borrow().clone();
        if let Some(wake) = wake {
            wake();
        }
    }

    /// Makes the run loop turn, with nothing to report.
    pub(crate) fn wake(&self) {
        let wake = self.wake.borrow().clone();
        if let Some(wake) = wake {
            wake();
        }
    }

    /// An event of a custom widget or native view, unless muted.
    pub(crate) fn emit_custom(&self, id: NodeId, event: AnyValue) {
        if !self.muted.get() {
            self.emit(id, UiEvent::Custom(event));
        }
    }

    /// Runs `f` with custom events muted.
    fn muted<T>(&self, f: impl FnOnce() -> T) -> T {
        let before = self.muted.replace(true);
        let result = f();
        self.muted.set(before);
        result
    }
}

pub(crate) struct State {
    pub(crate) options: BackendOptions,
    nodes: HashMap<NodeId, Node>,
    by_element: ElementMap,
    emitter: Events,
    log: Vec<Command>,
    pending_show: Vec<NodeId>,
    /// File icons whose file, size or thumbnail changed in this batch:
    /// loaded once each after it (`load_file_icons`), in that order.
    pending_icons: Vec<NodeId>,
    pending_icon_set: HashSet<NodeId>,
    /// What the work after a batch looks at, so it doesn't walk every
    /// node: the windows, the GPU surfaces without their child window yet,
    /// the scroll views whose content isn't in the live tree yet, and the
    /// lists and tables.
    windows: Vec<NodeId>,
    unattached_surfaces: Vec<NodeId>,
    unconnected_scrolls: Vec<NodeId>,
    lists: HashSet<NodeId>,
    /// The nodes this batch's commands named (`layout_lists`).
    touched: HashSet<NodeId>,
    /// Windows whose toolbar items changed in this batch: their toolbar is
    /// shown or hidden, and laid out, once after it (`update_toolbars`).
    pending_toolbars: Vec<NodeId>,
    /// Document tabs, which go in their window's title bar when they're
    /// the window's (`place_document_tabs`).
    document_tabs: Vec<NodeId>,
    /// Hosts the app made headers or sidebar panes, which take the chosen
    /// tab's layer under tabs in the title bar (`place_commanding_layer`).
    commanding_layer: Vec<NodeId>,
    menus: Menus,
    /// The app's icon, which every window gets.
    icon: Option<WindowIcon>,
    /// The app's id and icon as given, for the tray icon.
    pub(crate) app_info: AppInfo,
    /// A tab view's bar height, once one is measured (`tab_insets`).
    tab_bar: crate::tabs::BarHeight,
    /// A group's heading height, once one is measured (`titled_group_insets`).
    group_heading: crate::group::HeadingHeight,
    /// The app's language is right to left: windows' own rows (the title
    /// bar, menu bar and toolbar) are mirrored.
    right_to_left: bool,
}

/// The app's icon, as windows take it.
enum WindowIcon {
    /// An `.ico` file, with its sizes.
    File(String),
    /// Kept for as long as windows show it.
    Handle(w::HICON),
}

pub struct WinUiBackend {
    state: Rc<RefCell<State>>,
}

/// Shared access to a [`WinUiBackend`] after it was moved into a `Ui`.
#[derive(Clone)]
pub struct WinUiHandle {
    state: Rc<RefCell<State>>,
}

type R<T> = windows_core::Result<T>;

fn ok<T>(result: R<T>, what: &str) -> T {
    result.unwrap_or_else(|e| panic!("winui backend: {what} failed: {e}"))
}

/// COM identity of an element.
fn key(element: &impl Interface) -> usize {
    element.cast::<IUnknown>().map_or(0, |u| u.as_raw() as usize)
}

/// UIA's help text: a field's error, else the app's description, else the
/// tooltip, as the core's accessibility tree has it.
fn set_help_text(node: &Node) -> R<()> {
    let error = node.error.as_ref().and_then(|e| e.as_deref());
    let help = error.or(node.description.as_deref()).unwrap_or(&node.tooltip);
    w::AutomationProperties::SetHelpText(node.control(), help)
}

/// In UIA's content view unless the app hid it, or it has no room.
fn set_accessibility_view(node: &Node) -> R<()> {
    let hidden = node.a11y_hidden || node.no_room;
    w::AutomationProperties::SetAccessibilityView(
        &node.element,
        if hidden { w::AccessibilityView::Raw } else { w::AccessibilityView::Content },
    )
}

pub(crate) fn boxed(text: &str) -> IInspectable {
    ok(w::PropertyValue::CreateString(text), "boxing a string")
}

pub(crate) fn unboxed(value: R<IInspectable>) -> Option<String> {
    value.ok()?.cast::<w::IPropertyValue>().ok()?.GetString().ok()
}

fn violation(command: &Command, problem: &str) -> ! {
    panic!("winui backend: protocol violation in {command:?}: {problem}")
}

impl WinUiBackend {
    /// Starts the Windows App Runtime and XAML on this thread if needed.
    pub fn new(options: BackendOptions) -> WinUiBackend {
        runtime::init();
        WinUiBackend {
            state: Rc::new(RefCell::new(State {
                options,
                nodes: HashMap::new(),
                by_element: ElementMap::default(),
                emitter: Events { sink: EventSink::default(), wake: Rc::default(), muted: Rc::default() },
                log: Vec::new(),
                pending_show: Vec::new(),
                pending_icons: Vec::new(),
                pending_icon_set: HashSet::new(),
                windows: Vec::new(),
                unattached_surfaces: Vec::new(),
                unconnected_scrolls: Vec::new(),
                lists: HashSet::new(),
                touched: HashSet::new(),
                pending_toolbars: Vec::new(),
                document_tabs: Vec::new(),
                commanding_layer: Vec::new(),
                menus: Menus::default(),
                icon: None,
                app_info: AppInfo::default(),
                tab_bar: Rc::default(),
                group_heading: Rc::default(),
                right_to_left: false,
            })),
        }
    }

    pub fn handle(&self) -> WinUiHandle {
        WinUiHandle { state: self.state.clone() }
    }
}

impl State {
    fn emitter(&self) -> Events {
        self.emitter.clone()
    }
}

/// A Canvas without a background isn't hit-testable, so the pointer would
/// never rest on it, a right-click would pass it by, and so would the
/// wheel and dragged files: a clear one while it has a tooltip (as drawn
/// views have), a context menu or a drop target, or is a ScrollView's
/// content. A group's canvas only while it takes files.
fn set_hit_testable(node: &Node) -> R<()> {
    let panel = match &node.widget {
        Widget::Host(canvas) => canvas.cast::<w::IPanel>()?,
        Widget::Group(group)
            if node.file_drop_sent || node.hover.is_some() || node.double_click.is_some() || node.click.is_some() =>
        {
            group.canvas.cast::<w::IPanel>()?
        }
        _ => return Ok(()),
    };
    // A filled host takes the pointer already, and its style's fill
    // shows only while no local background hides it.
    if node.on_commanding_layer
        || node.tooltip.is_empty()
            && !node.scroll_content
            && !ContextMenu::has_items(&node.context_menu)
            && node.file_drop.is_none()
            && node.hover.is_none()
            && node.double_click.is_none()
            && node.click.is_none()
    {
        panel.cast::<w::IDependencyObject>()?.ClearValue(&w::Panel::BackgroundProperty()?)
    } else {
        let clear = w::SolidColorBrush::CreateInstanceWithColor(w::Color { a: 0, r: 0, g: 0, b: 0 })?;
        panel.SetBackground(&clear)
    }
}

/// Where a TextBox's first line starts: the default template's
/// `TextControlThemePadding` (10, 5, 6, 6: left, top, right, bottom) inside
/// its `TextControlBorderThemeThickness` (1), WinUI 3's values. They're
/// structs in the resources, which these bindings can't unbox.
const TEXT_AREA_INSETS: Insets = Insets::new(6.0, 7.0, 7.0, 11.0);

impl Backend for WinUiBackend {
    fn init(&mut self, events: EventSink) {
        self.state.borrow_mut().emitter.sink = events;
    }

    fn metrics(&self) -> PlatformMetrics {
        let dark = match self.state.borrow().options.appearance {
            Some(appearance) => appearance == Appearance::Dark,
            None => w::Application::Current()
                .and_then(|a| a.cast::<w::IApplication>()?.RequestedTheme())
                .is_ok_and(|t| t == w::ApplicationTheme::Dark),
        };
        let settings = w::UISettings::new().ok();
        // A selector bar over the pages, with no border around them.
        let bar = self.state.borrow().tab_bar.get().unwrap_or(crate::tabs::BAR_HEIGHT);
        // A card under a heading, as Settings groups settings.
        let heading = self.state.borrow().group_heading.get().unwrap_or(crate::group::HEADING_HEIGHT);
        let (group_insets, titled_group_insets) = crate::group::insets(heading);
        PlatformMetrics {
            scale_factor: unsafe { w::GetDpiForSystem() } as f32 / 96.0,
            spacing: SPACING,
            font_sizes: font_sizes(),
            dark_mode: dark,
            high_contrast: w::AccessibilitySettings::new()
                .and_then(|s| s.cast::<w::IAccessibilitySettings>()?.HighContrast())
                .unwrap_or(false),
            reduced_motion: settings
                .and_then(|s| s.cast::<w::IUISettings>().ok()?.AnimationsEnabled().ok())
                .is_some_and(|enabled| !enabled),
            tab_insets: Insets::new(bar, 0.0, 0.0, 0.0),
            group_insets,
            titled_group_insets,
            split_divider: crate::split::DIVIDER,
            text_area_insets: TEXT_AREA_INSETS,
        }
    }

    fn apply(&mut self, batch: &[Command]) {
        let mut state = self.state.borrow_mut();
        for command in batch {
            if state.options.record_commands {
                state.log.push(command.clone());
            }
            state.touch(command);
            if let Err(error) = state.apply(command) {
                panic!("winui backend: {command:?} failed: {error}");
            }
        }
        state.attach_surfaces();
        state.load_file_icons();
        state.connect_scroll_content();
        state.place_document_tabs();
        state.place_commanding_layer();
        state.update_toolbars();
        let lists = state.touched_lists();
        state.layout_lists(&lists);
    }

    fn measure(&mut self, id: NodeId, request: MeasureRequest) -> Size {
        self.measure_node(id, request)
    }

    fn perform(&mut self, id: NodeId, action: &A11yAction) -> Result<(), ActionError> {
        self.load(id);
        self.perform_action(id, action)
    }

    fn synthesize(&mut self, id: NodeId, input: &SyntheticInput) -> Result<(), ActionError> {
        self.load(id);
        self.synthesize_input(id, input)
    }

    /// Loaded, and neither it nor an element round it collapsed (a page of
    /// `Tabs` not chosen, a `Split`'s hidden pane), as the GPU surface's
    /// child window checks; nor a sidebar whose pane is folded away.
    fn shown(&self, id: NodeId) -> Option<bool> {
        let state = self.state.borrow();
        let node = state.nodes.get(&id)?;
        // Its view is the whole window's: only the pane is the sidebar.
        if let Widget::Sidebar(sidebar) = &node.widget
            && sidebar.folded()
        {
            return Some(false);
        }
        let element = node.control();
        let loaded = element.cast::<w::IFrameworkElement>().and_then(|e| e.IsLoaded()).unwrap_or(false);
        let mut current: Option<w::DependencyObject> = element.cast().ok();
        while let Some(object) = current {
            if object.cast::<w::IUIElement>().and_then(|e| e.Visibility()).is_ok_and(|v| v == w::Visibility::Collapsed)
            {
                return Some(false);
            }
            current = w::VisualTreeHelper::GetParent(&object).ok();
        }
        Some(loaded)
    }

    fn native_state(&self, id: NodeId) -> Option<NativeState> {
        self.read_native_state(id)
    }

    fn work_area(&self, window: Option<NodeId>) -> Option<Size> {
        let state = self.state.borrow();
        match window.and_then(|id| state.nodes.get(&id)).map(|n| &n.widget) {
            Some(Widget::Window(parts)) => windows::window_work_area(parts),
            _ => windows::primary_work_area(),
        }
    }

    /// The AppUserModelID groups the app's windows on the taskbar; only an
    /// unpackaged app sets it, as a package has its own. The name is the
    /// executable's (its version resource) or its shortcut's, so it's left.
    /// Each window gets the icon, as a Win32 app's get its class's.
    fn set_app_info(&mut self, info: &AppInfo) {
        self.state.borrow_mut().app_info = info.clone();
        if let Some(id) = &info.id
            && !packaged()
        {
            let id = HSTRING::from(id.as_str());
            _ = unsafe { w::SetCurrentProcessExplicitAppUserModelID(windows_core::PCWSTR(id.as_ptr())) };
        }
        // Windows' own toasts name the app from the registry (`notifications.rs`).
        crate::notifications::set_app_name(info.name.as_deref());
        let Some(icon) = info.icon.as_ref().and_then(window_icon) else { return };
        let mut state = self.state.borrow_mut();
        for id in &state.windows {
            if let Some(Widget::Window(parts)) = state.nodes.get(id).map(|n| &n.widget) {
                _ = set_icon(&parts.app_window, &icon);
            }
        }
        if let Some(WindowIcon::Handle(old)) = state.icon.replace(icon) {
            unsafe { _ = w::DestroyIcon(old) };
        }
    }

    fn locale(&self) -> Rc<dyn mitsuami_core::l10n::PlatformLocale> {
        Rc::new(crate::locale::WinLocale::new(self.state.borrow().options.locale.as_deref()))
    }

    /// Windows' own rows mirror; the content host doesn't, since the core
    /// mirrored the frames.
    fn set_locale(&mut self, _language: &mitsuami_core::l10n::LanguageIdentifier, right_to_left: bool) {
        let mut state = self.state.borrow_mut();
        state.right_to_left = right_to_left;
        for id in &state.windows {
            if let Some(Widget::Window(parts)) = state.nodes.get(id).map(|n| &n.widget) {
                _ = windows::set_window_direction(&parts.root, &parts.host, right_to_left);
            }
        }
    }

    fn services(&self) -> Box<dyn mitsuami_core::services::Services> {
        let private = self.state.borrow().options.private_clipboard;
        Box::new(crate::services::WinUiServices::new(self.handle(), private))
    }

    fn capture(&mut self, id: NodeId, reply: Reply<Result<Image, CaptureError>>) {
        let element = {
            let state = self.state.borrow();
            match state.nodes.get(&id) {
                // A window's capture is its content area, like its size, on
                // Mica's solid colour.
                Some(Node { widget: Widget::Window(parts), .. }) => {
                    parts.host.cast::<w::UIElement>().ok().map(|host| (host, windows::window_fill(parts)))
                }
                Some(node) => Some((node.element.clone(), None)),
                None => None,
            }
        };
        let Some((element, under)) = element else { return reply(Err(CaptureError::UnknownNode)) };
        // The popovers shown, each in a popup of its own.
        let popovers: Vec<w::UIElement> = self
            .state
            .borrow()
            .nodes
            .values()
            .filter_map(|node| match &node.widget {
                Widget::Popover(popover) if popover.shown() => popover.host.cast().ok(),
                _ => None,
            })
            .collect();
        crate::capture::capture_with_popups(element, under, &popovers, reply);
    }
}
