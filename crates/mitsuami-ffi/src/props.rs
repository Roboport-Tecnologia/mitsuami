//! Properties: a node's text, flags, numbers, choices, colours, strings and
//! keys, set by kind of value.

use mitsuami::core::services::Shortcut;
use mitsuami::core::style::TextDirection;
use mitsuami::core::{
    ButtonRole, ButtonStyle, Color, DocumentTabsStyle, FileLookup, HeaderEdge, ImageFit, ImageSource, InputPurpose,
    Key, ListStyle, Prop, Role, SelectionMode, TextAlign, TextStyle, Truncation, WidgetKind,
};

use super::*;

/// A node's text that `mimiSetTextProperty` sets.
pub type MimiTextProperty = i32;
/// A text's text.
///
/// @default ""
pub const MIMI_TEXT_PROPERTY_TEXT: MimiTextProperty = 1;
/// A button's caption; a checkbox's or a switch's label; for controls
/// that show none, the name assistive technology reads.
///
/// @default ""
pub const MIMI_TEXT_PROPERTY_LABEL: MimiTextProperty = 2;
/// A window's or a group's title.
///
/// @default ""
pub const MIMI_TEXT_PROPERTY_TITLE: MimiTextProperty = 3;
/// A text field's text.
///
/// @default ""
pub const MIMI_TEXT_PROPERTY_VALUE: MimiTextProperty = 4;
/// What a text field shows while it's empty.
///
/// @default ""
pub const MIMI_TEXT_PROPERTY_PLACEHOLDER: MimiTextProperty = 5;
/// What the platform shows by the pointer when it rests on a control.
///
/// @default ""
pub const MIMI_TEXT_PROPERTY_TOOLTIP: MimiTextProperty = 6;
/// An icon's name in the platform's own set: an SF Symbol, a themed icon,
/// a Segoe Fluent Icons glyph.
///
/// @default ""
pub const MIMI_TEXT_PROPERTY_ICON: MimiTextProperty = 7;
/// What's wrong with a text field's text; empty: nothing.
///
/// @default ""
pub const MIMI_TEXT_PROPERTY_ERROR: MimiTextProperty = 8;
/// The file or folder a file icon shows the icon of: a path in the
/// platform's own encoding (on Unix its bytes, on Windows WTF-8).
///
/// @path
///
/// @default ""
pub const MIMI_TEXT_PROPERTY_FILE: MimiTextProperty = 9;
/// What tests find the node by.
///
/// @default ""
pub const MIMI_TEXT_PROPERTY_TEST_ID: MimiTextProperty = 10;
/// The name assistive technology reads.
///
/// @default ""
pub const MIMI_TEXT_PROPERTY_A11Y_LABEL: MimiTextProperty = 11;
/// More about the node, read after its name: what a field is for.
///
/// @default ""
pub const MIMI_TEXT_PROPERTY_A11Y_DESCRIPTION: MimiTextProperty = 12;
/// Its value as read out ("3 of 5", "50%"), for a control composed of
/// others; empty: the widget's own.
///
/// @default ""
pub const MIMI_TEXT_PROPERTY_A11Y_VALUE: MimiTextProperty = 13;
/// The image file an image shows, decoded by the platform: PNG and JPEG
/// everywhere, other formats where the platform reads them. It's read when
/// set; set it again to read a file that changed. Pixels in memory are
/// `mimiSetImagePixels`'. A path in the platform's own encoding (on Unix
/// its bytes, on Windows WTF-8).
///
/// @path
///
/// @default ""
pub const MIMI_TEXT_PROPERTY_IMAGE_FILE: MimiTextProperty = 14;

/// A node's flag that `mimiSetBoolProperty` sets.
pub type MimiBoolProperty = i32;
/// It takes input (nodes are enabled unless set false).
///
/// @default MIMI_TRUE
pub const MIMI_BOOL_PROPERTY_ENABLED: MimiBoolProperty = 1;
/// A checkbox, a switch or a toggle button is on.
///
/// @default MIMI_FALSE
pub const MIMI_BOOL_PROPERTY_CHECKED: MimiBoolProperty = 2;
/// Document tabs' close buttons (and the platform's close keys).
///
/// @default MIMI_FALSE
pub const MIMI_BOOL_PROPERTY_TABS_CLOSABLE: MimiBoolProperty = 3;
/// Document tabs the user can drag to another place.
///
/// @default MIMI_FALSE
pub const MIMI_BOOL_PROPERTY_TABS_REORDERABLE: MimiBoolProperty = 4;
/// Document tabs' new-tab button.
///
/// @default MIMI_FALSE
pub const MIMI_BOOL_PROPERTY_NEW_TAB_BUTTON: MimiBoolProperty = 5;
/// A button shows only its icon; its caption stays its name.
///
/// @default MIMI_FALSE
pub const MIMI_BOOL_PROPERTY_ICON_ONLY: MimiBoolProperty = 6;
/// A container that's its window's header: on macOS a strip in the title
/// bar, under the title, spanning the window; elsewhere the content's top.
///
/// @default MIMI_FALSE
pub const MIMI_BOOL_PROPERTY_HEADER: MimiBoolProperty = 7;
/// A container reports `MIMI_TYPE_EVENT_DATA_CLICKED` when it, or a label
/// or icon inside it, is clicked (a control inside keeps its clicks).
/// Pointers only.
///
/// @default MIMI_FALSE
pub const MIMI_BOOL_PROPERTY_CLICKABLE: MimiBoolProperty = 8;
/// A container that's a pane down its window's side that navigates: on
/// WinUI under tabs in the title bar, on the chosen tab's layer.
///
/// @default MIMI_FALSE
pub const MIMI_BOOL_PROPERTY_SIDEBAR_PANE: MimiBoolProperty = 9;
/// A text the user can select and copy. Set it before the text is in a
/// window: a platform may not change it afterwards.
///
/// @default MIMI_FALSE
pub const MIMI_BOOL_PROPERTY_SELECTABLE: MimiBoolProperty = 10;
/// A popover is shown by its parent.
///
/// @default MIMI_FALSE
pub const MIMI_BOOL_PROPERTY_POPOVER_SHOWN: MimiBoolProperty = 11;
/// A search field searches on Return (and when cleared), not as the user
/// types.
///
/// @default MIMI_FALSE
pub const MIMI_BOOL_PROPERTY_SEARCH_ON_RETURN: MimiBoolProperty = 12;
/// A container the pointer passes through, with everything in it, to
/// what's under it.
///
/// @default MIMI_FALSE
pub const MIMI_BOOL_PROPERTY_CLICK_THROUGH: MimiBoolProperty = 13;
/// A text field or text area shows its text, which can be selected, but
/// not edited.
///
/// @default MIMI_FALSE
pub const MIMI_BOOL_PROPERTY_READ_ONLY: MimiBoolProperty = 14;
/// A text area's lines wrap to its width (they do unless set false).
///
/// @default MIMI_TRUE
pub const MIMI_BOOL_PROPERTY_LINE_WRAP: MimiBoolProperty = 15;
/// A text area keeps its end in view as its text is set: a log.
///
/// @default MIMI_FALSE
pub const MIMI_BOOL_PROPERTY_FOLLOWS_END: MimiBoolProperty = 16;
/// A container reports the pointer coming over it, or anything inside it,
/// and leaving (`MIMI_TYPE_EVENT_DATA_HOVER_CHANGED`).
///
/// @default MIMI_FALSE
pub const MIMI_BOOL_PROPERTY_REPORTS_HOVER: MimiBoolProperty = 17;
/// A sidebar is shown beside the window's content, or hidden, as the
/// platform hides one.
///
/// @default MIMI_TRUE
pub const MIMI_BOOL_PROPERTY_SIDEBAR_SHOWN: MimiBoolProperty = 18;
/// A checkbox shows the mixed state (some of what it stands for is on),
/// over `CHECKED`. A click leaves it wherever the platform lands; the app
/// clears it then.
///
/// @default MIMI_FALSE
pub const MIMI_BOOL_PROPERTY_MIXED: MimiBoolProperty = 19;
/// A number field goes from its maximum to its minimum when stepped past
/// it, and back. Unset, the platform's: AppKit's stepper wraps, GTK's,
/// Qt's and WinUI's stop. Numbers typed past an end are clamped.
///
/// @default platform
pub const MIMI_BOOL_PROPERTY_WRAP_AROUND: MimiBoolProperty = 20;
/// A text in italics.
///
/// @default MIMI_FALSE
pub const MIMI_BOOL_PROPERTY_ITALIC: MimiBoolProperty = 21;
/// A spinner spins. Stopped, it shows nothing but keeps its place.
///
/// @default MIMI_TRUE
pub const MIMI_BOOL_PROPERTY_RUNNING: MimiBoolProperty = 22;
/// A scroll view shows its scroll bars, as the platform shows them (it does
/// unless set false). Without them it still scrolls.
///
/// @default MIMI_TRUE
pub const MIMI_BOOL_PROPERTY_SCROLL_BARS: MimiBoolProperty = 23;
/// A container reports `MIMI_TYPE_EVENT_DATA_DOUBLE_CLICKED` when it, or a
/// label inside it, is double-clicked. Pointers only.
///
/// @default MIMI_FALSE
pub const MIMI_BOOL_PROPERTY_DOUBLE_CLICKABLE: MimiBoolProperty = 24;
/// A file icon shows a preview of what's in the file, where the platform
/// makes one.
///
/// @default MIMI_FALSE
pub const MIMI_BOOL_PROPERTY_THUMBNAIL: MimiBoolProperty = 25;
/// A window fills its screen, the platform's own way.
///
/// @default MIMI_FALSE
pub const MIMI_BOOL_PROPERTY_FULL_SCREEN: MimiBoolProperty = 26;
/// A window fills its screen's work area, as the platform's maximize (on
/// macOS, zoom) does.
///
/// @default MIMI_FALSE
pub const MIMI_BOOL_PROPERTY_MAXIMIZED: MimiBoolProperty = 27;
/// The user can resize a window (they can unless set false).
///
/// @default MIMI_TRUE
pub const MIMI_BOOL_PROPERTY_RESIZABLE: MimiBoolProperty = 28;
/// Leaves the node, and what's in it, out of what assistive technology
/// reads: decoration, or the parts of a control composed of others.
///
/// @default MIMI_FALSE
pub const MIMI_BOOL_PROPERTY_A11Y_HIDDEN: MimiBoolProperty = 29;
/// The node sends `MIMI_TYPE_EVENT_DATA_NODE_RESIZED` as its laid-out size
/// changes, and once when this is set.
///
/// @default MIMI_FALSE
pub const MIMI_BOOL_PROPERTY_REPORTS_SIZE: MimiBoolProperty = 30;
/// The node's context menu is built each time it opens: the platform
/// opening it sends `MIMI_TYPE_EVENT_DATA_MENU_OPENING`, and the menu the app
/// sets with `mimiSetMenu` then is the one shown (it depends on what's
/// selected or under the pointer then).
///
/// @default MIMI_FALSE
pub const MIMI_BOOL_PROPERTY_BUILDS_CONTEXT_MENU: MimiBoolProperty = 31;
/// As `BUILDS_CONTEXT_MENU`, for a menu button's menu (a split button's is
/// set, not built: AppKit's and WinUI's build theirs before showing).
///
/// @default MIMI_FALSE
pub const MIMI_BOOL_PROPERTY_BUILDS_BUTTON_MENU: MimiBoolProperty = 32;
/// A GPU surface takes focus, keys and the pointer, reporting them as
/// `MIMI_TYPE_EVENT_DATA_SURFACE_*` input events.
///
/// @default MIMI_FALSE
pub const MIMI_BOOL_PROPERTY_TAKES_INPUT: MimiBoolProperty = 33;
/// A GPU surface hides and holds the cursor, reporting its moves as
/// `SURFACE_MOTION`; the platform may end it (`POINTER_LOCK_ENDED`).
///
/// @default MIMI_FALSE
pub const MIMI_BOOL_PROPERTY_POINTER_LOCK: MimiBoolProperty = 34;
/// A GPU surface takes every key, the system's shortcuts too as far as the
/// platform lets an app, while it has focus (`KEYBOARD_GRAB_ENDED`).
///
/// @default MIMI_FALSE
pub const MIMI_BOOL_PROPERTY_KEYBOARD_GRAB: MimiBoolProperty = 35;
/// A GPU surface that takes input takes text as a text field does: keys
/// report what they type, and input methods compose in it.
///
/// @default MIMI_FALSE
pub const MIMI_BOOL_PROPERTY_TEXT_INPUT: MimiBoolProperty = 36;
/// While a GPU surface takes text, whether the platform's input methods
/// compose in it; on unless set false.
///
/// @default MIMI_TRUE
pub const MIMI_BOOL_PROPERTY_INPUT_METHOD: MimiBoolProperty = 37;
/// Where what the app presents isn't opaque, the window's backdrop shows
/// through the GPU surface (AppKit's vibrancy).
///
/// @default MIMI_FALSE
pub const MIMI_BOOL_PROPERTY_TRANSPARENT: MimiBoolProperty = 38;

