//! The [`Backend`] implementation.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk::glib;
use gtk::prelude::*;
use mitsuami_core::a11y::{A11yAction, ActionError};
use mitsuami_core::backend::{
    Appearance, Backend, CaptureError, EventSink, Image, MeasureRequest, NativeState, PlatformMetrics, SyntheticInput,
};
use mitsuami_core::services::Reply;
use mitsuami_core::{
    AppInfo, ButtonRole, ButtonStyle, Color, Command, CustomProps, ImageFit, ImageSource, Insets, Modality, NodeId,
    Opaque, Orientation, RowKey, Size, TextStyle, Truncation, WidgetKind,
};

use crate::custom::{DrawnArea, ErasedRender};
use crate::document_tabs::DocumentTabs;
use crate::file_drop::FileDropTarget;
use crate::host::{Events, Frames, Host};
use crate::radio::RadioGroup;
use crate::services::{ContextMenu, GtkServices, Menus};
use crate::sidebar::{Sidebar, Split};
use crate::surface::SurfaceArea;
use crate::tabs::Tabs;

mod apply;
mod button;
mod capture;
mod create;
mod dialogs;
mod file_icon;
mod handle;
mod input;
mod measure;
mod metrics;
mod native_state;
mod perform;
mod props;
mod scroll;
mod selection;
mod slider;
mod text;
mod vector_icon;
mod window;

pub(crate) use dialogs::{dialog_parent, file_filters};
pub(crate) use slider::{STEPS, Steps, update_marks};
pub(crate) use window::resize;

use button::ButtonFace;
use metrics::metrics;
use window::{FullScreen, Maximized, MinSize};

/// How the backend behaves; apps and tests want different things.
#[derive(Clone, Debug, Default)]
pub struct BackendOptions {
    /// Keep a log of applied commands (for tests).
    pub record_commands: bool,
    /// Force this appearance, so captures are comparable across machines
    /// regardless of system settings. GTK's settings are per display, so
    /// this applies to every window on it.
    pub appearance: Option<Appearance>,
    /// Take this as the user's language, and write numbers and dates as
    /// its region does, in UTC, whatever the system's settings (tests).
    pub locale: Option<String>,
}

/// Native widget → node. Shared with the windows' focus observers.
type WidgetMap = Rc<RefCell<HashMap<gtk::Widget, NodeId>>>;

pub(crate) struct WindowParts {
    pub(crate) window: gtk::Window,
    host: Host,
    /// libadwaita's, which a split view's content page can take: it shows
    /// the page's title and back button there.
    header: adw::HeaderBar,
    /// What's above the content: the header bar, or under a header, the
    /// top bars less the header. Measured again when they change.
    header_height: i32,
    /// The toolbar items in the header bar, in order.
    items: Vec<(NodeId, gtk::Widget)>,
    /// The app's menu, GNOME style: a menu button at the end of the header bar.
    pub(crate) menu_button: gtk::MenuButton,
    pub(crate) shortcuts: gtk::ShortcutController,
    full_screen: FullScreen,
    maximized: Maximized,
    /// The app's `Resizable`, and its `HeightFollowsContent`: GTK 4 can't
    /// hold one side, so either makes the window not resizable.
    resizable: bool,
    height_locked: bool,
    min_size: MinSize,
    /// The window's content beside its sidebar, while it has one.
    split: Option<Split>,
    /// The toolbar view the window is while a header is under its header
    /// bar, and the header's host (`crate::header`).
    top_bars: Option<(adw::ToolbarView, Host)>,
}

