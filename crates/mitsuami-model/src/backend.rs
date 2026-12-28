//! The contract every platform backend implements.

use crate::geometry::{Insets, Point, Rect};
use crate::services::Shortcut;
use crate::units::SpacingScale;
use crate::widget::{NodeId, Prop, TextStyle, WidgetKind};

/// Space available on one axis while measuring.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AvailableSpace {
    Definite(f32),
    MinContent,
    MaxContent,
}

/// What the layout engine asks when it measures a leaf widget.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeasureRequest {
    /// Sizes that are already fixed; measure the other axis given these.
    pub known_width: Option<f32>,
    pub known_height: Option<f32>,
    pub available_width: AvailableSpace,
    pub available_height: AvailableSpace,
}

/// Platform facts the core needs for unit resolution and defaults.
#[derive(Clone, Debug, PartialEq)]
pub struct PlatformMetrics {
    pub scale_factor: f32,
    pub spacing: SpacingScale,
    pub font_sizes: FontSizes,
    pub dark_mode: bool,
    pub high_contrast: bool,
    pub reduced_motion: bool,
    /// Where a `Tabs` shows its pages: this far in from its edges, past
    /// its tab strip and border.
    pub tab_insets: Insets,
    /// Where a `Group` shows its content: this far in from its edges,
    /// past its border and the platform's margins; `titled_group_insets`
    /// with a heading, which is inside the box on some platforms and above
    /// it on others.
    pub group_insets: Insets,
    pub titled_group_insets: Insets,
    /// How thick a `Split`'s divider is, between its panes.
    pub split_divider: f32,
    /// Where a `TextArea`'s first line starts: this far in from its edges,
    /// past its border and the text's own margins. What a hint laid over
    /// it lines up with.
    pub text_area_insets: Insets,
}

/// Light or dark. Backends can force one (tests do, so captures don't
/// depend on the system setting).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Appearance {
    Light,
    Dark,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FontSizes {
    pub large_title: f32,
    pub title: f32,
    pub headline: f32,
    pub body: f32,
    pub callout: f32,
    pub caption: f32,
    pub monospace: f32,
}

impl FontSizes {
    pub fn get(&self, style: TextStyle) -> f32 {
        match style {
            TextStyle::LargeTitle => self.large_title,
            TextStyle::Title => self.title,
            TextStyle::Headline => self.headline,
            TextStyle::Body => self.body,
            TextStyle::Callout => self.callout,
            TextStyle::Caption => self.caption,
            TextStyle::Monospace => self.monospace,
        }
    }
}

/// Raw input for the backend's `synthesize`.
#[derive(Clone, Debug, PartialEq)]
pub enum SyntheticInput {
    /// A key pressed and released, on its own.
    Key(Key),
    /// A key pressed and released with modifiers held: what a node's keys
    /// (`Prop::Keys`) take, where the focused control doesn't use it.
    Shortcut(Shortcut),
    /// An input method commits this text on a `GpuSurface` that takes
    /// text, as a composition ends.
    Text(String),
    /// An input method's composition on a `GpuSurface` that takes text
    /// shows this text so far (empty: it ends without committing).
    Compose(String),
    /// Scroll-wheel / trackpad scroll over a `ScrollView` or `List`, in logical units
    /// (positive = towards the end of the content).
    Scroll { dx: f32, dy: f32 },
    /// A primary-button click (down, then up) at this point, in the node's
    /// coordinates. Backends support it on drawn custom widgets, whose
    /// pointer handling is ours.
    Click(Point),
    /// The pointer comes over a node with a `Prop::Hover`, through the
    /// platform's own hover handling where it can be reached.
    PointerEnter,
    /// The pointer leaves a node with a `Prop::Hover`.
    PointerLeave,
    /// A double click on a node with a `Prop::DoubleClick`, through the
    /// platform's own handling where it can be reached.
    DoubleClick,
    /// A click on a node with a `Prop::Click`, as for `DoubleClick`.
    SingleClick,
    /// Files dragged from the file manager, over a node with a
    /// `Prop::FileDrop`: what the platform's drag handling does when they
    /// enter it, through the same path.
    DragFiles(Vec<std::path::PathBuf>),
    /// The drag leaves the node without dropping.
    DragLeave,
    /// The files are dropped on the node (having entered it first, as a
    /// real drop does).
    DropFiles(Vec<std::path::PathBuf>),
    /// Rows of a list with `Prop::RowMoves` dragged within it and dropped
    /// where the platform proposed, through the list's own drop handling.
    MoveRows { rows: Vec<crate::RowKey>, to: crate::RowDrop<crate::RowKey> },
}