/// A node's number that `mimiSetNumberProperty` sets.
pub type MimiNumberProperty = i32;
/// A progress bar's, a slider's or a number field's value; a split's first
/// pane's length, in points.
///
/// @default 0 MIMI_NODE_KIND_SPLIT=platform
pub const MIMI_NUMBER_PROPERTY_VALUE: MimiNumberProperty = 1;
/// An icon's size, in points.
///
/// @default platform
pub const MIMI_NUMBER_PROPERTY_ICON_SIZE: MimiNumberProperty = 2;
/// A text's most lines, the last cut off with the platform's ellipsis; 0
/// shows them all.
///
/// @default 0
pub const MIMI_NUMBER_PROPERTY_MAX_LINES: MimiNumberProperty = 3;
/// How many lines tall a text area is at its natural size; it scrolls past
/// them.
///
/// @default 3
pub const MIMI_NUMBER_PROPERTY_LINES: MimiNumberProperty = 4;
/// How far along a progress bar is, from 0 to 1 (clamped); NaN or a
/// negative value: not known, an indeterminate bar the platform animates.
///
/// @default -1
pub const MIMI_NUMBER_PROPERTY_PROGRESS: MimiNumberProperty = 5;

/// A node's choice that `mimiSetEnumProperty` sets: its value is of the
/// enum each names.
pub type MimiEnumProperty = i32;
/// A `MimiTextStyle`.
/// @enum MimiTextStyle
///
/// @default MIMI_TEXT_STYLE_BODY
pub const MIMI_ENUM_PROPERTY_TEXT_STYLE: MimiEnumProperty = 1;
/// A `MimiFontWeight`.
/// @enum MimiFontWeight
///
/// @default MIMI_FONT_WEIGHT_REGULAR
pub const MIMI_ENUM_PROPERTY_FONT_WEIGHT: MimiEnumProperty = 2;
/// A `MimiTextAlign`.
/// @enum MimiTextAlign
///
/// @default MIMI_TEXT_ALIGN_START
pub const MIMI_ENUM_PROPERTY_TEXT_ALIGN: MimiEnumProperty = 3;
/// A `MimiTextDirection`.
/// @enum MimiTextDirection
///
/// @default MIMI_TEXT_DIRECTION_INHERIT
pub const MIMI_ENUM_PROPERTY_TEXT_DIRECTION: MimiEnumProperty = 4;
/// A `MimiTruncation`.
/// @enum MimiTruncation
///
/// @default MIMI_TRUNCATION_END
pub const MIMI_ENUM_PROPERTY_TRUNCATION: MimiEnumProperty = 5;
/// A `MimiButtonRole`.
/// @enum MimiButtonRole
///
/// @default MIMI_BUTTON_ROLE_NORMAL
pub const MIMI_ENUM_PROPERTY_BUTTON_ROLE: MimiEnumProperty = 6;
/// A `MimiButtonStyle`.
/// @enum MimiButtonStyle
///
/// @default MIMI_BUTTON_STYLE_AUTOMATIC
pub const MIMI_ENUM_PROPERTY_BUTTON_STYLE: MimiEnumProperty = 7;
/// A `MimiInputPurpose`.
/// @enum MimiInputPurpose
///
/// @default MIMI_INPUT_PURPOSE_TEXT
pub const MIMI_ENUM_PROPERTY_INPUT_PURPOSE: MimiEnumProperty = 8;
/// A `MimiOrientation`.
/// @enum MimiOrientation
///
/// @default MIMI_ORIENTATION_HORIZONTAL
pub const MIMI_ENUM_PROPERTY_ORIENTATION: MimiEnumProperty = 9;
/// A `MimiTabsStyle`.
/// @enum MimiTabsStyle
///
/// @default MIMI_TABS_STYLE_AUTOMATIC
pub const MIMI_ENUM_PROPERTY_TABS_STYLE: MimiEnumProperty = 10;
/// A `MimiDocumentTabsStyle`.
/// @enum MimiDocumentTabsStyle
///
/// @default MIMI_DOCUMENT_TABS_STYLE_AUTOMATIC
pub const MIMI_ENUM_PROPERTY_DOCUMENT_TABS_STYLE: MimiEnumProperty = 11;
/// A `MimiHeaderEdge`.
/// @enum MimiHeaderEdge
///
/// @default MIMI_HEADER_EDGE_AUTOMATIC
pub const MIMI_ENUM_PROPERTY_HEADER_EDGE: MimiEnumProperty = 12;
/// A `MimiSelectionMode`.
/// @enum MimiSelectionMode
///
/// @default MIMI_SELECTION_MODE_SINGLE
pub const MIMI_ENUM_PROPERTY_SELECTION_MODE: MimiEnumProperty = 13;
/// A `MimiListStyle`.
/// @enum MimiListStyle
///
/// @default MIMI_LIST_STYLE_AUTOMATIC
pub const MIMI_ENUM_PROPERTY_LIST_STYLE: MimiEnumProperty = 14;
/// A `MimiFileLookup`.
/// @enum MimiFileLookup
///
/// @default MIMI_FILE_LOOKUP_DISK
pub const MIMI_ENUM_PROPERTY_FILE_LOOKUP: MimiEnumProperty = 15;
/// A `MimiImageFit`.
/// @enum MimiImageFit
///
/// @default MIMI_IMAGE_FIT_CONTAIN
pub const MIMI_ENUM_PROPERTY_IMAGE_FIT: MimiEnumProperty = 16;
/// A `MimiPlacement`: windows only.
/// @enum MimiPlacement
///
/// @default MIMI_PLACEMENT_SYSTEM
pub const MIMI_ENUM_PROPERTY_PLACEMENT: MimiEnumProperty = 17;
/// A GPU surface's cursor: `MimiCursor`. An image of the app's is
/// `mimiSetCursorImage`'s.
/// @enum MimiCursor
///
/// @default MIMI_CURSOR_DEFAULT
pub const MIMI_ENUM_PROPERTY_CURSOR: MimiEnumProperty = 18;