enum Widget {
    Window(WindowParts),
    Host(Host),
    Label(gtk::Label),
    Entry(gtk::Entry),
    Password(gtk::PasswordEntry),
    Search(gtk::SearchEntry),
    Button(gtk::Button),
    /// A menu button, and its own menu (apart from its context menu).
    MenuButton {
        button: gtk::MenuButton,
        menu: ContextMenu,
    },
    /// A split button, and its menu (apart from its context menu).
    SplitButton {
        button: adw::SplitButton,
        menu: ContextMenu,
    },
    Checkbox(gtk::CheckButton),
    Switch(gtk::Switch),
    Select {
        dropdown: gtk::DropDown,
        options: gtk::StringList,
    },
    RadioGroup(RadioGroup),
    /// A scale, and its step and marks, also kept on the scale for
    /// [`crate::show_step_marks`].
    Slider {
        scale: gtk::Scale,
        steps: Rc<Steps>,
    },
    SpinButton(gtk::SpinButton),
    /// A colour dialog button, its dialog without alpha.
    ColorWell(gtk::ColorDialogButton),
    /// A text view in a framed scrolled window, and what GTK has no place
    /// for: a text view has no placeholder, no number of lines, and doesn't
    /// follow its end (`Prop::FollowsEnd`); `following` while it keeps to
    /// its end as its text grows.
    TextArea {
        scrolled: gtk::ScrolledWindow,
        view: gtk::TextView,
        placeholder: Option<String>,
        lines: u32,
        follows_end: bool,
        following: Rc<Cell<bool>>,
    },
    /// A progress bar, and whether it pulses: GTK shows work of unknown
    /// length by `pulse()` calls, which a timer makes while it's set.
    Progress {
        bar: gtk::ProgressBar,
        pulsing: Rc<Cell<bool>>,
    },
    /// [`crate::list::spinner`]: libadwaita's, else GTK's.
    Spinner(gtk::Widget),
    Separator(gtk::Separator),
    /// A picture, and what it was given: GTK can't give pixels back, and
    /// reads its content fit back whether the app chose one or not.
    Picture {
        picture: gtk::Picture,
        source: Option<ImageSource>,
        fit: Option<ImageFit>,
    },
    /// A themed icon, and the size the app gave: GTK holds whole pixels.
    /// A colour without a theme class keeps its rule in the style sheet.
    Icon {
        image: gtk::Image,
        size: Option<f32>,
        color: Option<text::IconColorRule>,
        /// The name the app gave, which a vector icon hides, and the
        /// vector icon, which GTK can't give back (`None` inside: unset).
        name: String,
        vector: Option<Option<mitsuami_core::VectorIcon>>,
    },
    /// A file's icon, what the app gave (GTK shows a GIcon, not a path),
    /// and its size, as `Icon`'s.
    FileIcon {
        image: gtk::Image,
        file: Option<std::path::PathBuf>,
        thumbnail: Option<bool>,
        lookup: Option<mitsuami_core::FileLookup>,
        size: Option<f32>,
        /// The icon being read, cancelled by a new one or the node going.
        loading: Option<gtk::gio::Cancellable>,
    },
    GpuSurface(SurfaceArea),
    Scroll {
        scrolled: gtk::ScrolledWindow,
        viewport: gtk::Viewport,
        /// Where the viewport is in the scrolled window, as last reported.
        insets: Rc<Cell<Insets>>,
    },
    List(crate::list::List),
    Sidebar(Sidebar),
    Tabs(Tabs),
    DocumentTabs(DocumentTabs),
    Group(crate::group::Group),
    Split(crate::split::Split),
    /// A popover, by its parent; its children are in its host.
    Popover(crate::popover::Popover),
    /// A custom widget with a GTK render, and the props it last got.
    Custom {
        widget: gtk::Widget,
        render: Rc<dyn ErasedRender>,
        props: CustomProps,
    },
    /// A drawn custom widget.
    Drawn {
        drawn: DrawnArea,
        props: CustomProps,
    },
    /// A native view from app code, and the last `Prop::Native` it got.
    Native {
        widget: gtk::Widget,
        measure: Option<NativeMeasure>,
        last: Opaque,
    },
}

type NativeMeasure = Rc<dyn Fn(&gtk::Widget, &MeasureRequest) -> Size>;

