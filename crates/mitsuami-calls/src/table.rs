//! The table between the model and the C API: each property, by the value
//! that carries it.
//!
//! One description per property, read both ways: from a C property and its
//! value to a [`Prop`] (what mitsuami-ffi's setters and getters do), and from
//! a `Prop` to the C property, or the call, that sets it (what a plug-in's
//! views do through the calls). [`carried`] matches every `Prop` with no `_`
//! arm, so a prop the model gains doesn't build here until the C API says
//! how it's set, or this table says why it isn't.

use std::path::PathBuf;

use mitsuami_model::a11y::Role;
use mitsuami_model::geometry::WindowSize;
use mitsuami_model::widget::{
    ButtonRole, ButtonStyle, Cursor, DocumentTabsStyle, FileLookup, FontWeight, HeaderEdge, ImageFit, ImageSource,
    InputPurpose, ListStyle, Orientation, Prop, ScrollAxes, SelectionMode, SystemCursor, TabsStyle, TextStyle,
    Truncation, WidgetKind,
};
use mitsuami_model::{Color, KeyCode, MouseButton, Placement};
use mitsuami_sys as sys;

/// The C node kinds and the model's, one to one; a custom widget's kind
/// is its own (a drawn node, an extension's control).
pub const KINDS: [(sys::MimiNodeKind, WidgetKind); 38] = [
    (sys::MIMI_NODE_KIND_CONTAINER, WidgetKind::Container),
    (sys::MIMI_NODE_KIND_TEXT, WidgetKind::Text),
    (sys::MIMI_NODE_KIND_BUTTON, WidgetKind::Button),
    (sys::MIMI_NODE_KIND_TOGGLE_BUTTON, WidgetKind::ToggleButton),
    (sys::MIMI_NODE_KIND_MENU_BUTTON, WidgetKind::MenuButton),
    (sys::MIMI_NODE_KIND_SPLIT_BUTTON, WidgetKind::SplitButton),
    (sys::MIMI_NODE_KIND_TEXT_INPUT, WidgetKind::TextInput),
    (sys::MIMI_NODE_KIND_PASSWORD_INPUT, WidgetKind::PasswordInput),
    (sys::MIMI_NODE_KIND_SEARCH_INPUT, WidgetKind::SearchInput),
    (sys::MIMI_NODE_KIND_TEXT_AREA, WidgetKind::TextArea),
    (sys::MIMI_NODE_KIND_CHECKBOX, WidgetKind::Checkbox),
    (sys::MIMI_NODE_KIND_SWITCH, WidgetKind::Switch),
    (sys::MIMI_NODE_KIND_SELECT, WidgetKind::Select),
    (sys::MIMI_NODE_KIND_RADIO_GROUP, WidgetKind::RadioGroup),
    (sys::MIMI_NODE_KIND_SLIDER, WidgetKind::Slider),
    (sys::MIMI_NODE_KIND_NUMBER_INPUT, WidgetKind::NumberInput),
    (sys::MIMI_NODE_KIND_COLOR_WELL, WidgetKind::ColorWell),
    (sys::MIMI_NODE_KIND_PROGRESS, WidgetKind::Progress),
    (sys::MIMI_NODE_KIND_SPINNER, WidgetKind::Spinner),
    (sys::MIMI_NODE_KIND_SEPARATOR, WidgetKind::Separator),
    (sys::MIMI_NODE_KIND_IMAGE, WidgetKind::Image),
    (sys::MIMI_NODE_KIND_ICON, WidgetKind::Icon),
    (sys::MIMI_NODE_KIND_FILE_ICON, WidgetKind::FileIcon),
    (sys::MIMI_NODE_KIND_GROUP, WidgetKind::Group),
    (sys::MIMI_NODE_KIND_SPLIT, WidgetKind::Split),
    (sys::MIMI_NODE_KIND_TABS, WidgetKind::Tabs),
    (sys::MIMI_NODE_KIND_DOCUMENT_TABS, WidgetKind::DocumentTabs),
    (sys::MIMI_NODE_KIND_POPOVER, WidgetKind::Popover),
    (sys::MIMI_NODE_KIND_TOOLBAR_ITEM, WidgetKind::ToolbarItem),
    (sys::MIMI_NODE_KIND_SIDEBAR, WidgetKind::Sidebar),
    (sys::MIMI_NODE_KIND_GPU_SURFACE, WidgetKind::GpuSurface),
    (sys::MIMI_NODE_KIND_WINDOW, WidgetKind::Window),
    (sys::MIMI_NODE_KIND_SCROLL_VIEW, WidgetKind::ScrollView),
    (sys::MIMI_NODE_KIND_LIST, WidgetKind::List),
    (sys::MIMI_NODE_KIND_TABLE, WidgetKind::Table),
    (sys::MIMI_NODE_KIND_TREE, WidgetKind::Tree),
    (sys::MIMI_NODE_KIND_NATIVE_VIEW, WidgetKind::Native),
    (sys::MIMI_NODE_KIND_FRAGMENT, WidgetKind::Fragment),
];

/// The model's kind of a C node kind, for the plain ones.
pub fn widget_kind(kind: sys::MimiNodeKind) -> Option<WidgetKind> {
    KINDS.iter().find(|(c, _)| *c == kind).map(|(_, k)| *k)
}

/// The C node kind of the model's, for the plain ones.
pub fn node_kind(kind: WidgetKind) -> Option<sys::MimiNodeKind> {
    KINDS.iter().find(|(_, k)| *k == kind).map(|(c, _)| *c)
}