/// A text's style, from the platform's type scale.
pub type MimiTextStyle = i32;
pub const MIMI_TEXT_STYLE_BODY: MimiTextStyle = 0;
pub const MIMI_TEXT_STYLE_LARGE_TITLE: MimiTextStyle = 1;
pub const MIMI_TEXT_STYLE_TITLE: MimiTextStyle = 2;
pub const MIMI_TEXT_STYLE_HEADLINE: MimiTextStyle = 3;
pub const MIMI_TEXT_STYLE_CALLOUT: MimiTextStyle = 4;
pub const MIMI_TEXT_STYLE_CAPTION: MimiTextStyle = 5;
pub const MIMI_TEXT_STYLE_MONOSPACE: MimiTextStyle = 6;

pub type MimiFontWeight = i32;
pub const MIMI_FONT_WEIGHT_REGULAR: MimiFontWeight = 0;
pub const MIMI_FONT_WEIGHT_MEDIUM: MimiFontWeight = 1;
pub const MIMI_FONT_WEIGHT_SEMIBOLD: MimiFontWeight = 2;
pub const MIMI_FONT_WEIGHT_BOLD: MimiFontWeight = 3;

/// Where a text's lines go, by its direction.
pub type MimiTextAlign = i32;
pub const MIMI_TEXT_ALIGN_START: MimiTextAlign = 0;
pub const MIMI_TEXT_ALIGN_CENTER: MimiTextAlign = 1;
pub const MIMI_TEXT_ALIGN_END: MimiTextAlign = 2;

/// Which way text runs, and so where `start` and `end` are.
pub type MimiTextDirection = i32;
/// Its container's, and at the top, the app's language's.
pub const MIMI_TEXT_DIRECTION_INHERIT: MimiTextDirection = 0;
pub const MIMI_TEXT_DIRECTION_LTR: MimiTextDirection = 1;
pub const MIMI_TEXT_DIRECTION_RTL: MimiTextDirection = 2;

/// Where a text too long for its room is cut, with the platform's ellipsis.
pub type MimiTruncation = i32;
pub const MIMI_TRUNCATION_END: MimiTruncation = 0;
pub const MIMI_TRUNCATION_START: MimiTruncation = 1;
pub const MIMI_TRUNCATION_MIDDLE: MimiTruncation = 2;

/// What a button does in its window.
pub type MimiButtonRole = i32;
pub const MIMI_BUTTON_ROLE_NORMAL: MimiButtonRole = 0;
/// Return presses it.
pub const MIMI_BUTTON_ROLE_DEFAULT: MimiButtonRole = 1;
/// Escape presses it.
pub const MIMI_BUTTON_ROLE_CANCEL: MimiButtonRole = 2;
/// It deletes or discards: the platform marks it so.
pub const MIMI_BUTTON_ROLE_DESTRUCTIVE: MimiButtonRole = 3;

pub type MimiButtonStyle = i32;
pub const MIMI_BUTTON_STYLE_AUTOMATIC: MimiButtonStyle = 0;
pub const MIMI_BUTTON_STYLE_BORDERED: MimiButtonStyle = 1;
pub const MIMI_BUTTON_STYLE_BORDERLESS: MimiButtonStyle = 2;
pub const MIMI_BUTTON_STYLE_PROMINENT: MimiButtonStyle = 3;

/// What a text field is for, so the platform offers the right keyboard and
/// autofill.
pub type MimiInputPurpose = i32;
pub const MIMI_INPUT_PURPOSE_TEXT: MimiInputPurpose = 0;
pub const MIMI_INPUT_PURPOSE_EMAIL: MimiInputPurpose = 1;
pub const MIMI_INPUT_PURPOSE_URL: MimiInputPurpose = 2;
pub const MIMI_INPUT_PURPOSE_PHONE: MimiInputPurpose = 3;

/// A split's, a slider's or a separator's direction.
pub type MimiOrientation = i32;
pub const MIMI_ORIENTATION_HORIZONTAL: MimiOrientation = 0;
pub const MIMI_ORIENTATION_VERTICAL: MimiOrientation = 1;

pub type MimiTabsStyle = i32;
pub const MIMI_TABS_STYLE_AUTOMATIC: MimiTabsStyle = 0;
pub const MIMI_TABS_STYLE_TAB_BAR: MimiTabsStyle = 1;
pub const MIMI_TABS_STYLE_NAVIGATION: MimiTabsStyle = 2;

pub type MimiDocumentTabsStyle = i32;
pub const MIMI_DOCUMENT_TABS_STYLE_AUTOMATIC: MimiDocumentTabsStyle = 0;
pub const MIMI_DOCUMENT_TABS_STYLE_STRIP: MimiDocumentTabsStyle = 1;
pub const MIMI_DOCUMENT_TABS_STYLE_WINDOW: MimiDocumentTabsStyle = 2;
pub const MIMI_DOCUMENT_TABS_STYLE_TITLE_ROW: MimiDocumentTabsStyle = 3;

/// The line under a window's header.
pub type MimiHeaderEdge = i32;
pub const MIMI_HEADER_EDGE_AUTOMATIC: MimiHeaderEdge = 0;
pub const MIMI_HEADER_EDGE_SOFT: MimiHeaderEdge = 1;
pub const MIMI_HEADER_EDGE_HARD: MimiHeaderEdge = 2;

pub type MimiSelectionMode = i32;
pub const MIMI_SELECTION_MODE_NONE: MimiSelectionMode = 0;
pub const MIMI_SELECTION_MODE_SINGLE: MimiSelectionMode = 1;
pub const MIMI_SELECTION_MODE_MULTIPLE: MimiSelectionMode = 2;

pub type MimiListStyle = i32;
pub const MIMI_LIST_STYLE_AUTOMATIC: MimiListStyle = 0;
pub const MIMI_LIST_STYLE_PLAIN: MimiListStyle = 1;
pub const MIMI_LIST_STYLE_FRAMED: MimiListStyle = 2;

/// Where a file icon's icon comes from.
pub type MimiFileLookup = i32;
/// The file itself, on disk.
pub const MIMI_FILE_LOOKUP_DISK: MimiFileLookup = 0;
/// Its name's extension: for files that aren't there.
pub const MIMI_FILE_LOOKUP_FILE_NAME: MimiFileLookup = 1;
/// A folder's icon.
pub const MIMI_FILE_LOOKUP_FOLDER: MimiFileLookup = 2;

/// How an image fills its box.
pub type MimiImageFit = i32;
/// Whole, its aspect kept.
pub const MIMI_IMAGE_FIT_CONTAIN: MimiImageFit = 0;
pub const MIMI_IMAGE_FIT_STRETCH: MimiImageFit = 1;

/// Where a window first shows.
pub type MimiPlacement = i32;
/// Where the platform puts new windows.
pub const MIMI_PLACEMENT_SYSTEM: MimiPlacement = 0;
pub const MIMI_PLACEMENT_CENTERED: MimiPlacement = 1;

/// The cursor over a GPU surface: the platform's own, by what it means. A
/// platform with none for one shows its arrow.
pub type MimiCursor = i32;
/// The platform's own: the arrow.
pub const MIMI_CURSOR_DEFAULT: MimiCursor = 0;
/// None: the pointer still moves, unseen (a machine that draws its own).
pub const MIMI_CURSOR_HIDDEN: MimiCursor = 1;
/// The I-beam, over text.
pub const MIMI_CURSOR_TEXT: MimiCursor = 2;
/// Busy: nothing can be done.
pub const MIMI_CURSOR_WAIT: MimiCursor = 3;
/// Busy, but it can still be used.
pub const MIMI_CURSOR_PROGRESS: MimiCursor = 4;
/// A link: the pointing hand.
pub const MIMI_CURSOR_POINTER: MimiCursor = 5;
pub const MIMI_CURSOR_CROSSHAIR: MimiCursor = 6;
pub const MIMI_CURSOR_NOT_ALLOWED: MimiCursor = 7;
pub const MIMI_CURSOR_HELP: MimiCursor = 8;
pub const MIMI_CURSOR_MOVE: MimiCursor = 9;
pub const MIMI_CURSOR_RESIZE_NORTH_SOUTH: MimiCursor = 10;
pub const MIMI_CURSOR_RESIZE_EAST_WEST: MimiCursor = 11;
pub const MIMI_CURSOR_RESIZE_NORTH_WEST_SOUTH_EAST: MimiCursor = 12;
pub const MIMI_CURSOR_RESIZE_NORTH_EAST_SOUTH_WEST: MimiCursor = 13;

/// A node's colour that `mimiSetColorProperty` sets.
pub type MimiColorProperty = i32;
/// A text's or an icon's colour; an icon in full colour keeps its own.
///
/// @default platform
pub const MIMI_COLOR_PROPERTY_TEXT: MimiColorProperty = 1;
/// A colour well's colour: fixed, its alpha ignored.
///
/// @default platform
pub const MIMI_COLOR_PROPERTY_COLOR_WELL: MimiColorProperty = 2;