impl Widget {
    /// A text field's text widget, which assistive technology reads as
    /// the field: an entry, or a text area's text view.
    fn text_widget(&self) -> Option<&gtk::Widget> {
        match self {
            Widget::Entry(e) => Some(e.upcast_ref()),
            Widget::Password(e) => Some(e.upcast_ref()),
            Widget::TextArea { view, .. } => Some(view.upcast_ref()),
            _ => None,
        }
    }

    /// The widget that stands for the node: a window's content host.
    fn widget(&self) -> &gtk::Widget {
        match self {
            Widget::Window(WindowParts { host, .. }) | Widget::Host(host) => host.upcast_ref(),
            Widget::Label(w) => w.upcast_ref(),
            Widget::Entry(w) => w.upcast_ref(),
            Widget::Password(w) => w.upcast_ref(),
            Widget::Search(w) => w.upcast_ref(),
            Widget::Button(w) => w.upcast_ref(),
            Widget::MenuButton { button, .. } => button.upcast_ref(),
            Widget::SplitButton { button, .. } => button.upcast_ref(),
            Widget::Checkbox(w) => w.upcast_ref(),
            Widget::Switch(w) => w.upcast_ref(),
            Widget::Select { dropdown, .. } => dropdown.upcast_ref(),
            Widget::RadioGroup(group) => group.column.upcast_ref(),
            Widget::Slider { scale, .. } => scale.upcast_ref(),
            Widget::SpinButton(w) => w.upcast_ref(),
            Widget::ColorWell(w) => w.upcast_ref(),
            Widget::TextArea { scrolled, .. } => scrolled.upcast_ref(),
            Widget::Progress { bar, .. } => bar.upcast_ref(),
            Widget::Spinner(w) => w,
            Widget::Separator(w) => w.upcast_ref(),
            Widget::Picture { picture, .. } => picture.upcast_ref(),
            Widget::Icon { image, .. } | Widget::FileIcon { image, .. } => image.upcast_ref(),
            Widget::GpuSurface(surface) => surface.area.upcast_ref(),
            Widget::Scroll { scrolled, .. } => scrolled.upcast_ref(),
            Widget::List(list) => list.scrolled.upcast_ref(),
            Widget::Sidebar(sidebar) => sidebar.scrolled.upcast_ref(),
            Widget::Tabs(tabs) => tabs.root(),
            Widget::DocumentTabs(tabs) => tabs.root(),
            Widget::Group(group) => group.host.upcast_ref(),
            Widget::Split(split) => split.paned.upcast_ref(),
            Widget::Popover(popover) => popover.popover.upcast_ref(),
            Widget::Custom { widget, .. } | Widget::Native { widget, .. } => widget,
            Widget::Drawn { drawn, .. } => drawn.area.upcast_ref(),
        }
    }

    /// Built-in controls: they take `Enabled`.
    fn is_control(&self) -> bool {
        matches!(
            self,
            Widget::Label(_)
                | Widget::Entry(_)
                | Widget::Password(_)
                | Widget::Search(_)
                | Widget::Button(_)
                | Widget::MenuButton { .. }
                | Widget::SplitButton { .. }
                | Widget::Checkbox(_)
                | Widget::Switch(_)
                | Widget::Select { .. }
                | Widget::RadioGroup(_)
                | Widget::Slider { .. }
                | Widget::SpinButton(_)
                | Widget::ColorWell(_)
                | Widget::TextArea { .. }
                | Widget::DocumentTabs(_)
        )
    }

    /// Measured, never laid out inside: controls and escape hatches.
    fn is_leaf(&self) -> bool {
        !matches!(
            self,
            Widget::Window(_)
                | Widget::Host(_)
                | Widget::Scroll { .. }
                | Widget::List(_)
                | Widget::Sidebar(_)
                | Widget::Tabs(_)
                | Widget::Group(_)
                | Widget::Split(_)
        )
    }

    /// The widget that takes keyboard focus: a list's view, not its
    /// scrolled window.
    fn focus_widget(&self) -> gtk::Widget {
        match self {
            Widget::List(list) => list.view.clone().upcast(),
            Widget::Sidebar(sidebar) => sidebar.list.clone().upcast(),
            Widget::TextArea { view, .. } => view.clone().upcast(),
            widget => widget.widget().clone(),
        }
    }
}