/// How a prop reaches the C API.
#[derive(Clone, Debug, PartialEq)]
pub enum Carried {
    /// `mimiSetTextProperty`.
    Text(sys::MimiTextProperty, String),
    /// `mimiSetTextProperty`, a path's bytes.
    Path(sys::MimiTextProperty, PathBuf),
    /// `mimiSetBoolProperty`.
    Bool(sys::MimiBoolProperty, bool),
    /// `mimiSetNumberProperty`.
    Number(sys::MimiNumberProperty, f64),
    /// `mimiSetEnumProperty`.
    Enum(sys::MimiEnumProperty, i32),
    /// `mimiSetColorProperty`.
    Color(sys::MimiColorProperty, Color),
    /// `mimiSetStringsProperty`.
    Strings(sys::MimiStringsProperty, Vec<String>),
    /// `mimiSetIndexProperty`; -1 for none.
    Index(sys::MimiIndexProperty, i32),
    /// A call of its own, named.
    Call(&'static str),
    /// Set by the node's create info, or by the core as it builds the node
    /// (a list's rows' cells): never by itself.
    Made(&'static str),
    /// Not the core API's: a platform's extension carries it, or it's code in
    /// the backends (§10's limit).
    Elsewhere(&'static str),
    /// The C API has no way to set it yet: a gap, which the calls' side
    /// finds and closes (DESIGN.md §14, step 4).
    Gap(&'static str),
}

/// The `MimiA11yRole` of a role.
pub fn a11y_role_value(role: Role) -> sys::MimiA11yRole {
    match role {
        Role::None => sys::MIMI_A11Y_ROLE_NONE,
        Role::Window => sys::MIMI_A11Y_ROLE_WINDOW,
        Role::Group => sys::MIMI_A11Y_ROLE_GROUP,
        Role::StaticText => sys::MIMI_A11Y_ROLE_STATIC_TEXT,
        Role::Heading => sys::MIMI_A11Y_ROLE_HEADING,
        Role::Button => sys::MIMI_A11Y_ROLE_BUTTON,
        Role::ToggleButton => sys::MIMI_A11Y_ROLE_TOGGLE_BUTTON,
        Role::MenuButton => sys::MIMI_A11Y_ROLE_MENU_BUTTON,
        Role::TextField => sys::MIMI_A11Y_ROLE_TEXT_FIELD,
        Role::SearchField => sys::MIMI_A11Y_ROLE_SEARCH_FIELD,
        Role::TextArea => sys::MIMI_A11Y_ROLE_TEXT_AREA,
        Role::Checkbox => sys::MIMI_A11Y_ROLE_CHECKBOX,
        Role::Switch => sys::MIMI_A11Y_ROLE_SWITCH,
        Role::RadioGroup => sys::MIMI_A11Y_ROLE_RADIO_GROUP,
        Role::RadioButton => sys::MIMI_A11Y_ROLE_RADIO_BUTTON,
        Role::ComboBox => sys::MIMI_A11Y_ROLE_COMBO_BOX,
        Role::ProgressBar => sys::MIMI_A11Y_ROLE_PROGRESS_BAR,
        Role::Image => sys::MIMI_A11Y_ROLE_IMAGE,
        Role::Separator => sys::MIMI_A11Y_ROLE_SEPARATOR,
        Role::Slider => sys::MIMI_A11Y_ROLE_SLIDER,
        Role::SpinButton => sys::MIMI_A11Y_ROLE_SPIN_BUTTON,
        Role::ColorWell => sys::MIMI_A11Y_ROLE_COLOR_WELL,
        Role::List => sys::MIMI_A11Y_ROLE_LIST,
        Role::ListItem => sys::MIMI_A11Y_ROLE_LIST_ITEM,
        Role::Table => sys::MIMI_A11Y_ROLE_TABLE,
        Role::ColumnHeader => sys::MIMI_A11Y_ROLE_COLUMN_HEADER,
        Role::Row => sys::MIMI_A11Y_ROLE_ROW,
        Role::Cell => sys::MIMI_A11Y_ROLE_CELL,
        Role::Tree => sys::MIMI_A11Y_ROLE_TREE,
        Role::TreeItem => sys::MIMI_A11Y_ROLE_TREE_ITEM,
        Role::ScrollArea => sys::MIMI_A11Y_ROLE_SCROLL_AREA,
        Role::TabGroup => sys::MIMI_A11Y_ROLE_TAB_GROUP,
        Role::Tab => sys::MIMI_A11Y_ROLE_TAB,
        Role::TabList => sys::MIMI_A11Y_ROLE_TAB_LIST,
    }
}

/// The role a `MimiA11yRole` names; `None` for `MIMI_A11Y_ROLE_DEFAULT` and
/// values that aren't one.
pub fn a11y_role(value: sys::MimiA11yRole) -> Option<Role> {
    [
        Role::None,
        Role::Window,
        Role::Group,
        Role::StaticText,
        Role::Heading,
        Role::Button,
        Role::ToggleButton,
        Role::MenuButton,
        Role::TextField,
        Role::SearchField,
        Role::TextArea,
        Role::Checkbox,
        Role::Switch,
        Role::RadioGroup,
        Role::RadioButton,
        Role::ComboBox,
        Role::ProgressBar,
        Role::Image,
        Role::Separator,
        Role::Slider,
        Role::SpinButton,
        Role::ColorWell,
        Role::List,
        Role::ListItem,
        Role::Table,
        Role::ColumnHeader,
        Role::Row,
        Role::Cell,
        Role::Tree,
        Role::TreeItem,
        Role::ScrollArea,
        Role::TabGroup,
        Role::Tab,
        Role::TabList,
    ]
    .into_iter()
    .find(|role| a11y_role_value(*role) == value)
}

/// How a window's size is given to the C API: its sizing and its size.
pub fn window_sizing_value(size: WindowSize) -> (sys::MimiWindowSizing, sys::MimiExtent2Df) {
    let extent = |width, height| sys::MimiExtent2Df { width, height };
    match size {
        WindowSize::Fixed(s) => (sys::MIMI_WINDOW_SIZING_FIXED, extent(s.width, s.height)),
        WindowSize::FitHeight(width) => (sys::MIMI_WINDOW_SIZING_FIT_CONTENT_HEIGHT, extent(width, 0.0)),
        WindowSize::FollowHeight(width) => (sys::MIMI_WINDOW_SIZING_FOLLOW_CONTENT_HEIGHT, extent(width, 0.0)),
        WindowSize::FollowHeightUntilResized(width) => {
            (sys::MIMI_WINDOW_SIZING_FOLLOW_CONTENT_HEIGHT_UNTIL_RESIZED, extent(width, 0.0))
        }
        WindowSize::Screen { width, height } => (sys::MIMI_WINDOW_SIZING_SCREEN_FRACTION, extent(width, height)),
    }
}

/// The window size a C sizing and size give; `None` for a sizing C doesn't
/// have.
pub fn window_size(sizing: sys::MimiWindowSizing, width: f32, height: f32) -> Option<WindowSize> {
    [
        WindowSize::Fixed(mitsuami_model::geometry::Size::new(width, height)),
        WindowSize::FitHeight(width),
        WindowSize::FollowHeight(width),
        WindowSize::FollowHeightUntilResized(width),
        WindowSize::Screen { width, height },
    ]
    .into_iter()
    .find(|size| window_sizing_value(*size).0 == sizing)
}

/// A colour as the C API has it: a semantic one by its name alone.
pub fn color_value(color: Color) -> sys::MimiColor {
    let semantic = |semantic| sys::MimiColor { semantic, r: 0, g: 0, b: 0, a: 0 };
    match color {
        Color::Rgba(r, g, b, a) => sys::MimiColor { semantic: sys::MIMI_SEMANTIC_COLOR_NONE, r, g, b, a },
        Color::Label => semantic(sys::MIMI_SEMANTIC_COLOR_LABEL),
        Color::SecondaryLabel => semantic(sys::MIMI_SEMANTIC_COLOR_SECONDARY_LABEL),
        Color::Placeholder => semantic(sys::MIMI_SEMANTIC_COLOR_PLACEHOLDER),
        Color::Accent => semantic(sys::MIMI_SEMANTIC_COLOR_ACCENT),
        Color::OnAccent => semantic(sys::MIMI_SEMANTIC_COLOR_ON_ACCENT),
        Color::Separator => semantic(sys::MIMI_SEMANTIC_COLOR_SEPARATOR),
        Color::ControlBackground => semantic(sys::MIMI_SEMANTIC_COLOR_CONTROL_BACKGROUND),
        Color::WindowBackground => semantic(sys::MIMI_SEMANTIC_COLOR_WINDOW_BACKGROUND),
        Color::Error => semantic(sys::MIMI_SEMANTIC_COLOR_ERROR),
        Color::Warning => semantic(sys::MIMI_SEMANTIC_COLOR_WARNING),
        Color::Success => semantic(sys::MIMI_SEMANTIC_COLOR_SUCCESS),
    }
}

/// A C colour as the model has it; `None` for a semantic colour C doesn't
/// name.
pub fn color(c: sys::MimiColor) -> Option<Color> {
    if c.semantic == sys::MIMI_SEMANTIC_COLOR_NONE {
        return Some(Color::Rgba(c.r, c.g, c.b, c.a));
    }
    [
        Color::Label,
        Color::SecondaryLabel,
        Color::Placeholder,
        Color::Accent,
        Color::OnAccent,
        Color::Separator,
        Color::ControlBackground,
        Color::WindowBackground,
        Color::Error,
        Color::Warning,
        Color::Success,
    ]
    .into_iter()
    .find(|color| color_value(*color).semantic == c.semantic)
}

/// Two-way maps between a C enum's values and a Rust enum's.
macro_rules! enum_map {
    // Each Rust value is a path, or a path around one: both a pattern and
    // an expression, so the way to C is a `match` with no `_` arm, and a
    // variant the model gains fails to compile until it's in the table.
    // `; else` gives the way to C for what C has no value of its own for:
    // a variant carried another way, or, for an enum the model marks
    // `#[non_exhaustive]`, the rest, which must have an arm.
    ($($from:ident / $to:ident: $ty:ty {
        $($c:ident => $($r:ident)::+ $(($($inner:ident)::+))?),* $(,)?
    } $(; else { $($extra:pat => $xc:ident),* $(,)? })?)*) => {$(
        /// The Rust value of a C value, if the C enum has it.
        pub fn $from(value: i32) -> Option<$ty> {
            #[allow(unreachable_patterns)]
            match value {
                $(sys::$c => Some($($r)::+ $(($($inner)::+))?),)*
                _ => None,
            }
        }

        /// The C value of a Rust value.
        pub fn $to(value: &$ty) -> i32 {
            match value {
                $($($r)::+ $(($($inner)::+))? => sys::$c,)*
                $($($extra => sys::$xc,)*)?
            }
        }
    )*};
}

enum_map! {
    scroll_axes / scroll_axes_value: ScrollAxes {
        MIMI_SCROLL_AXES_VERTICAL => ScrollAxes::Vertical,
        MIMI_SCROLL_AXES_HORIZONTAL => ScrollAxes::Horizontal,
        MIMI_SCROLL_AXES_BOTH => ScrollAxes::Both,
    }
    text_style / text_style_value: TextStyle {
        MIMI_TEXT_STYLE_BODY => TextStyle::Body,
        MIMI_TEXT_STYLE_LARGE_TITLE => TextStyle::LargeTitle,
        MIMI_TEXT_STYLE_TITLE => TextStyle::Title,
        MIMI_TEXT_STYLE_HEADLINE => TextStyle::Headline,
        MIMI_TEXT_STYLE_CALLOUT => TextStyle::Callout,
        MIMI_TEXT_STYLE_CAPTION => TextStyle::Caption,
        MIMI_TEXT_STYLE_MONOSPACE => TextStyle::Monospace,
    }
    font_weight / font_weight_value: FontWeight {
        MIMI_FONT_WEIGHT_REGULAR => FontWeight::Regular,
        MIMI_FONT_WEIGHT_MEDIUM => FontWeight::Medium,
        MIMI_FONT_WEIGHT_SEMIBOLD => FontWeight::Semibold,
        MIMI_FONT_WEIGHT_BOLD => FontWeight::Bold,
    }
    truncation / truncation_value: Truncation {
        MIMI_TRUNCATION_END => Truncation::End,
        MIMI_TRUNCATION_START => Truncation::Start,
        MIMI_TRUNCATION_MIDDLE => Truncation::Middle,
    }
    button_role / button_role_value: ButtonRole {
        MIMI_BUTTON_ROLE_NORMAL => ButtonRole::Normal,
        MIMI_BUTTON_ROLE_DEFAULT => ButtonRole::Default,
        MIMI_BUTTON_ROLE_CANCEL => ButtonRole::Cancel,
        MIMI_BUTTON_ROLE_DESTRUCTIVE => ButtonRole::Destructive,
    }
    button_style / button_style_value: ButtonStyle {
        MIMI_BUTTON_STYLE_AUTOMATIC => ButtonStyle::Automatic,
        MIMI_BUTTON_STYLE_BORDERED => ButtonStyle::Bordered,
        MIMI_BUTTON_STYLE_BORDERLESS => ButtonStyle::Borderless,
        MIMI_BUTTON_STYLE_PROMINENT => ButtonStyle::Prominent,
    }
    input_purpose / input_purpose_value: InputPurpose {
        MIMI_INPUT_PURPOSE_TEXT => InputPurpose::Text,
        MIMI_INPUT_PURPOSE_EMAIL => InputPurpose::Email,
        MIMI_INPUT_PURPOSE_URL => InputPurpose::Url,
        MIMI_INPUT_PURPOSE_PHONE => InputPurpose::Phone,
    }
    orientation / orientation_value: Orientation {
        MIMI_ORIENTATION_HORIZONTAL => Orientation::Horizontal,
        MIMI_ORIENTATION_VERTICAL => Orientation::Vertical,
    }
    tabs_style / tabs_style_value: TabsStyle {
        MIMI_TABS_STYLE_AUTOMATIC => TabsStyle::Automatic,
        MIMI_TABS_STYLE_TAB_BAR => TabsStyle::TabBar,
        MIMI_TABS_STYLE_NAVIGATION => TabsStyle::Navigation,
    }
    document_tabs_style / document_tabs_style_value: DocumentTabsStyle {
        MIMI_DOCUMENT_TABS_STYLE_AUTOMATIC => DocumentTabsStyle::Automatic,
        MIMI_DOCUMENT_TABS_STYLE_STRIP => DocumentTabsStyle::Strip,
        MIMI_DOCUMENT_TABS_STYLE_WINDOW => DocumentTabsStyle::Window,
        MIMI_DOCUMENT_TABS_STYLE_TITLE_ROW => DocumentTabsStyle::TitleRow,
    }
    header_edge / header_edge_value: HeaderEdge {
        MIMI_HEADER_EDGE_AUTOMATIC => HeaderEdge::Automatic,
        MIMI_HEADER_EDGE_SOFT => HeaderEdge::Soft,
        MIMI_HEADER_EDGE_HARD => HeaderEdge::Hard,
    }
    selection_mode / selection_mode_value: SelectionMode {
        MIMI_SELECTION_MODE_NONE => SelectionMode::None,
        MIMI_SELECTION_MODE_SINGLE => SelectionMode::Single,
        MIMI_SELECTION_MODE_MULTIPLE => SelectionMode::Multiple,
    }
    list_style / list_style_value: ListStyle {
        MIMI_LIST_STYLE_AUTOMATIC => ListStyle::Automatic,
        MIMI_LIST_STYLE_PLAIN => ListStyle::Plain,
        MIMI_LIST_STYLE_FRAMED => ListStyle::Framed,
    }
    file_lookup / file_lookup_value: FileLookup {
        MIMI_FILE_LOOKUP_DISK => FileLookup::Disk,
        MIMI_FILE_LOOKUP_FILE_NAME => FileLookup::FileName,
        MIMI_FILE_LOOKUP_FOLDER => FileLookup::Folder,
    }
    image_fit / image_fit_value: ImageFit {
        MIMI_IMAGE_FIT_CONTAIN => ImageFit::Contain,
        MIMI_IMAGE_FIT_STRETCH => ImageFit::Stretch,
    }
    cursor / cursor_value: Cursor {
        MIMI_CURSOR_DEFAULT => Cursor::Default,
        MIMI_CURSOR_HIDDEN => Cursor::Hidden,
        MIMI_CURSOR_TEXT => Cursor::System(SystemCursor::Text),
        MIMI_CURSOR_WAIT => Cursor::System(SystemCursor::Wait),
        MIMI_CURSOR_PROGRESS => Cursor::System(SystemCursor::Progress),
        MIMI_CURSOR_POINTER => Cursor::System(SystemCursor::Pointer),
        MIMI_CURSOR_CROSSHAIR => Cursor::System(SystemCursor::Crosshair),
        MIMI_CURSOR_NOT_ALLOWED => Cursor::System(SystemCursor::NotAllowed),
        MIMI_CURSOR_HELP => Cursor::System(SystemCursor::Help),
        MIMI_CURSOR_MOVE => Cursor::System(SystemCursor::Move),
        MIMI_CURSOR_RESIZE_NORTH_SOUTH => Cursor::System(SystemCursor::ResizeNorthSouth),
        MIMI_CURSOR_RESIZE_EAST_WEST => Cursor::System(SystemCursor::ResizeEastWest),
        MIMI_CURSOR_RESIZE_NORTH_WEST_SOUTH_EAST => Cursor::System(SystemCursor::ResizeNorthWestSouthEast),
        MIMI_CURSOR_RESIZE_NORTH_EAST_SOUTH_WEST => Cursor::System(SystemCursor::ResizeNorthEastSouthWest),
    }; else {
        // Set by `mimiSetCursorImage`, not this property.
        Cursor::Image { .. } => MIMI_CURSOR_DEFAULT,
    }
    key_code / key_code_value: KeyCode {
        MIMI_KEY_CODE_UNIDENTIFIED => KeyCode::Unidentified,
        MIMI_KEY_CODE_KEY_A => KeyCode::KeyA,
        MIMI_KEY_CODE_KEY_B => KeyCode::KeyB,
        MIMI_KEY_CODE_KEY_C => KeyCode::KeyC,
        MIMI_KEY_CODE_KEY_D => KeyCode::KeyD,
        MIMI_KEY_CODE_KEY_E => KeyCode::KeyE,
        MIMI_KEY_CODE_KEY_F => KeyCode::KeyF,
        MIMI_KEY_CODE_KEY_G => KeyCode::KeyG,
        MIMI_KEY_CODE_KEY_H => KeyCode::KeyH,
        MIMI_KEY_CODE_KEY_I => KeyCode::KeyI,
        MIMI_KEY_CODE_KEY_J => KeyCode::KeyJ,
        MIMI_KEY_CODE_KEY_K => KeyCode::KeyK,
        MIMI_KEY_CODE_KEY_L => KeyCode::KeyL,
        MIMI_KEY_CODE_KEY_M => KeyCode::KeyM,
        MIMI_KEY_CODE_KEY_N => KeyCode::KeyN,
        MIMI_KEY_CODE_KEY_O => KeyCode::KeyO,
        MIMI_KEY_CODE_KEY_P => KeyCode::KeyP,
        MIMI_KEY_CODE_KEY_Q => KeyCode::KeyQ,
        MIMI_KEY_CODE_KEY_R => KeyCode::KeyR,
        MIMI_KEY_CODE_KEY_S => KeyCode::KeyS,
        MIMI_KEY_CODE_KEY_T => KeyCode::KeyT,
        MIMI_KEY_CODE_KEY_U => KeyCode::KeyU,
        MIMI_KEY_CODE_KEY_V => KeyCode::KeyV,
        MIMI_KEY_CODE_KEY_W => KeyCode::KeyW,
        MIMI_KEY_CODE_KEY_X => KeyCode::KeyX,
        MIMI_KEY_CODE_KEY_Y => KeyCode::KeyY,
        MIMI_KEY_CODE_KEY_Z => KeyCode::KeyZ,
        MIMI_KEY_CODE_DIGIT_0 => KeyCode::Digit0,
        MIMI_KEY_CODE_DIGIT_1 => KeyCode::Digit1,
        MIMI_KEY_CODE_DIGIT_2 => KeyCode::Digit2,
        MIMI_KEY_CODE_DIGIT_3 => KeyCode::Digit3,
        MIMI_KEY_CODE_DIGIT_4 => KeyCode::Digit4,
        MIMI_KEY_CODE_DIGIT_5 => KeyCode::Digit5,
        MIMI_KEY_CODE_DIGIT_6 => KeyCode::Digit6,
        MIMI_KEY_CODE_DIGIT_7 => KeyCode::Digit7,
        MIMI_KEY_CODE_DIGIT_8 => KeyCode::Digit8,
        MIMI_KEY_CODE_DIGIT_9 => KeyCode::Digit9,
        MIMI_KEY_CODE_BACKQUOTE => KeyCode::Backquote,
        MIMI_KEY_CODE_MINUS => KeyCode::Minus,
        MIMI_KEY_CODE_EQUAL => KeyCode::Equal,
        MIMI_KEY_CODE_BRACKET_LEFT => KeyCode::BracketLeft,
        MIMI_KEY_CODE_BRACKET_RIGHT => KeyCode::BracketRight,
        MIMI_KEY_CODE_BACKSLASH => KeyCode::Backslash,
        MIMI_KEY_CODE_SEMICOLON => KeyCode::Semicolon,
        MIMI_KEY_CODE_QUOTE => KeyCode::Quote,
        MIMI_KEY_CODE_COMMA => KeyCode::Comma,
        MIMI_KEY_CODE_PERIOD => KeyCode::Period,
        MIMI_KEY_CODE_SLASH => KeyCode::Slash,
        MIMI_KEY_CODE_INTL_BACKSLASH => KeyCode::IntlBackslash,
        MIMI_KEY_CODE_INTL_RO => KeyCode::IntlRo,
        MIMI_KEY_CODE_INTL_YEN => KeyCode::IntlYen,
        MIMI_KEY_CODE_ESCAPE => KeyCode::Escape,
        MIMI_KEY_CODE_TAB => KeyCode::Tab,
        MIMI_KEY_CODE_CAPS_LOCK => KeyCode::CapsLock,
        MIMI_KEY_CODE_BACKSPACE => KeyCode::Backspace,
        MIMI_KEY_CODE_ENTER => KeyCode::Enter,
        MIMI_KEY_CODE_SPACE => KeyCode::Space,
        MIMI_KEY_CODE_SHIFT_LEFT => KeyCode::ShiftLeft,
        MIMI_KEY_CODE_SHIFT_RIGHT => KeyCode::ShiftRight,
        MIMI_KEY_CODE_CONTROL_LEFT => KeyCode::ControlLeft,
        MIMI_KEY_CODE_CONTROL_RIGHT => KeyCode::ControlRight,
        MIMI_KEY_CODE_ALT_LEFT => KeyCode::AltLeft,
        MIMI_KEY_CODE_ALT_RIGHT => KeyCode::AltRight,
        MIMI_KEY_CODE_META_LEFT => KeyCode::MetaLeft,
        MIMI_KEY_CODE_META_RIGHT => KeyCode::MetaRight,
        MIMI_KEY_CODE_CONTEXT_MENU => KeyCode::ContextMenu,
        MIMI_KEY_CODE_INSERT => KeyCode::Insert,
        MIMI_KEY_CODE_DELETE => KeyCode::Delete,
        MIMI_KEY_CODE_HOME => KeyCode::Home,
        MIMI_KEY_CODE_END => KeyCode::End,
        MIMI_KEY_CODE_PAGE_UP => KeyCode::PageUp,
        MIMI_KEY_CODE_PAGE_DOWN => KeyCode::PageDown,
        MIMI_KEY_CODE_ARROW_UP => KeyCode::ArrowUp,
        MIMI_KEY_CODE_ARROW_DOWN => KeyCode::ArrowDown,
        MIMI_KEY_CODE_ARROW_LEFT => KeyCode::ArrowLeft,
        MIMI_KEY_CODE_ARROW_RIGHT => KeyCode::ArrowRight,
        MIMI_KEY_CODE_PRINT_SCREEN => KeyCode::PrintScreen,
        MIMI_KEY_CODE_SCROLL_LOCK => KeyCode::ScrollLock,
        MIMI_KEY_CODE_PAUSE => KeyCode::Pause,
        MIMI_KEY_CODE_NUM_LOCK => KeyCode::NumLock,
        MIMI_KEY_CODE_NUMPAD_0 => KeyCode::Numpad0,
        MIMI_KEY_CODE_NUMPAD_1 => KeyCode::Numpad1,
        MIMI_KEY_CODE_NUMPAD_2 => KeyCode::Numpad2,
        MIMI_KEY_CODE_NUMPAD_3 => KeyCode::Numpad3,
        MIMI_KEY_CODE_NUMPAD_4 => KeyCode::Numpad4,
        MIMI_KEY_CODE_NUMPAD_5 => KeyCode::Numpad5,
        MIMI_KEY_CODE_NUMPAD_6 => KeyCode::Numpad6,
        MIMI_KEY_CODE_NUMPAD_7 => KeyCode::Numpad7,
        MIMI_KEY_CODE_NUMPAD_8 => KeyCode::Numpad8,
        MIMI_KEY_CODE_NUMPAD_9 => KeyCode::Numpad9,
        MIMI_KEY_CODE_NUMPAD_DIVIDE => KeyCode::NumpadDivide,
        MIMI_KEY_CODE_NUMPAD_MULTIPLY => KeyCode::NumpadMultiply,
        MIMI_KEY_CODE_NUMPAD_SUBTRACT => KeyCode::NumpadSubtract,
        MIMI_KEY_CODE_NUMPAD_ADD => KeyCode::NumpadAdd,
        MIMI_KEY_CODE_NUMPAD_ENTER => KeyCode::NumpadEnter,
        MIMI_KEY_CODE_NUMPAD_DECIMAL => KeyCode::NumpadDecimal,
        MIMI_KEY_CODE_NUMPAD_EQUAL => KeyCode::NumpadEqual,
        MIMI_KEY_CODE_NUMPAD_COMMA => KeyCode::NumpadComma,
        MIMI_KEY_CODE_KANA_MODE => KeyCode::KanaMode,
        MIMI_KEY_CODE_LANG_1 => KeyCode::Lang1,
        MIMI_KEY_CODE_LANG_2 => KeyCode::Lang2,
        MIMI_KEY_CODE_CONVERT => KeyCode::Convert,
        MIMI_KEY_CODE_NON_CONVERT => KeyCode::NonConvert,
        MIMI_KEY_CODE_F1 => KeyCode::F1,
        MIMI_KEY_CODE_F2 => KeyCode::F2,
        MIMI_KEY_CODE_F3 => KeyCode::F3,
        MIMI_KEY_CODE_F4 => KeyCode::F4,
        MIMI_KEY_CODE_F5 => KeyCode::F5,
        MIMI_KEY_CODE_F6 => KeyCode::F6,
        MIMI_KEY_CODE_F7 => KeyCode::F7,
        MIMI_KEY_CODE_F8 => KeyCode::F8,
        MIMI_KEY_CODE_F9 => KeyCode::F9,
        MIMI_KEY_CODE_F10 => KeyCode::F10,
        MIMI_KEY_CODE_F11 => KeyCode::F11,
        MIMI_KEY_CODE_F12 => KeyCode::F12,
        MIMI_KEY_CODE_F13 => KeyCode::F13,
        MIMI_KEY_CODE_F14 => KeyCode::F14,
        MIMI_KEY_CODE_F15 => KeyCode::F15,
        MIMI_KEY_CODE_F16 => KeyCode::F16,
        MIMI_KEY_CODE_F17 => KeyCode::F17,
        MIMI_KEY_CODE_F18 => KeyCode::F18,
        MIMI_KEY_CODE_F19 => KeyCode::F19,
        MIMI_KEY_CODE_F20 => KeyCode::F20,
        MIMI_KEY_CODE_F21 => KeyCode::F21,
        MIMI_KEY_CODE_F22 => KeyCode::F22,
        MIMI_KEY_CODE_F23 => KeyCode::F23,
        MIMI_KEY_CODE_F24 => KeyCode::F24,
    }; else {
        _ => MIMI_KEY_CODE_UNIDENTIFIED,
    }
    mouse_button / mouse_button_value: MouseButton {
        MIMI_MOUSE_BUTTON_PRIMARY => MouseButton::Primary,
        MIMI_MOUSE_BUTTON_SECONDARY => MouseButton::Secondary,
        MIMI_MOUSE_BUTTON_MIDDLE => MouseButton::Middle,
        MIMI_MOUSE_BUTTON_BACK => MouseButton::Back,
        MIMI_MOUSE_BUTTON_FORWARD => MouseButton::Forward,
    }; else {
        // Its number is `otherButton`'s.
        _ => MIMI_MOUSE_BUTTON_OTHER,
    }
    placement / placement_value: Placement {
        MIMI_PLACEMENT_SYSTEM => Placement::System,
        MIMI_PLACEMENT_CENTERED => Placement::Centred,
    }
}

/// Props a C property carries as it is: `(C property, Prop variant)`, each
/// list read both ways.
macro_rules! plain {
    ($($from:ident: $ty:ty { $($c:ident => $v:ident),* $(,)? })*) => {
        $(
            /// The prop a C property and its value set, if it's one of the
            /// plain ones; else the value, given back, with nothing copied.
            pub fn $from(property: i32, value: $ty) -> Result<Prop, $ty> {
                match property {
                    $(sys::$c => Ok(Prop::$v(value)),)*
                    _ => Err(value),
                }
            }
        )*

        /// How a plain prop is carried; `None` for the others.
        fn plain(prop: &Prop) -> Option<Carried> {
            plain!(@arms prop; $($from: $ty { $($c => $v),* })*)
        }
    };
    (@arms $prop:ident; $($from:ident: $ty:ty { $($c:ident => $v:ident),* })*) => {
        match $prop {
            $($(Prop::$v(value) => Some(plain!(@carry $from, sys::$c, value)),)*)*
            _ => None,
        }
    };
    (@carry text_prop, $c:expr, $value:ident) => { Carried::Text($c, $value.clone()) };
    (@carry bool_prop, $c:expr, $value:ident) => { Carried::Bool($c, *$value) };
    (@carry number_prop, $c:expr, $value:ident) => { Carried::Number($c, *$value) };
    (@carry color_prop, $c:expr, $value:ident) => { Carried::Color($c, *$value) };
    (@carry strings_prop, $c:expr, $value:ident) => { Carried::Strings($c, $value.clone()) };
}

plain! {
    text_prop: String {
        MIMI_TEXT_PROPERTY_TEXT => Text,
        MIMI_TEXT_PROPERTY_LABEL => Label,
        MIMI_TEXT_PROPERTY_TITLE => Title,
        MIMI_TEXT_PROPERTY_VALUE => Value,
        MIMI_TEXT_PROPERTY_PLACEHOLDER => Placeholder,
        MIMI_TEXT_PROPERTY_TOOLTIP => Tooltip,
        MIMI_TEXT_PROPERTY_ICON => Icon,
    }
    bool_prop: bool {
        MIMI_BOOL_PROPERTY_ENABLED => Enabled,
        MIMI_BOOL_PROPERTY_CHECKED => Checked,
        MIMI_BOOL_PROPERTY_TABS_CLOSABLE => TabsClosable,
        MIMI_BOOL_PROPERTY_TABS_REORDERABLE => TabsReorderable,
        MIMI_BOOL_PROPERTY_NEW_TAB_BUTTON => NewTabButton,
        MIMI_BOOL_PROPERTY_ICON_ONLY => IconOnly,
        MIMI_BOOL_PROPERTY_HEADER => Header,
        MIMI_BOOL_PROPERTY_CLICKABLE => Click,
        MIMI_BOOL_PROPERTY_SIDEBAR_PANE => SidebarPane,
        MIMI_BOOL_PROPERTY_SELECTABLE => Selectable,
        MIMI_BOOL_PROPERTY_POPOVER_SHOWN => PopoverShown,
        MIMI_BOOL_PROPERTY_SEARCH_ON_RETURN => SearchOnReturn,
        MIMI_BOOL_PROPERTY_CLICK_THROUGH => ClickThrough,
        MIMI_BOOL_PROPERTY_READ_ONLY => ReadOnly,
        MIMI_BOOL_PROPERTY_LINE_WRAP => LineWrap,
        MIMI_BOOL_PROPERTY_FOLLOWS_END => FollowsEnd,
        MIMI_BOOL_PROPERTY_REPORTS_HOVER => Hover,
        MIMI_BOOL_PROPERTY_SIDEBAR_SHOWN => SidebarShown,
        MIMI_BOOL_PROPERTY_MIXED => Mixed,
        MIMI_BOOL_PROPERTY_WRAP_AROUND => WrapAround,
        MIMI_BOOL_PROPERTY_ITALIC => Italic,
        MIMI_BOOL_PROPERTY_RUNNING => Running,
        MIMI_BOOL_PROPERTY_SCROLL_BARS => ScrollBars,
        MIMI_BOOL_PROPERTY_DOUBLE_CLICKABLE => DoubleClick,
        MIMI_BOOL_PROPERTY_THUMBNAIL => Thumbnail,
        MIMI_BOOL_PROPERTY_TAKES_INPUT => TakesInput,
        MIMI_BOOL_PROPERTY_POINTER_LOCK => PointerLock,
        MIMI_BOOL_PROPERTY_KEYBOARD_GRAB => KeyboardGrab,
        MIMI_BOOL_PROPERTY_TEXT_INPUT => TextInput,
        MIMI_BOOL_PROPERTY_INPUT_METHOD => InputMethod,
        MIMI_BOOL_PROPERTY_TRANSPARENT => Transparent,
        MIMI_BOOL_PROPERTY_FULL_SCREEN => FullScreen,
        MIMI_BOOL_PROPERTY_MAXIMIZED => Maximized,
        MIMI_BOOL_PROPERTY_RESIZABLE => Resizable,
    }
    number_prop: f64 {
        MIMI_NUMBER_PROPERTY_VALUE => Number,
    }
    color_prop: Color {
        MIMI_COLOR_PROPERTY_TEXT => TextColor,
    }
    strings_prop: Vec<String> {
        MIMI_STRINGS_PROPERTY_OPTIONS => Options,
        MIMI_STRINGS_PROPERTY_TAB_ICONS => TabIcons,
    }
}

/// The prop an enum property's value sets, if it's a prop's (text alignment
/// and direction are style) and the value is the enum's: `Err` for a value
/// the enum hasn't.
pub fn enum_prop(property: sys::MimiEnumProperty, value: i32) -> Option<Result<Prop, ()>> {
    let got = match property {
        sys::MIMI_ENUM_PROPERTY_TEXT_STYLE => text_style(value).map(Prop::TextStyle),
        sys::MIMI_ENUM_PROPERTY_FONT_WEIGHT => font_weight(value).map(Prop::FontWeight),
        sys::MIMI_ENUM_PROPERTY_TRUNCATION => truncation(value).map(Prop::Truncation),
        sys::MIMI_ENUM_PROPERTY_BUTTON_ROLE => button_role(value).map(Prop::ButtonRole),
        sys::MIMI_ENUM_PROPERTY_BUTTON_STYLE => button_style(value).map(Prop::ButtonStyle),
        sys::MIMI_ENUM_PROPERTY_INPUT_PURPOSE => input_purpose(value).map(Prop::InputPurpose),
        sys::MIMI_ENUM_PROPERTY_ORIENTATION => orientation(value).map(Prop::Orientation),
        sys::MIMI_ENUM_PROPERTY_TABS_STYLE => tabs_style(value).map(Prop::TabsStyle),
        sys::MIMI_ENUM_PROPERTY_DOCUMENT_TABS_STYLE => document_tabs_style(value).map(Prop::DocumentTabsStyle),
        sys::MIMI_ENUM_PROPERTY_HEADER_EDGE => header_edge(value).map(Prop::HeaderEdge),
        sys::MIMI_ENUM_PROPERTY_SELECTION_MODE => selection_mode(value).map(Prop::SelectionMode),
        sys::MIMI_ENUM_PROPERTY_LIST_STYLE => list_style(value).map(Prop::ListStyle),
        sys::MIMI_ENUM_PROPERTY_FILE_LOOKUP => file_lookup(value).map(Prop::FileLookup),
        sys::MIMI_ENUM_PROPERTY_IMAGE_FIT => image_fit(value).map(Prop::ImageFit),
        sys::MIMI_ENUM_PROPERTY_CURSOR => cursor(value).map(Prop::Cursor),
        sys::MIMI_ENUM_PROPERTY_PLACEMENT => placement(value).map(Prop::Placement),
        sys::MIMI_ENUM_PROPERTY_SCROLL_AXES => scroll_axes(value).map(Prop::ScrollAxes),
        _ => return None,
    };
    Some(got.ok_or(()))
}

/// How `prop` is set through the C API.
pub fn carried(prop: &Prop) -> Carried {
    if let Some(plain) = plain(prop) {
        return plain;
    }
    use sys::*;
    match prop {
        // The plain ones, above.
        Prop::Text(_)
        | Prop::Label(_)
        | Prop::Title(_)
        | Prop::Value(_)
        | Prop::Placeholder(_)
        | Prop::Tooltip(_)
        | Prop::Icon(_)
        | Prop::Enabled(_)
        | Prop::Checked(_)
        | Prop::TabsClosable(_)
        | Prop::TabsReorderable(_)
        | Prop::NewTabButton(_)
        | Prop::IconOnly(_)
        | Prop::Header(_)
        | Prop::Click(_)
        | Prop::SidebarPane(_)
        | Prop::Selectable(_)
        | Prop::PopoverShown(_)
        | Prop::SearchOnReturn(_)
        | Prop::ClickThrough(_)
        | Prop::ReadOnly(_)
        | Prop::LineWrap(_)
        | Prop::FollowsEnd(_)
        | Prop::Hover(_)
        | Prop::SidebarShown(_)
        | Prop::Mixed(_)
        | Prop::WrapAround(_)
        | Prop::Italic(_)
        | Prop::Running(_)
        | Prop::ScrollBars(_)
        | Prop::DoubleClick(_)
        | Prop::Thumbnail(_)
        | Prop::TakesInput(_)
        | Prop::PointerLock(_)
        | Prop::KeyboardGrab(_)
        | Prop::TextInput(_)
        | Prop::InputMethod(_)
        | Prop::Transparent(_)
        | Prop::FullScreen(_)
        | Prop::Maximized(_)
        | Prop::Resizable(_)
        | Prop::Number(_)
        | Prop::TextColor(_)
        | Prop::Options(_)
        | Prop::TabIcons(_) => unreachable!("plain props are carried above"),

        // Texts with a value of their own.
        Prop::Error(error) => Carried::Text(MIMI_TEXT_PROPERTY_ERROR, error.clone().unwrap_or_default()),
        Prop::File(path) => Carried::Path(MIMI_TEXT_PROPERTY_FILE, path.clone()),
        Prop::Image(ImageSource::File(path)) => Carried::Path(MIMI_TEXT_PROPERTY_IMAGE_FILE, path.clone()),
        Prop::Image(_) => Carried::Call("mimiSetImagePixels"),

        // Numbers with a value of their own.
        Prop::Progress(progress) => Carried::Number(MIMI_NUMBER_PROPERTY_PROGRESS, progress.unwrap_or(-1.0)),
        Prop::IconSize(size) => Carried::Number(MIMI_NUMBER_PROPERTY_ICON_SIZE, f64::from(*size)),
        Prop::MaxLines(lines) => Carried::Number(MIMI_NUMBER_PROPERTY_MAX_LINES, f64::from(lines.unwrap_or(0))),
        Prop::Lines(lines) => Carried::Number(MIMI_NUMBER_PROPERTY_LINES, f64::from(*lines)),
        Prop::Range { .. } | Prop::Step(_) => Carried::Call("mimiSetNumberRange"),

        // Choices.
        Prop::TextStyle(v) => Carried::Enum(MIMI_ENUM_PROPERTY_TEXT_STYLE, text_style_value(v)),
        Prop::FontWeight(v) => Carried::Enum(MIMI_ENUM_PROPERTY_FONT_WEIGHT, font_weight_value(v)),
        Prop::Truncation(v) => Carried::Enum(MIMI_ENUM_PROPERTY_TRUNCATION, truncation_value(v)),
        Prop::ButtonRole(v) => Carried::Enum(MIMI_ENUM_PROPERTY_BUTTON_ROLE, button_role_value(v)),
        Prop::ButtonStyle(v) => Carried::Enum(MIMI_ENUM_PROPERTY_BUTTON_STYLE, button_style_value(v)),
        Prop::InputPurpose(v) => Carried::Enum(MIMI_ENUM_PROPERTY_INPUT_PURPOSE, input_purpose_value(v)),
        Prop::Orientation(v) => Carried::Enum(MIMI_ENUM_PROPERTY_ORIENTATION, orientation_value(v)),
        Prop::TabsStyle(v) => Carried::Enum(MIMI_ENUM_PROPERTY_TABS_STYLE, tabs_style_value(v)),
        Prop::DocumentTabsStyle(v) => {
            Carried::Enum(MIMI_ENUM_PROPERTY_DOCUMENT_TABS_STYLE, document_tabs_style_value(v))
        }
        Prop::HeaderEdge(v) => Carried::Enum(MIMI_ENUM_PROPERTY_HEADER_EDGE, header_edge_value(v)),
        Prop::SelectionMode(v) => Carried::Enum(MIMI_ENUM_PROPERTY_SELECTION_MODE, selection_mode_value(v)),
        Prop::ListStyle(v) => Carried::Enum(MIMI_ENUM_PROPERTY_LIST_STYLE, list_style_value(v)),
        Prop::FileLookup(v) => Carried::Enum(MIMI_ENUM_PROPERTY_FILE_LOOKUP, file_lookup_value(v)),
        Prop::ImageFit(v) => Carried::Enum(MIMI_ENUM_PROPERTY_IMAGE_FIT, image_fit_value(v)),
        Prop::Cursor(Cursor::Image { .. }) => Carried::Call("mimiSetCursorImage"),
        Prop::Cursor(v) => Carried::Enum(MIMI_ENUM_PROPERTY_CURSOR, cursor_value(v)),
        Prop::Placement(v) => Carried::Enum(MIMI_ENUM_PROPERTY_PLACEMENT, placement_value(v)),
        Prop::ScrollAxes(v) => Carried::Enum(MIMI_ENUM_PROPERTY_SCROLL_AXES, scroll_axes_value(v)),

        // Colours and indexes with a rule of their own.
        Prop::ColorValue(color) => Carried::Color(MIMI_COLOR_PROPERTY_COLOR_WELL, *color),
        Prop::SelectedIndex(index) => {
            Carried::Index(MIMI_INDEX_PROPERTY_SELECTED, index.map_or(-1, |i| i32::try_from(i).unwrap_or(i32::MAX)))
        }
        Prop::TabTitles(titles) => Carried::Strings(MIMI_STRINGS_PROPERTY_TAB_TITLES, titles.clone()),

        // Calls of their own.
        Prop::Frame(_) => Carried::Call("mimiSetWindowFrame"),
        Prop::MinSize(_) => Carried::Call("mimiSetWindowMinSize"),
        Prop::Modal { .. } => Carried::Call("mimiSetWindowModal"),
        Prop::VectorIcon(_) => Carried::Call("mimiSetVectorIcon"),
        Prop::ContextMenu(_) | Prop::ContextMenuOnOpen(_) | Prop::Menu(_) | Prop::MenuOnOpen(_) => {
            Carried::Call("mimiSetMenu")
        }
        Prop::Sections(_) => Carried::Call("mimiSetSidebarSections"),
        Prop::Suggestions(_) => Carried::Call("mimiSetSuggestions"),
        Prop::Rows(_) => Carried::Call("mimiSetRows"),
        Prop::TreeRows(_) => Carried::Call("mimiSetTreeRoots"),
        Prop::TreeLoading(_) => Carried::Call("mimiSetTreeRowLoading"),
        Prop::Sort(_) => Carried::Call("mimiSetTableSort"),
        Prop::Selected(_) => Carried::Call("mimiSetRowSelection"),
        Prop::TextCursor(_) => Carried::Call("mimiSetTextCursor"),
        Prop::FileDrop(_) => Carried::Call("mimiSetFileDrop"),
        Prop::RowFiles(_) => Carried::Call("mimiSetRowFiles"),
        Prop::Keys(_) => Carried::Call("mimiSetKeys"),

        // Made with the node.
        Prop::Columns(_) => Carried::Made("mimiCreateTable"),
        Prop::EstimatedRowHeight(_) | Prop::Row(_) | Prop::Cell(_) | Prop::RowMoves(_) => {
            Carried::Made("mimiCreateList's create info and row builder")
        }
        Prop::Drawing(_) => Carried::Made("mimiCreateDrawn's draw callback"),
        Prop::HeightFollowsContent(_) => Carried::Made("mimiCreateWindow's size"),

        // Not the core API's.
        Prop::Native(_) => Carried::Elsewhere("a platform's native view, through its extension"),
        Prop::Tweak(_) => Carried::Elsewhere("a platform's tweak, through its extension"),
        Prop::Custom(_) => Carried::Elsewhere("a custom widget is code in the backends"),

        // The core's own, from the node's style: a view never sets them, and
        // the C API carries the style (`mimiSetLayout`, the text alignment
        // and direction enum properties).
        Prop::TextAlign(_) | Prop::LayoutDirection(_) | Prop::PaneMinimums(_) | Prop::PanesShown(_) => {
            Carried::Made("the core, from the node's style")
        }
    }
}