/// One of the platform's own colours, which follow dark mode, high
/// contrast and the accent.
pub type MimiSemanticColor = i32;
/// Not one: the colour's fixed `r`, `g`, `b`, `a`.
pub const MIMI_SEMANTIC_COLOR_NONE: MimiSemanticColor = 0;
pub const MIMI_SEMANTIC_COLOR_LABEL: MimiSemanticColor = 1;
pub const MIMI_SEMANTIC_COLOR_SECONDARY_LABEL: MimiSemanticColor = 2;
pub const MIMI_SEMANTIC_COLOR_PLACEHOLDER: MimiSemanticColor = 3;
pub const MIMI_SEMANTIC_COLOR_ACCENT: MimiSemanticColor = 4;
/// Text and icons on the accent colour.
pub const MIMI_SEMANTIC_COLOR_ON_ACCENT: MimiSemanticColor = 5;
pub const MIMI_SEMANTIC_COLOR_SEPARATOR: MimiSemanticColor = 6;
pub const MIMI_SEMANTIC_COLOR_CONTROL_BACKGROUND: MimiSemanticColor = 7;
pub const MIMI_SEMANTIC_COLOR_WINDOW_BACKGROUND: MimiSemanticColor = 8;
pub const MIMI_SEMANTIC_COLOR_ERROR: MimiSemanticColor = 9;
pub const MIMI_SEMANTIC_COLOR_WARNING: MimiSemanticColor = 10;
pub const MIMI_SEMANTIC_COLOR_SUCCESS: MimiSemanticColor = 11;

/// A colour: one of the platform's (`semantic`), or a fixed one.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MimiColor {
    pub semantic: MimiSemanticColor,
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

/// A node's list of strings that `mimiSetStringsProperty` sets.
pub type MimiStringsProperty = i32;
/// A tab view's or document tabs' titles, in order: one per page for a tab
/// view (those past its pages wait for theirs).
///
/// @default ""
pub const MIMI_STRINGS_PROPERTY_TAB_TITLES: MimiStringsProperty = 1;
/// A drop-down's or radio group's options, in order.
///
/// @default ""
pub const MIMI_STRINGS_PROPERTY_OPTIONS: MimiStringsProperty = 2;
/// A tab view's icons, a name in the platform's own set per tab, in order
/// (an empty one: none), where the platform's tabs show one.
///
/// @default ""
pub const MIMI_STRINGS_PROPERTY_TAB_ICONS: MimiStringsProperty = 3;

/// A node's index that `mimiSetIndexProperty` sets.
pub type MimiIndexProperty = i32;
/// The chosen option, tab, document tab or sidebar item; none (-1) only
/// where the platform can show none (a sidebar can,
/// though GTK chooses its first item as the window shows, which the app
/// hears as the user's choice: `SELECTION_CHANGED`).
///
/// @default -1 MIMI_NODE_KIND_SELECT=0 MIMI_NODE_KIND_TABS=0 MIMI_NODE_KIND_DOCUMENT_TABS=0
pub const MIMI_INDEX_PROPERTY_SELECTED: MimiIndexProperty = 1;

/// A key on the keyboard, for shortcuts.
pub type MimiKey = i32;
/// The key that types `MimiShortcut.character`.
pub const MIMI_KEY_CHARACTER: MimiKey = 0;
pub const MIMI_KEY_ENTER: MimiKey = 1;
pub const MIMI_KEY_ESCAPE: MimiKey = 2;
pub const MIMI_KEY_TAB: MimiKey = 3;
/// The key that deletes backwards: Delete (⌫) on Apple keyboards.
pub const MIMI_KEY_BACKSPACE: MimiKey = 4;
/// The key that deletes forwards.
pub const MIMI_KEY_DELETE: MimiKey = 5;
pub const MIMI_KEY_UP: MimiKey = 6;
pub const MIMI_KEY_DOWN: MimiKey = 7;
pub const MIMI_KEY_LEFT: MimiKey = 8;
pub const MIMI_KEY_RIGHT: MimiKey = 9;
pub const MIMI_KEY_HOME: MimiKey = 10;
pub const MIMI_KEY_END: MimiKey = 11;
pub const MIMI_KEY_PAGE_UP: MimiKey = 12;
pub const MIMI_KEY_PAGE_DOWN: MimiKey = 13;
/// A function key: `MimiShortcut.character` is its number (1 for F1).
pub const MIMI_KEY_FUNCTION: MimiKey = 14;

/// The modifiers a shortcut holds down: a new modifier is a new bit.
pub type MimiShortcutModifierFlags = MimiFlags64;
/// ⌘ on macOS, Ctrl elsewhere.
pub const MIMI_SHORTCUT_MODIFIER_PRIMARY_BIT: MimiShortcutModifierFlags = 0x1;
pub const MIMI_SHORTCUT_MODIFIER_SHIFT_BIT: MimiShortcutModifierFlags = 0x2;
/// ⌥ on macOS, Alt elsewhere.
pub const MIMI_SHORTCUT_MODIFIER_ALT_BIT: MimiShortcutModifierFlags = 0x4;

/// A key and its modifiers. Complete by definition, so it has no `type`:
/// a modifier to come is a bit in `modifiers`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MimiShortcut {
    pub key: MimiKey,
    /// The character, for `MIMI_KEY_CHARACTER` (a Unicode code point); the
    /// number, for `MIMI_KEY_FUNCTION`.
    pub character: u32,
    pub modifiers: MimiShortcutModifierFlags,
}

/// What a node is to assistive technology, for `mimiSetA11yRole`: a
/// container composed of other controls can read out as one control.
pub type MimiA11yRole = i32;
/// The widget's own.
pub const MIMI_A11Y_ROLE_DEFAULT: MimiA11yRole = 0;
/// Nothing: read out as part of what's around it.
pub const MIMI_A11Y_ROLE_NONE: MimiA11yRole = 1;
pub const MIMI_A11Y_ROLE_WINDOW: MimiA11yRole = 2;
pub const MIMI_A11Y_ROLE_GROUP: MimiA11yRole = 3;
pub const MIMI_A11Y_ROLE_STATIC_TEXT: MimiA11yRole = 4;
pub const MIMI_A11Y_ROLE_HEADING: MimiA11yRole = 5;
pub const MIMI_A11Y_ROLE_BUTTON: MimiA11yRole = 6;
pub const MIMI_A11Y_ROLE_TOGGLE_BUTTON: MimiA11yRole = 7;
pub const MIMI_A11Y_ROLE_MENU_BUTTON: MimiA11yRole = 8;
pub const MIMI_A11Y_ROLE_TEXT_FIELD: MimiA11yRole = 9;
pub const MIMI_A11Y_ROLE_SEARCH_FIELD: MimiA11yRole = 10;
pub const MIMI_A11Y_ROLE_TEXT_AREA: MimiA11yRole = 11;
pub const MIMI_A11Y_ROLE_CHECKBOX: MimiA11yRole = 12;
pub const MIMI_A11Y_ROLE_SWITCH: MimiA11yRole = 13;
pub const MIMI_A11Y_ROLE_RADIO_GROUP: MimiA11yRole = 14;
pub const MIMI_A11Y_ROLE_RADIO_BUTTON: MimiA11yRole = 15;
pub const MIMI_A11Y_ROLE_COMBO_BOX: MimiA11yRole = 16;
pub const MIMI_A11Y_ROLE_PROGRESS_BAR: MimiA11yRole = 17;
pub const MIMI_A11Y_ROLE_IMAGE: MimiA11yRole = 18;
pub const MIMI_A11Y_ROLE_SEPARATOR: MimiA11yRole = 19;
pub const MIMI_A11Y_ROLE_SLIDER: MimiA11yRole = 20;
pub const MIMI_A11Y_ROLE_SPIN_BUTTON: MimiA11yRole = 21;
pub const MIMI_A11Y_ROLE_COLOR_WELL: MimiA11yRole = 22;
pub const MIMI_A11Y_ROLE_LIST: MimiA11yRole = 23;
pub const MIMI_A11Y_ROLE_LIST_ITEM: MimiA11yRole = 24;
pub const MIMI_A11Y_ROLE_TABLE: MimiA11yRole = 25;
pub const MIMI_A11Y_ROLE_COLUMN_HEADER: MimiA11yRole = 26;
pub const MIMI_A11Y_ROLE_ROW: MimiA11yRole = 27;
pub const MIMI_A11Y_ROLE_CELL: MimiA11yRole = 28;
pub const MIMI_A11Y_ROLE_TREE: MimiA11yRole = 29;
pub const MIMI_A11Y_ROLE_TREE_ITEM: MimiA11yRole = 30;
pub const MIMI_A11Y_ROLE_SCROLL_AREA: MimiA11yRole = 31;
pub const MIMI_A11Y_ROLE_TAB_GROUP: MimiA11yRole = 32;
pub const MIMI_A11Y_ROLE_TAB: MimiA11yRole = 33;
pub const MIMI_A11Y_ROLE_TAB_LIST: MimiA11yRole = 34;

pub(crate) fn unknown(what: &str, value: i32, enum_name: &str) -> Error {
    Error::of(what, "enum", format!("{what} is {value}, which isn't a {enum_name}"))
}