struct Node {
    kind: WidgetKind,
    widget: Widget,
    parent: Option<NodeId>,
    /// Row hosts: which row of their list they show.
    row: Option<RowKey>,
    /// Cell hosts: which column of their table's row they show.
    column: Option<usize>,
    /// Props GTK can't report back faithfully.
    text_style: Option<TextStyle>,
    /// Labels: the colour the app gave, for the theme colours GTK has no
    /// class for.
    text_color: Option<Color>,
    role: Option<ButtonRole>,
    button_style: Option<ButtonStyle>,
    /// Text fields: the error the app gave (its message isn't read back),
    /// and the description it gave, which the error replaces while there
    /// is one.
    error: Option<Option<String>>,
    description: Option<String>,
    /// Sliders: whether the app gave an `Orientation`.
    orientation: Option<Orientation>,
    /// Checkboxes: whether the app gave `Mixed`.
    mixed: Option<bool>,
    /// Buttons: what they show, which is remade from all three when one
    /// changes (a label, a `ButtonContent`, or an icon alone).
    button: ButtonFace,
    /// The app's raw settings, run after every other prop.
    tweak: Option<Opaque>,
    /// Switches, selects, sliders and progress bars have no caption, only
    /// an accessible label, which GTK doesn't read back.
    a11y_label: Option<String>,
    /// Number inputs: whether the app took the step away (`Step(None)`),
    /// so the platform's own shows, which is read back as none.
    step_unset: bool,
    /// Windows: modal, and the window they belong to.
    modal: Option<(Option<NodeId>, Modality)>,
    /// Signal handlers on objects that outlive the node.
    settings_handlers: Vec<(glib::Object, glib::SignalHandlerId)>,
    /// The context menu, once the app gave one.
    context_menu: Option<ContextMenu>,
    /// Search fields: the list of suggestions under them, once the app
    /// gave some.
    suggestions: Option<crate::suggestions::Suggestions>,
    /// The controller that reports hover, once the core asked for it.
    hover: Option<gtk::EventControllerMotion>,
    /// The gesture that reports double clicks, and what it reports, once
    /// the core asked for it.
    double_click: Option<(gtk::GestureClick, std::rc::Rc<dyn Fn()>)>,
    /// The gesture that reports clicks, and what it reports, once the
    /// core asked for it.
    click: Option<(gtk::GestureClick, std::rc::Rc<dyn Fn()>)>,
    /// Hosts: the window's header, once the app said whether it is one,
    /// and its edge, which GTK has no choice of.
    header: Option<crate::header::Header>,
    header_edge: Option<mitsuami_core::HeaderEdge>,
    /// Hosts: whether the app made it a sidebar pane, which this platform
    /// leaves as it is.
    sidebar_pane: Option<bool>,
    /// Whether the app set `ClickThrough`, which the host holds.
    click_through: bool,
    /// Hosts: what they take when files are dropped on them, once the app
    /// said (`None` inside: nothing).
    file_drop: Option<Option<FileDropTarget>>,
    /// Hosts, groups and lists: the controller of their keys, once the
    /// app gave some.
    keys: Option<gtk::ShortcutController>,
    /// Labels: where the app aligned the text, which GTK mirrors in a
    /// right-to-left label.
    align: Option<mitsuami_core::HorizontalAlign>,
    /// Labels: where the app cut them off, which GTK doesn't keep without
    /// a line limit.
    truncation: Option<Truncation>,
    /// The children `Insert` put in its widget, in order (not counting a
    /// group's heading and card, or a context menu's popover).
    children: usize,
}