/// A key, by what it types or does: a character (`Char(' ')` is the
/// space bar), or a key that types none. For shortcuts, key bindings and
/// synthesized input.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    Char(char),
    Enter,
    Escape,
    Tab,
    /// The key that deletes backwards: Delete (⌫) on Apple keyboards.
    Backspace,
    /// The key that deletes forwards: ⌦ on Apple keyboards.
    Delete,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
    /// A function key, from F1.
    F(u8),
}

impl From<char> for Key {
    fn from(c: char) -> Key {
        Key::Char(c)
    }
}

/// What a native widget actually shows, read back from the platform.
/// Tests compare this with the core's state to catch backend desyncs.
#[derive(Clone, Debug, PartialEq)]
pub struct NativeState {
    pub kind: WidgetKind,
    pub props: Vec<Prop>,
    pub frame: Rect,
    pub parent: Option<NodeId>,
    pub children: Vec<NodeId>,
    /// Has keyboard focus (for text fields: is being edited).
    pub focused: bool,
    /// `ScrollView`s, `List`s, `Table`s and `TextArea`s only: the current
    /// scroll offset (a text area's, in its own scroll view).
    pub scroll_offset: Option<Point>,
    /// `ScrollView`s only: where the viewport is in the frame, inside the
    /// room scroll bars that aren't overlaid take (`UiEvent::ViewportInsets`).
    pub viewport_insets: Option<Insets>,
    /// A focused text field's or text area's selection, in characters (an
    /// empty one is the caret); `None` for anything else.
    pub selection: Option<std::ops::Range<usize>>,
}

/// An RGBA8 screenshot in physical pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub scale_factor: f32,
    pub rgba: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CaptureError {
    UnknownNode,
    Unsupported,
    Failed(String),
}

/// A native toolkit mitsuami shows apps with: what a UI shows its views
/// with. A view that picks the platform's own strings or behaviour asks
/// it at run time (`Ui::toolkit`): a plug-in's views are built once for
/// every library of their platform, GTK's and Qt's alike on Linux, and an
/// app built with both of a platform's toolkits (`gtk-kde`,
/// `win32-fallback`) runs on the one chosen as it starts.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Toolkit {
    /// AppKit, on macOS.
    AppKit,
    /// WinUI 3, on Windows, with the Windows App Runtime.
    WinUI,
    /// The classic Win32 controls, on Windows (the `win32` and
    /// `win32-fallback` features).
    Win32,
    /// GTK 4 and libadwaita, on Linux.
    Gtk,
    /// Qt Quick and Kirigami, on Linux (the `kde` and `gtk-kde` features).
    Kirigami,
}

impl Toolkit {
    /// The target's own: GTK on Linux and WinUI on Windows, where Kirigami
    /// and Win32 are a backend's to say.
    pub fn of_target() -> Toolkit {
        #[cfg(target_os = "macos")]
        let toolkit = Toolkit::AppKit;
        #[cfg(windows)]
        let toolkit = Toolkit::WinUI;
        #[cfg(not(any(target_os = "macos", windows)))]
        let toolkit = Toolkit::Gtk;
        toolkit
    }
}