/// The prop a text property sets, from the bytes the app passed (`what`):
/// `None` for those that aren't props (accessibility, the test id), which
/// any node takes. A path's are the platform's, the others' UTF-8.
pub(crate) fn text_prop(property: MimiTextProperty, bytes: &[u8], what: &str) -> Result<Option<Prop>> {
    match property {
        MIMI_TEXT_PROPERTY_FILE => return Ok(Some(Prop::File(paths::from_bytes(bytes, what)?))),
        MIMI_TEXT_PROPERTY_IMAGE_FILE if bytes.is_empty() => {
            return Err(Error::of(what, "empty", "an image's file is empty: give a path"));
        }
        MIMI_TEXT_PROPERTY_IMAGE_FILE => {
            return Ok(Some(Prop::Image(ImageSource::File(paths::from_bytes(bytes, what)?))));
        }
        _ => {}
    }
    let value = utf8(bytes, what)?;
    Ok(Some(match property {
        MIMI_TEXT_PROPERTY_TEXT => Prop::Text(value),
        MIMI_TEXT_PROPERTY_LABEL => Prop::Label(value),
        MIMI_TEXT_PROPERTY_TITLE => Prop::Title(value),
        MIMI_TEXT_PROPERTY_VALUE => Prop::Value(value),
        MIMI_TEXT_PROPERTY_PLACEHOLDER => Prop::Placeholder(value),
        MIMI_TEXT_PROPERTY_TOOLTIP => Prop::Tooltip(value),
        MIMI_TEXT_PROPERTY_ICON => Prop::Icon(value),
        MIMI_TEXT_PROPERTY_ERROR => Prop::Error((!value.is_empty()).then_some(value)),
        MIMI_TEXT_PROPERTY_TEST_ID => return Ok(None),
        MIMI_TEXT_PROPERTY_A11Y_LABEL => return Ok(None),
        MIMI_TEXT_PROPERTY_A11Y_DESCRIPTION => return Ok(None),
        MIMI_TEXT_PROPERTY_A11Y_VALUE => return Ok(None),
        other => return Err(unknown("property", other, "MimiTextProperty")),
    }))
}

/// Sets one of a node's texts.
///
/// # Safety
/// `value` is null or a NUL-terminated string.
///
/// @errors node
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiSetTextProperty(
    node: MimiNode,
    property: MimiTextProperty,
    value: *const c_char,
) -> MimiResult {
    api("mimiSetTextProperty", &[("node", node.0)], || {
        kinds::node("mimiSetTextProperty", "node", node)?;
        let (ui, id) = crate::node(node)?;
        let bytes = unsafe { bytes(value) };
        let Some(prop) = text_prop(property, bytes, "value")? else {
            let value = utf8(bytes, "value")?;
            match property {
                MIMI_TEXT_PROPERTY_TEST_ID => {
                    ui.set_test_id(id, value);
                    return Ok(());
                }
                MIMI_TEXT_PROPERTY_A11Y_LABEL => {
                    ui.update_a11y(id, |a11y| a11y.label = (!value.is_empty()).then_some(value));
                    return Ok(());
                }
                MIMI_TEXT_PROPERTY_A11Y_DESCRIPTION => {
                    ui.update_a11y(id, |a11y| a11y.description = (!value.is_empty()).then_some(value));
                    return Ok(());
                }
                MIMI_TEXT_PROPERTY_A11Y_VALUE => {
                    ui.update_a11y(id, |a11y| a11y.value = (!value.is_empty()).then_some(value));
                    return Ok(());
                }
                _ => unreachable!("text_prop knows its properties"),
            }
        };
        crate::set_prop(&ui, id, prop)?;
        Ok(())
    })
}

/// The prop a bool property sets: `None` for those that aren't props
/// (accessibility, size reports, menus built as they open).
pub(crate) fn bool_prop(property: MimiBoolProperty, value: bool) -> Result<Option<Prop>> {
    Ok(Some(match property {
        MIMI_BOOL_PROPERTY_ENABLED => Prop::Enabled(value),
        MIMI_BOOL_PROPERTY_CHECKED => Prop::Checked(value),
        MIMI_BOOL_PROPERTY_TABS_CLOSABLE => Prop::TabsClosable(value),
        MIMI_BOOL_PROPERTY_TABS_REORDERABLE => Prop::TabsReorderable(value),
        MIMI_BOOL_PROPERTY_NEW_TAB_BUTTON => Prop::NewTabButton(value),
        MIMI_BOOL_PROPERTY_ICON_ONLY => Prop::IconOnly(value),
        MIMI_BOOL_PROPERTY_HEADER => Prop::Header(value),
        MIMI_BOOL_PROPERTY_CLICKABLE => Prop::Click(value),
        MIMI_BOOL_PROPERTY_SIDEBAR_PANE => Prop::SidebarPane(value),
        MIMI_BOOL_PROPERTY_SELECTABLE => Prop::Selectable(value),
        MIMI_BOOL_PROPERTY_POPOVER_SHOWN => Prop::PopoverShown(value),
        MIMI_BOOL_PROPERTY_SEARCH_ON_RETURN => Prop::SearchOnReturn(value),
        MIMI_BOOL_PROPERTY_CLICK_THROUGH => Prop::ClickThrough(value),
        MIMI_BOOL_PROPERTY_READ_ONLY => Prop::ReadOnly(value),
        MIMI_BOOL_PROPERTY_LINE_WRAP => Prop::LineWrap(value),
        MIMI_BOOL_PROPERTY_FOLLOWS_END => Prop::FollowsEnd(value),
        MIMI_BOOL_PROPERTY_REPORTS_HOVER => Prop::Hover(value),
        MIMI_BOOL_PROPERTY_SIDEBAR_SHOWN => Prop::SidebarShown(value),
        MIMI_BOOL_PROPERTY_MIXED => Prop::Mixed(value),
        MIMI_BOOL_PROPERTY_WRAP_AROUND => Prop::WrapAround(value),
        MIMI_BOOL_PROPERTY_ITALIC => Prop::Italic(value),
        MIMI_BOOL_PROPERTY_RUNNING => Prop::Running(value),
        MIMI_BOOL_PROPERTY_SCROLL_BARS => Prop::ScrollBars(value),
        MIMI_BOOL_PROPERTY_DOUBLE_CLICKABLE => Prop::DoubleClick(value),
        MIMI_BOOL_PROPERTY_THUMBNAIL => Prop::Thumbnail(value),
        MIMI_BOOL_PROPERTY_TAKES_INPUT => Prop::TakesInput(value),
        MIMI_BOOL_PROPERTY_POINTER_LOCK => Prop::PointerLock(value),
        MIMI_BOOL_PROPERTY_KEYBOARD_GRAB => Prop::KeyboardGrab(value),
        MIMI_BOOL_PROPERTY_TEXT_INPUT => Prop::TextInput(value),
        MIMI_BOOL_PROPERTY_INPUT_METHOD => Prop::InputMethod(value),
        MIMI_BOOL_PROPERTY_TRANSPARENT => Prop::Transparent(value),
        MIMI_BOOL_PROPERTY_FULL_SCREEN => Prop::FullScreen(value),
        MIMI_BOOL_PROPERTY_MAXIMIZED => Prop::Maximized(value),
        MIMI_BOOL_PROPERTY_RESIZABLE => Prop::Resizable(value),
        MIMI_BOOL_PROPERTY_A11Y_HIDDEN => return Ok(None),
        MIMI_BOOL_PROPERTY_REPORTS_SIZE => return Ok(None),
        MIMI_BOOL_PROPERTY_BUILDS_CONTEXT_MENU => return Ok(None),
        MIMI_BOOL_PROPERTY_BUILDS_BUTTON_MENU => return Ok(None),
        other => return Err(unknown("property", other, "MimiBoolProperty")),
    }))
}

/// Sets one of a node's flags.
///
/// @errors node
#[unsafe(no_mangle)]
pub extern "C" fn mimiSetBoolProperty(node: MimiNode, property: MimiBoolProperty, value: MimiBool32) -> MimiResult {
    api("mimiSetBoolProperty", &[("node", node.0)], || {
        kinds::node("mimiSetBoolProperty", "node", node)?;
        let (ui, id) = crate::node(node)?;
        let value = boolean(value);
        let Some(prop) = bool_prop(property, value)? else {
            match property {
                MIMI_BOOL_PROPERTY_A11Y_HIDDEN => {
                    ui.update_a11y(id, |a11y| a11y.hidden = value);
                    return Ok(());
                }
                MIMI_BOOL_PROPERTY_REPORTS_SIZE => {
                    menus::reports_size(&ui, id, value);
                    return Ok(());
                }
                MIMI_BOOL_PROPERTY_BUILDS_CONTEXT_MENU => {
                    return menus::builds(&ui, id, MIMI_MENU_TARGET_CONTEXT_MENU, value);
                }
                MIMI_BOOL_PROPERTY_BUILDS_BUTTON_MENU => {
                    return menus::builds(&ui, id, MIMI_MENU_TARGET_BUTTON_MENU, value);
                }
                _ => unreachable!("bool_prop knows its properties"),
            }
        };
        crate::set_prop(&ui, id, prop)?;
        Ok(())
    })
}

/// The prop a number property sets.
pub(crate) fn number_prop(property: MimiNumberProperty, value: f64) -> Result<Prop> {
    Ok(match property {
        // Not known yet: NaN or negative, an indeterminate bar.
        MIMI_NUMBER_PROPERTY_PROGRESS => Prop::Progress((value >= 0.0).then(|| value.min(1.0))),
        _ if !value.is_finite() => {
            return Err(Error::of("value", "finite", format!("value is {value}: this property takes a finite number")));
        }
        MIMI_NUMBER_PROPERTY_VALUE => Prop::Number(value),
        // Checked as the f32 it becomes: past f32's range, it's infinite.
        MIMI_NUMBER_PROPERTY_ICON_SIZE if value > 0.0 && (value as f32).is_finite() => Prop::IconSize(value as f32),
        MIMI_NUMBER_PROPERTY_MAX_LINES if value >= 0.0 => Prop::MaxLines((value >= 1.0).then_some(value as u32)),
        MIMI_NUMBER_PROPERTY_LINES if value >= 1.0 => Prop::Lines(value as u32),
        MIMI_NUMBER_PROPERTY_ICON_SIZE | MIMI_NUMBER_PROPERTY_MAX_LINES | MIMI_NUMBER_PROPERTY_LINES => {
            return Err(Error::of("value", "range", format!("value is {value}, out of the property's range")));
        }
        other => return Err(unknown("property", other, "MimiNumberProperty")),
    })
}