pub(crate) struct State {
    options: BackendOptions,
    nodes: HashMap<NodeId, Node>,
    by_widget: WidgetMap,
    frames: Frames,
    events: Events,
    log: Vec<Command>,
    pending_show: Vec<NodeId>,
    /// The app's menus and windows' own, and each window's primary menu.
    pub(crate) menus: Menus,
    /// A list changed (its rows, a row's size, its scroll position): the
    /// list view must lay out again before its rows are known.
    lists_dirty: Cell<bool>,
    /// How many lists and tables there are, so a batch needn't look.
    lists: usize,
    /// How many document tabs there are, so a batch needn't look for
    /// ones in the title's row.
    document_tabs: usize,
    /// How many headers there are, so a batch needn't look for them.
    headers: usize,
    /// File icons being read, which tests' settles wait for.
    loads: file_icon::Loads,
    /// Widgets in shown windows whose new style GTK hasn't applied yet,
    /// which tests' settles wait for.
    restyles: Rc<Cell<usize>>,
    /// The app's id, which notifications are sent under.
    pub(crate) app_id: Option<String>,
    /// The window that was active last, which a click on a notification
    /// brings forward.
    pub(crate) last_active: Rc<Cell<Option<NodeId>>>,
    /// The activation token of a launch that found no window to bring
    /// forward, for the window its handler opens: the next presented.
    pub(crate) activation_token: Option<String>,
    /// Started on a host's loop (`start`): the process and its
    /// application are the host's.
    pub(crate) embedded: bool,
}

thread_local! {
    /// The program name, default icon name and application name mitsuami
    /// set, which a later `set_app_info` replaces. The process's, as they
    /// are, for every backend it starts.
    static NAMED: RefCell<Named> = RefCell::default();
}

#[derive(Default)]
struct Named {
    prgname: Option<String>,
    icon: Option<String>,
    name: bool,
}

impl Drop for State {
    /// GTK keeps toplevels alive until they're destroyed; a backend's
    /// windows go with it.
    fn drop(&mut self) {
        for menu in self.nodes.values().filter_map(|node| node.context_menu.as_ref()) {
            menu.close();
        }
        for node in self.nodes.values() {
            if let Widget::Window(parts) = &node.widget {
                parts.window.destroy();
            }
        }
    }
}

pub struct GtkBackend {
    state: Rc<RefCell<State>>,
}

/// Shared access to a [`GtkBackend`] after it was moved into a `Ui`.
#[derive(Clone)]
pub struct GtkHandle {
    state: Rc<RefCell<State>>,
}

/// A [`GtkHandle`] that doesn't keep the backend: for closures the backend
/// itself holds.
#[derive(Clone)]
pub(crate) struct WeakGtkHandle {
    state: std::rc::Weak<RefCell<State>>,
}

fn violation(command: &Command, problem: &str) -> ! {
    panic!("gtk backend: protocol violation in {command:?}: {problem}")
}