/// Sets one of a node's numbers.
///
/// @errors node
#[unsafe(no_mangle)]
pub extern "C" fn mimiSetNumberProperty(node: MimiNode, property: MimiNumberProperty, value: f64) -> MimiResult {
    api("mimiSetNumberProperty", &[("node", node.0)], || {
        kinds::node("mimiSetNumberProperty", "node", node)?;
        let (ui, id) = crate::node(node)?;
        let prop = number_prop(property, value)?;
        crate::set_prop(&ui, id, prop)?;
        Ok(())
    })
}

/// A slider's or number field's range, and its step (0: the platform's).
/// Set it before its value: the platform clamps the value it shows into
/// the new range, and sends no `NUMBER_CHANGED` for it, as for any change
/// the app makes. An app (or a binding) keeping the value clamps its own
/// copy too, or sets the value again after.
///
/// @errors node
/// @param min default=0
/// @param max default=100
/// @param step default=0
#[unsafe(no_mangle)]
pub extern "C" fn mimiSetNumberRange(node: MimiNode, min: f64, max: f64, step: f64) -> MimiResult {
    api("mimiSetNumberRange", &[("node", node.0)], || {
        kinds::node("mimiSetNumberRange", "node", node)?;
        let (ui, id) = crate::node(node)?;
        finite("the range", &[min, max, step])?;
        if min > max {
            return Err(Error::invalid("range-empty", format!("the range {min} to {max} is empty")));
        }
        if step < 0.0 {
            return Err(Error::of("step", "range", format!("step is {step}")));
        }
        // Both or neither.
        check_prop(&ui, id, &Prop::Step(None))?;
        crate::set_prop(&ui, id, Prop::Range { min, max })?;
        crate::set_prop(&ui, id, Prop::Step((step > 0.0).then_some(step)))?;
        Ok(())
    })
}

/// What an enum property sets: a prop, or a node's style.
pub(crate) enum EnumTarget {
    Prop(Prop),
    Align(TextAlign),
    Direction(TextDirection),
}

/// What an enum property sets, for `value` of the enum it names.
pub(crate) fn enum_target(property: MimiEnumProperty, value: i32) -> Result<EnumTarget> {
    macro_rules! pick {
        ($name:literal; $($value:ident => $out:expr),* $(,)?) => {
            match value {
                $($value => $out,)*
                other => return Err(unknown("value", other, $name)),
            }
        };
    }
    Ok(EnumTarget::Prop(match property {
        MIMI_ENUM_PROPERTY_TEXT_STYLE => Prop::TextStyle(pick!("MimiTextStyle";
            MIMI_TEXT_STYLE_BODY => TextStyle::Body,
            MIMI_TEXT_STYLE_LARGE_TITLE => TextStyle::LargeTitle,
            MIMI_TEXT_STYLE_TITLE => TextStyle::Title,
            MIMI_TEXT_STYLE_HEADLINE => TextStyle::Headline,
            MIMI_TEXT_STYLE_CALLOUT => TextStyle::Callout,
            MIMI_TEXT_STYLE_CAPTION => TextStyle::Caption,
            MIMI_TEXT_STYLE_MONOSPACE => TextStyle::Monospace,
        )),
        MIMI_ENUM_PROPERTY_FONT_WEIGHT => Prop::FontWeight(pick!("MimiFontWeight";
            MIMI_FONT_WEIGHT_REGULAR => mitsuami::core::FontWeight::Regular,
            MIMI_FONT_WEIGHT_MEDIUM => mitsuami::core::FontWeight::Medium,
            MIMI_FONT_WEIGHT_SEMIBOLD => mitsuami::core::FontWeight::Semibold,
            MIMI_FONT_WEIGHT_BOLD => mitsuami::core::FontWeight::Bold,
        )),
        // Style, which the core resolves against the direction.
        MIMI_ENUM_PROPERTY_TEXT_ALIGN => {
            let align = pick!("MimiTextAlign";
                MIMI_TEXT_ALIGN_START => TextAlign::Start,
                MIMI_TEXT_ALIGN_CENTER => TextAlign::Center,
                MIMI_TEXT_ALIGN_END => TextAlign::End,
            );
            return Ok(EnumTarget::Align(align));
        }
        MIMI_ENUM_PROPERTY_TEXT_DIRECTION => {
            let direction = pick!("MimiTextDirection";
                MIMI_TEXT_DIRECTION_INHERIT => TextDirection::Inherit,
                MIMI_TEXT_DIRECTION_LTR => TextDirection::Ltr,
                MIMI_TEXT_DIRECTION_RTL => TextDirection::Rtl,
            );
            return Ok(EnumTarget::Direction(direction));
        }
        MIMI_ENUM_PROPERTY_TRUNCATION => Prop::Truncation(pick!("MimiTruncation";
            MIMI_TRUNCATION_END => Truncation::End,
            MIMI_TRUNCATION_START => Truncation::Start,
            MIMI_TRUNCATION_MIDDLE => Truncation::Middle,
        )),
        MIMI_ENUM_PROPERTY_BUTTON_ROLE => Prop::ButtonRole(pick!("MimiButtonRole";
            MIMI_BUTTON_ROLE_NORMAL => ButtonRole::Normal,
            MIMI_BUTTON_ROLE_DEFAULT => ButtonRole::Default,
            MIMI_BUTTON_ROLE_CANCEL => ButtonRole::Cancel,
            MIMI_BUTTON_ROLE_DESTRUCTIVE => ButtonRole::Destructive,
        )),
        MIMI_ENUM_PROPERTY_BUTTON_STYLE => Prop::ButtonStyle(pick!("MimiButtonStyle";
            MIMI_BUTTON_STYLE_AUTOMATIC => ButtonStyle::Automatic,
            MIMI_BUTTON_STYLE_BORDERED => ButtonStyle::Bordered,
            MIMI_BUTTON_STYLE_BORDERLESS => ButtonStyle::Borderless,
            MIMI_BUTTON_STYLE_PROMINENT => ButtonStyle::Prominent,
        )),
        MIMI_ENUM_PROPERTY_INPUT_PURPOSE => Prop::InputPurpose(pick!("MimiInputPurpose";
            MIMI_INPUT_PURPOSE_TEXT => InputPurpose::Text,
            MIMI_INPUT_PURPOSE_EMAIL => InputPurpose::Email,
            MIMI_INPUT_PURPOSE_URL => InputPurpose::Url,
            MIMI_INPUT_PURPOSE_PHONE => InputPurpose::Phone,
        )),
        MIMI_ENUM_PROPERTY_ORIENTATION => Prop::Orientation(pick!("MimiOrientation";
            MIMI_ORIENTATION_HORIZONTAL => mitsuami::core::Orientation::Horizontal,
            MIMI_ORIENTATION_VERTICAL => mitsuami::core::Orientation::Vertical,
        )),
        MIMI_ENUM_PROPERTY_TABS_STYLE => Prop::TabsStyle(pick!("MimiTabsStyle";
            MIMI_TABS_STYLE_AUTOMATIC => mitsuami::core::TabsStyle::Automatic,
            MIMI_TABS_STYLE_TAB_BAR => mitsuami::core::TabsStyle::TabBar,
            MIMI_TABS_STYLE_NAVIGATION => mitsuami::core::TabsStyle::Navigation,
        )),
        MIMI_ENUM_PROPERTY_DOCUMENT_TABS_STYLE => Prop::DocumentTabsStyle(pick!("MimiDocumentTabsStyle";
            MIMI_DOCUMENT_TABS_STYLE_AUTOMATIC => DocumentTabsStyle::Automatic,
            MIMI_DOCUMENT_TABS_STYLE_STRIP => DocumentTabsStyle::Strip,
            MIMI_DOCUMENT_TABS_STYLE_WINDOW => DocumentTabsStyle::Window,
            MIMI_DOCUMENT_TABS_STYLE_TITLE_ROW => DocumentTabsStyle::TitleRow,
        )),
        MIMI_ENUM_PROPERTY_HEADER_EDGE => Prop::HeaderEdge(pick!("MimiHeaderEdge";
            MIMI_HEADER_EDGE_AUTOMATIC => HeaderEdge::Automatic,
            MIMI_HEADER_EDGE_SOFT => HeaderEdge::Soft,
            MIMI_HEADER_EDGE_HARD => HeaderEdge::Hard,
        )),
        MIMI_ENUM_PROPERTY_SELECTION_MODE => Prop::SelectionMode(pick!("MimiSelectionMode";
            MIMI_SELECTION_MODE_NONE => SelectionMode::None,
            MIMI_SELECTION_MODE_SINGLE => SelectionMode::Single,
            MIMI_SELECTION_MODE_MULTIPLE => SelectionMode::Multiple,
        )),
        MIMI_ENUM_PROPERTY_LIST_STYLE => Prop::ListStyle(pick!("MimiListStyle";
            MIMI_LIST_STYLE_AUTOMATIC => ListStyle::Automatic,
            MIMI_LIST_STYLE_PLAIN => ListStyle::Plain,
            MIMI_LIST_STYLE_FRAMED => ListStyle::Framed,
        )),
        MIMI_ENUM_PROPERTY_FILE_LOOKUP => Prop::FileLookup(pick!("MimiFileLookup";
            MIMI_FILE_LOOKUP_DISK => FileLookup::Disk,
            MIMI_FILE_LOOKUP_FILE_NAME => FileLookup::FileName,
            MIMI_FILE_LOOKUP_FOLDER => FileLookup::Folder,
        )),
        MIMI_ENUM_PROPERTY_IMAGE_FIT => Prop::ImageFit(pick!("MimiImageFit";
            MIMI_IMAGE_FIT_CONTAIN => ImageFit::Contain,
            MIMI_IMAGE_FIT_STRETCH => ImageFit::Stretch,
        )),
        MIMI_ENUM_PROPERTY_CURSOR => {
            use mitsuami::core::{Cursor, SystemCursor as S};
            Prop::Cursor(pick!("MimiCursor";
                MIMI_CURSOR_DEFAULT => Cursor::Default,
                MIMI_CURSOR_HIDDEN => Cursor::Hidden,
                MIMI_CURSOR_TEXT => Cursor::System(S::Text),
                MIMI_CURSOR_WAIT => Cursor::System(S::Wait),
                MIMI_CURSOR_PROGRESS => Cursor::System(S::Progress),
                MIMI_CURSOR_POINTER => Cursor::System(S::Pointer),
                MIMI_CURSOR_CROSSHAIR => Cursor::System(S::Crosshair),
                MIMI_CURSOR_NOT_ALLOWED => Cursor::System(S::NotAllowed),
                MIMI_CURSOR_HELP => Cursor::System(S::Help),
                MIMI_CURSOR_MOVE => Cursor::System(S::Move),
                MIMI_CURSOR_RESIZE_NORTH_SOUTH => Cursor::System(S::ResizeNorthSouth),
                MIMI_CURSOR_RESIZE_EAST_WEST => Cursor::System(S::ResizeEastWest),
                MIMI_CURSOR_RESIZE_NORTH_WEST_SOUTH_EAST => Cursor::System(S::ResizeNorthWestSouthEast),
                MIMI_CURSOR_RESIZE_NORTH_EAST_SOUTH_WEST => Cursor::System(S::ResizeNorthEastSouthWest),
            ))
        }
        MIMI_ENUM_PROPERTY_PLACEMENT => Prop::Placement(pick!("MimiPlacement";
            MIMI_PLACEMENT_SYSTEM => mitsuami::core::Placement::System,
            MIMI_PLACEMENT_CENTERED => mitsuami::core::Placement::Centred,
        )),
        other => return Err(unknown("property", other, "MimiEnumProperty")),
    }))
}

/// Sets one of a node's choices: `value` is of the enum `property` names.
///
/// @errors node
#[unsafe(no_mangle)]
pub extern "C" fn mimiSetEnumProperty(node: MimiNode, property: MimiEnumProperty, value: i32) -> MimiResult {
    api("mimiSetEnumProperty", &[("node", node.0)], || {
        kinds::node("mimiSetEnumProperty", "node", node)?;
        let (ui, id) = crate::node(node)?;
        let prop = match enum_target(property, value)? {
            EnumTarget::Prop(prop) => prop,
            // Style, which the core resolves against the direction.
            EnumTarget::Align(align) => {
                ui.update_style(id, |s| s.text_align = Some(align));
                return Ok(());
            }
            EnumTarget::Direction(direction) => {
                ui.update_style(id, |s| s.direction = direction);
                return Ok(());
            }
        };
        crate::set_prop(&ui, id, prop)?;
        Ok(())
    })
}

pub(crate) fn color(c: MimiColor, what: &str) -> Result<Color> {
    Ok(match c.semantic {
        MIMI_SEMANTIC_COLOR_NONE => Color::Rgba(c.r, c.g, c.b, c.a),
        MIMI_SEMANTIC_COLOR_LABEL => Color::Label,
        MIMI_SEMANTIC_COLOR_SECONDARY_LABEL => Color::SecondaryLabel,
        MIMI_SEMANTIC_COLOR_PLACEHOLDER => Color::Placeholder,
        MIMI_SEMANTIC_COLOR_ACCENT => Color::Accent,
        MIMI_SEMANTIC_COLOR_ON_ACCENT => Color::OnAccent,
        MIMI_SEMANTIC_COLOR_SEPARATOR => Color::Separator,
        MIMI_SEMANTIC_COLOR_CONTROL_BACKGROUND => Color::ControlBackground,
        MIMI_SEMANTIC_COLOR_WINDOW_BACKGROUND => Color::WindowBackground,
        MIMI_SEMANTIC_COLOR_ERROR => Color::Error,
        MIMI_SEMANTIC_COLOR_WARNING => Color::Warning,
        MIMI_SEMANTIC_COLOR_SUCCESS => Color::Success,
        other => return Err(unknown(&format!("{what}.semantic"), other, "MimiSemanticColor")),
    })
}

/// The prop a colour property sets.
pub(crate) fn color_prop(property: MimiColorProperty, value: Color) -> Result<Prop> {
    Ok(match property {
        MIMI_COLOR_PROPERTY_TEXT => Prop::TextColor(value),
        MIMI_COLOR_PROPERTY_COLOR_WELL => match value {
            Color::Rgba(r, g, b, _) => Prop::ColorValue(Color::Rgba(r, g, b, 255)),
            _ => {
                return Err(Error::of(
                    "value.semantic",
                    "color-well",
                    "a colour well's colour is fixed: MIMI_SEMANTIC_COLOR_NONE",
                ));
            }
        },
        other => return Err(unknown("property", other, "MimiColorProperty")),
    })
}

/// Sets one of a node's colours.
///
/// @errors node
#[unsafe(no_mangle)]
pub extern "C" fn mimiSetColorProperty(node: MimiNode, property: MimiColorProperty, value: MimiColor) -> MimiResult {
    api("mimiSetColorProperty", &[("node", node.0)], || {
        kinds::node("mimiSetColorProperty", "node", node)?;
        let (ui, id) = crate::node(node)?;
        let value = color(value, "value")?;
        let prop = color_prop(property, value)?;
        crate::set_prop(&ui, id, prop)?;
        Ok(())
    })
}

/// # Safety
/// `values` points to `count` strings.
unsafe fn strings(values: *const *const c_char, count: u32, what: &str) -> Result<Vec<String>> {
    unsafe { array(values, count, what)? }.iter().map(|&s| unsafe { text(s, &format!("one of {what}")) }).collect()
}

/// The prop a strings property sets: `None` for tab titles, which the
/// library keeps (`Prop::TabTitles`' kinds take them).
pub(crate) fn strings_prop(property: MimiStringsProperty, values: Vec<String>) -> Result<Option<Prop>> {
    Ok(Some(match property {
        MIMI_STRINGS_PROPERTY_TAB_TITLES => return Ok(None),
        MIMI_STRINGS_PROPERTY_OPTIONS => Prop::Options(values),
        MIMI_STRINGS_PROPERTY_TAB_ICONS => Prop::TabIcons(values),
        other => return Err(unknown("property", other, "MimiStringsProperty")),
    }))
}

/// Sets one of a node's lists of strings.
///
/// # Safety
/// `values` points to `valueCount` strings.
///
/// @errors node
/// @param values len=valueCount
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiSetStringsProperty(
    node: MimiNode,
    property: MimiStringsProperty,
    valueCount: u32,
    values: *const *const c_char,
) -> MimiResult {
    api("mimiSetStringsProperty", &[("node", node.0)], || {
        kinds::node("mimiSetStringsProperty", "node", node)?;
        let (ui, id) = crate::node(node)?;
        let values = unsafe { strings(values, valueCount, "values")? };
        let Some(prop) = strings_prop(property, values.clone())? else {
            // Tab views keep the app's titles, and show those their pages
            // reach.
            check_prop(&ui, id, &Prop::TabTitles(Vec::new()))?;
            {
                STATE.with(|s| {
                    if let Some(s) = s.borrow_mut().as_mut() {
                        s.tab_titles.insert(id.raw(), values);
                    }
                });
                sync_tabs(&ui, id);
                return Ok(());
            }
        };
        crate::set_prop(&ui, id, prop)?;
        Ok(())
    })
}

/// Sets one of a node's indexes; -1 is none.
///
/// @errors node
#[unsafe(no_mangle)]
pub extern "C" fn mimiSetIndexProperty(node: MimiNode, property: MimiIndexProperty, index: i32) -> MimiResult {
    api("mimiSetIndexProperty", &[("node", node.0)], || {
        kinds::node("mimiSetIndexProperty", "node", node)?;
        let (ui, id) = crate::node(node)?;
        let index = match index {
            -1 => None,
            i if i >= 0 => Some(i as usize),
            other => return Err(Error::of("value", "range", format!("index is {other}: an index or -1"))),
        };
        // A sidebar's selection is one of its items, or none.
        if ui.kind(id) == Some(WidgetKind::Sidebar)
            && let Some(i) = index.filter(|i| *i >= sidebar_items(&ui, id))
        {
            return Err(Error::of(
                "value",
                "past-end",
                format!("index {i} is past the sidebar's {} items", sidebar_items(&ui, id)),
            ));
        }
        match property {
            MIMI_INDEX_PROPERTY_SELECTED => crate::set_prop(&ui, id, Prop::SelectedIndex(index))?,
            other => return Err(unknown("property", other, "MimiIndexProperty")),
        }
        sync_tabs(&ui, id);
        Ok(())
    })
}