/// Runs the GTK main context until `done` holds or `timeout` passes.
fn pump_until(timeout: Duration, mut done: impl FnMut() -> bool) -> bool {
    let context = glib::MainContext::default();
    let started = Instant::now();
    loop {
        while context.iteration(false) {}
        if done() {
            return true;
        }
        if started.elapsed() > timeout {
            return false;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// The node a widget belongs to: the nearest known widget among it and its
/// ancestors. Composite widgets (an entry's text, a scroll view's
/// viewport) put focus on children we didn't create.
fn owning_node(map: &WidgetMap, widget: Option<gtk::Widget>) -> Option<NodeId> {
    let map = map.borrow();
    let mut current = widget;
    while let Some(widget) = current {
        if let Some(id) = map.get(&widget) {
            return Some(*id);
        }
        current = widget.parent();
    }
    None
}

impl GtkBackend {
    /// GTK must be initialized (`gtk::init`) on this thread.
    pub fn new(options: BackendOptions) -> GtkBackend {
        assert!(gtk::is_initialized_main_thread(), "mitsuami: initialize GTK on the main thread first");
        if let Some(appearance) = options.appearance
            && let Some(settings) = gtk::Settings::default()
        {
            // libadwaita takes the scheme from its style manager, and warns
            // about GTK's setting.
            // libadwaita has its own stylesheet, which it keeps by giving GTK
            // an empty theme: naming GTK's Adwaita brought GTK's back over
            // it, and tests drew GTK's look, which apps don't (flat and
            // suggested split buttons didn't show, the maintainer's review,
            // 2026-10-31). Without libadwaita, GTK's own, whatever the user's.
            if adw::is_initialized() {
                adw::StyleManager::default().set_color_scheme(match appearance {
                    Appearance::Dark => adw::ColorScheme::ForceDark,
                    Appearance::Light => adw::ColorScheme::ForceLight,
                });
            } else {
                settings.set_gtk_application_prefer_dark_theme(appearance == Appearance::Dark);
                settings.set_gtk_theme_name(Some("Adwaita"));
            }
        }
        text::load_theme_colors();
        let state = Rc::new(RefCell::new(State {
            options,
            nodes: HashMap::new(),
            by_widget: WidgetMap::default(),
            frames: Frames::default(),
            events: Events::default(),
            log: Vec::new(),
            pending_show: Vec::new(),
            menus: Menus::default(),
            lists_dirty: Cell::new(false),
            document_tabs: 0,
            headers: 0,
            lists: 0,
            loads: file_icon::Loads::default(),
            restyles: Rc::default(),
            app_id: None,
            last_active: Rc::default(),
            activation_token: None,
            embedded: false,
        }));
        state.borrow_mut().menus.backend = Rc::downgrade(&state);
        GtkBackend { state }
    }

    pub fn handle(&self) -> GtkHandle {
        GtkHandle { state: self.state.clone() }
    }

    /// For an app started on a host's loop.
    pub(crate) fn set_embedded(&self) {
        self.state.borrow_mut().embedded = true;
    }
}

impl Backend for GtkBackend {
    fn init(&mut self, events: EventSink) {
        self.state.borrow().events.set_sink(events);
    }

    fn metrics(&self) -> PlatformMetrics {
        metrics()
    }

    /// A tab bar's pages are elsewhere than navigation tabs': each view
    /// measures its own.
    fn tab_insets(&self, id: NodeId) -> Option<mitsuami_core::Insets> {
        match self.state.borrow().nodes.get(&id).map(|n| &n.widget) {
            Some(Widget::Tabs(tabs)) => Some(tabs.insets()),
            _ => None,
        }
    }

    fn scroll_bar_room(&self, id: NodeId) -> mitsuami_core::Insets {
        match self.state.borrow().nodes.get(&id).map(|n| &n.widget) {
            Some(Widget::Scroll { scrolled, insets, .. }) => scroll::bar_room(scrolled, insets.get()),
            _ => mitsuami_core::Insets::ZERO,
        }
    }

    fn apply(&mut self, batch: &[Command]) {
        let mut state = self.state.borrow_mut();
        let events = state.events.clone();
        events.muted(|| {
            for command in batch {
                if state.options.record_commands {
                    state.log.push(command.clone());
                }
                state.apply(command);
            }
            if state.document_tabs > 0 {
                state.place_title_row_tabs();
            }
            if state.headers > 0 {
                state.place_headers();
            }
        });
        text::flush_icon_colors();
        if state.lists > 0 {
            state.lists_dirty.set(true);
        }
    }

    fn measure(&mut self, id: NodeId, request: MeasureRequest) -> Size {
        self.measure_node(id, request)
    }

    fn perform(&mut self, id: NodeId, action: &A11yAction) -> Result<(), ActionError> {
        self.perform_action(id, action)
    }

    fn synthesize(&mut self, id: NodeId, input: &SyntheticInput) -> Result<(), ActionError> {
        self.synthesize_input(id, input)
    }

    /// Mapped, as GTK has what it shows: a collapsed split view's other
    /// page and a tab view's other pages are unmapped.
    fn shown(&self, id: NodeId) -> Option<bool> {
        Some(self.state.borrow().nodes.get(&id)?.widget.widget().is_mapped())
    }

    fn native_state(&self, id: NodeId) -> Option<NativeState> {
        self.read_native_state(id)
    }

    fn work_area(&self, window: Option<NodeId>) -> Option<Size> {
        let state = self.state.borrow();
        match window.and_then(|id| state.nodes.get(&id)).map(|n| &n.widget) {
            Some(Widget::Window(parts)) => window::work_area(Some(&parts.window), Some(parts.header_height())),
            _ => window::work_area(None, None),
        }
    }

    fn services(&self) -> Box<dyn mitsuami_core::services::Services> {
        Box::new(GtkServices::new(self.handle()))
    }

    fn locale(&self) -> Rc<dyn mitsuami_core::l10n::PlatformLocale> {
        Rc::new(crate::locale::GtkLocale::new(self.state.borrow().options.locale.as_deref()))
    }

    /// And the windows' own strings, in the new language.
    fn set_locale(&mut self, language: &mitsuami_core::l10n::LanguageIdentifier, right_to_left: bool) {
        crate::locale::set_app_locale(language, right_to_left);
        let tooltip = mitsuami_core::l10n::tr("mitsuami-main-menu", &[]);
        for node in self.state.borrow().nodes.values() {
            if let Widget::Window(parts) = &node.widget {
                parts.menu_button.set_tooltip_text(Some(&tooltip));
            }
        }
    }

    /// Without a `GtkApplication`, GTK takes the Wayland app id and the X11
    /// class from the program name, which `run` also sets before GTK
    /// starts (X11 reads it then). GTK 4 windows show only themed icons,
    /// and GNOME apps install theirs named after their id, so windows show
    /// the icon of that name; the app's image is for the other platforms.
    ///
    /// They're the process's: what a host set (an embedded start's, or
    /// GTK app's) stays, and what mitsuami set goes for a new id.
    /// GLib keeps the first application name it's given, so that one
    /// stays.
    fn set_app_info(&mut self, info: &AppInfo) {
        let embedded = {
            let mut state = self.state.borrow_mut();
            state.app_id = info.id.clone();
            state.embedded
        };
        NAMED.with_borrow_mut(|named| set_names(named, info, embedded));
    }

    /// Only what GTK has drawn can be captured: this replies from the frame
    /// clock, once the widget is shown at its size, after that frame's
    /// layout (so changes made before the call are included).
    fn capture(&mut self, id: NodeId, reply: Reply<Result<Image, CaptureError>>) {
        self.capture_node(id, reply);
    }
}

/// `set_app_info`'s names: unset ones, and those mitsuami set unless the
/// app is embedded.
fn set_names(named: &mut Named, info: &AppInfo, embedded: bool) {
    if let Some(id) = &info.id {
        // `run` sets the program name before GTK starts.
        let ours = |shown: Option<&str>, set: &Option<String>| {
            shown.is_none() || !embedded && (shown == Some(id.as_str()) || shown == set.as_deref())
        };
        if ours(glib::prgname().as_deref(), &named.prgname) {
            glib::set_prgname(Some(id.as_str()));
            named.prgname = Some(id.clone());
        }
        if ours(gtk::Window::default_icon_name().as_deref(), &named.icon) {
            gtk::Window::set_default_icon_name(id);
            named.icon = Some(id.clone());
        }
    }
    // GLib gives the program's name for an application name never set.
    if let Some(name) = &info.name
        && !named.name
        && glib::application_name().is_none_or(|set| Some(&set) == glib::prgname().as_ref())
    {
        glib::set_application_name(name);
        named.name = true;
    }
}

/// A colour well's colour as the core keeps it: opaque, its channels
/// rounded to bytes.
pub(crate) fn opaque(rgba: &gtk::gdk::RGBA) -> mitsuami_core::Color {
    let c = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
    mitsuami_core::Color::rgb(c(rgba.red()), c(rgba.green()), c(rgba.blue()))
}

/// An opaque colour for a colour well; a semantic one isn't a well's.
pub(crate) fn well_rgba(color: mitsuami_core::Color) -> Option<gtk::gdk::RGBA> {
    match color {
        mitsuami_core::Color::Rgba(r, g, b, _) => {
            Some(gtk::gdk::RGBA::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0))
        }
        _ => None,
    }
}