/// How many items a sidebar's sections hold.
pub(crate) fn sidebar_items(ui: &Ui, id: NodeId) -> usize {
    ui.props(id)
        .iter()
        .find_map(|p| match p {
            Prop::Sections(sections) => Some(sections.iter().map(|s| s.items.len()).sum()),
            _ => None,
        })
        .unwrap_or(0)
}

/// What a search field suggests for its text: titles, and as many details
/// (NULL, or a NULL or empty one, for none), shown under it as its platform
/// shows a field's suggestions. None: no list. Picking one sends
/// `MIMI_TYPE_EVENT_DATA_SUGGESTION_CHOSEN`.
///
/// # Safety
/// `titles` points to `count` strings, and `details` is null or does too.
///
/// @errors node
/// @param titles len=count
/// @param details optional len=count
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiSetSuggestions(
    node: MimiNode,
    count: u32,
    titles: *const *const c_char,
    details: *const *const c_char,
) -> MimiResult {
    api("mimiSetSuggestions", &[("node", node.0)], || {
        kinds::node("mimiSetSuggestions", "node", node)?;
        let (ui, id) = crate::node(node)?;
        let titles = unsafe { strings(titles, count, "titles")? };
        let details = if details.is_null() {
            vec![String::new(); titles.len()]
        } else {
            unsafe { strings(details, count, "details")? }
        };
        let list = titles
            .into_iter()
            .zip(details)
            .map(|(title, detail)| mitsuami::core::Suggestion { title, detail: (!detail.is_empty()).then_some(detail) })
            .collect();
        crate::set_prop(&ui, id, Prop::Suggestions(list))?;
        Ok(())
    })
}

pub(crate) fn shortcut(s: &MimiShortcut, what: &str) -> Result<Shortcut> {
    let key = match s.key {
        MIMI_KEY_CHARACTER => Key::Char(char::from_u32(s.character).filter(|c| !c.is_control()).ok_or_else(|| {
            Error::of(
                &format!("{what}.character"),
                "character",
                format!("{what}.character is {}, not a character", s.character),
            )
        })?),
        MIMI_KEY_ENTER => Key::Enter,
        MIMI_KEY_ESCAPE => Key::Escape,
        MIMI_KEY_TAB => Key::Tab,
        MIMI_KEY_BACKSPACE => Key::Backspace,
        MIMI_KEY_DELETE => Key::Delete,
        MIMI_KEY_UP => Key::Up,
        MIMI_KEY_DOWN => Key::Down,
        MIMI_KEY_LEFT => Key::Left,
        MIMI_KEY_RIGHT => Key::Right,
        MIMI_KEY_HOME => Key::Home,
        MIMI_KEY_END => Key::End,
        MIMI_KEY_PAGE_UP => Key::PageUp,
        MIMI_KEY_PAGE_DOWN => Key::PageDown,
        MIMI_KEY_FUNCTION => {
            Key::F(u8::try_from(s.character).ok().filter(|n| (1..=24).contains(n)).ok_or_else(|| {
                Error::of(
                    &format!("{what}.character"),
                    "function-key",
                    format!("{what}.character is {}: F1 to F24", s.character),
                )
            })?)
        }
        other => return Err(unknown(&format!("{what}.key"), other, "MimiKey")),
    };
    let known = MIMI_SHORTCUT_MODIFIER_PRIMARY_BIT | MIMI_SHORTCUT_MODIFIER_SHIFT_BIT | MIMI_SHORTCUT_MODIFIER_ALT_BIT;
    if s.modifiers & !known != 0 {
        return Err(Error::of(
            &format!("{what}.modifiers"),
            "bits",
            format!("{what}.modifiers has unknown bits {:#x}", s.modifiers & !known),
        ));
    }
    let mut shortcut =
        if s.modifiers & MIMI_SHORTCUT_MODIFIER_PRIMARY_BIT != 0 { Shortcut::primary(key) } else { Shortcut::new(key) };
    if s.modifiers & MIMI_SHORTCUT_MODIFIER_SHIFT_BIT != 0 {
        shortcut = shortcut.shift();
    }
    if s.modifiers & MIMI_SHORTCUT_MODIFIER_ALT_BIT != 0 {
        shortcut = shortcut.alt();
    }
    Ok(shortcut)
}

/// The keys a container takes while it, or a control in it, has keyboard
/// focus and the focused control doesn't use them: each sends
/// `MIMI_TYPE_EVENT_DATA_KEY_PRESSED` with its index here. On a text field
/// or search field, the keys it takes before its own editing (the arrows,
/// Return, Escape). None: it takes none.
///
/// # Safety
/// `keys` points to `keyCount` shortcuts.
///
/// @errors node
/// @param keys len=keyCount
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiSetKeys(node: MimiNode, keyCount: u32, keys: *const MimiShortcut) -> MimiResult {
    api("mimiSetKeys", &[("node", node.0)], || {
        kinds::node("mimiSetKeys", "node", node)?;
        let (ui, id) = crate::node(node)?;
        let keys = unsafe { array(keys, keyCount, "keys")? }
            .iter()
            .enumerate()
            .map(|(i, k)| shortcut(k, &format!("keys[{i}]")))
            .collect::<Result<Vec<_>>>()?;
        crate::set_prop(&ui, id, Prop::Keys(keys))?;
        Ok(())
    })
}

/// Makes the node read out as `role` to assistive technology, in place of
/// what its widget is; `MIMI_A11Y_ROLE_DEFAULT` goes back to the widget's.
///
/// @errors node
#[unsafe(no_mangle)]
pub extern "C" fn mimiSetA11yRole(node: MimiNode, role: MimiA11yRole) -> MimiResult {
    api("mimiSetA11yRole", &[("node", node.0)], || {
        kinds::node("mimiSetA11yRole", "node", node)?;
        let (ui, id) = crate::node(node)?;
        let role = match role {
            MIMI_A11Y_ROLE_DEFAULT => None,
            r => Some(a11y_role(r).ok_or_else(|| unknown("role", r, "MimiA11yRole"))?),
        };
        ui.update_a11y(id, |a11y| a11y.role = role);
        Ok(())
    })
}

/// `MimiA11yRole`'s roles from `MIMI_A11Y_ROLE_NONE` on, in its order.
const ROLES: [Role; 34] = [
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
];

/// The role a `MimiA11yRole` names; `None` for `MIMI_A11Y_ROLE_DEFAULT` and
/// values that aren't one.
pub(crate) fn a11y_role(role: MimiA11yRole) -> Option<Role> {
    usize::try_from(role.checked_sub(MIMI_A11Y_ROLE_NONE)?).ok().and_then(|i| ROLES.get(i)).copied()
}

/// The `MimiA11yRole` for a role.
pub(crate) fn a11y_role_of(role: Role) -> MimiA11yRole {
    let at = ROLES.iter().position(|r| *r == role).expect("every role is a MimiA11yRole");
    MIMI_A11Y_ROLE_NONE + at as MimiA11yRole
}

/// Names the node by another's text, as a label beside a field does: what
/// assistive technology reads as its name. `MIMI_NULL_HANDLE` takes it
/// away.
///
/// @errors node
/// @param label optional
#[unsafe(no_mangle)]
pub extern "C" fn mimiSetA11yLabelledBy(node: MimiNode, label: MimiNode) -> MimiResult {
    api("mimiSetA11yLabelledBy", &[("node", node.0), ("label", label.0)], || {
        kinds::node("mimiSetA11yLabelledBy", "node", node)?;
        if label.0 != 0 {
            kinds::node("mimiSetA11yLabelledBy", "label", label)?;
        }
        let (ui, id) = crate::node(node)?;
        let label = if label.0 == 0 { None } else { Some(crate::node(label)?.1) };
        if label == Some(id) {
            return Err(Error::of("labelledBy", "itself", "a node can't be labelled by itself"));
        }
        ui.update_a11y(id, |a11y| a11y.labelled_by = label);
        Ok(())
    })
}

/// Keeps a tab view's titles one per page and its shown page one of them,
/// as backends take it: whatever order the app adds pages, sets titles and
/// chooses a page in. Titles past the pages wait for theirs; a page
/// without one has an empty title. With pages, one shows (the first if
/// the chosen one isn't there); without, none. Document tabs have no
/// pages: their titles are their tabs. Does nothing to other nodes.
pub(crate) fn sync_tabs(ui: &Ui, id: NodeId) {
    let kind = ui.kind(id);
    if !matches!(kind, Some(WidgetKind::Tabs | WidgetKind::DocumentTabs)) {
        return;
    }
    let given =
        STATE.with(|s| s.borrow().as_ref().and_then(|s| s.tab_titles.get(&id.raw()).cloned())).unwrap_or_default();
    let (titles, count) = match kind {
        Some(WidgetKind::Tabs) => {
            let pages = ui.children(id).len();
            let mut titles = given;
            titles.resize(pages, String::new());
            (titles, pages)
        }
        _ => {
            let count = given.len();
            (given, count)
        }
    };
    let chosen = ui.props(id).iter().find_map(|p| match p {
        Prop::SelectedIndex(i) => Some(*i),
        _ => None,
    });
    let shown = chosen.flatten().filter(|i| *i < count).or((count > 0).then_some(0));
    ui.set_prop(id, Prop::TabTitles(titles));
    if chosen != Some(shown) {
        ui.set_prop(id, Prop::SelectedIndex(shown));
    }
}
