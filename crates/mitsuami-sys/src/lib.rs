//! mitsuami's C API, declared for Rust: for plug-ins, which call it through the table
//! [`Api`] that their `mimiExtensionMain` fills from what it's handed, and link none of
//! it. Generated from the crate's Rust source by mitsuami-ffi-gen: don't edit.

#![allow(non_camel_case_types, non_snake_case, non_upper_case_globals)]
#![allow(clippy::identity_op, clippy::erasing_op, clippy::derivable_impls)]

use core::ffi::{CStr, c_char, c_void};

// What a plug-in is written with, by hand. Its `Error` and `Result` stay in it:
// the names are everyone's.
pub mod plugin;
pub use plugin::{Extension, Function, api, c_string, listener_data, load, ok, say, text};

// The extensions a library may have in it, each declared in a module of its own.
pub mod extensions;

/// The API these declarations are of: what a plug-in registers with.
pub const MIMI_CURRENT_API_VERSION: MimiVersion = (1 << 48) | (0 << 32) | 0;

/// A row's key: the app's, unique among a list's, table's or tree's rows.
pub type MimiRowKey = u64;

/// A boolean, 32 bits as Vulkan's and OpenXR's are, so bindings don't
/// guess C's `bool`. 0 is false and any other value true, as in C's own
/// tests; the library only ever writes `MIMI_TRUE` or `MIMI_FALSE`.
pub type MimiBool32 = u32;

/// A version: `MIMI_MAKE_VERSION(major, minor, patch)`.
pub type MimiVersion = u64;

pub type MimiFlags64 = u64;

/// The size of `MimiExtensionProperties.extensionName`.
pub const MIMI_MAX_EXTENSION_NAME_SIZE: usize = 128;
/// The numbers of extensions nobody reserved: one in the works, or an
/// app's own. Their tag starts with `X` (`MIMI_XBTV_editor`), which no
/// reserved tag does, and they're picked without asking: two that picked
/// the same can't both be registered.
pub const MIMI_ADHOC_EXTENSION_NUMBER_FIRST: u32 = 10000;
/// The last number of the range `MIMI_ADHOC_EXTENSION_NUMBER_FIRST`
/// starts.
pub const MIMI_ADHOC_EXTENSION_NUMBER_LAST: u32 = 20000;
/// The size of the buffer `mimiResultToString` writes.
pub const MIMI_MAX_RESULT_STRING_SIZE: usize = 64;
/// How large a key code's name is, with its NUL: what
/// `mimiKeyCodeToString`'s buffer holds.
pub const MIMI_MAX_KEY_CODE_STRING_SIZE: usize = 32;
pub const MIMI_TRUE: MimiBool32 = 1;
pub const MIMI_FALSE: MimiBool32 = 0;

/// A canvas while a draw callback runs: `MIMI_DEFINE_HANDLE`, gone when the
/// callback returns.
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct MimiCanvas(pub u64);

impl MimiCanvas {
    /// `MIMI_NULL_HANDLE`.
    pub const NULL: MimiCanvas = MimiCanvas(0);
}

/// A GPU surface's native surface, acquired by the app: `MIMI_DEFINE_HANDLE`.
/// It keeps the native surface alive, after its node is gone too, until
/// `mimiReleaseSurface`, so what the app made on it never outlives it. Any
/// thread may use it.
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct MimiSurface(pub u64);

impl MimiSurface {
    /// `MIMI_NULL_HANDLE`.
    pub const NULL: MimiSurface = MimiSurface(0);
}

/// The instance: the app. `MIMI_DEFINE_HANDLE` in the header, so each
/// handle type is its own pointer type on 64-bit targets; under it is an
/// id, never an address.
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct MimiInstance(pub u64);

impl MimiInstance {
    /// `MIMI_NULL_HANDLE`.
    pub const NULL: MimiInstance = MimiInstance(0);
}

/// A node: a widget or a window. Its id is never reused, so a destroyed
/// node's handle is `MIMI_ERROR_HANDLE_INVALID`, never another node.
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct MimiNode(pub u64);

impl MimiNode {
    /// `MIMI_NULL_HANDLE`.
    pub const NULL: MimiNode = MimiNode(0);
}

/// A timer: made by `mimiCreateTimer`, ended only by `mimiDestroyTimer` (a
/// one-shot timer stops once it has fired) or with the instance.
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct MimiTimer(pub u64);

impl MimiTimer {
    /// `MIMI_NULL_HANDLE`.
    pub const NULL: MimiTimer = MimiTimer(0);
}

/// A one-shot request while it waits for its answer: made by the call
/// that asks (`mimiShowAlert`…), ended by the event that answers it, which
/// names it. `mimiCancelRequest` hurries that answer, as cancelled.
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct MimiRequest(pub u64);

impl MimiRequest {
    /// `MIMI_NULL_HANDLE`.
    pub const NULL: MimiRequest = MimiRequest(0);
}

/// What assistive technology asked of a drawn widget.
pub type MimiDrawnAction = i32;
pub const MIMI_DRAWN_ACTION_ACTIVATE: MimiDrawnAction = 1;
pub const MIMI_DRAWN_ACTION_INCREMENT: MimiDrawnAction = 2;
pub const MIMI_DRAWN_ACTION_DECREMENT: MimiDrawnAction = 3;
pub const MIMI_DRAWN_ACTION_SET_VALUE: MimiDrawnAction = 4;

/// A press of the pointer's primary button, or its release.
pub type MimiPointerKind = i32;
pub const MIMI_POINTER_KIND_DOWN: MimiPointerKind = 1;
pub const MIMI_POINTER_KIND_UP: MimiPointerKind = 2;

/// A step of a path, with the points it takes: none for `CLOSE`, `points[0]`
/// for `MOVE_TO` and `LINE_TO`, all three for `CUBIC_TO` (two controls,
/// then the end).
pub type MimiPathVerb = i32;
pub const MIMI_PATH_VERB_MOVE_TO: MimiPathVerb = 1;
pub const MIMI_PATH_VERB_LINE_TO: MimiPathVerb = 2;
pub const MIMI_PATH_VERB_CUBIC_TO: MimiPathVerb = 3;
pub const MIMI_PATH_VERB_CLOSE: MimiPathVerb = 4;

/// The toolkit a library shows its UI with: what an app picks the
/// platform's own strings by, such as icons' names (an SF Symbol, a
/// symbolic theme icon, a Breeze icon, a Segoe Fluent Icons glyph). Fixed
/// as the library was built, or, for a library built with both of a
/// platform's toolkits (mitsuami's `gtk-kde`, `win32-fallback`), chosen as
/// the app starts, as Rust's `toolkit()` says and `platform!`'s toolkit
/// arms follow.
pub type MimiToolkit = i32;
/// AppKit, on macOS.
pub const MIMI_TOOLKIT_APPKIT: MimiToolkit = 1;
/// WinUI 3, on Windows.
pub const MIMI_TOOLKIT_WINUI: MimiToolkit = 2;
/// GTK 4 and libadwaita, on Linux.
pub const MIMI_TOOLKIT_GTK: MimiToolkit = 3;
/// Qt Quick and Kirigami, on Linux: a build with mitsuami's `kde` feature,
/// or `gtk-kde` in a KDE Plasma session.
pub const MIMI_TOOLKIT_QT: MimiToolkit = 4;
/// The classic Win32 controls, on Windows: a build with mitsuami's `win32`
/// feature, or `win32-fallback` where the Windows App Runtime can't join
/// the process. Its native extension is `MIMI_ROP_win32_native`.
pub const MIMI_TOOLKIT_WIN32: MimiToolkit = 5;

/// What a translation's argument is.
pub type MimiTranslationArgType = i32;
pub const MIMI_TRANSLATION_ARG_TYPE_STRING: MimiTranslationArgType = 0;
/// A number, formatted for the language.
pub const MIMI_TRANSLATION_ARG_TYPE_NUMBER: MimiTranslationArgType = 1;
/// A moment, `number` seconds since 1970 (UTC), for Fluent's `DATETIME`.
pub const MIMI_TRANSLATION_ARG_TYPE_DATE: MimiTranslationArgType = 2;
/// No value: a selector's default variant, an empty placeable.
pub const MIMI_TRANSLATION_ARG_TYPE_NONE: MimiTranslationArgType = 3;

/// How a number is written.
pub type MimiNumberStyle = i32;
pub const MIMI_NUMBER_STYLE_DECIMAL: MimiNumberStyle = 0;
/// The value times 100, with the region's percent sign.
pub const MIMI_NUMBER_STYLE_PERCENT: MimiNumberStyle = 1;
/// An amount of `MimiNumberFormat.currency`.
pub const MIMI_NUMBER_STYLE_CURRENCY: MimiNumberStyle = 2;

/// How a currency is named next to its amount.
pub type MimiCurrencyDisplay = i32;
/// Its symbol (€), where the region has one.
pub const MIMI_CURRENCY_DISPLAY_SYMBOL: MimiCurrencyDisplay = 0;
/// Its code (EUR).
pub const MIMI_CURRENCY_DISPLAY_CODE: MimiCurrencyDisplay = 1;
/// Its name (euros), where the platform has one.
pub const MIMI_CURRENCY_DISPLAY_NAME: MimiCurrencyDisplay = 2;

/// How long a date or a time is written, from the shortest (`9/29/26`,
/// `3:04 PM`) to the longest (`Tuesday, September 29, 2026`).
pub type MimiDateTimeStyle = i32;
/// Not shown.
pub const MIMI_DATE_TIME_STYLE_NONE: MimiDateTimeStyle = 0;
pub const MIMI_DATE_TIME_STYLE_SHORT: MimiDateTimeStyle = 1;
pub const MIMI_DATE_TIME_STYLE_MEDIUM: MimiDateTimeStyle = 2;
pub const MIMI_DATE_TIME_STYLE_LONG: MimiDateTimeStyle = 3;
pub const MIMI_DATE_TIME_STYLE_FULL: MimiDateTimeStyle = 4;

/// How a length is measured.
pub type MimiLengthUnit = i32;
/// As the layout decides: a zeroed length is auto.
pub const MIMI_LENGTH_UNIT_AUTO: MimiLengthUnit = 0;
/// Points.
pub const MIMI_LENGTH_UNIT_POINTS: MimiLengthUnit = 1;
/// One of the platform's spacings: `value` is a `MimiSpacing`.
pub const MIMI_LENGTH_UNIT_SPACING: MimiLengthUnit = 2;
/// A percentage of the container's.
pub const MIMI_LENGTH_UNIT_PERCENT: MimiLengthUnit = 3;
/// The node's font size.
pub const MIMI_LENGTH_UNIT_EM: MimiLengthUnit = 4;
/// The platform's body font size.
pub const MIMI_LENGTH_UNIT_REM: MimiLengthUnit = 5;
/// The node's natural size: a list's least or most size, as high as its
/// rows.
pub const MIMI_LENGTH_UNIT_MAX_CONTENT: MimiLengthUnit = 6;
/// A fraction of a grid's free space: grid tracks only.
pub const MIMI_LENGTH_UNIT_FR: MimiLengthUnit = 7;
/// A percentage of the window's content's width.
pub const MIMI_LENGTH_UNIT_VW: MimiLengthUnit = 8;
/// A percentage of the window's content's height.
pub const MIMI_LENGTH_UNIT_VH: MimiLengthUnit = 9;
/// A percentage of the window's content's smaller side.
pub const MIMI_LENGTH_UNIT_VMIN: MimiLengthUnit = 10;
/// A percentage of the window's content's larger side.
pub const MIMI_LENGTH_UNIT_VMAX: MimiLengthUnit = 11;
/// Its content's least size: grid tracks only, as both a track's least and
/// its most.
pub const MIMI_LENGTH_UNIT_MIN_CONTENT: MimiLengthUnit = 12;

/// The platform's own spacings, which follow its design: a length's
/// `value` with `MIMI_LENGTH_UNIT_SPACING`.
pub type MimiSpacing = i32;
pub const MIMI_SPACING_NONE: MimiSpacing = 0;
pub const MIMI_SPACING_XS: MimiSpacing = 1;
pub const MIMI_SPACING_SM: MimiSpacing = 2;
pub const MIMI_SPACING_MD: MimiSpacing = 3;
pub const MIMI_SPACING_LG: MimiSpacing = 4;
pub const MIMI_SPACING_XL: MimiSpacing = 5;
/// A level of indentation, as the platform's forms indent.
pub const MIMI_SPACING_INDENT: MimiSpacing = 6;

/// Which way a container lays out its children.
pub type MimiLayoutDirection = i32;
pub const MIMI_LAYOUT_DIRECTION_COLUMN: MimiLayoutDirection = 0;
pub const MIMI_LAYOUT_DIRECTION_ROW: MimiLayoutDirection = 1;
/// A row from its end: the first child at the end of the text's
/// direction.
pub const MIMI_LAYOUT_DIRECTION_ROW_REVERSE: MimiLayoutDirection = 2;
/// A column from the bottom: the first child last.
pub const MIMI_LAYOUT_DIRECTION_COLUMN_REVERSE: MimiLayoutDirection = 3;

/// Where children go across a container (`alignItems`), or one child
/// (`alignSelf`).
pub type MimiAlign = i32;
/// The container's own: stretch, for a child its container's.
pub const MIMI_ALIGN_AUTO: MimiAlign = 0;
pub const MIMI_ALIGN_START: MimiAlign = 1;
pub const MIMI_ALIGN_END: MimiAlign = 2;
pub const MIMI_ALIGN_CENTER: MimiAlign = 3;
pub const MIMI_ALIGN_STRETCH: MimiAlign = 4;
pub const MIMI_ALIGN_BASELINE: MimiAlign = 5;

/// Where children go along a container, and the room between them.
pub type MimiJustify = i32;
/// At the start.
pub const MIMI_JUSTIFY_AUTO: MimiJustify = 0;
pub const MIMI_JUSTIFY_START: MimiJustify = 1;
pub const MIMI_JUSTIFY_END: MimiJustify = 2;
pub const MIMI_JUSTIFY_CENTER: MimiJustify = 3;
pub const MIMI_JUSTIFY_STRETCH: MimiJustify = 4;
pub const MIMI_JUSTIFY_SPACE_BETWEEN: MimiJustify = 5;
pub const MIMI_JUSTIFY_SPACE_AROUND: MimiJustify = 6;
pub const MIMI_JUSTIFY_SPACE_EVENLY: MimiJustify = 7;

/// How a container lays out its children.
pub type MimiDisplay = i32;
/// In a row or a column (`direction`).
pub const MIMI_DISPLAY_FLEX: MimiDisplay = 0;
/// In a grid's tracks (`gridRows`, `gridColumns`).
pub const MIMI_DISPLAY_GRID: MimiDisplay = 1;
/// One below the other, each as wide as the container, as a page's
/// paragraphs.
pub const MIMI_DISPLAY_BLOCK: MimiDisplay = 2;

/// How a node is placed.
pub type MimiPosition = i32;
/// In the flow, moved by `inset`.
pub const MIMI_POSITION_RELATIVE: MimiPosition = 0;
/// Out of the flow, `inset` from its container's edges.
pub const MIMI_POSITION_ABSOLUTE: MimiPosition = 1;

/// What a menu item is, in a flat list: a submenu is its
/// `SUBMENU_BEGIN` (its title), its items, and its `SUBMENU_END`.
/// Submenus go 16 deep at most.
pub type MimiMenuItemKind = i32;
pub const MIMI_MENU_ITEM_KIND_ITEM: MimiMenuItemKind = 0;
pub const MIMI_MENU_ITEM_KIND_SEPARATOR: MimiMenuItemKind = 1;
pub const MIMI_MENU_ITEM_KIND_SUBMENU_BEGIN: MimiMenuItemKind = 2;
pub const MIMI_MENU_ITEM_KIND_SUBMENU_END: MimiMenuItemKind = 3;

/// A menu item's mark.
pub type MimiMenuCheck = i32;
pub const MIMI_MENU_CHECK_NONE: MimiMenuCheck = 0;
pub const MIMI_MENU_CHECK_CHECKBOX_OFF: MimiMenuCheck = 1;
pub const MIMI_MENU_CHECK_CHECKBOX_ON: MimiMenuCheck = 2;
pub const MIMI_MENU_CHECK_RADIO_OFF: MimiMenuCheck = 3;
pub const MIMI_MENU_CHECK_RADIO_ON: MimiMenuCheck = 4;

/// An item every app has, which a platform may move to a place of its own
/// (macOS's app menu). Menu bars only.
pub type MimiMenuRole = i32;
pub const MIMI_MENU_ROLE_NONE: MimiMenuRole = 0;
pub const MIMI_MENU_ROLE_ABOUT: MimiMenuRole = 1;
pub const MIMI_MENU_ROLE_SETTINGS: MimiMenuRole = 2;
pub const MIMI_MENU_ROLE_QUIT: MimiMenuRole = 3;

/// Which menu: what `mimiSetMenu` sets and what a chosen item came from.
pub type MimiMenuTarget = i32;
/// A node's context menu, shown on the platform's own gestures.
pub const MIMI_MENU_TARGET_CONTEXT_MENU: MimiMenuTarget = 1;
/// A menu button's or split button's menu.
pub const MIMI_MENU_TARGET_BUTTON_MENU: MimiMenuTarget = 2;
/// The app's or a window's menu bar.
pub const MIMI_MENU_TARGET_MENU_BAR: MimiMenuTarget = 3;
/// The tray icon's menu.
pub const MIMI_MENU_TARGET_TRAY: MimiMenuTarget = 4;
/// The menu of one of a sidebar's items (`MimiSidebarItem.menuItems`),
/// chosen from the sidebar: apart from the sidebar's own context menu.
/// Set with the sidebar's sections, not by `mimiSetMenu`.
pub const MIMI_MENU_TARGET_SIDEBAR_ITEM: MimiMenuTarget = 5;

/// What a node is.
pub type MimiNodeKind = i32;
/// A box that lays out its children: a column unless its layout says
/// otherwise.
pub const MIMI_NODE_KIND_CONTAINER: MimiNodeKind = 1;
pub const MIMI_NODE_KIND_TEXT: MimiNodeKind = 2;
pub const MIMI_NODE_KIND_BUTTON: MimiNodeKind = 3;
pub const MIMI_NODE_KIND_TOGGLE_BUTTON: MimiNodeKind = 4;
pub const MIMI_NODE_KIND_MENU_BUTTON: MimiNodeKind = 5;
pub const MIMI_NODE_KIND_SPLIT_BUTTON: MimiNodeKind = 6;
pub const MIMI_NODE_KIND_TEXT_INPUT: MimiNodeKind = 7;
pub const MIMI_NODE_KIND_PASSWORD_INPUT: MimiNodeKind = 8;
pub const MIMI_NODE_KIND_SEARCH_INPUT: MimiNodeKind = 9;
pub const MIMI_NODE_KIND_TEXT_AREA: MimiNodeKind = 10;
pub const MIMI_NODE_KIND_CHECKBOX: MimiNodeKind = 11;
pub const MIMI_NODE_KIND_SWITCH: MimiNodeKind = 12;
/// A drop-down: one of its options is always chosen.
pub const MIMI_NODE_KIND_SELECT: MimiNodeKind = 13;
pub const MIMI_NODE_KIND_RADIO_GROUP: MimiNodeKind = 14;
pub const MIMI_NODE_KIND_SLIDER: MimiNodeKind = 15;
pub const MIMI_NODE_KIND_NUMBER_INPUT: MimiNodeKind = 16;
pub const MIMI_NODE_KIND_COLOR_WELL: MimiNodeKind = 17;
pub const MIMI_NODE_KIND_PROGRESS: MimiNodeKind = 18;
pub const MIMI_NODE_KIND_SPINNER: MimiNodeKind = 19;
pub const MIMI_NODE_KIND_SEPARATOR: MimiNodeKind = 20;
pub const MIMI_NODE_KIND_IMAGE: MimiNodeKind = 21;
/// An icon from the platform's own set, by name, or a vector icon.
pub const MIMI_NODE_KIND_ICON: MimiNodeKind = 22;
/// A file's or folder's icon, as the platform's file manager shows it.
pub const MIMI_NODE_KIND_FILE_ICON: MimiNodeKind = 23;
/// A titled box around related controls: a column.
pub const MIMI_NODE_KIND_GROUP: MimiNodeKind = 24;
/// Two panes the user resizes: its two children, side by side, or one over
/// the other with `MIMI_ENUM_PROPERTY_ORIENTATION`. The first is as long as
/// `MIMI_NUMBER_PROPERTY_VALUE` (its content's, until it's set), and the
/// second takes the rest. A pane's least width (or height) in its layout
/// is as far as the divider goes. A pane left less room than its content
/// is cut off at the divider, on every platform; for it to scroll instead,
/// make it a list or put it in a scroll view.
pub const MIMI_NODE_KIND_SPLIT: MimiNodeKind = 25;
/// A tab view: each child container is a page.
pub const MIMI_NODE_KIND_TABS: MimiNodeKind = 26;
/// A document tab strip: its titles are its tabs.
pub const MIMI_NODE_KIND_DOCUMENT_TABS: MimiNodeKind = 27;
/// A container shown over the content, anchored to its parent.
pub const MIMI_NODE_KIND_POPOVER: MimiNodeKind = 28;
/// A container in a window's toolbar.
pub const MIMI_NODE_KIND_TOOLBAR_ITEM: MimiNodeKind = 29;
/// A window's sidebar.
pub const MIMI_NODE_KIND_SIDEBAR: MimiNodeKind = 30;
/// A surface the app draws on with its own GPU API.
pub const MIMI_NODE_KIND_GPU_SURFACE: MimiNodeKind = 31;
/// Made by `mimiCreateWindow`.
pub const MIMI_NODE_KIND_WINDOW: MimiNodeKind = 32;
/// Made by `mimiCreateScrollView`.
pub const MIMI_NODE_KIND_SCROLL_VIEW: MimiNodeKind = 33;
pub const MIMI_NODE_KIND_LIST: MimiNodeKind = 34;
pub const MIMI_NODE_KIND_TABLE: MimiNodeKind = 35;
pub const MIMI_NODE_KIND_TREE: MimiNodeKind = 36;
/// A widget the app draws.
pub const MIMI_NODE_KIND_DRAWN: MimiNodeKind = 37;
/// A view the app made with the platform's own toolkit.
pub const MIMI_NODE_KIND_NATIVE_VIEW: MimiNodeKind = 38;
/// A group of nodes laid out as its parent's own children, never shown
/// itself: what a binding's control flow (a part shown or not, a list of
/// views) keeps its nodes in, so changing them changes the parent's in
/// place. `mimiCreateNode` makes it; it takes no properties.
pub const MIMI_NODE_KIND_FRAGMENT: MimiNodeKind = 39;

/// Which way a scroll view scrolls.
pub type MimiScrollAxes = i32;
pub const MIMI_SCROLL_AXES_VERTICAL: MimiScrollAxes = 0;
pub const MIMI_SCROLL_AXES_HORIZONTAL: MimiScrollAxes = 1;
pub const MIMI_SCROLL_AXES_BOTH: MimiScrollAxes = 2;

/// A node's text that `mimiSetTextProperty` sets.
pub type MimiTextProperty = i32;
/// A text's text.
pub const MIMI_TEXT_PROPERTY_TEXT: MimiTextProperty = 1;
/// A button's caption; a checkbox's or a switch's label; for controls
/// that show none, the name assistive technology reads.
pub const MIMI_TEXT_PROPERTY_LABEL: MimiTextProperty = 2;
/// A window's or a group's title.
pub const MIMI_TEXT_PROPERTY_TITLE: MimiTextProperty = 3;
/// A text field's text.
pub const MIMI_TEXT_PROPERTY_VALUE: MimiTextProperty = 4;
/// What a text field shows while it's empty.
pub const MIMI_TEXT_PROPERTY_PLACEHOLDER: MimiTextProperty = 5;
/// What the platform shows by the pointer when it rests on a control.
pub const MIMI_TEXT_PROPERTY_TOOLTIP: MimiTextProperty = 6;
/// An icon's name in the platform's own set: an SF Symbol, a themed icon,
/// a Segoe Fluent Icons glyph.
pub const MIMI_TEXT_PROPERTY_ICON: MimiTextProperty = 7;
/// What's wrong with a text field's text; empty: nothing.
pub const MIMI_TEXT_PROPERTY_ERROR: MimiTextProperty = 8;
/// The file or folder a file icon shows the icon of: a path in the
/// platform's own encoding (on Unix its bytes, on Windows WTF-8). An empty
/// one names nothing, and is refused.
pub const MIMI_TEXT_PROPERTY_FILE: MimiTextProperty = 9;
/// What tests find the node by.
pub const MIMI_TEXT_PROPERTY_TEST_ID: MimiTextProperty = 10;
/// The name assistive technology reads.
pub const MIMI_TEXT_PROPERTY_A11Y_LABEL: MimiTextProperty = 11;
/// More about the node, read after its name: what a field is for.
pub const MIMI_TEXT_PROPERTY_A11Y_DESCRIPTION: MimiTextProperty = 12;
/// Its value as read out ("3 of 5", "50%"), for a control composed of
/// others; empty: the widget's own.
pub const MIMI_TEXT_PROPERTY_A11Y_VALUE: MimiTextProperty = 13;
/// The image file an image shows, decoded by the platform: PNG and JPEG
/// everywhere, other formats where the platform reads them. It's read when
/// set; set it again to read a file that changed. Pixels in memory are
/// `mimiSetImagePixels`'. A path in the platform's own encoding (on Unix
/// its bytes, on Windows WTF-8).
pub const MIMI_TEXT_PROPERTY_IMAGE_FILE: MimiTextProperty = 14;

/// A node's flag that `mimiSetBoolProperty` sets.
pub type MimiBoolProperty = i32;
/// It takes input (nodes are enabled unless set false).
pub const MIMI_BOOL_PROPERTY_ENABLED: MimiBoolProperty = 1;
/// A checkbox, a switch or a toggle button is on.
pub const MIMI_BOOL_PROPERTY_CHECKED: MimiBoolProperty = 2;
/// Document tabs' close buttons (and the platform's close keys).
pub const MIMI_BOOL_PROPERTY_TABS_CLOSABLE: MimiBoolProperty = 3;
/// Document tabs the user can drag to another place.
pub const MIMI_BOOL_PROPERTY_TABS_REORDERABLE: MimiBoolProperty = 4;
/// Document tabs' new-tab button.
pub const MIMI_BOOL_PROPERTY_NEW_TAB_BUTTON: MimiBoolProperty = 5;
/// A button shows only its icon; its caption stays its name.
pub const MIMI_BOOL_PROPERTY_ICON_ONLY: MimiBoolProperty = 6;
/// A container that's its window's header: on macOS a strip in the title
/// bar, under the title, spanning the window; elsewhere the content's top.
pub const MIMI_BOOL_PROPERTY_HEADER: MimiBoolProperty = 7;
/// A container reports `MIMI_TYPE_EVENT_DATA_CLICKED` when it, or a label
/// or icon inside it, is clicked (a control inside keeps its clicks).
/// Pointers only.
pub const MIMI_BOOL_PROPERTY_CLICKABLE: MimiBoolProperty = 8;
/// A container that's a pane down its window's side that navigates: on
/// WinUI under tabs in the title bar, on the chosen tab's layer.
pub const MIMI_BOOL_PROPERTY_SIDEBAR_PANE: MimiBoolProperty = 9;
/// A text the user can select and copy. Set it before the text is in a
/// window: a platform may not change it afterwards.
pub const MIMI_BOOL_PROPERTY_SELECTABLE: MimiBoolProperty = 10;
/// A popover is shown by its parent.
pub const MIMI_BOOL_PROPERTY_POPOVER_SHOWN: MimiBoolProperty = 11;
/// A search field searches on Return (and when cleared), not as the user
/// types.
pub const MIMI_BOOL_PROPERTY_SEARCH_ON_RETURN: MimiBoolProperty = 12;
/// A container the pointer passes through, with everything in it, to
/// what's under it.
pub const MIMI_BOOL_PROPERTY_CLICK_THROUGH: MimiBoolProperty = 13;
/// A text field or text area shows its text, which can be selected, but
/// not edited.
pub const MIMI_BOOL_PROPERTY_READ_ONLY: MimiBoolProperty = 14;
/// A text area's lines wrap to its width (they do unless set false).
pub const MIMI_BOOL_PROPERTY_LINE_WRAP: MimiBoolProperty = 15;
/// A text area keeps its end in view as its text is set: a log.
pub const MIMI_BOOL_PROPERTY_FOLLOWS_END: MimiBoolProperty = 16;
/// A container reports the pointer coming over it, or anything inside it,
/// and leaving (`MIMI_TYPE_EVENT_DATA_HOVER_CHANGED`).
pub const MIMI_BOOL_PROPERTY_REPORTS_HOVER: MimiBoolProperty = 17;
/// A sidebar is shown beside the window's content, or hidden, as the
/// platform hides one.
pub const MIMI_BOOL_PROPERTY_SIDEBAR_SHOWN: MimiBoolProperty = 18;
/// A checkbox shows the mixed state (some of what it stands for is on),
/// over `CHECKED`. A click leaves it wherever the platform lands; the app
/// clears it then.
pub const MIMI_BOOL_PROPERTY_MIXED: MimiBoolProperty = 19;
/// A number field goes from its maximum to its minimum when stepped past
/// it, and back. Unset, the platform's: AppKit's stepper wraps, GTK's,
/// Qt's and WinUI's stop. Numbers typed past an end are clamped.
pub const MIMI_BOOL_PROPERTY_WRAP_AROUND: MimiBoolProperty = 20;
/// A text in italics.
pub const MIMI_BOOL_PROPERTY_ITALIC: MimiBoolProperty = 21;
/// A spinner spins. Stopped, it shows nothing but keeps its place.
pub const MIMI_BOOL_PROPERTY_RUNNING: MimiBoolProperty = 22;
/// A scroll view shows its scroll bars, as the platform shows them (it does
/// unless set false). Without them it still scrolls.
pub const MIMI_BOOL_PROPERTY_SCROLL_BARS: MimiBoolProperty = 23;
/// A container reports `MIMI_TYPE_EVENT_DATA_DOUBLE_CLICKED` when it, or a
/// label inside it, is double-clicked. Pointers only.
pub const MIMI_BOOL_PROPERTY_DOUBLE_CLICKABLE: MimiBoolProperty = 24;
/// A file icon shows a preview of what's in the file, where the platform
/// makes one.
pub const MIMI_BOOL_PROPERTY_THUMBNAIL: MimiBoolProperty = 25;
/// A window fills its screen, the platform's own way.
pub const MIMI_BOOL_PROPERTY_FULL_SCREEN: MimiBoolProperty = 26;
/// A window fills its screen's work area, as the platform's maximize (on
/// macOS, zoom) does.
pub const MIMI_BOOL_PROPERTY_MAXIMIZED: MimiBoolProperty = 27;
/// The user can resize a window (they can unless set false).
pub const MIMI_BOOL_PROPERTY_RESIZABLE: MimiBoolProperty = 28;
/// Leaves the node, and what's in it, out of what assistive technology
/// reads: decoration, or the parts of a control composed of others.
pub const MIMI_BOOL_PROPERTY_A11Y_HIDDEN: MimiBoolProperty = 29;
/// The node sends `MIMI_TYPE_EVENT_DATA_NODE_RESIZED` as its laid-out size
/// changes, and once when this is set.
pub const MIMI_BOOL_PROPERTY_REPORTS_SIZE: MimiBoolProperty = 30;
/// The node's context menu is built each time it opens: the platform
/// opening it sends `MIMI_TYPE_EVENT_DATA_MENU_OPENING`, and the menu the app
/// sets with `mimiSetMenu` then is the one shown (it depends on what's
/// selected or under the pointer then).
pub const MIMI_BOOL_PROPERTY_BUILDS_CONTEXT_MENU: MimiBoolProperty = 31;
/// As `BUILDS_CONTEXT_MENU`, for a menu button's menu (a split button's is
/// set, not built: AppKit's and WinUI's build theirs before showing).
pub const MIMI_BOOL_PROPERTY_BUILDS_BUTTON_MENU: MimiBoolProperty = 32;
/// A GPU surface takes focus, keys and the pointer, reporting them as
/// `MIMI_TYPE_EVENT_DATA_SURFACE_*` input events.
pub const MIMI_BOOL_PROPERTY_TAKES_INPUT: MimiBoolProperty = 33;
/// A GPU surface hides and holds the cursor, reporting its moves as
/// `SURFACE_MOTION`; the platform may end it (`POINTER_LOCK_ENDED`).
pub const MIMI_BOOL_PROPERTY_POINTER_LOCK: MimiBoolProperty = 34;
/// A GPU surface takes every key, the system's shortcuts too as far as the
/// platform lets an app, while it has focus (`KEYBOARD_GRAB_ENDED`).
pub const MIMI_BOOL_PROPERTY_KEYBOARD_GRAB: MimiBoolProperty = 35;
/// A GPU surface that takes input takes text as a text field does: keys
/// report what they type, and input methods compose in it.
pub const MIMI_BOOL_PROPERTY_TEXT_INPUT: MimiBoolProperty = 36;
/// While a GPU surface takes text, whether the platform's input methods
/// compose in it; on unless set false.
pub const MIMI_BOOL_PROPERTY_INPUT_METHOD: MimiBoolProperty = 37;
/// Where what the app presents isn't opaque, the window's backdrop shows
/// through the GPU surface (AppKit's vibrancy).
pub const MIMI_BOOL_PROPERTY_TRANSPARENT: MimiBoolProperty = 38;

/// A node's number that `mimiSetNumberProperty` sets.
pub type MimiNumberProperty = i32;
/// A progress bar's, a slider's or a number field's value; a split's first
/// pane's length, in points. A slider's or number field's is kept within
/// its range (`mimiSetNumberRange`).
pub const MIMI_NUMBER_PROPERTY_VALUE: MimiNumberProperty = 1;
/// An icon's size, in points.
pub const MIMI_NUMBER_PROPERTY_ICON_SIZE: MimiNumberProperty = 2;
/// A text's most lines, the last cut off with the platform's ellipsis; 0
/// shows them all.
pub const MIMI_NUMBER_PROPERTY_MAX_LINES: MimiNumberProperty = 3;
/// How many lines tall a text area is at its natural size; it scrolls past
/// them.
pub const MIMI_NUMBER_PROPERTY_LINES: MimiNumberProperty = 4;
/// How far along a progress bar is, from 0 to 1 (clamped); NaN or a
/// negative value: not known, an indeterminate bar the platform animates.
pub const MIMI_NUMBER_PROPERTY_PROGRESS: MimiNumberProperty = 5;

/// A node's choice that `mimiSetEnumProperty` sets: its value is of the
/// enum each names.
pub type MimiEnumProperty = i32;
/// A `MimiTextStyle`.
pub const MIMI_ENUM_PROPERTY_TEXT_STYLE: MimiEnumProperty = 1;
/// A `MimiFontWeight`.
pub const MIMI_ENUM_PROPERTY_FONT_WEIGHT: MimiEnumProperty = 2;
/// A `MimiTextAlign`.
pub const MIMI_ENUM_PROPERTY_TEXT_ALIGN: MimiEnumProperty = 3;
/// A `MimiTextDirection`.
pub const MIMI_ENUM_PROPERTY_TEXT_DIRECTION: MimiEnumProperty = 4;
/// A `MimiTruncation`.
pub const MIMI_ENUM_PROPERTY_TRUNCATION: MimiEnumProperty = 5;
/// A `MimiButtonRole`.
pub const MIMI_ENUM_PROPERTY_BUTTON_ROLE: MimiEnumProperty = 6;
/// A `MimiButtonStyle`.
pub const MIMI_ENUM_PROPERTY_BUTTON_STYLE: MimiEnumProperty = 7;
/// A `MimiInputPurpose`.
pub const MIMI_ENUM_PROPERTY_INPUT_PURPOSE: MimiEnumProperty = 8;
/// A `MimiOrientation`.
pub const MIMI_ENUM_PROPERTY_ORIENTATION: MimiEnumProperty = 9;
/// A `MimiTabsStyle`.
pub const MIMI_ENUM_PROPERTY_TABS_STYLE: MimiEnumProperty = 10;
/// A `MimiDocumentTabsStyle`.
pub const MIMI_ENUM_PROPERTY_DOCUMENT_TABS_STYLE: MimiEnumProperty = 11;
/// A `MimiHeaderEdge`.
pub const MIMI_ENUM_PROPERTY_HEADER_EDGE: MimiEnumProperty = 12;
/// A `MimiSelectionMode`.
pub const MIMI_ENUM_PROPERTY_SELECTION_MODE: MimiEnumProperty = 13;
/// A `MimiListStyle`.
pub const MIMI_ENUM_PROPERTY_LIST_STYLE: MimiEnumProperty = 14;
/// A `MimiFileLookup`.
pub const MIMI_ENUM_PROPERTY_FILE_LOOKUP: MimiEnumProperty = 15;
/// A `MimiImageFit`.
pub const MIMI_ENUM_PROPERTY_IMAGE_FIT: MimiEnumProperty = 16;
/// A `MimiPlacement`: windows only.
pub const MIMI_ENUM_PROPERTY_PLACEMENT: MimiEnumProperty = 17;
/// A GPU surface's cursor: `MimiCursor`. An image of the app's is
/// `mimiSetCursorImage`'s.
pub const MIMI_ENUM_PROPERTY_CURSOR: MimiEnumProperty = 18;
/// Which way a scroll view scrolls: `MimiScrollAxes`, as it was made
/// (`mimiCreateScrollView`) or set since.
pub const MIMI_ENUM_PROPERTY_SCROLL_AXES: MimiEnumProperty = 19;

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
pub const MIMI_COLOR_PROPERTY_TEXT: MimiColorProperty = 1;
/// A colour well's colour: fixed, its alpha ignored.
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

/// A node's list of strings that `mimiSetStringsProperty` sets.
pub type MimiStringsProperty = i32;
/// A tab view's or document tabs' titles, in order: one per page for a tab
/// view (those past its pages wait for theirs).
pub const MIMI_STRINGS_PROPERTY_TAB_TITLES: MimiStringsProperty = 1;
/// A drop-down's or radio group's options, in order.
pub const MIMI_STRINGS_PROPERTY_OPTIONS: MimiStringsProperty = 2;
/// A tab view's icons, a name in the platform's own set per tab, in order
/// (an empty one: none), where the platform's tabs show one.
pub const MIMI_STRINGS_PROPERTY_TAB_ICONS: MimiStringsProperty = 3;

/// A node's index that `mimiSetIndexProperty` sets.
pub type MimiIndexProperty = i32;
/// The chosen option, tab, document tab or sidebar item; none (-1) only
/// where the platform can show none (a sidebar can,
/// though GTK chooses its first item as the window shows, which the app
/// hears as the user's choice: `SELECTION_CHANGED`).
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

/// How a request ended.
pub type MimiRequestOutcome = i32;
/// Done: the answer has what was asked for.
pub const MIMI_REQUEST_OUTCOME_COMPLETED: MimiRequestOutcome = 0;
/// The user cancelled, the app did (`mimiCancelRequest`), or the instance
/// ended before the platform answered.
pub const MIMI_REQUEST_OUTCOME_CANCELLED: MimiRequestOutcome = 1;
/// The platform can't do it here (no notification server, no trash).
pub const MIMI_REQUEST_OUTCOME_UNAVAILABLE: MimiRequestOutcome = 2;
/// It failed: the event's message says why.
pub const MIMI_REQUEST_OUTCOME_FAILED: MimiRequestOutcome = 3;

/// Which request a `MIMI_TYPE_EVENT_DATA_REQUEST_FINISHED` answers.
pub type MimiRequestType = i32;
pub const MIMI_REQUEST_TYPE_LAUNCH: MimiRequestType = 1;
pub const MIMI_REQUEST_TYPE_TRASH: MimiRequestType = 2;
pub const MIMI_REQUEST_TYPE_NOTIFICATION: MimiRequestType = 3;
pub const MIMI_REQUEST_TYPE_CAPTURE: MimiRequestType = 4;
/// `mimiSetClipboardText`.
pub const MIMI_REQUEST_TYPE_CLIPBOARD: MimiRequestType = 5;

/// How serious an alert is.
pub type MimiAlertStyle = i32;
pub const MIMI_ALERT_STYLE_INFO: MimiAlertStyle = 0;
pub const MIMI_ALERT_STYLE_WARNING: MimiAlertStyle = 1;
pub const MIMI_ALERT_STYLE_CRITICAL: MimiAlertStyle = 2;

/// What `mimiLaunch` opens.
pub type MimiLaunchTarget = i32;
/// A file or folder, in the app the platform opens it with: `target` is a
/// path in the platform's own encoding (on Unix its bytes, on Windows
/// WTF-8).
pub const MIMI_LAUNCH_TARGET_PATH: MimiLaunchTarget = 0;
/// A link, in the user's browser or the app for its scheme.
pub const MIMI_LAUNCH_TARGET_URL: MimiLaunchTarget = 1;

/// What a call did. `MIMI_SUCCESS` and the positive codes succeeded; the
/// negative ones failed and changed nothing. `MIMI_SUCCEEDED(r)` and
/// `MIMI_FAILED(r)` test them; the debug messenger says why one failed.
pub type MimiResult = i32;
pub const MIMI_SUCCESS: MimiResult = 0;
/// `mimiPumpEvents` waited its whole timeout and nothing happened.
pub const MIMI_TIMEOUT_EXPIRED: MimiResult = 1;
/// An argument is wrong: a NULL that can't be, a struct of the wrong type,
/// a value out of its range, a string that isn't UTF-8.
pub const MIMI_ERROR_VALIDATION_FAILURE: MimiResult = -1;
/// Something went wrong inside the library or the platform.
pub const MIMI_ERROR_RUNTIME_FAILURE: MimiResult = -2;
/// A handle is `MIMI_NULL_HANDLE`, or names something destroyed.
pub const MIMI_ERROR_HANDLE_INVALID: MimiResult = -3;
/// Called on another thread than the instance's.
pub const MIMI_ERROR_WRONG_THREAD: MimiResult = -4;
/// Called when it can't be: before the instance runs, from a callback
/// that rules it out.
pub const MIMI_ERROR_CALL_ORDER_INVALID: MimiResult = -5;
/// The buffer given to a two-call function is too small.
pub const MIMI_ERROR_SIZE_INSUFFICIENT: MimiResult = -6;
/// Not on this platform, or not in this mode.
pub const MIMI_ERROR_FEATURE_UNSUPPORTED: MimiResult = -7;
/// An extension asked for isn't in this library.
pub const MIMI_ERROR_EXTENSION_NOT_PRESENT: MimiResult = -8;
/// The function's extension wasn't enabled.
pub const MIMI_ERROR_FUNCTION_UNSUPPORTED: MimiResult = -9;
/// The app was written for an API version this library doesn't have.
pub const MIMI_ERROR_API_VERSION_UNSUPPORTED: MimiResult = -10;
/// There already is one, of something there's one of.
pub const MIMI_ERROR_LIMIT_REACHED: MimiResult = -11;
/// A file couldn't be read or written.
pub const MIMI_ERROR_FILE_ACCESS_ERROR: MimiResult = -12;
/// The platform couldn't start.
pub const MIMI_ERROR_INITIALIZATION_FAILED: MimiResult = -13;

/// Where rows dragged within a list or tree were dropped.
pub type MimiRowDrop = i32;
/// Onto `targetRow`.
pub const MIMI_ROW_DROP_ONTO_ROW: MimiRowDrop = 0;
/// Between rows, before `targetRow`.
pub const MIMI_ROW_DROP_BEFORE_ROW: MimiRowDrop = 1;
/// After the last row; `targetRow` is 0.
pub const MIMI_ROW_DROP_AT_END: MimiRowDrop = 2;

/// Which platform's native surface a GPU surface is: which platform
/// extension's getter gives its handles (`mimiGetWaylandSurfaceROP`…).
pub type MimiSurfacePlatform = i32;
/// One this library doesn't name.
pub const MIMI_SURFACE_PLATFORM_UNKNOWN: MimiSurfacePlatform = 0;
pub const MIMI_SURFACE_PLATFORM_WAYLAND: MimiSurfacePlatform = 1;
pub const MIMI_SURFACE_PLATFORM_XCB: MimiSurfacePlatform = 2;
pub const MIMI_SURFACE_PLATFORM_XLIB: MimiSurfacePlatform = 3;
pub const MIMI_SURFACE_PLATFORM_APPKIT: MimiSurfacePlatform = 4;
pub const MIMI_SURFACE_PLATFORM_WIN32: MimiSurfacePlatform = 5;

/// A key by where it is on the keyboard, whatever the layout says it types:
/// the W3C UI Events `code` names (`KEY_A` is the key right of Caps Lock,
/// also on an AZERTY keyboard).
pub type MimiKeyCode = i32;
/// A key without a name here: the event's `nativeCode` says which.
pub const MIMI_KEY_CODE_UNIDENTIFIED: MimiKeyCode = 0;
pub const MIMI_KEY_CODE_KEY_A: MimiKeyCode = 1;
pub const MIMI_KEY_CODE_KEY_B: MimiKeyCode = 2;
pub const MIMI_KEY_CODE_KEY_C: MimiKeyCode = 3;
pub const MIMI_KEY_CODE_KEY_D: MimiKeyCode = 4;
pub const MIMI_KEY_CODE_KEY_E: MimiKeyCode = 5;
pub const MIMI_KEY_CODE_KEY_F: MimiKeyCode = 6;
pub const MIMI_KEY_CODE_KEY_G: MimiKeyCode = 7;
pub const MIMI_KEY_CODE_KEY_H: MimiKeyCode = 8;
pub const MIMI_KEY_CODE_KEY_I: MimiKeyCode = 9;
pub const MIMI_KEY_CODE_KEY_J: MimiKeyCode = 10;
pub const MIMI_KEY_CODE_KEY_K: MimiKeyCode = 11;
pub const MIMI_KEY_CODE_KEY_L: MimiKeyCode = 12;
pub const MIMI_KEY_CODE_KEY_M: MimiKeyCode = 13;
pub const MIMI_KEY_CODE_KEY_N: MimiKeyCode = 14;
pub const MIMI_KEY_CODE_KEY_O: MimiKeyCode = 15;
pub const MIMI_KEY_CODE_KEY_P: MimiKeyCode = 16;
pub const MIMI_KEY_CODE_KEY_Q: MimiKeyCode = 17;
pub const MIMI_KEY_CODE_KEY_R: MimiKeyCode = 18;
pub const MIMI_KEY_CODE_KEY_S: MimiKeyCode = 19;
pub const MIMI_KEY_CODE_KEY_T: MimiKeyCode = 20;
pub const MIMI_KEY_CODE_KEY_U: MimiKeyCode = 21;
pub const MIMI_KEY_CODE_KEY_V: MimiKeyCode = 22;
pub const MIMI_KEY_CODE_KEY_W: MimiKeyCode = 23;
pub const MIMI_KEY_CODE_KEY_X: MimiKeyCode = 24;
pub const MIMI_KEY_CODE_KEY_Y: MimiKeyCode = 25;
pub const MIMI_KEY_CODE_KEY_Z: MimiKeyCode = 26;
pub const MIMI_KEY_CODE_DIGIT_0: MimiKeyCode = 27;
pub const MIMI_KEY_CODE_DIGIT_1: MimiKeyCode = 28;
pub const MIMI_KEY_CODE_DIGIT_2: MimiKeyCode = 29;
pub const MIMI_KEY_CODE_DIGIT_3: MimiKeyCode = 30;
pub const MIMI_KEY_CODE_DIGIT_4: MimiKeyCode = 31;
pub const MIMI_KEY_CODE_DIGIT_5: MimiKeyCode = 32;
pub const MIMI_KEY_CODE_DIGIT_6: MimiKeyCode = 33;
pub const MIMI_KEY_CODE_DIGIT_7: MimiKeyCode = 34;
pub const MIMI_KEY_CODE_DIGIT_8: MimiKeyCode = 35;
pub const MIMI_KEY_CODE_DIGIT_9: MimiKeyCode = 36;
pub const MIMI_KEY_CODE_BACKQUOTE: MimiKeyCode = 37;
pub const MIMI_KEY_CODE_MINUS: MimiKeyCode = 38;
pub const MIMI_KEY_CODE_EQUAL: MimiKeyCode = 39;
pub const MIMI_KEY_CODE_BRACKET_LEFT: MimiKeyCode = 40;
pub const MIMI_KEY_CODE_BRACKET_RIGHT: MimiKeyCode = 41;
pub const MIMI_KEY_CODE_BACKSLASH: MimiKeyCode = 42;
pub const MIMI_KEY_CODE_SEMICOLON: MimiKeyCode = 43;
pub const MIMI_KEY_CODE_QUOTE: MimiKeyCode = 44;
pub const MIMI_KEY_CODE_COMMA: MimiKeyCode = 45;
pub const MIMI_KEY_CODE_PERIOD: MimiKeyCode = 46;
pub const MIMI_KEY_CODE_SLASH: MimiKeyCode = 47;
pub const MIMI_KEY_CODE_INTL_BACKSLASH: MimiKeyCode = 48;
pub const MIMI_KEY_CODE_INTL_RO: MimiKeyCode = 49;
pub const MIMI_KEY_CODE_INTL_YEN: MimiKeyCode = 50;
pub const MIMI_KEY_CODE_ESCAPE: MimiKeyCode = 51;
pub const MIMI_KEY_CODE_TAB: MimiKeyCode = 52;
pub const MIMI_KEY_CODE_CAPS_LOCK: MimiKeyCode = 53;
pub const MIMI_KEY_CODE_BACKSPACE: MimiKeyCode = 54;
pub const MIMI_KEY_CODE_ENTER: MimiKeyCode = 55;
pub const MIMI_KEY_CODE_SPACE: MimiKeyCode = 56;
pub const MIMI_KEY_CODE_SHIFT_LEFT: MimiKeyCode = 57;
pub const MIMI_KEY_CODE_SHIFT_RIGHT: MimiKeyCode = 58;
pub const MIMI_KEY_CODE_CONTROL_LEFT: MimiKeyCode = 59;
pub const MIMI_KEY_CODE_CONTROL_RIGHT: MimiKeyCode = 60;
pub const MIMI_KEY_CODE_ALT_LEFT: MimiKeyCode = 61;
pub const MIMI_KEY_CODE_ALT_RIGHT: MimiKeyCode = 62;
pub const MIMI_KEY_CODE_META_LEFT: MimiKeyCode = 63;
pub const MIMI_KEY_CODE_META_RIGHT: MimiKeyCode = 64;
pub const MIMI_KEY_CODE_CONTEXT_MENU: MimiKeyCode = 65;
pub const MIMI_KEY_CODE_INSERT: MimiKeyCode = 66;
pub const MIMI_KEY_CODE_DELETE: MimiKeyCode = 67;
pub const MIMI_KEY_CODE_HOME: MimiKeyCode = 68;
pub const MIMI_KEY_CODE_END: MimiKeyCode = 69;
pub const MIMI_KEY_CODE_PAGE_UP: MimiKeyCode = 70;
pub const MIMI_KEY_CODE_PAGE_DOWN: MimiKeyCode = 71;
pub const MIMI_KEY_CODE_ARROW_UP: MimiKeyCode = 72;
pub const MIMI_KEY_CODE_ARROW_DOWN: MimiKeyCode = 73;
pub const MIMI_KEY_CODE_ARROW_LEFT: MimiKeyCode = 74;
pub const MIMI_KEY_CODE_ARROW_RIGHT: MimiKeyCode = 75;
pub const MIMI_KEY_CODE_PRINT_SCREEN: MimiKeyCode = 76;
pub const MIMI_KEY_CODE_SCROLL_LOCK: MimiKeyCode = 77;
pub const MIMI_KEY_CODE_PAUSE: MimiKeyCode = 78;
pub const MIMI_KEY_CODE_NUM_LOCK: MimiKeyCode = 79;
pub const MIMI_KEY_CODE_NUMPAD_0: MimiKeyCode = 80;
pub const MIMI_KEY_CODE_NUMPAD_1: MimiKeyCode = 81;
pub const MIMI_KEY_CODE_NUMPAD_2: MimiKeyCode = 82;
pub const MIMI_KEY_CODE_NUMPAD_3: MimiKeyCode = 83;
pub const MIMI_KEY_CODE_NUMPAD_4: MimiKeyCode = 84;
pub const MIMI_KEY_CODE_NUMPAD_5: MimiKeyCode = 85;
pub const MIMI_KEY_CODE_NUMPAD_6: MimiKeyCode = 86;
pub const MIMI_KEY_CODE_NUMPAD_7: MimiKeyCode = 87;
pub const MIMI_KEY_CODE_NUMPAD_8: MimiKeyCode = 88;
pub const MIMI_KEY_CODE_NUMPAD_9: MimiKeyCode = 89;
pub const MIMI_KEY_CODE_NUMPAD_DIVIDE: MimiKeyCode = 90;
pub const MIMI_KEY_CODE_NUMPAD_MULTIPLY: MimiKeyCode = 91;
pub const MIMI_KEY_CODE_NUMPAD_SUBTRACT: MimiKeyCode = 92;
pub const MIMI_KEY_CODE_NUMPAD_ADD: MimiKeyCode = 93;
pub const MIMI_KEY_CODE_NUMPAD_ENTER: MimiKeyCode = 94;
pub const MIMI_KEY_CODE_NUMPAD_DECIMAL: MimiKeyCode = 95;
pub const MIMI_KEY_CODE_NUMPAD_EQUAL: MimiKeyCode = 96;
pub const MIMI_KEY_CODE_NUMPAD_COMMA: MimiKeyCode = 97;
pub const MIMI_KEY_CODE_KANA_MODE: MimiKeyCode = 98;
pub const MIMI_KEY_CODE_LANG_1: MimiKeyCode = 99;
pub const MIMI_KEY_CODE_LANG_2: MimiKeyCode = 100;
pub const MIMI_KEY_CODE_CONVERT: MimiKeyCode = 101;
pub const MIMI_KEY_CODE_NON_CONVERT: MimiKeyCode = 102;
pub const MIMI_KEY_CODE_F1: MimiKeyCode = 103;
pub const MIMI_KEY_CODE_F2: MimiKeyCode = 104;
pub const MIMI_KEY_CODE_F3: MimiKeyCode = 105;
pub const MIMI_KEY_CODE_F4: MimiKeyCode = 106;
pub const MIMI_KEY_CODE_F5: MimiKeyCode = 107;
pub const MIMI_KEY_CODE_F6: MimiKeyCode = 108;
pub const MIMI_KEY_CODE_F7: MimiKeyCode = 109;
pub const MIMI_KEY_CODE_F8: MimiKeyCode = 110;
pub const MIMI_KEY_CODE_F9: MimiKeyCode = 111;
pub const MIMI_KEY_CODE_F10: MimiKeyCode = 112;
pub const MIMI_KEY_CODE_F11: MimiKeyCode = 113;
pub const MIMI_KEY_CODE_F12: MimiKeyCode = 114;
pub const MIMI_KEY_CODE_F13: MimiKeyCode = 115;
pub const MIMI_KEY_CODE_F14: MimiKeyCode = 116;
pub const MIMI_KEY_CODE_F15: MimiKeyCode = 117;
pub const MIMI_KEY_CODE_F16: MimiKeyCode = 118;
pub const MIMI_KEY_CODE_F17: MimiKeyCode = 119;
pub const MIMI_KEY_CODE_F18: MimiKeyCode = 120;
pub const MIMI_KEY_CODE_F19: MimiKeyCode = 121;
pub const MIMI_KEY_CODE_F20: MimiKeyCode = 122;
pub const MIMI_KEY_CODE_F21: MimiKeyCode = 123;
pub const MIMI_KEY_CODE_F22: MimiKeyCode = 124;
pub const MIMI_KEY_CODE_F23: MimiKeyCode = 125;
pub const MIMI_KEY_CODE_F24: MimiKeyCode = 126;

/// A pointer button, as the platform names it: the primary one is the
/// left one for right-handed users.
pub type MimiMouseButton = i32;
pub const MIMI_MOUSE_BUTTON_PRIMARY: MimiMouseButton = 1;
pub const MIMI_MOUSE_BUTTON_SECONDARY: MimiMouseButton = 2;
pub const MIMI_MOUSE_BUTTON_MIDDLE: MimiMouseButton = 3;
pub const MIMI_MOUSE_BUTTON_BACK: MimiMouseButton = 4;
pub const MIMI_MOUSE_BUTTON_FORWARD: MimiMouseButton = 5;
/// Another: the event's `otherButton` is the platform's number for it.
pub const MIMI_MOUSE_BUTTON_OTHER: MimiMouseButton = 6;

/// How far a scroll went.
pub type MimiScrollUnit = i32;
/// A wheel's notches (fractions, for high-resolution wheels).
pub const MIMI_SCROLL_UNIT_LINES: MimiScrollUnit = 1;
/// A trackpad's (or a precise wheel's) distance, in points.
pub const MIMI_SCROLL_UNIT_POINTS: MimiScrollUnit = 2;

/// Which way a table is sorted.
pub type MimiSortOrder = i32;
pub const MIMI_SORT_ORDER_ASCENDING: MimiSortOrder = 0;
pub const MIMI_SORT_ORDER_DESCENDING: MimiSortOrder = 1;
/// Unsorted, as a table starts: `mimiSetTableSort`'s column is passed over.
pub const MIMI_SORT_ORDER_NONE: MimiSortOrder = 2;

/// What a struct is: every struct the app and the library exchange starts
/// with its type and a `next` pointer for structs chained on it.
pub type MimiStructureType = i32;
pub const MIMI_TYPE_UNKNOWN: MimiStructureType = 0;
pub const MIMI_TYPE_INSTANCE_CREATE_INFO: MimiStructureType = 1;
pub const MIMI_TYPE_DEBUG_MESSENGER_CREATE_INFO: MimiStructureType = 2;
pub const MIMI_TYPE_DEBUG_MESSENGER_CALLBACK_DATA: MimiStructureType = 3;
pub const MIMI_TYPE_EXTENSION_PROPERTIES: MimiStructureType = 4;
pub const MIMI_TYPE_EXTENSION_REGISTRATION_INFO: MimiStructureType = 5;
pub const MIMI_TYPE_REQUEST_CREATE_INFO: MimiStructureType = 6;
pub const MIMI_TYPE_EXTENSION_LOAD_INFO: MimiStructureType = 7;
pub const MIMI_TYPE_TOOLKIT_SELECTION_INFO: MimiStructureType = 8;
pub const MIMI_TYPE_NODE_CREATE_INFO: MimiStructureType = 10;
pub const MIMI_TYPE_WINDOW_CREATE_INFO: MimiStructureType = 11;
pub const MIMI_TYPE_SCROLL_VIEW_CREATE_INFO: MimiStructureType = 12;
pub const MIMI_TYPE_LAYOUT_INFO: MimiStructureType = 13;
pub const MIMI_TYPE_ALERT_INFO: MimiStructureType = 20;
pub const MIMI_TYPE_OPEN_FILE_DIALOG_INFO: MimiStructureType = 21;
pub const MIMI_TYPE_SAVE_FILE_DIALOG_INFO: MimiStructureType = 22;
pub const MIMI_TYPE_LAUNCH_INFO: MimiStructureType = 23;
pub const MIMI_TYPE_TRASH_INFO: MimiStructureType = 24;
pub const MIMI_TYPE_NOTIFICATION_INFO: MimiStructureType = 25;
pub const MIMI_TYPE_TIMER_CREATE_INFO: MimiStructureType = 26;
pub const MIMI_TYPE_TRAY_INFO: MimiStructureType = 27;
pub const MIMI_TYPE_FILE_DROP_INFO: MimiStructureType = 28;
pub const MIMI_TYPE_MENU_ITEM: MimiStructureType = 29;
pub const MIMI_TYPE_SIDEBAR_SECTION: MimiStructureType = 32;
pub const MIMI_TYPE_SIDEBAR_ITEM: MimiStructureType = 33;
pub const MIMI_TYPE_IMAGE_PIXELS: MimiStructureType = 34;
pub const MIMI_TYPE_LIST_CREATE_INFO: MimiStructureType = 35;
pub const MIMI_TYPE_TABLE_COLUMN: MimiStructureType = 36;
pub const MIMI_TYPE_TABLE_CREATE_INFO: MimiStructureType = 37;
pub const MIMI_TYPE_TREE_ITEM: MimiStructureType = 38;
pub const MIMI_TYPE_TREE_CREATE_INFO: MimiStructureType = 39;
pub const MIMI_TYPE_DRAWN_CREATE_INFO: MimiStructureType = 40;
pub const MIMI_TYPE_PLATFORM_METRICS: MimiStructureType = 41;
pub const MIMI_TYPE_NUMBER_FORMAT: MimiStructureType = 42;
pub const MIMI_TYPE_DATE_TIME_FORMAT: MimiStructureType = 43;
pub const MIMI_TYPE_ALERT_BUTTON: MimiStructureType = 30;
pub const MIMI_TYPE_FILE_FILTER: MimiStructureType = 31;
pub const MIMI_TYPE_EVENT_DATA_INSTANCE_READY: MimiStructureType = 100;
pub const MIMI_TYPE_EVENT_DATA_NODE_DESTROYED: MimiStructureType = 101;
pub const MIMI_TYPE_EVENT_DATA_CLICKED: MimiStructureType = 102;
pub const MIMI_TYPE_EVENT_DATA_DOUBLE_CLICKED: MimiStructureType = 103;
pub const MIMI_TYPE_EVENT_DATA_TEXT_CHANGED: MimiStructureType = 104;
pub const MIMI_TYPE_EVENT_DATA_TOGGLED: MimiStructureType = 105;
pub const MIMI_TYPE_EVENT_DATA_NUMBER_CHANGED: MimiStructureType = 106;
pub const MIMI_TYPE_EVENT_DATA_SELECTION_CHANGED: MimiStructureType = 107;
pub const MIMI_TYPE_EVENT_DATA_COLOR_CHANGED: MimiStructureType = 108;
pub const MIMI_TYPE_EVENT_DATA_SUBMITTED: MimiStructureType = 109;
pub const MIMI_TYPE_EVENT_DATA_SEARCHED: MimiStructureType = 110;
pub const MIMI_TYPE_EVENT_DATA_SUGGESTION_CHOSEN: MimiStructureType = 111;
pub const MIMI_TYPE_EVENT_DATA_FOCUS_CHANGED: MimiStructureType = 112;
pub const MIMI_TYPE_EVENT_DATA_HOVER_CHANGED: MimiStructureType = 113;
pub const MIMI_TYPE_EVENT_DATA_KEY_PRESSED: MimiStructureType = 114;
pub const MIMI_TYPE_EVENT_DATA_SCROLLED: MimiStructureType = 115;
pub const MIMI_TYPE_EVENT_DATA_POPOVER_SHOWN_CHANGED: MimiStructureType = 116;
pub const MIMI_TYPE_EVENT_DATA_TAB_CLOSE_REQUESTED: MimiStructureType = 117;
pub const MIMI_TYPE_EVENT_DATA_TAB_MOVED: MimiStructureType = 118;
pub const MIMI_TYPE_EVENT_DATA_NEW_TAB_REQUESTED: MimiStructureType = 119;
pub const MIMI_TYPE_EVENT_DATA_WINDOW_CLOSE_REQUESTED: MimiStructureType = 120;
pub const MIMI_TYPE_EVENT_DATA_WINDOW_RESIZED: MimiStructureType = 121;
pub const MIMI_TYPE_EVENT_DATA_WINDOW_ACTIVE_CHANGED: MimiStructureType = 122;
pub const MIMI_TYPE_EVENT_DATA_WINDOW_FULL_SCREEN_CHANGED: MimiStructureType = 123;
pub const MIMI_TYPE_EVENT_DATA_WINDOW_MAXIMIZED_CHANGED: MimiStructureType = 124;
pub const MIMI_TYPE_EVENT_DATA_WINDOW_FRAME_CHANGED: MimiStructureType = 125;
pub const MIMI_TYPE_EVENT_DATA_NODE_RESIZED: MimiStructureType = 126;
pub const MIMI_TYPE_EVENT_DATA_MENU_ITEM_CHOSEN: MimiStructureType = 127;
pub const MIMI_TYPE_EVENT_DATA_MENU_OPENING: MimiStructureType = 128;
pub const MIMI_TYPE_EVENT_DATA_FILES_DROPPED: MimiStructureType = 129;
pub const MIMI_TYPE_EVENT_DATA_FILE_DROP_HOVER_CHANGED: MimiStructureType = 130;
pub const MIMI_TYPE_EVENT_DATA_SIDEBAR_SHOWN_CHANGED: MimiStructureType = 131;
pub const MIMI_TYPE_EVENT_DATA_SIDEBAR_ITEM_ACTIVATED: MimiStructureType = 132;
pub const MIMI_TYPE_EVENT_DATA_ROW_SELECTION_CHANGED: MimiStructureType = 133;
pub const MIMI_TYPE_EVENT_DATA_ROW_ACTIVATED: MimiStructureType = 134;
pub const MIMI_TYPE_EVENT_DATA_ROWS_MOVED: MimiStructureType = 135;
pub const MIMI_TYPE_EVENT_DATA_TABLE_SORT_CHANGED: MimiStructureType = 136;
pub const MIMI_TYPE_EVENT_DATA_TREE_ROW_EXPANDED_CHANGED: MimiStructureType = 137;
pub const MIMI_TYPE_EVENT_DATA_DRAWN_POINTER: MimiStructureType = 138;
pub const MIMI_TYPE_EVENT_DATA_DRAWN_ACTION: MimiStructureType = 139;
pub const MIMI_TYPE_EVENT_DATA_SURFACE_READY: MimiStructureType = 140;
pub const MIMI_TYPE_EVENT_DATA_SURFACE_RESIZED: MimiStructureType = 141;
pub const MIMI_TYPE_EVENT_DATA_SURFACE_KEY: MimiStructureType = 142;
pub const MIMI_TYPE_EVENT_DATA_SURFACE_TEXT: MimiStructureType = 143;
pub const MIMI_TYPE_EVENT_DATA_SURFACE_PREEDIT: MimiStructureType = 144;
pub const MIMI_TYPE_EVENT_DATA_SURFACE_DELETE_SURROUNDING: MimiStructureType = 145;
pub const MIMI_TYPE_EVENT_DATA_SURFACE_POINTER_MOVED: MimiStructureType = 146;
pub const MIMI_TYPE_EVENT_DATA_SURFACE_POINTER_LEFT: MimiStructureType = 147;
pub const MIMI_TYPE_EVENT_DATA_SURFACE_BUTTON: MimiStructureType = 148;
pub const MIMI_TYPE_EVENT_DATA_SURFACE_SCROLL: MimiStructureType = 149;
pub const MIMI_TYPE_EVENT_DATA_SURFACE_MOTION: MimiStructureType = 150;
pub const MIMI_TYPE_EVENT_DATA_SURFACE_RAW_MOTION: MimiStructureType = 151;
pub const MIMI_TYPE_EVENT_DATA_POINTER_LOCK_ENDED: MimiStructureType = 152;
pub const MIMI_TYPE_EVENT_DATA_KEYBOARD_GRAB_ENDED: MimiStructureType = 153;
pub const MIMI_TYPE_EVENT_DATA_ALERT_ANSWERED: MimiStructureType = 200;
pub const MIMI_TYPE_EVENT_DATA_FILE_DIALOG_ANSWERED: MimiStructureType = 201;
pub const MIMI_TYPE_EVENT_DATA_CLIPBOARD_TEXT_RECEIVED: MimiStructureType = 202;
pub const MIMI_TYPE_EVENT_DATA_REQUEST_FINISHED: MimiStructureType = 203;
pub const MIMI_TYPE_EVENT_DATA_TIMER_FIRED: MimiStructureType = 300;
pub const MIMI_TYPE_EVENT_DATA_POSTED: MimiStructureType = 301;
pub const MIMI_TYPE_EVENT_DATA_LANGUAGE_CHANGED: MimiStructureType = 302;
pub const MIMI_TYPE_EVENT_DATA_NOTIFICATION_ACTIVATED: MimiStructureType = 303;
pub const MIMI_TYPE_EVENT_DATA_REOPENED: MimiStructureType = 304;
pub const MIMI_TYPE_EVENT_DATA_INSTANCE_ENDED: MimiStructureType = 305;

/// How a window's size follows its content.
pub type MimiWindowSizing = i32;
/// `size.width` wide, and as tall as its content when it shows: the
/// default, as Rust's `Window` is.
pub const MIMI_WINDOW_SIZING_FIT_CONTENT_HEIGHT: MimiWindowSizing = 0;
/// `size` is its content's size; the user may resize it.
pub const MIMI_WINDOW_SIZING_FIXED: MimiWindowSizing = 1;
/// `size.width` wide, and as tall as its content, always, as a dialog.
pub const MIMI_WINDOW_SIZING_FOLLOW_CONTENT_HEIGHT: MimiWindowSizing = 2;
/// As `FOLLOW_CONTENT_HEIGHT` until the user resizes it.
pub const MIMI_WINDOW_SIZING_FOLLOW_CONTENT_HEIGHT_UNTIL_RESIZED: MimiWindowSizing = 3;
/// `size` is a fraction of the screen's work area, each side above 0 and
/// at most 1.
pub const MIMI_WINDOW_SIZING_SCREEN_FRACTION: MimiWindowSizing = 4;

/// Whom a modal window blocks.
pub type MimiModality = i32;
/// The owner window: a sheet on macOS. Without an owner, the app.
pub const MIMI_MODALITY_OWNER: MimiModality = 0;
/// The whole app.
pub const MIMI_MODALITY_APPLICATION: MimiModality = 1;

/// The accessibility actions a drawn widget takes, each sent as
/// `MIMI_TYPE_EVENT_DATA_DRAWN_ACTION`.
pub type MimiDrawnActionFlags = MimiFlags64;
/// Its primary action: press, toggle.
pub const MIMI_DRAWN_ACTION_ACTIVATE_BIT: MimiDrawnActionFlags = 0x1;
/// Step its value up or down: a slider, a rating.
pub const MIMI_DRAWN_ACTION_INCREMENT_BIT: MimiDrawnActionFlags = 0x2;
pub const MIMI_DRAWN_ACTION_DECREMENT_BIT: MimiDrawnActionFlags = 0x4;
/// Set its value to a text assistive technology gives.
pub const MIMI_DRAWN_ACTION_SET_VALUE_BIT: MimiDrawnActionFlags = 0x8;

/// `MimiDrawnCreateInfo`'s flags: none yet.
pub type MimiDrawnCreateFlags = MimiFlags64;

/// How the instance starts.
pub type MimiInstanceCreateFlags = MimiFlags64;
/// One process per app id and user session: launching it again hands the
/// launch to the running one, and the new one ends.
pub const MIMI_INSTANCE_CREATE_SINGLE_INSTANCE_BIT: MimiInstanceCreateFlags = 0x1;
/// It keeps running while no window is open, until `mimiRequestExit`.
pub const MIMI_INSTANCE_CREATE_RUNS_WITHOUT_WINDOWS_BIT: MimiInstanceCreateFlags = 0x2;
/// The host owns the loop: the platform starts as the instance is made,
/// and the host's loop turns it, the platform's own (a GTK, Qt or AppKit
/// app hosting the windows) or its code through `mimiPumpEvents`.
/// `mimiRunInstance` isn't called. Not with
/// `MIMI_INSTANCE_CREATE_SINGLE_INSTANCE_BIT`: the host's app is the
/// instance. As a run does, it ends when its last window goes, and at
/// once if it has none when `INSTANCE_READY`'s callback returns: a host
/// that makes its windows later, or only shows dialogs or a tray, adds
/// `MIMI_INSTANCE_CREATE_RUNS_WITHOUT_WINDOWS_BIT` and ends it with
/// `mimiRequestExit` or `mimiDestroyInstance`.
pub const MIMI_INSTANCE_CREATE_EMBEDDED_BIT: MimiInstanceCreateFlags = 0x4;

/// How serious a message is; as flags, which ones the messenger hears.
pub type MimiDebugMessageSeverityFlags = MimiFlags64;
pub const MIMI_DEBUG_MESSAGE_SEVERITY_VERBOSE_BIT: MimiDebugMessageSeverityFlags = 0x1;
pub const MIMI_DEBUG_MESSAGE_SEVERITY_INFO_BIT: MimiDebugMessageSeverityFlags = 0x10;
pub const MIMI_DEBUG_MESSAGE_SEVERITY_WARNING_BIT: MimiDebugMessageSeverityFlags = 0x100;
/// A call failed.
pub const MIMI_DEBUG_MESSAGE_SEVERITY_ERROR_BIT: MimiDebugMessageSeverityFlags = 0x1000;

/// Toolkits, as flags: which an app may run on.
pub type MimiToolkitFlags = MimiFlags64;
pub const MIMI_TOOLKIT_APPKIT_BIT: MimiToolkitFlags = 0x1;
pub const MIMI_TOOLKIT_WINUI_BIT: MimiToolkitFlags = 0x2;
pub const MIMI_TOOLKIT_GTK_BIT: MimiToolkitFlags = 0x4;
pub const MIMI_TOOLKIT_QT_BIT: MimiToolkitFlags = 0x8;
pub const MIMI_TOOLKIT_WIN32_BIT: MimiToolkitFlags = 0x10;

/// Which of `MimiNumberFormat`'s fields are given: those left out are the
/// default, as Fluent's `NUMBER()` options left out are. Other bits are
/// refused, so a field added later is never read by mistake.
pub type MimiNumberFormatFlags = MimiFlags64;
pub const MIMI_NUMBER_FORMAT_STYLE_BIT: MimiNumberFormatFlags = 0x1;
pub const MIMI_NUMBER_FORMAT_USE_GROUPING_BIT: MimiNumberFormatFlags = 0x2;
pub const MIMI_NUMBER_FORMAT_MINIMUM_INTEGER_DIGITS_BIT: MimiNumberFormatFlags = 0x4;
pub const MIMI_NUMBER_FORMAT_MINIMUM_FRACTION_DIGITS_BIT: MimiNumberFormatFlags = 0x8;
pub const MIMI_NUMBER_FORMAT_MAXIMUM_FRACTION_DIGITS_BIT: MimiNumberFormatFlags = 0x10;
pub const MIMI_NUMBER_FORMAT_MINIMUM_SIGNIFICANT_DIGITS_BIT: MimiNumberFormatFlags = 0x20;
pub const MIMI_NUMBER_FORMAT_MAXIMUM_SIGNIFICANT_DIGITS_BIT: MimiNumberFormatFlags = 0x40;

/// Reserved: 0.
pub type MimiDateTimeFormatFlags = MimiFlags64;

/// Which of a `MimiLayoutInfo`'s fields to apply.
pub type MimiLayoutFlags = MimiFlags64;
pub const MIMI_LAYOUT_DIRECTION_BIT: MimiLayoutFlags = 0x1;
pub const MIMI_LAYOUT_WRAP_BIT: MimiLayoutFlags = 0x2;
/// `gap` between rows and between columns.
pub const MIMI_LAYOUT_GAP_BIT: MimiLayoutFlags = 0x4;
pub const MIMI_LAYOUT_ROW_GAP_BIT: MimiLayoutFlags = 0x8;
pub const MIMI_LAYOUT_COLUMN_GAP_BIT: MimiLayoutFlags = 0x10;
pub const MIMI_LAYOUT_PADDING_BIT: MimiLayoutFlags = 0x20;
pub const MIMI_LAYOUT_MARGIN_BIT: MimiLayoutFlags = 0x40;
pub const MIMI_LAYOUT_WIDTH_BIT: MimiLayoutFlags = 0x80;
pub const MIMI_LAYOUT_HEIGHT_BIT: MimiLayoutFlags = 0x100;
pub const MIMI_LAYOUT_MIN_WIDTH_BIT: MimiLayoutFlags = 0x200;
pub const MIMI_LAYOUT_MIN_HEIGHT_BIT: MimiLayoutFlags = 0x400;
pub const MIMI_LAYOUT_MAX_WIDTH_BIT: MimiLayoutFlags = 0x800;
pub const MIMI_LAYOUT_MAX_HEIGHT_BIT: MimiLayoutFlags = 0x1000;
pub const MIMI_LAYOUT_BASIS_BIT: MimiLayoutFlags = 0x2000;
pub const MIMI_LAYOUT_GROW_BIT: MimiLayoutFlags = 0x4000;
pub const MIMI_LAYOUT_SHRINK_BIT: MimiLayoutFlags = 0x8000;
pub const MIMI_LAYOUT_ALIGN_ITEMS_BIT: MimiLayoutFlags = 0x10000;
pub const MIMI_LAYOUT_ALIGN_SELF_BIT: MimiLayoutFlags = 0x20000;
pub const MIMI_LAYOUT_JUSTIFY_CONTENT_BIT: MimiLayoutFlags = 0x40000;
/// `position` and `inset`.
pub const MIMI_LAYOUT_POSITION_BIT: MimiLayoutFlags = 0x80000;
/// `gridRowCount` and `gridRows`: makes it a grid.
pub const MIMI_LAYOUT_GRID_ROWS_BIT: MimiLayoutFlags = 0x100000;
/// `gridColumnCount` and `gridColumns`: makes it a grid.
pub const MIMI_LAYOUT_GRID_COLUMNS_BIT: MimiLayoutFlags = 0x200000;
/// `hidden`: a hidden node takes no room, and keeps its layout for when it
/// shows again.
pub const MIMI_LAYOUT_HIDDEN_BIT: MimiLayoutFlags = 0x400000;
/// `gridRow`: the grid rows a child of a grid takes.
pub const MIMI_LAYOUT_GRID_ROW_BIT: MimiLayoutFlags = 0x800000;
/// `gridColumn`: the grid columns a child of a grid takes.
pub const MIMI_LAYOUT_GRID_COLUMN_BIT: MimiLayoutFlags = 0x1000000;
/// `aspectRatio`: its width over its height, kept as it's laid out.
pub const MIMI_LAYOUT_ASPECT_RATIO_BIT: MimiLayoutFlags = 0x2000000;
/// `justifySelf`: where a grid's child sits across its cell.
pub const MIMI_LAYOUT_JUSTIFY_SELF_BIT: MimiLayoutFlags = 0x4000000;
/// `display`: a flex box, a grid or a block.
pub const MIMI_LAYOUT_DISPLAY_BIT: MimiLayoutFlags = 0x8000000;
/// `alignContent`: where a wrapped flex box's lines go across it.
pub const MIMI_LAYOUT_ALIGN_CONTENT_BIT: MimiLayoutFlags = 0x10000000;

/// `MimiTrayInfo`'s flags: none yet.
pub type MimiTrayFlags = MimiFlags64;

/// What a node takes dropped on it.
pub type MimiFileDropFlags = MimiFlags64;
pub const MIMI_FILE_DROP_FOLDERS_BIT: MimiFileDropFlags = 0x1;
/// Any file, whatever its extension.
pub const MIMI_FILE_DROP_ANY_FILE_BIT: MimiFileDropFlags = 0x2;

/// `MimiNodeCreateInfo`'s flags: none yet.
pub type MimiNodeCreateFlags = MimiFlags64;

/// `MimiScrollViewCreateInfo`'s flags: none yet.
pub type MimiScrollViewCreateFlags = MimiFlags64;

/// `MimiExtensionRegistrationInfo`'s flags: none yet.
pub type MimiExtensionRegistrationFlags = MimiFlags64;

/// The modifiers a shortcut holds down: a new modifier is a new bit.
pub type MimiShortcutModifierFlags = MimiFlags64;
/// ⌘ on macOS, Ctrl elsewhere.
pub const MIMI_SHORTCUT_MODIFIER_PRIMARY_BIT: MimiShortcutModifierFlags = 0x1;
pub const MIMI_SHORTCUT_MODIFIER_SHIFT_BIT: MimiShortcutModifierFlags = 0x2;
/// ⌥ on macOS, Alt elsewhere.
pub const MIMI_SHORTCUT_MODIFIER_ALT_BIT: MimiShortcutModifierFlags = 0x4;

/// `MimiAlertInfo`'s flags: none yet.
pub type MimiAlertFlags = MimiFlags64;

/// How an open dialog asks.
pub type MimiOpenFileDialogFlags = MimiFlags64;
/// Folders, not files.
pub const MIMI_OPEN_FILE_DIALOG_FOLDERS_BIT: MimiOpenFileDialogFlags = 0x1;
/// More than one.
pub const MIMI_OPEN_FILE_DIALOG_MULTIPLE_BIT: MimiOpenFileDialogFlags = 0x2;

/// `MimiSaveFileDialogInfo`'s flags: none yet.
pub type MimiSaveFileDialogFlags = MimiFlags64;

/// `MimiLaunchInfo`'s flags: none yet.
pub type MimiLaunchFlags = MimiFlags64;

/// `MimiTrashInfo`'s flags: none yet.
pub type MimiTrashFlags = MimiFlags64;

/// `MimiNotificationInfo`'s flags: none yet.
pub type MimiNotificationFlags = MimiFlags64;

/// `MimiRequestCreateInfo`'s flags: none yet.
pub type MimiRequestCreateFlags = MimiFlags64;

/// Where a list's or tree's rows can be dragged to, within it.
pub type MimiRowMoveFlags = MimiFlags64;
/// Onto another row (into a folder, say).
pub const MIMI_ROW_MOVE_ONTO_ROWS_BIT: MimiRowMoveFlags = 0x1;
/// Between rows (to reorder them).
pub const MIMI_ROW_MOVE_BETWEEN_ROWS_BIT: MimiRowMoveFlags = 0x2;

/// How a list, table or tree is made beyond its rows: the bits of its
/// create info's `flags`.
pub type MimiRowsCreateFlags = MimiFlags64;
/// Rows that come, go or move just take their places, with no animation:
/// for rows set again whole (a refresh), which the platform would animate
/// each time. Only WinUI's lists animate rows (sliding and fading in); the
/// other platforms' show them so already. On WinUI it's a tweak of the
/// list's (`mitsuami::winui::without_item_animations`), which a tweak the
/// app sets on it (`mimiSetWinUiTweakROP`) replaces.
pub const MIMI_ROWS_CREATE_NO_ROW_ANIMATIONS_BIT: MimiRowsCreateFlags = 0x1;

/// The modifier keys held with an input event. `META` is Command on macOS,
/// the Super (Windows) key elsewhere.
pub type MimiKeyModifierFlags = MimiFlags64;
pub const MIMI_KEY_MODIFIER_SHIFT_BIT: MimiKeyModifierFlags = 0x1;
pub const MIMI_KEY_MODIFIER_CONTROL_BIT: MimiKeyModifierFlags = 0x2;
pub const MIMI_KEY_MODIFIER_ALT_BIT: MimiKeyModifierFlags = 0x4;
pub const MIMI_KEY_MODIFIER_META_BIT: MimiKeyModifierFlags = 0x8;

/// What a table's column does.
pub type MimiTableColumnFlags = MimiFlags64;
/// It takes the room the table has past its columns' widths, shared with
/// the other columns that do: a file's name, say.
pub const MIMI_TABLE_COLUMN_EXPAND_BIT: MimiTableColumnFlags = 0x1;
/// Its cells fill their row, without the platform's padding: as wide as
/// the column and as high as the row (a commit graph whose lines join from
/// row to row).
pub const MIMI_TABLE_COLUMN_FILLS_ROW_BIT: MimiTableColumnFlags = 0x2;
/// Pressing its header sorts the table by it:
/// `MIMI_TYPE_EVENT_DATA_TABLE_SORT_CHANGED`.
pub const MIMI_TABLE_COLUMN_SORTABLE_BIT: MimiTableColumnFlags = 0x4;

/// How a timer runs.
pub type MimiTimerCreateFlags = MimiFlags64;
/// It fires every interval until destroyed, not once.
pub const MIMI_TIMER_CREATE_REPEAT_BIT: MimiTimerCreateFlags = 0x1;

/// What a tree's row does.
pub type MimiTreeItemFlags = MimiFlags64;
/// It opens (a folder, empty or with children not read yet), with the
/// platform's disclosure; without, it never does (a file).
pub const MIMI_TREE_ITEM_OPENS_BIT: MimiTreeItemFlags = 0x1;

/// How a window is made.
pub type MimiWindowCreateFlags = MimiFlags64;
/// The window goes as soon as the user asks to close it, instead of staying
/// until the app destroys it.
pub const MIMI_WINDOW_CREATE_DESTROY_ON_CLOSE_BIT: MimiWindowCreateFlags = 0x1;

/// Draws a drawn widget, at `size`, onto `canvas` with `mimiCanvas*` calls,
/// the only calls it may make: others fail with
/// `MIMI_ERROR_CALL_ORDER_INVALID`. Called whenever the platform needs a
/// frame: its size or the platform's look changed, or `mimiRedraw` asked.
/// `userData` is the widget's.
pub type PFN_mimiDrawCallback =
    Option<unsafe extern "C" fn(node: MimiNode, canvas: MimiCanvas, size: MimiExtent2Df, userData: *mut c_void)>;

/// A node's listener, called with each event about a node before the
/// app's callback is: what made a control out of nodes (an extension)
/// follows them with it, as the app follows its own with `userData`. It
/// may make the calls the event callback may. Strings and arrays in the
/// event live until it returns.
pub type PFN_mimiNodeListener =
    Option<unsafe extern "C" fn(event: *const MimiEventDataBaseHeader, userData: *mut c_void)>;

/// Called with each event, on the instance's thread: see
/// `MimiEventDataBaseHeader`. The event and what it points to live until
/// it returns.
pub type PFN_mimiEventCallback =
    Option<unsafe extern "C" fn(event: *const MimiEventDataBaseHeader, userData: *mut c_void)>;

/// Called with each message, on whichever thread the call it's about was
/// made: it must make no `mimi*` calls.
pub type PFN_mimiDebugMessengerCallback = Option<
    unsafe extern "C" fn(
        messageSeverity: MimiDebugMessageSeverityFlags,
        callbackData: *const MimiDebugMessengerCallbackData,
        userData: *mut c_void,
    ),
>;

/// Any function, type-erased, as `mimiGetInstanceProcAddr` gives it: cast
/// it to the function's own `PFN_`.
pub type PFN_mimiVoidFunction = Option<unsafe extern "C" fn()>;

/// Builds a row's content as the platform shows it: make nodes in `row`
/// (as `parent`), which is the list's own container for it, and set their
/// properties. Calls that change rows, destroy nodes, turn the loop or
/// end the instance fail with `MIMI_ERROR_CALL_ORDER_INVALID`, and so does
/// putting the list, or what holds it, in the row. `row` stays the list's:
/// it can't be destroyed or moved. It has no parent yet: the list places
/// it once the callback returns, so `mimiGetParent` gives
/// `MIMI_NULL_HANDLE` for it here; `list` is its list. When the platform
/// lets the row go, it and everything in it are destroyed, each node
/// sending `NODE_DESTROYED`. `userData` is the list's.
pub type PFN_mimiBuildRowCallback =
    Option<unsafe extern "C" fn(list: MimiNode, row: MimiNode, key: MimiRowKey, userData: *mut c_void)>;

/// Called as an instance that enabled a plug-in's extension ends
/// (`MimiExtensionRegistrationInfo::pfnInstanceEnding`).
pub type PFN_mimiInstanceEnding = Option<unsafe extern "C" fn(instance: MimiInstance)>;

/// A function by name, as `mimiGetInstanceProcAddr` gives one, for a
/// plug-in: with `MIMI_NULL_HANDLE` it gives every core function, not
/// only those that need no instance, as a plug-in is loaded before there
/// is one and its functions are called with nothing but a node. With an
/// instance, those and the functions of the extensions it enabled.
pub type PFN_mimiGetProcAddr = Option<
    unsafe extern "C" fn(
        instance: MimiInstance,
        name: *const c_char,
        function: *mut PFN_mimiVoidFunction,
    ) -> MimiResult,
>;

/// What a plug-in's library exports as `mimiExtensionMain`: called once
/// as the library is loaded. It keeps `loadInfo->pfnGetProcAddr`
/// and calls `mimiRegisterExtension` for each extension it holds. What it
/// returns but `MIMI_SUCCESS` fails the load. `loadInfo` lives until it
/// returns.
pub type PFN_mimiExtensionMain = Option<unsafe extern "C" fn(loadInfo: *const MimiExtensionLoadInfo) -> MimiResult>;

/// Called when a request `mimiCreateRequest` made is cancelled (by the
/// app, the end of its node, or of the instance), before its cancelled
/// answer is sent: what waits for it stops. It must not answer it.
pub type PFN_mimiRequestCancelled = Option<unsafe extern "C" fn(request: MimiRequest, extensionData: *mut c_void)>;

/// Builds a cell's content as the platform shows its row, as
/// `PFN_mimiBuildRowCallback` builds a list's row: `cell` is the table's
/// own container for it, and `column` its column's index. `userData` is
/// the table's.
pub type PFN_mimiBuildCellCallback =
    Option<unsafe extern "C" fn(table: MimiNode, cell: MimiNode, key: MimiRowKey, column: u32, userData: *mut c_void)>;

/// Called on the instance's thread with what `mimiPostCallback` was
/// given. It may make the calls the event callback may.
pub type PFN_mimiPostedCallback = Option<unsafe extern "C" fn(userData: *mut c_void)>;

/// What `mimiCreateDrawn` makes. Chain a `MimiLayoutInfo` on `next` to lay it
/// out from the start.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiDrawnCreateInfo {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// Reserved: 0.
    pub flags: MimiDrawnCreateFlags,
    pub parent: MimiNode,
    /// Given back in its events and to `pfnDraw`.
    pub userData: *mut c_void,
    /// Its natural size, in points, which its layout may change.
    pub size: MimiExtent2Df,
    /// The accessibility actions it takes. Its role, label and value are
    /// any node's: `mimiSetA11yRole`, `MIMI_TEXT_PROPERTY_A11Y_*`.
    pub actionFlags: MimiDrawnActionFlags,
    /// Required.
    pub pfnDraw: PFN_mimiDrawCallback,
}

impl Default for MimiDrawnCreateInfo {
    fn default() -> MimiDrawnCreateInfo {
        MimiDrawnCreateInfo { r#type: MIMI_TYPE_DRAWN_CREATE_INFO, ..unsafe { core::mem::zeroed() } }
    }
}

/// The pointer's primary button went down or up on a drawn widget:
/// `position` is in its own points, from its top left.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataDrawnPointer {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub kind: MimiPointerKind,
    pub position: MimiOffset2Df,
}

impl Default for MimiEventDataDrawnPointer {
    fn default() -> MimiEventDataDrawnPointer {
        MimiEventDataDrawnPointer { r#type: MIMI_TYPE_EVENT_DATA_DRAWN_POINTER, ..unsafe { core::mem::zeroed() } }
    }
}

/// Assistive technology asked a drawn widget for one of the actions it
/// takes: `value` is the text for `MIMI_DRAWN_ACTION_SET_VALUE`, NULL
/// otherwise, and lives until the callback returns.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataDrawnAction {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub action: MimiDrawnAction,
    pub value: *const c_char,
}

impl Default for MimiEventDataDrawnAction {
    fn default() -> MimiEventDataDrawnAction {
        MimiEventDataDrawnAction { r#type: MIMI_TYPE_EVENT_DATA_DRAWN_ACTION, ..unsafe { core::mem::zeroed() } }
    }
}

/// One step of a path, in the widget's points.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiPathElement {
    pub verb: MimiPathVerb,
    pub points: [MimiOffset2Df; 3],
}

impl Default for MimiPathElement {
    fn default() -> MimiPathElement {
        MimiPathElement { ..unsafe { core::mem::zeroed() } }
    }
}

/// What every event starts with: switch on `type`, then cast to the event's
/// own struct (`MIMI_TYPE_EVENT_DATA_CLICKED`: `MimiEventDataClicked`).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataBaseHeader {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
}

impl Default for MimiEventDataBaseHeader {
    fn default() -> MimiEventDataBaseHeader {
        MimiEventDataBaseHeader { ..unsafe { core::mem::zeroed() } }
    }
}

/// The instance has started: make the windows. The first event.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataInstanceReady {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub instance: MimiInstance,
}

impl Default for MimiEventDataInstanceReady {
    fn default() -> MimiEventDataInstanceReady {
        MimiEventDataInstanceReady { r#type: MIMI_TYPE_EVENT_DATA_INSTANCE_READY, ..unsafe { core::mem::zeroed() } }
    }
}

/// An embedded instance's app is done: its last window closed, or
/// `mimiRequestExit`. Every node has sent `NODE_DESTROYED` and its other
/// calls fail now: destroy it, which may be done in this callback. The
/// last event. A running instance's end is `mimiRunInstance` returning.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataInstanceEnded {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub instance: MimiInstance,
}

impl Default for MimiEventDataInstanceEnded {
    fn default() -> MimiEventDataInstanceEnded {
        MimiEventDataInstanceEnded { r#type: MIMI_TYPE_EVENT_DATA_INSTANCE_ENDED, ..unsafe { core::mem::zeroed() } }
    }
}

/// How every event about a node starts: after `type` and `next`, the node
/// and its `userData` (what it was made with, or what `mimiSetNodeUserData`
/// set since). `mimiGetEventNode` gives it for any
/// event, so an app that keeps an object per node sends each event to its
/// object without a case per event type.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataNodeHeader {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// The node the event is about; `MIMI_NULL_HANDLE` in an event about
    /// none.
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
}

impl Default for MimiEventDataNodeHeader {
    fn default() -> MimiEventDataNodeHeader {
        MimiEventDataNodeHeader { ..unsafe { core::mem::zeroed() } }
    }
}

/// How every answer to a request starts: after `type` and `next`, the
/// request, the `userData` it was made with, and how it ended.
/// `mimiGetEventRequest` gives it for any event, so an app or binding that
/// keeps what waits for each request finds it without a case per answer,
/// an extension's answers too.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataRequestHeader {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// The request answered; `MIMI_NULL_HANDLE` in an event that answers
    /// none.
    pub request: MimiRequest,
    /// The `userData` the request was made with.
    pub userData: *mut c_void,
    pub outcome: MimiRequestOutcome,
}

impl Default for MimiEventDataRequestHeader {
    fn default() -> MimiEventDataRequestHeader {
        MimiEventDataRequestHeader { ..unsafe { core::mem::zeroed() } }
    }
}

/// A node is gone: destroyed by the app, with its parent, or with the
/// instance. The last event that names it: free its `nodeUserData`
/// here. It comes after the call or the turn that destroyed it, and once
/// a node is destroyed it's the only event about it the app gets.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataNodeDestroyed {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    /// The instance it was of, which `mimiGetNodeInstance` can't give for
    /// a node that's gone: for undoing what the node's code set on it (a
    /// menu bar, a tray).
    pub instance: MimiInstance,
}

impl Default for MimiEventDataNodeDestroyed {
    fn default() -> MimiEventDataNodeDestroyed {
        MimiEventDataNodeDestroyed { r#type: MIMI_TYPE_EVENT_DATA_NODE_DESTROYED, ..unsafe { core::mem::zeroed() } }
    }
}

/// A button, a toggle button or a container that reports clicks
/// (`MIMI_BOOL_PROPERTY_CLICKABLE`) was clicked.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataClicked {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
}

impl Default for MimiEventDataClicked {
    fn default() -> MimiEventDataClicked {
        MimiEventDataClicked { r#type: MIMI_TYPE_EVENT_DATA_CLICKED, ..unsafe { core::mem::zeroed() } }
    }
}

/// A container that reports it (`MIMI_BOOL_PROPERTY_DOUBLE_CLICKABLE`)
/// was double-clicked.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataDoubleClicked {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
}

impl Default for MimiEventDataDoubleClicked {
    fn default() -> MimiEventDataDoubleClicked {
        MimiEventDataDoubleClicked { r#type: MIMI_TYPE_EVENT_DATA_DOUBLE_CLICKED, ..unsafe { core::mem::zeroed() } }
    }
}

/// The user changed a text field's text.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataTextChanged {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub text: *const c_char,
}

impl Default for MimiEventDataTextChanged {
    fn default() -> MimiEventDataTextChanged {
        MimiEventDataTextChanged { r#type: MIMI_TYPE_EVENT_DATA_TEXT_CHANGED, ..unsafe { core::mem::zeroed() } }
    }
}

/// The user turned a checkbox, a switch or a toggle button on or off.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataToggled {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub checked: MimiBool32,
}

impl Default for MimiEventDataToggled {
    fn default() -> MimiEventDataToggled {
        MimiEventDataToggled { r#type: MIMI_TYPE_EVENT_DATA_TOGGLED, ..unsafe { core::mem::zeroed() } }
    }
}

/// The user changed a slider's or a number field's value.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataNumberChanged {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub value: f64,
}

impl Default for MimiEventDataNumberChanged {
    fn default() -> MimiEventDataNumberChanged {
        MimiEventDataNumberChanged { r#type: MIMI_TYPE_EVENT_DATA_NUMBER_CHANGED, ..unsafe { core::mem::zeroed() } }
    }
}

/// The user chose an option of a drop-down or a radio group, a tab, a
/// document tab, or a sidebar's item: `index` is which (a sidebar's counts
/// its items across its sections). Not sent for the app's own
/// `MIMI_INDEX_PROPERTY_SELECTED`. A sidebar with no item chosen when its
/// window shows may send it for its first item on GTK, which focuses a
/// window's first control as it shows it, and a list that takes focus
/// selects the row focus lands on, as the user's choice: the app hears it
/// as one.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataSelectionChanged {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub index: u32,
}

impl Default for MimiEventDataSelectionChanged {
    fn default() -> MimiEventDataSelectionChanged {
        MimiEventDataSelectionChanged {
            r#type: MIMI_TYPE_EVENT_DATA_SELECTION_CHANGED,
            ..unsafe { core::mem::zeroed() }
        }
    }
}

/// The user chose a colour in a colour well.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataColorChanged {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub color: MimiColor,
}

impl Default for MimiEventDataColorChanged {
    fn default() -> MimiEventDataColorChanged {
        MimiEventDataColorChanged { r#type: MIMI_TYPE_EVENT_DATA_COLOR_CHANGED, ..unsafe { core::mem::zeroed() } }
    }
}

/// Return in a text field.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataSubmitted {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
}

impl Default for MimiEventDataSubmitted {
    fn default() -> MimiEventDataSubmitted {
        MimiEventDataSubmitted { r#type: MIMI_TYPE_EVENT_DATA_SUBMITTED, ..unsafe { core::mem::zeroed() } }
    }
}

/// A search field searches, when its platform does: `text` is what for.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataSearched {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub text: *const c_char,
}

impl Default for MimiEventDataSearched {
    fn default() -> MimiEventDataSearched {
        MimiEventDataSearched { r#type: MIMI_TYPE_EVENT_DATA_SEARCHED, ..unsafe { core::mem::zeroed() } }
    }
}

/// The user picked a search field's suggestion: `index` is which.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataSuggestionChosen {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub index: u32,
}

impl Default for MimiEventDataSuggestionChosen {
    fn default() -> MimiEventDataSuggestionChosen {
        MimiEventDataSuggestionChosen {
            r#type: MIMI_TYPE_EVENT_DATA_SUGGESTION_CHOSEN,
            ..unsafe { core::mem::zeroed() }
        }
    }
}

/// The node took the keyboard focus, or lost it.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataFocusChanged {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub focused: MimiBool32,
}

impl Default for MimiEventDataFocusChanged {
    fn default() -> MimiEventDataFocusChanged {
        MimiEventDataFocusChanged { r#type: MIMI_TYPE_EVENT_DATA_FOCUS_CHANGED, ..unsafe { core::mem::zeroed() } }
    }
}

/// The pointer came over a container that reports it
/// (`MIMI_BOOL_PROPERTY_REPORTS_HOVER`), or left.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataHoverChanged {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub hovered: MimiBool32,
}

impl Default for MimiEventDataHoverChanged {
    fn default() -> MimiEventDataHoverChanged {
        MimiEventDataHoverChanged { r#type: MIMI_TYPE_EVENT_DATA_HOVER_CHANGED, ..unsafe { core::mem::zeroed() } }
    }
}

/// A key the node takes (`mimiSetKeys`) was pressed: `index` is its
/// place in the list the app gave.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataKeyPressed {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub index: u32,
}

impl Default for MimiEventDataKeyPressed {
    fn default() -> MimiEventDataKeyPressed {
        MimiEventDataKeyPressed { r#type: MIMI_TYPE_EVENT_DATA_KEY_PRESSED, ..unsafe { core::mem::zeroed() } }
    }
}

/// A scroll view's offset changed, by the user or `mimiScrollTo`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataScrolled {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub offset: MimiOffset2Df,
}

impl Default for MimiEventDataScrolled {
    fn default() -> MimiEventDataScrolled {
        MimiEventDataScrolled { r#type: MIMI_TYPE_EVENT_DATA_SCROLLED, ..unsafe { core::mem::zeroed() } }
    }
}

/// The user dismissed a popover (a click outside it, Escape), or it
/// showed.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataPopoverShownChanged {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub shown: MimiBool32,
}

impl Default for MimiEventDataPopoverShownChanged {
    fn default() -> MimiEventDataPopoverShownChanged {
        MimiEventDataPopoverShownChanged {
            r#type: MIMI_TYPE_EVENT_DATA_POPOVER_SHOWN_CHANGED,
            ..unsafe { core::mem::zeroed() }
        }
    }
}

/// The user asked to close a document tab: `index` is which. It stays
/// until the app takes it away.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataTabCloseRequested {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub index: u32,
}

impl Default for MimiEventDataTabCloseRequested {
    fn default() -> MimiEventDataTabCloseRequested {
        MimiEventDataTabCloseRequested {
            r#type: MIMI_TYPE_EVENT_DATA_TAB_CLOSE_REQUESTED,
            ..unsafe { core::mem::zeroed() }
        }
    }
}

/// The user moved a document tab from `fromIndex` to `toIndex`. It's
/// shown there already, and the titles and the chosen tab follow.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataTabMoved {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub fromIndex: u32,
    pub toIndex: u32,
}

impl Default for MimiEventDataTabMoved {
    fn default() -> MimiEventDataTabMoved {
        MimiEventDataTabMoved { r#type: MIMI_TYPE_EVENT_DATA_TAB_MOVED, ..unsafe { core::mem::zeroed() } }
    }
}

/// The user asked for a new document tab.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataNewTabRequested {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
}

impl Default for MimiEventDataNewTabRequested {
    fn default() -> MimiEventDataNewTabRequested {
        MimiEventDataNewTabRequested {
            r#type: MIMI_TYPE_EVENT_DATA_NEW_TAB_REQUESTED,
            ..unsafe { core::mem::zeroed() }
        }
    }
}

/// The user asked to close a window: its close button, Escape on a
/// modal one, quitting. It stays until the app destroys it, unless it
/// was made with `MIMI_WINDOW_CREATE_DESTROY_ON_CLOSE_BIT`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataWindowCloseRequested {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
}

impl Default for MimiEventDataWindowCloseRequested {
    fn default() -> MimiEventDataWindowCloseRequested {
        MimiEventDataWindowCloseRequested {
            r#type: MIMI_TYPE_EVENT_DATA_WINDOW_CLOSE_REQUESTED,
            ..unsafe { core::mem::zeroed() }
        }
    }
}

/// A window's content was resized, by the user or the platform.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataWindowResized {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub size: MimiExtent2Df,
}

impl Default for MimiEventDataWindowResized {
    fn default() -> MimiEventDataWindowResized {
        MimiEventDataWindowResized { r#type: MIMI_TYPE_EVENT_DATA_WINDOW_RESIZED, ..unsafe { core::mem::zeroed() } }
    }
}

/// A window became the active one, taking keys, or stopped being it.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataWindowActiveChanged {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub active: MimiBool32,
}

impl Default for MimiEventDataWindowActiveChanged {
    fn default() -> MimiEventDataWindowActiveChanged {
        MimiEventDataWindowActiveChanged {
            r#type: MIMI_TYPE_EVENT_DATA_WINDOW_ACTIVE_CHANGED,
            ..unsafe { core::mem::zeroed() }
        }
    }
}

/// The user or the platform put a window in full screen or took it
/// out; not sent for the app's own `MIMI_BOOL_PROPERTY_FULL_SCREEN`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataWindowFullScreenChanged {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub fullScreen: MimiBool32,
}

impl Default for MimiEventDataWindowFullScreenChanged {
    fn default() -> MimiEventDataWindowFullScreenChanged {
        MimiEventDataWindowFullScreenChanged {
            r#type: MIMI_TYPE_EVENT_DATA_WINDOW_FULL_SCREEN_CHANGED,
            ..unsafe { core::mem::zeroed() }
        }
    }
}

/// The user or the platform maximized a window or restored it; not sent
/// for the app's own `MIMI_BOOL_PROPERTY_MAXIMIZED`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataWindowMaximizedChanged {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub maximized: MimiBool32,
}

impl Default for MimiEventDataWindowMaximizedChanged {
    fn default() -> MimiEventDataWindowMaximizedChanged {
        MimiEventDataWindowMaximizedChanged {
            r#type: MIMI_TYPE_EVENT_DATA_WINDOW_MAXIMIZED_CHANGED,
            ..unsafe { core::mem::zeroed() }
        }
    }
}

/// A window's restored frame changed, as it showed or as the user moved
/// or resized it: what `mimiGetWindowFrame` gives.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataWindowFrameChanged {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub frame: MimiRect2Df,
    pub hasPosition: MimiBool32,
}

impl Default for MimiEventDataWindowFrameChanged {
    fn default() -> MimiEventDataWindowFrameChanged {
        MimiEventDataWindowFrameChanged {
            r#type: MIMI_TYPE_EVENT_DATA_WINDOW_FRAME_CHANGED,
            ..unsafe { core::mem::zeroed() }
        }
    }
}

/// A node that reports it (`MIMI_BOOL_PROPERTY_REPORTS_SIZE`) was laid out at
/// another size: sent once when the property is set, then on each change.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataNodeResized {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub size: MimiExtent2Df,
}

impl Default for MimiEventDataNodeResized {
    fn default() -> MimiEventDataNodeResized {
        MimiEventDataNodeResized { r#type: MIMI_TYPE_EVENT_DATA_NODE_RESIZED, ..unsafe { core::mem::zeroed() } }
    }
}

/// The user chose a menu item: by a click or its shortcut. `node` is the node
/// whose context menu or button menu it was, the sidebar whose item's, the
/// window whose menu bar, or `MIMI_NULL_HANDLE` for the app's menu bar and
/// the tray. `menu` says which of them: each has its own ids.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataMenuItemChosen {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub menu: MimiMenuTarget,
    /// The `id` the item was given.
    pub itemId: u32,
}

impl Default for MimiEventDataMenuItemChosen {
    fn default() -> MimiEventDataMenuItemChosen {
        MimiEventDataMenuItemChosen { r#type: MIMI_TYPE_EVENT_DATA_MENU_ITEM_CHOSEN, ..unsafe { core::mem::zeroed() } }
    }
}

/// A menu the app builds as it opens (`MIMI_BOOL_PROPERTY_BUILDS_CONTEXT_MENU`, `…_BUTTON_MENU`) is
/// opening: set it with `mimiSetMenu` before returning, and that's the menu
/// shown.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataMenuOpening {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub menu: MimiMenuTarget,
}

impl Default for MimiEventDataMenuOpening {
    fn default() -> MimiEventDataMenuOpening {
        MimiEventDataMenuOpening { r#type: MIMI_TYPE_EVENT_DATA_MENU_OPENING, ..unsafe { core::mem::zeroed() } }
    }
}

/// Files or folders were dropped on a node that takes them (`mimiSetFileDrop`).
/// The paths live until the callback returns.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataFilesDropped {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub pathCount: u32,
    /// Paths in the platform's own encoding, not necessarily UTF-8: on
    /// Unix their bytes, on Windows WTF-8.
    pub paths: *const *const c_char,
}

impl Default for MimiEventDataFilesDropped {
    fn default() -> MimiEventDataFilesDropped {
        MimiEventDataFilesDropped { r#type: MIMI_TYPE_EVENT_DATA_FILES_DROPPED, ..unsafe { core::mem::zeroed() } }
    }
}

/// Files the node takes are over it, or have left.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataFileDropHoverChanged {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub hovering: MimiBool32,
}

impl Default for MimiEventDataFileDropHoverChanged {
    fn default() -> MimiEventDataFileDropHoverChanged {
        MimiEventDataFileDropHoverChanged {
            r#type: MIMI_TYPE_EVENT_DATA_FILE_DROP_HOVER_CHANGED,
            ..unsafe { core::mem::zeroed() }
        }
    }
}

/// The user showed or hid a window's sidebar (where the platform lets them,
/// a toggle or a drag); not sent for the app's own
/// `MIMI_BOOL_PROPERTY_SIDEBAR_SHOWN`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataSidebarShownChanged {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub shown: MimiBool32,
}

impl Default for MimiEventDataSidebarShownChanged {
    fn default() -> MimiEventDataSidebarShownChanged {
        MimiEventDataSidebarShownChanged {
            r#type: MIMI_TYPE_EVENT_DATA_SIDEBAR_SHOWN_CHANGED,
            ..unsafe { core::mem::zeroed() }
        }
    }
}

/// The user activated a sidebar's item (a double-click, or Return) where
/// the platform's sidebars have it: `index` counts its items across its
/// sections. Choosing one is `MIMI_TYPE_EVENT_DATA_SELECTION_CHANGED`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataSidebarItemActivated {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub index: u32,
}

impl Default for MimiEventDataSidebarItemActivated {
    fn default() -> MimiEventDataSidebarItemActivated {
        MimiEventDataSidebarItemActivated {
            r#type: MIMI_TYPE_EVENT_DATA_SIDEBAR_ITEM_ACTIVATED,
            ..unsafe { core::mem::zeroed() }
        }
    }
}

/// An alert was answered: `buttonIndex` is the button chosen. With
/// `MIMI_REQUEST_OUTCOME_CANCELLED` (cancelled by the app, or the instance
/// ended first), it's 0.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataAlertAnswered {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// The request answered: its handle ends with this event.
    pub request: MimiRequest,
    /// The `userData` the request was made with.
    pub userData: *mut c_void,
    pub outcome: MimiRequestOutcome,
    pub buttonIndex: u32,
}

impl Default for MimiEventDataAlertAnswered {
    fn default() -> MimiEventDataAlertAnswered {
        MimiEventDataAlertAnswered { r#type: MIMI_TYPE_EVENT_DATA_ALERT_ANSWERED, ..unsafe { core::mem::zeroed() } }
    }
}

/// An open or save dialog was answered: the paths chosen, none if the user
/// cancelled (`MIMI_REQUEST_OUTCOME_CANCELLED`). They live until the callback
/// returns.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataFileDialogAnswered {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// The request answered: its handle ends with this event.
    pub request: MimiRequest,
    /// The `userData` the request was made with.
    pub userData: *mut c_void,
    pub outcome: MimiRequestOutcome,
    pub pathCount: u32,
    /// Paths in the platform's own encoding, not necessarily UTF-8: on
    /// Unix their bytes, on Windows WTF-8.
    pub paths: *const *const c_char,
}

impl Default for MimiEventDataFileDialogAnswered {
    fn default() -> MimiEventDataFileDialogAnswered {
        MimiEventDataFileDialogAnswered {
            r#type: MIMI_TYPE_EVENT_DATA_FILE_DIALOG_ANSWERED,
            ..unsafe { core::mem::zeroed() }
        }
    }
}

/// The clipboard's text, as `mimiRequestClipboardText` asked: NULL if it holds
/// none.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataClipboardTextReceived {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// The request answered: its handle ends with this event.
    pub request: MimiRequest,
    /// The `userData` the request was made with.
    pub userData: *mut c_void,
    pub outcome: MimiRequestOutcome,
    pub text: *const c_char,
}

impl Default for MimiEventDataClipboardTextReceived {
    fn default() -> MimiEventDataClipboardTextReceived {
        MimiEventDataClipboardTextReceived {
            r#type: MIMI_TYPE_EVENT_DATA_CLIPBOARD_TEXT_RECEIVED,
            ..unsafe { core::mem::zeroed() }
        }
    }
}

/// A launch, a move to the trash, a notification or a capture is done:
/// `outcome` says how, and with `MIMI_REQUEST_OUTCOME_FAILED`, `message` why.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataRequestFinished {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// The request answered: its handle ends with this event.
    pub request: MimiRequest,
    /// The `userData` the request was made with.
    pub userData: *mut c_void,
    /// How it went.
    pub outcome: MimiRequestOutcome,
    /// Which kind of request it was.
    pub requestType: MimiRequestType,
    /// With `MIMI_REQUEST_OUTCOME_FAILED`, why; else NULL.
    pub message: *const c_char,
}

impl Default for MimiEventDataRequestFinished {
    fn default() -> MimiEventDataRequestFinished {
        MimiEventDataRequestFinished { r#type: MIMI_TYPE_EVENT_DATA_REQUEST_FINISHED, ..unsafe { core::mem::zeroed() } }
    }
}

/// A timer's time came.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataTimerFired {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub timer: MimiTimer,
    /// The `userData` the timer was made with.
    pub userData: *mut c_void,
}

impl Default for MimiEventDataTimerFired {
    fn default() -> MimiEventDataTimerFired {
        MimiEventDataTimerFired { r#type: MIMI_TYPE_EVENT_DATA_TIMER_FIRED, ..unsafe { core::mem::zeroed() } }
    }
}

/// What `mimiPostEvent` posted, from whichever thread, now on the instance's.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataPosted {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// The `userData` it was posted with.
    pub userData: *mut c_void,
}

impl Default for MimiEventDataPosted {
    fn default() -> MimiEventDataPosted {
        MimiEventDataPosted { r#type: MIMI_TYPE_EVENT_DATA_POSTED, ..unsafe { core::mem::zeroed() } }
    }
}

/// The app's language changed, or its translations did: translate what's
/// shown again. `language` is a BCP 47 tag.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataLanguageChanged {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub language: *const c_char,
}

impl Default for MimiEventDataLanguageChanged {
    fn default() -> MimiEventDataLanguageChanged {
        MimiEventDataLanguageChanged { r#type: MIMI_TYPE_EVENT_DATA_LANGUAGE_CHANGED, ..unsafe { core::mem::zeroed() } }
    }
}

/// The user clicked a notification the app showed: `id` is the id it was shown
/// with.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataNotificationActivated {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub id: *const c_char,
}

impl Default for MimiEventDataNotificationActivated {
    fn default() -> MimiEventDataNotificationActivated {
        MimiEventDataNotificationActivated {
            r#type: MIMI_TYPE_EVENT_DATA_NOTIFICATION_ACTIVATED,
            ..unsafe { core::mem::zeroed() }
        }
    }
}

/// The app was launched again while it runs as a single instance
/// (`MIMI_INSTANCE_CREATE_SINGLE_INSTANCE_BIT`), or asked to open files: the
/// new launch's arguments and the files, which live until the callback returns.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataReopened {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub argumentCount: u32,
    /// In the platform's own encoding, as paths are, not necessarily
    /// UTF-8: a file's name in an argument needn't be (on Unix their
    /// bytes, on Windows WTF-8). Text, not paths: a binding gives them as
    /// its language gives a program's own arguments, as they are.
    pub arguments: *const *const c_char,
    pub fileCount: u32,
    /// Paths in the platform's own encoding, not necessarily UTF-8: on
    /// Unix their bytes, on Windows WTF-8.
    pub files: *const *const c_char,
    /// The folder the new launch was started in, which relative files and
    /// arguments are from; NULL where the platform doesn't say.
    pub workingDirectory: *const c_char,
}

impl Default for MimiEventDataReopened {
    fn default() -> MimiEventDataReopened {
        MimiEventDataReopened { r#type: MIMI_TYPE_EVENT_DATA_REOPENED, ..unsafe { core::mem::zeroed() } }
    }
}

/// Pixels in memory for `mimiSetImagePixels`: straight (not premultiplied)
/// RGBA8, top row first.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiImagePixels {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub width: u32,
    pub height: u32,
    /// Bytes from one row's start to the next's; 0: `width * 4`, rows
    /// packed. More skips the rest of each row, so a part of a larger
    /// image needs no copy.
    pub rowPitch: u32,
    /// Pixels to a point; 0: 1. An image made at its window's scale
    /// factor is shown pixel for pixel.
    pub scale: f32,
    pub data: *const u8,
}

impl Default for MimiImagePixels {
    fn default() -> MimiImagePixels {
        MimiImagePixels { r#type: MIMI_TYPE_IMAGE_PIXELS, ..unsafe { core::mem::zeroed() } }
    }
}

/// The app, as the platform knows it.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiApplicationInfo {
    /// Its id, reverse-DNS (`com.example.App`); NULL: none.
    pub id: *const c_char,
    /// Its name, as the platform shows it; NULL: the executable's.
    pub name: *const c_char,
    /// The API version the app was written for: `MIMI_CURRENT_API_VERSION`.
    pub apiVersion: MimiVersion,
}

impl Default for MimiApplicationInfo {
    fn default() -> MimiApplicationInfo {
        MimiApplicationInfo { ..unsafe { core::mem::zeroed() } }
    }
}

/// What `mimiCreateInstance` makes. Chain a `MimiDebugMessengerCreateInfo`
/// on `next` to hear about errors, creating the instance's own included.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiInstanceCreateInfo {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub flags: MimiInstanceCreateFlags,
    pub applicationInfo: MimiApplicationInfo,
    /// Its icon in the user's icon theme, by name, as Linux apps give
    /// theirs; `iconFile` where there's no theme. NULL: none.
    pub iconName: *const c_char,
    /// Its icon, an image file. NULL: none.
    pub iconFile: *const c_char,
    pub enabledExtensionCount: u32,
    pub enabledExtensionNames: *const *const c_char,
    /// Hears every event, as it happens: required. Events reach the app
    /// only this way, in every mode.
    pub pfnEventCallback: PFN_mimiEventCallback,
    /// Passed to `pfnEventCallback`.
    pub userData: *mut c_void,
}

impl Default for MimiInstanceCreateInfo {
    fn default() -> MimiInstanceCreateInfo {
        MimiInstanceCreateInfo { r#type: MIMI_TYPE_INSTANCE_CREATE_INFO, ..unsafe { core::mem::zeroed() } }
    }
}

/// A message, for the messenger's callback. It and its strings live until
/// the callback returns.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiDebugMessengerCallbackData {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// What was found, which never changes meaning while the words of
    /// `message` may: `"MIMI-SetTextProperty-kind"`. Silence a message, or
    /// assert on one in a test, by its id.
    pub messageId: *const c_char,
    /// The function the message is about (`"mimiCreateNode"`).
    pub functionName: *const c_char,
    pub message: *const c_char,
    /// What the function returned: `MIMI_SUCCESS` for a warning.
    pub result: MimiResult,
    /// The node the message is about; `MIMI_NULL_HANDLE`: none.
    pub node: MimiNode,
    /// That node's name, from `mimiSetNodeDebugName`; NULL: none.
    pub nodeName: *const c_char,
}

impl Default for MimiDebugMessengerCallbackData {
    fn default() -> MimiDebugMessengerCallbackData {
        MimiDebugMessengerCallbackData {
            r#type: MIMI_TYPE_DEBUG_MESSENGER_CALLBACK_DATA,
            ..unsafe { core::mem::zeroed() }
        }
    }
}

/// Where the library's messages go, for the instance's life; chained on
/// `MimiInstanceCreateInfo`. Without one, warnings and errors go to stderr.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiDebugMessengerCreateInfo {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// Which severities it hears; 0: warnings and errors.
    pub messageSeverities: MimiDebugMessageSeverityFlags,
    pub pfnUserCallback: PFN_mimiDebugMessengerCallback,
    pub userData: *mut c_void,
}

impl Default for MimiDebugMessengerCreateInfo {
    fn default() -> MimiDebugMessengerCreateInfo {
        MimiDebugMessengerCreateInfo { r#type: MIMI_TYPE_DEBUG_MESSENGER_CREATE_INFO, ..unsafe { core::mem::zeroed() } }
    }
}

/// The toolkits the app may run on, chained on `MimiInstanceCreateInfo`:
/// for a library built with both of a platform's (`gtk-kde`,
/// `win32-fallback`) whose app doesn't work well on one. The toolkit is
/// chosen among them as the instance is made, and `MITSUAMI_BACKEND`
/// naming another is ignored, with a warning. A platform's only toolkit,
/// macOS's or a build's, must be among them too: list every platform's
/// the app ships on. Without it, or with none set, any.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiToolkitSelectionInfo {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub allowedToolkits: MimiToolkitFlags,
}

impl Default for MimiToolkitSelectionInfo {
    fn default() -> MimiToolkitSelectionInfo {
        MimiToolkitSelectionInfo { r#type: MIMI_TYPE_TOOLKIT_SELECTION_INFO, ..unsafe { core::mem::zeroed() } }
    }
}

/// An extension this library has.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiExtensionProperties {
    pub r#type: MimiStructureType,
    pub next: *mut c_void,
    pub extensionName: [c_char; MIMI_MAX_EXTENSION_NAME_SIZE],
    pub extensionVersion: u32,
}

impl Default for MimiExtensionProperties {
    fn default() -> MimiExtensionProperties {
        MimiExtensionProperties { r#type: MIMI_TYPE_EXTENSION_PROPERTIES, ..unsafe { core::mem::zeroed() } }
    }
}

/// A language's translations: Fluent source, as in a `.ftl` file.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiLocale {
    /// Its BCP 47 tag (`en-US`, `pt-BR`).
    pub language: *const c_char,
    pub source: *const c_char,
}

impl Default for MimiLocale {
    fn default() -> MimiLocale {
        MimiLocale { ..unsafe { core::mem::zeroed() } }
    }
}

/// A translation's argument: `{ $name }` in the Fluent message.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiTranslationArg {
    pub name: *const c_char,
    pub argType: MimiTranslationArgType,
    /// For `MIMI_TRANSLATION_ARG_TYPE_STRING`.
    pub string: *const c_char,
    /// For `NUMBER` and `DATE`.
    pub number: f64,
}

impl Default for MimiTranslationArg {
    fn default() -> MimiTranslationArg {
        MimiTranslationArg { ..unsafe { core::mem::zeroed() } }
    }
}

/// How `mimiFormatNumber` writes a number: Fluent's `NUMBER()` options,
/// which are ECMAScript `Intl.NumberFormat`'s. Each platform does what its
/// own formatter can of them. A mask of 0 is a plain decimal, grouped.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiNumberFormat {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub mask: MimiNumberFormatFlags,
    pub style: MimiNumberStyle,
    /// For `MIMI_NUMBER_STYLE_CURRENCY`: its ISO 4217 code (`EUR`).
    pub currency: *const c_char,
    pub currencyDisplay: MimiCurrencyDisplay,
    /// Separators between groups of digits, where the region has them.
    pub useGrouping: MimiBool32,
    /// 1 to 21.
    pub minimumIntegerDigits: u32,
    /// 0 to 100, no more than the maximum. The fraction digits left out
    /// are the style's own (a decimal's 0 to 3, a currency's cents), which
    /// the defaults here are a decimal's.
    pub minimumFractionDigits: u32,
    /// 0 to 100.
    pub maximumFractionDigits: u32,
    /// 1 to 21, no more than the maximum: significant digits, in place of
    /// the fraction digits when either is given.
    pub minimumSignificantDigits: u32,
    /// 1 to 21.
    pub maximumSignificantDigits: u32,
}

impl Default for MimiNumberFormat {
    fn default() -> MimiNumberFormat {
        MimiNumberFormat { r#type: MIMI_TYPE_NUMBER_FORMAT, ..unsafe { core::mem::zeroed() } }
    }
}

/// How `mimiFormatDateTime` writes a moment: Fluent's `DATETIME()`
/// `dateStyle` and `timeStyle`. Each platform maps them to the styles it
/// has. Neither: the date, short.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiDateTimeFormat {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub flags: MimiDateTimeFormatFlags,
    pub dateStyle: MimiDateTimeStyle,
    pub timeStyle: MimiDateTimeStyle,
}

impl Default for MimiDateTimeFormat {
    fn default() -> MimiDateTimeFormat {
        MimiDateTimeFormat { r#type: MIMI_TYPE_DATE_TIME_FORMAT, ..unsafe { core::mem::zeroed() } }
    }
}

/// A length: `mimiLengthPoints(8)`, `mimiLengthSpacing(MIMI_SPACING_MD)`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiLength {
    pub unit: MimiLengthUnit,
    pub value: f32,
}

impl Default for MimiLength {
    fn default() -> MimiLength {
        MimiLength { ..unsafe { core::mem::zeroed() } }
    }
}

/// Each side of a box, by where text starts and ends, so they follow the
/// text's direction.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEdges {
    pub top: MimiLength,
    pub end: MimiLength,
    pub bottom: MimiLength,
    pub start: MimiLength,
}

impl Default for MimiEdges {
    fn default() -> MimiEdges {
        MimiEdges { ..unsafe { core::mem::zeroed() } }
    }
}

/// A grid track's size: between `min` and `max`. `{fr, fr}` is a plain
/// `1fr`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiTrack {
    pub min: MimiLength,
    pub max: MimiLength,
}

impl Default for MimiTrack {
    fn default() -> MimiTrack {
        MimiTrack { ..unsafe { core::mem::zeroed() } }
    }
}

/// Where a grid's child goes along one of its axes, as CSS's `grid-row`
/// and `grid-column`: from line `start` (1 is the first; a negative one
/// counts from the end; 0: where the grid's flow puts it), across `span`
/// tracks (0: one).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiGridPlacement {
    pub start: i32,
    pub span: u32,
}

impl Default for MimiGridPlacement {
    fn default() -> MimiGridPlacement {
        MimiGridPlacement { ..unsafe { core::mem::zeroed() } }
    }
}

/// Part of a node's layout: the fields `mask` names, as flexbox and CSS
/// grid have them. Fields it doesn't name are left as they were, and
/// aren't read. Chained on a `MimiNodeCreateInfo`, the node is made with
/// it.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiLayoutInfo {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub mask: MimiLayoutFlags,
    pub direction: MimiLayoutDirection,
    pub wrap: MimiBool32,
    pub gap: MimiLength,
    pub rowGap: MimiLength,
    pub columnGap: MimiLength,
    pub padding: MimiEdges,
    pub margin: MimiEdges,
    pub width: MimiLength,
    pub height: MimiLength,
    pub minWidth: MimiLength,
    pub minHeight: MimiLength,
    pub maxWidth: MimiLength,
    pub maxHeight: MimiLength,
    pub basis: MimiLength,
    /// How much of the free space it takes; nodes start at 0.
    pub grow: f32,
    /// How much it gives up when space is short; nodes start at 1.
    pub shrink: f32,
    pub alignItems: MimiAlign,
    pub alignSelf: MimiAlign,
    pub justifyContent: MimiJustify,
    pub position: MimiPosition,
    pub inset: MimiEdges,
    /// A node is a grid while it has tracks, its rows' or its columns':
    /// none for both makes it a flex box again.
    pub gridRowCount: u32,
    pub gridRows: *const MimiTrack,
    pub gridColumnCount: u32,
    pub gridColumns: *const MimiTrack,
    pub hidden: MimiBool32,
    pub gridRow: MimiGridPlacement,
    pub gridColumn: MimiGridPlacement,
    /// Its width over its height (16/9: 1.78), which a side the layout
    /// leaves free follows; 0: none.
    pub aspectRatio: f32,
    /// In a grid's cell, where it sits along the row (`alignSelf` is
    /// along the column).
    pub justifySelf: MimiAlign,
    /// How it lays out its children. Setting a grid's tracks makes it a
    /// grid too, and none left a flex box again.
    pub display: MimiDisplay,
    /// Where a wrapped flex box's lines go across it, and the room between
    /// them.
    pub alignContent: MimiJustify,
}

impl Default for MimiLayoutInfo {
    fn default() -> MimiLayoutInfo {
        MimiLayoutInfo { r#type: MIMI_TYPE_LAYOUT_INFO, ..unsafe { core::mem::zeroed() } }
    }
}

/// What `mimiCreateList` makes. Chain a `MimiLayoutInfo` on `next` to lay it
/// out from the start.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiListCreateInfo {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// The node it's appended to as it's made; `MIMI_NULL_HANDLE`: in no
    /// tree yet.
    pub parent: MimiNode,
    /// Given back in its events and to `pfnBuildRow`.
    pub userData: *mut c_void,
    /// Where the user can drag rows within it; 0: rows don't move.
    pub moveFlags: MimiRowMoveFlags,
    /// `MIMI_ROWS_CREATE_*` bits.
    pub flags: MimiRowsCreateFlags,
    /// How high its rows are, about, in points, for the platform to size
    /// its scroll bar and scroll far without building the rows between
    /// (a history of thousands); 0: the platform's guess.
    pub estimatedRowHeight: f32,
    /// Required.
    pub pfnBuildRow: PFN_mimiBuildRowCallback,
}

impl Default for MimiListCreateInfo {
    fn default() -> MimiListCreateInfo {
        MimiListCreateInfo { r#type: MIMI_TYPE_LIST_CREATE_INFO, ..unsafe { core::mem::zeroed() } }
    }
}

/// One entry of a menu, in a flat list. It has a `type` and `next`, as
/// every struct that describes something does, so an item can grow (an
/// icon) by a struct chained on it.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiMenuItem {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// An item's or a submenu's title.
    pub title: *const c_char,
    pub kind: MimiMenuItemKind,
    /// What choosing the item reports, in `MIMI_TYPE_EVENT_DATA_MENU_ITEM_CHOSEN`.
    pub id: u32,
    pub check: MimiMenuCheck,
    pub role: MimiMenuRole,
    /// Its shortcut, shown in the menu (in a menu bar it also chooses the
    /// item); a zeroed one (`MIMI_KEY_CHARACTER`, character 0) is none.
    pub shortcut: MimiShortcut,
    pub disabled: MimiBool32,
}

impl Default for MimiMenuItem {
    fn default() -> MimiMenuItem {
        MimiMenuItem { r#type: MIMI_TYPE_MENU_ITEM, ..unsafe { core::mem::zeroed() } }
    }
}

/// The tray icon: `mimiSetTray`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiTrayInfo {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// Reserved: 0.
    pub flags: MimiTrayFlags,
    pub title: *const c_char,
    /// Its icon in the user's icon theme, by name; `iconFile` where there's
    /// no theme.
    pub iconName: *const c_char,
    pub iconFile: *const c_char,
    pub tooltip: *const c_char,
    pub itemCount: u32,
    pub items: *const MimiMenuItem,
    /// The bytes of an image file (PNG everywhere, others where the
    /// platform reads them), as the app embeds it, for `iconFile`'s place.
    pub iconDataSize: u32,
    pub iconData: *const u8,
    /// An image for dark backgrounds, where the platform wants one (a
    /// file); `darkIconData` its bytes. Neither: the icon above everywhere.
    pub darkIconFile: *const c_char,
    pub darkIconDataSize: u32,
    pub darkIconData: *const u8,
}

impl Default for MimiTrayInfo {
    fn default() -> MimiTrayInfo {
        MimiTrayInfo { r#type: MIMI_TYPE_TRAY_INFO, ..unsafe { core::mem::zeroed() } }
    }
}

/// What a container takes dropped on it from the platform's file manager.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiFileDropInfo {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub flags: MimiFileDropFlags,
    /// Files with these extensions (without the dot), unless
    /// `MIMI_FILE_DROP_ANY_FILE_BIT` takes any.
    pub extensionCount: u32,
    pub extensions: *const *const c_char,
}

impl Default for MimiFileDropInfo {
    fn default() -> MimiFileDropInfo {
        MimiFileDropInfo { r#type: MIMI_TYPE_FILE_DROP_INFO, ..unsafe { core::mem::zeroed() } }
    }
}

/// What `mimiCreateNode` makes. Chain a `MimiLayoutInfo` on `next` to lay it
/// out from the start, and give it a `parent` to put it in its place: a
/// tree built top-down takes one call per node.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiNodeCreateInfo {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// Reserved: 0.
    pub flags: MimiNodeCreateFlags,
    pub kind: MimiNodeKind,
    /// The node it's appended to as it's made, as `mimiAppendChildren`
    /// would; `MIMI_NULL_HANDLE`: in no tree yet.
    pub parent: MimiNode,
    /// Given back in its events.
    pub userData: *mut c_void,
    /// Its text, for kinds that have one: a text's text; a button's, a
    /// checkbox's or a switch's label; a text field's
    /// value; a group's title; an icon's name in the platform's set; a file
    /// icon's file. NULL for other kinds.
    pub text: *const c_char,
}

impl Default for MimiNodeCreateInfo {
    fn default() -> MimiNodeCreateInfo {
        MimiNodeCreateInfo { r#type: MIMI_TYPE_NODE_CREATE_INFO, ..unsafe { core::mem::zeroed() } }
    }
}

/// What `mimiCreateScrollView` makes: the scroll view and its content.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiScrollViewCreateInfo {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// Reserved: 0.
    pub flags: MimiScrollViewCreateFlags,
    pub axes: MimiScrollAxes,
    /// The node the scroll view is appended to as it's made;
    /// `MIMI_NULL_HANDLE`: in no tree yet.
    pub parent: MimiNode,
    /// Given back in the scroll view's events.
    pub userData: *mut c_void,
    /// Given back in its content's events.
    pub contentUserData: *mut c_void,
}

impl Default for MimiScrollViewCreateInfo {
    fn default() -> MimiScrollViewCreateInfo {
        MimiScrollViewCreateInfo { r#type: MIMI_TYPE_SCROLL_VIEW_CREATE_INFO, ..unsafe { core::mem::zeroed() } }
    }
}

/// A function an extension adds, as `mimiGetInstanceProcAddr` gives it to
/// an instance that enabled the extension.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiExtensionFunction {
    /// Its name, ending in the extension's tag (`"mimiCreateChartACME"`).
    pub name: *const c_char,
    pub pfnFunction: PFN_mimiVoidFunction,
}

impl Default for MimiExtensionFunction {
    fn default() -> MimiExtensionFunction {
        MimiExtensionFunction { ..unsafe { core::mem::zeroed() } }
    }
}

/// What `mimiRegisterExtension` registers: an extension a plug-in holds.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiExtensionRegistrationInfo {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// Reserved: 0.
    pub flags: MimiExtensionRegistrationFlags,
    /// The API version the plug-in was written against
    /// (`MIMI_CURRENT_API_VERSION`): the newest it calls.
    pub apiVersion: MimiVersion,
    /// `MIMI_<TAG>_<name>`, as the registry reserves it, or with a tag
    /// that starts with `X` for a number nobody reserved.
    pub extensionName: *const c_char,
    /// Its own version, which `mimiEnumerateInstanceExtensionProperties`
    /// gives.
    pub extensionVersion: u32,
    /// Its number: its values are `1000000000 + (number - 1) * 1000` and
    /// the 999 after. The one the registry reserved for its name, or one
    /// of `MIMI_ADHOC_EXTENSION_NUMBER_FIRST` to `…_LAST`.
    pub extensionNumber: u32,
    pub requiredExtensionCount: u32,
    /// The extensions that must be enabled with it.
    pub requiredExtensionNames: *const *const c_char,
    pub functionCount: u32,
    pub functions: *const MimiExtensionFunction,
    pub usedExtensionCount: u32,
    /// The extensions it builds on where the library has them, which an
    /// instance that enables it enables with it: what differs by
    /// platform (a GPU surface's handles), so the app needn't know which.
    /// One the library hasn't is passed over.
    pub usedExtensionNames: *const *const c_char,
    /// Called as each instance that enabled it ends, by its run ending or
    /// by `mimiDestroyInstance`, once: before the library answers its
    /// waiting requests and tells its node listeners their nodes ended,
    /// so the plug-in can let go of what it keeps for that instance. Its
    /// calls still work then.
    pub pfnInstanceEnding: PFN_mimiInstanceEnding,
}

impl Default for MimiExtensionRegistrationInfo {
    fn default() -> MimiExtensionRegistrationInfo {
        MimiExtensionRegistrationInfo {
            r#type: MIMI_TYPE_EXTENSION_REGISTRATION_INFO,
            ..unsafe { core::mem::zeroed() }
        }
    }
}

/// What a plug-in's `mimiExtensionMain` is given: the library that loads
/// it.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiExtensionLoadInfo {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// The library's API version (`mimiGetApiVersion`): a plug-in that
    /// needs a newer one fails its load.
    pub apiVersion: MimiVersion,
    /// How the plug-in gets the API's functions. It links no `mimi*`
    /// function: it gets each through this, so it works in any library
    /// that has the API, whatever its name.
    pub pfnGetProcAddr: PFN_mimiGetProcAddr,
}

impl Default for MimiExtensionLoadInfo {
    fn default() -> MimiExtensionLoadInfo {
        MimiExtensionLoadInfo { r#type: MIMI_TYPE_EXTENSION_LOAD_INFO, ..unsafe { core::mem::zeroed() } }
    }
}

/// A colour: one of the platform's (`semantic`), or a fixed one.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiColor {
    pub semantic: MimiSemanticColor,
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Default for MimiColor {
    fn default() -> MimiColor {
        MimiColor { ..unsafe { core::mem::zeroed() } }
    }
}

/// A key and its modifiers. Complete by definition, so it has no `type`:
/// a modifier to come is a bit in `modifiers`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiShortcut {
    pub key: MimiKey,
    /// The character, for `MIMI_KEY_CHARACTER` (a Unicode code point); the
    /// number, for `MIMI_KEY_FUNCTION`.
    pub character: u32,
    pub modifiers: MimiShortcutModifierFlags,
}

impl Default for MimiShortcut {
    fn default() -> MimiShortcut {
        MimiShortcut { ..unsafe { core::mem::zeroed() } }
    }
}

/// Distances in from each side of a box, in points, by where text starts
/// and ends.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiInsets {
    pub top: f32,
    pub end: f32,
    pub bottom: f32,
    pub start: f32,
}

impl Default for MimiInsets {
    fn default() -> MimiInsets {
        MimiInsets { ..unsafe { core::mem::zeroed() } }
    }
}

/// What the platform sizes and shows things by now, as the Rust API's
/// widgets read it: for what the app draws or lays out itself to match
/// (a drawn widget as tall as a line of body text). Font sizes are in
/// points, the scale in pixels to a point. The app sets `type`; what's
/// chained on `next` is filled in too, as metrics come.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiPlatformMetrics {
    pub r#type: MimiStructureType,
    pub next: *mut c_void,
    pub scaleFactor: f32,
    /// Each text style's font size: `MIMI_TEXT_STYLE_BODY`'s, and so on.
    pub bodySize: f32,
    pub largeTitleSize: f32,
    pub titleSize: f32,
    pub headlineSize: f32,
    pub calloutSize: f32,
    pub captionSize: f32,
    pub monospaceSize: f32,
    /// The user's settings: dark mode, more contrast, less motion.
    pub darkMode: MimiBool32,
    pub highContrast: MimiBool32,
    pub reducedMotion: MimiBool32,
    /// The spacing scale, in points: what `MIMI_LENGTH_UNIT_SPACING`'s
    /// `MIMI_SPACING_XS` to `MIMI_SPACING_XL`, and `MIMI_SPACING_INDENT`,
    /// are on this platform.
    pub spacingXs: f32,
    pub spacingSm: f32,
    pub spacingMd: f32,
    pub spacingLg: f32,
    pub spacingXl: f32,
    pub spacingIndent: f32,
    /// Where a tab view, a group without a title, one with a title and a
    /// text area put their content, from their edges, in points; `start`
    /// is the left.
    pub tabInsets: MimiInsets,
    pub groupInsets: MimiInsets,
    pub titledGroupInsets: MimiInsets,
    pub textAreaInsets: MimiInsets,
    /// A split's divider's thickness, in points.
    pub splitDivider: f32,
}

impl Default for MimiPlatformMetrics {
    fn default() -> MimiPlatformMetrics {
        MimiPlatformMetrics { r#type: MIMI_TYPE_PLATFORM_METRICS, ..unsafe { core::mem::zeroed() } }
    }
}

/// One of an alert's buttons.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiAlertButton {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub title: *const c_char,
    /// It destroys something (Delete): drawn so where the platform's alerts
    /// draw one. At most one button is.
    pub destructive: MimiBool32,
}

impl Default for MimiAlertButton {
    fn default() -> MimiAlertButton {
        MimiAlertButton { r#type: MIMI_TYPE_ALERT_BUTTON, ..unsafe { core::mem::zeroed() } }
    }
}

/// What `mimiShowAlert` shows.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiAlertInfo {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// Reserved: 0.
    pub flags: MimiAlertFlags,
    /// The window it shows on; `MIMI_NULL_HANDLE`: the focused one.
    pub window: MimiNode,
    /// Given back in its answer.
    pub userData: *mut c_void,
    pub title: *const c_char,
    pub message: *const c_char,
    pub style: MimiAlertStyle,
    /// In order of importance, the first the default. None: the platform's
    /// OK.
    pub buttonCount: u32,
    pub buttons: *const MimiAlertButton,
}

impl Default for MimiAlertInfo {
    fn default() -> MimiAlertInfo {
        MimiAlertInfo { r#type: MIMI_TYPE_ALERT_INFO, ..unsafe { core::mem::zeroed() } }
    }
}

/// A kind of file a dialog offers: its name, and its extensions (without
/// the dot); none: every file, as an "All files" choice.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiFileFilter {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub name: *const c_char,
    pub extensionCount: u32,
    pub extensions: *const *const c_char,
}

impl Default for MimiFileFilter {
    fn default() -> MimiFileFilter {
        MimiFileFilter { r#type: MIMI_TYPE_FILE_FILTER, ..unsafe { core::mem::zeroed() } }
    }
}

/// What `mimiShowOpenFileDialog` asks for.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiOpenFileDialogInfo {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub window: MimiNode,
    pub userData: *mut c_void,
    pub flags: MimiOpenFileDialogFlags,
    pub title: *const c_char,
    /// Where it starts, if it's there: a path in the platform's own
    /// encoding (on Unix its bytes, on Windows WTF-8).
    pub startFolder: *const c_char,
    /// The kinds of file it offers, the first chosen to start with.
    pub filterCount: u32,
    pub filters: *const MimiFileFilter,
}

impl Default for MimiOpenFileDialogInfo {
    fn default() -> MimiOpenFileDialogInfo {
        MimiOpenFileDialogInfo { r#type: MIMI_TYPE_OPEN_FILE_DIALOG_INFO, ..unsafe { core::mem::zeroed() } }
    }
}

/// What `mimiShowSaveFileDialog` asks for.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiSaveFileDialogInfo {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// Reserved: 0.
    pub flags: MimiSaveFileDialogFlags,
    pub window: MimiNode,
    pub userData: *mut c_void,
    pub title: *const c_char,
    /// The name it suggests.
    pub name: *const c_char,
    /// Where it starts, if it's there: a path in the platform's own
    /// encoding (on Unix its bytes, on Windows WTF-8).
    pub startFolder: *const c_char,
    /// The kinds of file it offers to save as, the first chosen to start
    /// with.
    pub filterCount: u32,
    pub filters: *const MimiFileFilter,
}

impl Default for MimiSaveFileDialogInfo {
    fn default() -> MimiSaveFileDialogInfo {
        MimiSaveFileDialogInfo { r#type: MIMI_TYPE_SAVE_FILE_DIALOG_INFO, ..unsafe { core::mem::zeroed() } }
    }
}

/// What `mimiLaunch` opens.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiLaunchInfo {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// Reserved: 0.
    pub flags: MimiLaunchFlags,
    pub window: MimiNode,
    pub userData: *mut c_void,
    pub targetType: MimiLaunchTarget,
    pub target: *const c_char,
}

impl Default for MimiLaunchInfo {
    fn default() -> MimiLaunchInfo {
        MimiLaunchInfo { r#type: MIMI_TYPE_LAUNCH_INFO, ..unsafe { core::mem::zeroed() } }
    }
}

/// What `mimiMoveToTrash` moves.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiTrashInfo {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// Reserved: 0.
    pub flags: MimiTrashFlags,
    pub window: MimiNode,
    pub userData: *mut c_void,
    pub pathCount: u32,
    /// Paths in the platform's own encoding: on Unix their bytes, on
    /// Windows WTF-8.
    pub paths: *const *const c_char,
}

impl Default for MimiTrashInfo {
    fn default() -> MimiTrashInfo {
        MimiTrashInfo { r#type: MIMI_TYPE_TRASH_INFO, ..unsafe { core::mem::zeroed() } }
    }
}

/// What `mimiShowNotification` shows.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiNotificationInfo {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// Reserved: 0.
    pub flags: MimiNotificationFlags,
    pub userData: *mut c_void,
    /// What it's known by: showing another with the same id replaces it,
    /// `mimiWithdrawNotification` takes it away, and a click on it sends
    /// `MIMI_TYPE_EVENT_DATA_NOTIFICATION_ACTIVATED` with it.
    pub id: *const c_char,
    pub title: *const c_char,
    pub body: *const c_char,
}

impl Default for MimiNotificationInfo {
    fn default() -> MimiNotificationInfo {
        MimiNotificationInfo { r#type: MIMI_TYPE_NOTIFICATION_INFO, ..unsafe { core::mem::zeroed() } }
    }
}

/// What `mimiCreateRequest` makes: a request of an extension's, answered
/// by an event of its own.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiRequestCreateInfo {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// Reserved: 0.
    pub flags: MimiRequestCreateFlags,
    /// The node the request is about: destroyed, the request is
    /// cancelled. `MIMI_NULL_HANDLE`: none.
    pub node: MimiNode,
    /// The app's, given back in the answer.
    pub userData: *mut c_void,
    /// The answer's `type`: an event of the extension's, 200 to 299 in
    /// its range.
    pub answerType: MimiStructureType,
    /// The answer's size in bytes: a cancelled answer is that many, zero
    /// after its header (`MimiEventDataRequestHeader`).
    pub answerSize: u32,
    pub pfnCancelled: PFN_mimiRequestCancelled,
    /// Given to `pfnCancelled`.
    pub extensionData: *mut c_void,
}

impl Default for MimiRequestCreateInfo {
    fn default() -> MimiRequestCreateInfo {
        MimiRequestCreateInfo { r#type: MIMI_TYPE_REQUEST_CREATE_INFO, ..unsafe { core::mem::zeroed() } }
    }
}

/// The user changed which rows are selected: all of them, in the order of
/// the rows. The keys live until the callback returns. Not sent for the
/// app's own `mimiSetRowSelection`, nor for selected rows its changes of
/// rows take out.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataRowSelectionChanged {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub rowCount: u32,
    pub rows: *const MimiRowKey,
}

impl Default for MimiEventDataRowSelectionChanged {
    fn default() -> MimiEventDataRowSelectionChanged {
        MimiEventDataRowSelectionChanged {
            r#type: MIMI_TYPE_EVENT_DATA_ROW_SELECTION_CHANGED,
            ..unsafe { core::mem::zeroed() }
        }
    }
}

/// The user activated a row: a double-click, or Return.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataRowActivated {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub row: MimiRowKey,
}

impl Default for MimiEventDataRowActivated {
    fn default() -> MimiEventDataRowActivated {
        MimiEventDataRowActivated { r#type: MIMI_TYPE_EVENT_DATA_ROW_ACTIVATED, ..unsafe { core::mem::zeroed() } }
    }
}

/// The user dragged rows within a list or tree that lets them, and dropped
/// them: the rows (the selection, when a selected row was dragged), in the
/// order they're shown, and where. Nothing moved: the app moves its rows,
/// or leaves them. The keys live until the callback returns.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataRowsMoved {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub rowCount: u32,
    pub rows: *const MimiRowKey,
    pub drop: MimiRowDrop,
    pub targetRow: MimiRowKey,
}

impl Default for MimiEventDataRowsMoved {
    fn default() -> MimiEventDataRowsMoved {
        MimiEventDataRowsMoved { r#type: MIMI_TYPE_EVENT_DATA_ROWS_MOVED, ..unsafe { core::mem::zeroed() } }
    }
}

/// One item of a sidebar.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiSidebarItem {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub title: *const c_char,
    /// Its icon in the platform's own set (an SF Symbol, a symbolic theme
    /// icon, a Segoe Fluent Icons glyph); NULL or empty: none.
    pub icon: *const c_char,
    /// A second line under the title, in the platform's secondary style;
    /// NULL or empty: none.
    pub subtitle: *const c_char,
    /// Its context menu (none: no menu), shown the platform's way on the
    /// item. Choosing an item sends `MIMI_TYPE_EVENT_DATA_MENU_ITEM_CHOSEN`
    /// from the sidebar, with `MIMI_MENU_TARGET_SIDEBAR_ITEM`: ids are
    /// unique across its items, and apart from the sidebar's own context
    /// menu's.
    pub menuItemCount: u32,
    pub menuItems: *const MimiMenuItem,
}

impl Default for MimiSidebarItem {
    fn default() -> MimiSidebarItem {
        MimiSidebarItem { r#type: MIMI_TYPE_SIDEBAR_ITEM, ..unsafe { core::mem::zeroed() } }
    }
}

/// A group of a sidebar's items, under a heading unless its title is NULL
/// or empty.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiSidebarSection {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub title: *const c_char,
    pub itemCount: u32,
    pub items: *const MimiSidebarItem,
}

impl Default for MimiSidebarSection {
    fn default() -> MimiSidebarSection {
        MimiSidebarSection { r#type: MIMI_TYPE_SIDEBAR_SECTION, ..unsafe { core::mem::zeroed() } }
    }
}

/// How large a GPU surface is, in the physical pixels a GPU surface on it
/// is configured with, and their scale (pixels to a point). Empty until
/// it's laid out.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiSurfaceSize {
    pub width: u32,
    pub height: u32,
    pub scale: f32,
}

impl Default for MimiSurfaceSize {
    fn default() -> MimiSurfaceSize {
        MimiSurfaceSize { ..unsafe { core::mem::zeroed() } }
    }
}

/// The surface exists: get its native handles (through its platform's
/// surface extension) and make the app's GPU surface on it. Sent once,
/// before any `SURFACE_RESIZED`; its size may still be empty.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataSurfaceReady {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub size: MimiSurfaceSize,
}

impl Default for MimiEventDataSurfaceReady {
    fn default() -> MimiEventDataSurfaceReady {
        MimiEventDataSurfaceReady { r#type: MIMI_TYPE_EVENT_DATA_SURFACE_READY, ..unsafe { core::mem::zeroed() } }
    }
}

/// The surface's size in pixels, or its scale, changed: configure the GPU
/// surface for it. `mimiGetSurfaceSize` gives it on any thread too.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataSurfaceResized {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub size: MimiSurfaceSize,
}

impl Default for MimiEventDataSurfaceResized {
    fn default() -> MimiEventDataSurfaceResized {
        MimiEventDataSurfaceResized { r#type: MIMI_TYPE_EVENT_DATA_SURFACE_RESIZED, ..unsafe { core::mem::zeroed() } }
    }
}

/// A key went down, or up, while a surface that takes input had focus. On
/// one that takes text, a key an input method takes for its composition
/// isn't reported: it's the input method's, as in a text field.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataSurfaceKey {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub keyCode: MimiKeyCode,
    /// The platform's own code for the key: a macOS virtual key code, a
    /// Linux evdev code, a Windows scan code (`0xE0` in the high byte for
    /// extended keys).
    pub nativeCode: u32,
    pub pressed: MimiBool32,
    /// The platform's own repeat of a key held down.
    pub repeat: MimiBool32,
    pub modifiers: MimiKeyModifierFlags,
    /// On a surface that takes text, what the key typed, with Shift, Caps
    /// Lock, AltGr or Option and a dead key composed in; NULL for a key
    /// that types nothing, a release, or a surface that doesn't take text.
    /// It lives until the callback returns.
    pub text: *const c_char,
    /// The character the key types with no modifiers held, in the
    /// keyboard's layout (what a shortcut names it by), as a Unicode code
    /// point; 0 for a key that types none.
    pub unmodified: u32,
}

impl Default for MimiEventDataSurfaceKey {
    fn default() -> MimiEventDataSurfaceKey {
        MimiEventDataSurfaceKey { r#type: MIMI_TYPE_EVENT_DATA_SURFACE_KEY, ..unsafe { core::mem::zeroed() } }
    }
}

/// On a surface that takes text, text an input method committed, which no
/// single key typed. It lives until the callback returns.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataSurfaceText {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub text: *const c_char,
}

impl Default for MimiEventDataSurfaceText {
    fn default() -> MimiEventDataSurfaceText {
        MimiEventDataSurfaceText { r#type: MIMI_TYPE_EVENT_DATA_SURFACE_TEXT, ..unsafe { core::mem::zeroed() } }
    }
}

/// On a surface that takes text, an input method's composition in
/// progress, for the app to draw at its caret: the platform can't show it
/// on a surface that's the app's to draw. Empty when the composition ends.
/// `cursor` is where its own caret is, in bytes into `text`; -1: none.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataSurfacePreedit {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub text: *const c_char,
    pub cursor: i32,
}

impl Default for MimiEventDataSurfacePreedit {
    fn default() -> MimiEventDataSurfacePreedit {
        MimiEventDataSurfacePreedit { r#type: MIMI_TYPE_EVENT_DATA_SURFACE_PREEDIT, ..unsafe { core::mem::zeroed() } }
    }
}

/// On a surface that takes text, an input method takes back text around
/// the app's caret, `before` and `after` it, in characters, which the app
/// deletes before what comes next.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataSurfaceDeleteSurrounding {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub before: u32,
    pub after: u32,
}

impl Default for MimiEventDataSurfaceDeleteSurrounding {
    fn default() -> MimiEventDataSurfaceDeleteSurrounding {
        MimiEventDataSurfaceDeleteSurrounding {
            r#type: MIMI_TYPE_EVENT_DATA_SURFACE_DELETE_SURROUNDING,
            ..unsafe { core::mem::zeroed() }
        }
    }
}

/// The pointer moved over the surface (anywhere, while a button is held),
/// in points from its top left. Not sent while the pointer is locked.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataSurfacePointerMoved {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub position: MimiOffset2Df,
    pub modifiers: MimiKeyModifierFlags,
}

impl Default for MimiEventDataSurfacePointerMoved {
    fn default() -> MimiEventDataSurfacePointerMoved {
        MimiEventDataSurfacePointerMoved {
            r#type: MIMI_TYPE_EVENT_DATA_SURFACE_POINTER_MOVED,
            ..unsafe { core::mem::zeroed() }
        }
    }
}

/// The pointer left the surface.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataSurfacePointerLeft {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
}

impl Default for MimiEventDataSurfacePointerLeft {
    fn default() -> MimiEventDataSurfacePointerLeft {
        MimiEventDataSurfacePointerLeft {
            r#type: MIMI_TYPE_EVENT_DATA_SURFACE_POINTER_LEFT,
            ..unsafe { core::mem::zeroed() }
        }
    }
}

/// A pointer button went down or up at `position`, in points from the
/// surface's top left.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataSurfaceButton {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub button: MimiMouseButton,
    /// For `MIMI_MOUSE_BUTTON_OTHER`, the platform's number for it.
    pub otherButton: u32,
    pub pressed: MimiBool32,
    pub position: MimiOffset2Df,
    pub modifiers: MimiKeyModifierFlags,
}

impl Default for MimiEventDataSurfaceButton {
    fn default() -> MimiEventDataSurfaceButton {
        MimiEventDataSurfaceButton { r#type: MIMI_TYPE_EVENT_DATA_SURFACE_BUTTON, ..unsafe { core::mem::zeroed() } }
    }
}

/// The wheel turned, or a trackpad scrolled. Positive: towards the end
/// (down, right), with the user's scrolling direction applied.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataSurfaceScroll {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub unit: MimiScrollUnit,
    pub delta: MimiOffset2Df,
    pub modifiers: MimiKeyModifierFlags,
}

impl Default for MimiEventDataSurfaceScroll {
    fn default() -> MimiEventDataSurfaceScroll {
        MimiEventDataSurfaceScroll { r#type: MIMI_TYPE_EVENT_DATA_SURFACE_SCROLL, ..unsafe { core::mem::zeroed() } }
    }
}

/// While the pointer is locked: how far it moved, in points, accelerated
/// as the cursor would be.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataSurfaceMotion {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub delta: MimiOffset2Df,
}

impl Default for MimiEventDataSurfaceMotion {
    fn default() -> MimiEventDataSurfaceMotion {
        MimiEventDataSurfaceMotion { r#type: MIMI_TYPE_EVENT_DATA_SURFACE_MOTION, ..unsafe { core::mem::zeroed() } }
    }
}

/// While the pointer is locked: how far the mouse moved, in the device's
/// own counts, before the host's acceleration, sent with `SURFACE_MOTION`
/// for an app that applies its own (a game's camera).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataSurfaceRawMotion {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub delta: MimiOffset2Df,
}

impl Default for MimiEventDataSurfaceRawMotion {
    fn default() -> MimiEventDataSurfaceRawMotion {
        MimiEventDataSurfaceRawMotion {
            r#type: MIMI_TYPE_EVENT_DATA_SURFACE_RAW_MOTION,
            ..unsafe { core::mem::zeroed() }
        }
    }
}

/// The platform ended the surface's pointer lock (the user pressed its key
/// for it, another app took the pointer): `MIMI_BOOL_PROPERTY_POINTER_LOCK`
/// is false now.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataPointerLockEnded {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
}

impl Default for MimiEventDataPointerLockEnded {
    fn default() -> MimiEventDataPointerLockEnded {
        MimiEventDataPointerLockEnded {
            r#type: MIMI_TYPE_EVENT_DATA_POINTER_LOCK_ENDED,
            ..unsafe { core::mem::zeroed() }
        }
    }
}

/// The platform ended the surface's keyboard grab (it lost focus):
/// `MIMI_BOOL_PROPERTY_KEYBOARD_GRAB` is false now.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataKeyboardGrabEnded {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
}

impl Default for MimiEventDataKeyboardGrabEnded {
    fn default() -> MimiEventDataKeyboardGrabEnded {
        MimiEventDataKeyboardGrabEnded {
            r#type: MIMI_TYPE_EVENT_DATA_KEYBOARD_GRAB_ENDED,
            ..unsafe { core::mem::zeroed() }
        }
    }
}

/// One of a table's columns.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiTableColumn {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// Its header's title; `mimiSetTableColumnTitle` changes it.
    pub title: *const c_char,
    /// How wide it starts, in points; 0: as wide as the platform makes a
    /// column. The user can resize it, as the platform lets them.
    pub width: f32,
    pub flags: MimiTableColumnFlags,
}

impl Default for MimiTableColumn {
    fn default() -> MimiTableColumn {
        MimiTableColumn { r#type: MIMI_TYPE_TABLE_COLUMN, ..unsafe { core::mem::zeroed() } }
    }
}

/// What `mimiCreateTable` makes. Chain a `MimiLayoutInfo` on `next` to lay
/// it out from the start.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiTableCreateInfo {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub parent: MimiNode,
    /// Given back in its events and to `pfnBuildCell`.
    pub userData: *mut c_void,
    /// `MIMI_ROWS_CREATE_*` bits.
    pub flags: MimiRowsCreateFlags,
    /// How high its rows are, about, in points, for the platform to size
    /// its scroll bar and scroll far without building the rows between
    /// (a history of thousands); 0: the platform's guess.
    pub estimatedRowHeight: f32,
    /// Its columns, in order: one or more.
    pub columnCount: u32,
    pub columns: *const MimiTableColumn,
    /// Required.
    pub pfnBuildCell: PFN_mimiBuildCellCallback,
}

impl Default for MimiTableCreateInfo {
    fn default() -> MimiTableCreateInfo {
        MimiTableCreateInfo { r#type: MIMI_TYPE_TABLE_CREATE_INFO, ..unsafe { core::mem::zeroed() } }
    }
}

/// The user sorted a table by one of its sortable columns, or the other
/// way round: the app sorts its rows (`mimiSetRows`) to match. Not sent for
/// the app's own `mimiSetTableSort`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiEventDataTableSortChanged {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub column: u32,
    pub order: MimiSortOrder,
}

impl Default for MimiEventDataTableSortChanged {
    fn default() -> MimiEventDataTableSortChanged {
        MimiEventDataTableSortChanged {
            r#type: MIMI_TYPE_EVENT_DATA_TABLE_SORT_CHANGED,
            ..unsafe { core::mem::zeroed() }
        }
    }
}

/// What `mimiCreateTimer` makes.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiTimerCreateInfo {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub flags: MimiTimerCreateFlags,
    /// How long until it fires, in milliseconds; 0: at the next turn. A
    /// repeating timer's is at least 1: at 0 it would fire every turn, and
    /// the loop would never rest.
    pub intervalMilliseconds: u32,
    /// Given back in its `MIMI_TYPE_EVENT_DATA_TIMER_FIRED` events.
    pub userData: *mut c_void,
}

impl Default for MimiTimerCreateInfo {
    fn default() -> MimiTimerCreateInfo {
        MimiTimerCreateInfo { r#type: MIMI_TYPE_TIMER_CREATE_INFO, ..unsafe { core::mem::zeroed() } }
    }
}

/// One of a tree's rows, among its parent's.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiTreeItem {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// Its key, unique in the tree.
    pub key: MimiRowKey,
    pub flags: MimiTreeItemFlags,
}

impl Default for MimiTreeItem {
    fn default() -> MimiTreeItem {
        MimiTreeItem { r#type: MIMI_TYPE_TREE_ITEM, ..unsafe { core::mem::zeroed() } }
    }
}

/// What `mimiCreateTree` makes. Chain a `MimiLayoutInfo` on `next` to lay it
/// out from the start.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiTreeCreateInfo {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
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

impl Default for MimiTreeCreateInfo {
    fn default() -> MimiTreeCreateInfo {
        MimiTreeCreateInfo { r#type: MIMI_TYPE_TREE_CREATE_INFO, ..unsafe { core::mem::zeroed() } }
    }
}

/// The user opened or closed a row (its disclosure, the platform's keys,
/// assistive technology): read its children then, if they aren't yet. Not
/// sent for the app's own `mimiSetTreeExpanded`.
#[repr(C)]
#[derive(Clone, Copy)]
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

impl Default for MimiEventDataTreeRowExpandedChanged {
    fn default() -> MimiEventDataTreeRowExpandedChanged {
        MimiEventDataTreeRowExpandedChanged {
            r#type: MIMI_TYPE_EVENT_DATA_TREE_ROW_EXPANDED_CHANGED,
            ..unsafe { core::mem::zeroed() }
        }
    }
}

/// What every struct the app passes in starts with: for walking `next`
/// chains.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiBaseInStructure {
    pub r#type: MimiStructureType,
    pub next: *const MimiBaseInStructure,
}

impl Default for MimiBaseInStructure {
    fn default() -> MimiBaseInStructure {
        MimiBaseInStructure { ..unsafe { core::mem::zeroed() } }
    }
}

/// A size, in points.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiExtent2Df {
    pub width: f32,
    pub height: f32,
}

impl Default for MimiExtent2Df {
    fn default() -> MimiExtent2Df {
        MimiExtent2Df { ..unsafe { core::mem::zeroed() } }
    }
}

/// A position, in points.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiOffset2Df {
    pub x: f32,
    pub y: f32,
}

impl Default for MimiOffset2Df {
    fn default() -> MimiOffset2Df {
        MimiOffset2Df { ..unsafe { core::mem::zeroed() } }
    }
}

/// A rectangle, in points.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiRect2Df {
    pub offset: MimiOffset2Df,
    pub extent: MimiExtent2Df,
}

impl Default for MimiRect2Df {
    fn default() -> MimiRect2Df {
        MimiRect2Df { ..unsafe { core::mem::zeroed() } }
    }
}

/// What `mimiCreateWindow` makes. It shows at the end of the turn it's
/// made in, with its content.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MimiWindowCreateInfo {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub flags: MimiWindowCreateFlags,
    /// Given back in its events.
    pub userData: *mut c_void,
    pub title: *const c_char,
    /// Its content's size, in points, as `sizing` says. A width of 0 is
    /// 480, Rust's `Window`'s; a height of 0 is the content's, unless the
    /// size is fixed. Left zero, with `sizing`, the window is 480 wide and
    /// as tall as its content, as Rust's is.
    pub size: MimiExtent2Df,
    pub sizing: MimiWindowSizing,
}

impl Default for MimiWindowCreateInfo {
    fn default() -> MimiWindowCreateInfo {
        MimiWindowCreateInfo { r#type: MIMI_TYPE_WINDOW_CREATE_INFO, ..unsafe { core::mem::zeroed() } }
    }
}

/// Every function of the core, as a plug-in has them: looked up by name once, as it's
/// loaded.
#[derive(Clone, Copy)]
pub struct Api {
    /// Acquires a GPU surface's native surface, once it's ready
    /// (`SURFACE_READY`), for the app's render thread: it keeps the native
    /// surface alive until `mimiReleaseSurface`, after the node or the
    /// instance is gone too.
    /// Any thread may call it.
    ///
    /// `surface` is valid for a write.
    pub mimiAcquireSurface: unsafe extern "C" fn(node: MimiNode, surface: *mut MimiSurface) -> MimiResult,
    /// Calls `pfnListener` with each of the instance's events that's about no
    /// node (a notification clicked, the app launched again, its language
    /// changed), before the app's callback, which hears them too: for a
    /// plug-in, whose views hear what the app hears. Events a listener takes
    /// in the app's place (a request's answer, a timer's, the app's menus'
    /// choices with `mimiSetMenuListener`) aren't these. `userData` is the
    /// listener's; `mimiRemoveInstanceListener` takes it away.
    pub mimiAddInstanceListener: unsafe extern "C" fn(
        instance: MimiInstance,
        pfnListener: PFN_mimiNodeListener,
        userData: *mut c_void,
    ) -> MimiResult,
    /// Calls `pfnListener` with each event about `node` from now on, before
    /// the app's callback gets it, `MIMI_TYPE_EVENT_DATA_NODE_DESTROYED`
    /// last: for extensions, whose controls are made of nodes the app hears
    /// from too. `userData` is the listener's own; the node's stays the
    /// app's. A node has as many listeners as were added, called in that
    /// order, and they go with it: there's no removing one. A listener hears
    /// an event; it can't keep it from the app.
    pub mimiAddNodeListener:
        unsafe extern "C" fn(node: MimiNode, pfnListener: PFN_mimiNodeListener, userData: *mut c_void) -> MimiResult,
    /// Answers a request `mimiCreateRequest` made: sends `answer`, an event
    /// of the extension's that starts as `MimiEventDataRequestHeader` does
    /// (its `type` the request's `answerType`, its `request` this one, the
    /// `userData` the request was made with, and how it ended), to the app's
    /// callback, now. It's the app's until the callback returns. After it
    /// the request's handle is gone. One already cancelled has had its
    /// answer, or is about to: this one goes nowhere, and the call succeeds.
    ///
    /// `answer` points to an event that starts as
    /// `MimiEventDataRequestHeader` does.
    pub mimiAnswerRequest:
        unsafe extern "C" fn(request: MimiRequest, answer: *const MimiEventDataBaseHeader) -> MimiResult,
    /// Puts `children` last in `parent`, in order, each among the nodes of its
    /// sort: a window's content first, then its toolbar items and its sidebar;
    /// a container's content, then its popovers. A child already in a tree
    /// moves. If any can't go there, none moves.
    ///
    /// `children` points to `childCount` nodes.
    pub mimiAppendChildren:
        unsafe extern "C" fn(parent: MimiNode, childCount: u32, children: *const MimiNode) -> MimiResult,
    /// Cancels a request that's still waiting: its answer comes after this
    /// call, as `MIMI_REQUEST_OUTCOME_CANCELLED`, and whatever the platform
    /// answers later goes nowhere. Cancelling it again before that answer does
    /// nothing; after it, the handle is gone (`MIMI_ERROR_HANDLE_INVALID`).
    ///
    /// An alert or a dialog it shows is taken down; the clipboard and the
    /// others are no longer waited for.
    pub mimiCancelRequest: unsafe extern "C" fn(request: MimiRequest) -> MimiResult,
    /// Draws the ellipse inside `rect`, filled or its outline, as
    /// `mimiCanvasDrawRect` does.
    ///
    /// `rect` points to a rectangle.
    pub mimiCanvasDrawEllipse: unsafe extern "C" fn(
        canvas: MimiCanvas,
        rect: *const MimiRect2Df,
        color: MimiColor,
        strokeWidth: f32,
    ) -> MimiResult,
    /// Draws a path of lines and curves, filled or its outline, as
    /// `mimiCanvasDrawRect` does. It starts with `MIMI_PATH_VERB_MOVE_TO`.
    ///
    /// `elements` points to `elementCount` elements.
    pub mimiCanvasDrawPath: unsafe extern "C" fn(
        canvas: MimiCanvas,
        elementCount: u32,
        elements: *const MimiPathElement,
        color: MimiColor,
        strokeWidth: f32,
    ) -> MimiResult,
    /// Draws a rectangle, its corners rounded `cornerRadius`: filled in
    /// `color`, or with `strokeWidth` above 0, its outline that wide.
    ///
    /// `rect` points to a rectangle.
    pub mimiCanvasDrawRect: unsafe extern "C" fn(
        canvas: MimiCanvas,
        rect: *const MimiRect2Df,
        cornerRadius: f32,
        color: MimiColor,
        strokeWidth: f32,
    ) -> MimiResult,
    /// Captures a window's content as the platform draws it, offscreen, and
    /// writes it to `path` (in the platform's own encoding: on Unix its bytes,
    /// on Windows WTF-8) as a PNG in pixels (the window's scale), for tests
    /// and tools; `MIMI_TYPE_EVENT_DATA_REQUEST_FINISHED` says how it went.
    /// It has the toolkit's widgets, not what a GPU surface's renderer draws:
    /// on Wayland a surface is a subsurface the toolkit doesn't draw, and
    /// elsewhere it's the platform's to include.
    ///
    /// `path` is a NUL-terminated string; `request` is null or valid for a
    /// write.
    pub mimiCaptureWindow: unsafe extern "C" fn(
        window: MimiNode,
        path: *const c_char,
        userData: *mut c_void,
        request: *mut MimiRequest,
    ) -> MimiResult,
    /// Centres a window on its screen.
    pub mimiCenterWindow: unsafe extern "C" fn(window: MimiNode) -> MimiResult,
    /// How many graphemes (characters as people see them, what
    /// `mimiSelectText` counts) the first `byteCount` bytes of `text` hold:
    /// with the bytes up to a place in the text, its place in graphemes,
    /// which C can't count alone (a flag, an emoji of several, an accent
    /// combined). The bytes are UTF-8, and end between characters.
    ///
    /// `text` holds `byteCount` bytes; `count` is valid for a write.
    pub mimiCountGraphemes: unsafe extern "C" fn(text: *const c_char, byteCount: u32, count: *mut u32) -> MimiResult,
    /// Makes a drawn widget: a control the app draws, measured at `size`,
    /// redrawn as the platform needs (`pfnDraw`), and told what the pointer
    /// (`DRAWN_POINTER`) and assistive technology (`DRAWN_ACTION`) do.
    ///
    /// `createInfo` points to a valid `MimiDrawnCreateInfo` and its chain;
    /// `drawn` is valid for a write.
    pub mimiCreateDrawn: unsafe extern "C" fn(
        instance: MimiInstance,
        createInfo: *const MimiDrawnCreateInfo,
        drawn: *mut MimiNode,
    ) -> MimiResult,
    /// Makes the instance: checks the app's API version and the extensions it
    /// enables, and keeps how it runs. It doesn't start the platform:
    /// `mimiRunInstance` does. One instance at a time; the thread that makes
    /// it is the one every other call is made on (the main thread, as macOS
    /// requires). `MIMI_ERROR_INITIALIZATION_FAILED`: the library lists two
    /// extensions with one name or number. It settles the toolkit the app runs
    /// on, among those a chained `MimiToolkitSelectionInfo` allows:
    /// `MIMI_ERROR_FEATURE_UNSUPPORTED` where none of them can run (only WinUI
    /// allowed, and no Windows App Runtime) or the library has none of them,
    /// and where the platform's loop can't be a host's (embedded on WinUI).
    ///
    /// `createInfo` points to a valid `MimiInstanceCreateInfo`; `instance` is
    /// valid for a write.
    pub mimiCreateInstance:
        unsafe extern "C" fn(createInfo: *const MimiInstanceCreateInfo, instance: *mut MimiInstance) -> MimiResult,
    /// Makes a list: the platform's own list control, which scrolls,
    /// recycles and draws its rows, and has the app build each (with
    /// `pfnBuildRow`) only as it shows it. Its rows are `mimiSetRows`' keys;
    /// it selects one row at a time unless `MIMI_ENUM_PROPERTY_SELECTION_MODE`
    /// says otherwise.
    ///
    /// `createInfo` points to a valid `MimiListCreateInfo` and its chain;
    /// `list` is valid for a write.
    pub mimiCreateList: unsafe extern "C" fn(
        instance: MimiInstance,
        createInfo: *const MimiListCreateInfo,
        list: *mut MimiNode,
    ) -> MimiResult,
    /// Makes a node, last in `createInfo->parent` or in no tree yet. If it
    /// can't go in that parent, nothing is made. Windows, scroll views, lists,
    /// tables, trees, drawn widgets and native views have their own
    /// `mimiCreate*`.
    ///
    /// `createInfo` points to a valid `MimiNodeCreateInfo` and its chain;
    /// `node` is valid for a write.
    pub mimiCreateNode: unsafe extern "C" fn(
        instance: MimiInstance,
        createInfo: *const MimiNodeCreateInfo,
        node: *mut MimiNode,
    ) -> MimiResult,
    /// Makes a request for an extension's call, as the core's alerts and
    /// dialogs are (the app may cancel it, and exactly one answer comes): the
    /// extension gives `*request` to the app, and answers it with
    /// `mimiAnswerRequest` when it has what was asked for. If it's cancelled
    /// first, by the app (`mimiCancelRequest`), the end of
    /// `createInfo->node` or of the instance, the library calls
    /// `pfnCancelled`, then sends the answer itself: `answerSize` bytes,
    /// zero but for its header, whose outcome is
    /// `MIMI_REQUEST_OUTCOME_CANCELLED`. An answer the extension sends after
    /// that goes nowhere.
    ///
    /// `createInfo` points to a valid `MimiRequestCreateInfo`; `request` is
    /// valid for a write.
    pub mimiCreateRequest: unsafe extern "C" fn(
        instance: MimiInstance,
        createInfo: *const MimiRequestCreateInfo,
        request: *mut MimiRequest,
    ) -> MimiResult,
    /// Makes a scroll view along `axes`, last in `createInfo->parent` or in no
    /// tree yet, and the container it scrolls: append to `*content`. The content keeps its natural length along the scrolling
    /// axes and stretches across the other; it's a column unless it scrolls
    /// only sideways.
    ///
    /// `createInfo` points to a valid `MimiScrollViewCreateInfo`; `scrollView`
    /// and `content` are valid for writes.
    pub mimiCreateScrollView: unsafe extern "C" fn(
        instance: MimiInstance,
        createInfo: *const MimiScrollViewCreateInfo,
        scrollView: *mut MimiNode,
        content: *mut MimiNode,
    ) -> MimiResult,
    /// Makes a table: the platform's own table control, with a header over its
    /// columns, which has the app build a row's cells (with `pfnBuildCell`)
    /// only as it shows the row. Its rows are `mimiSetRows`' keys; it selects
    /// one row at a time unless `MIMI_ENUM_PROPERTY_SELECTION_MODE` says
    /// otherwise. It starts unsorted.
    ///
    /// `createInfo` points to a valid `MimiTableCreateInfo`, its columns and
    /// its chain; `table` is valid for a write.
    pub mimiCreateTable: unsafe extern "C" fn(
        instance: MimiInstance,
        createInfo: *const MimiTableCreateInfo,
        table: *mut MimiNode,
    ) -> MimiResult,
    /// Makes a timer, running from now: it sends
    /// `MIMI_TYPE_EVENT_DATA_TIMER_FIRED` when its time comes, and again each
    /// interval if it repeats. It's the app's until `mimiDestroyTimer`: a
    /// one-shot timer stops once it has fired.
    ///
    /// `createInfo` points to a valid `MimiTimerCreateInfo`; `timer` is valid
    /// for a write.
    pub mimiCreateTimer: unsafe extern "C" fn(
        instance: MimiInstance,
        createInfo: *const MimiTimerCreateInfo,
        timer: *mut MimiTimer,
    ) -> MimiResult,
    /// Makes a tree: the platform's own tree control, which draws disclosures,
    /// indents the levels, and has the app build each row (with
    /// `pfnBuildRow`) only as it shows it. Its rows are `mimiSetTreeRoots`' and
    /// `mimiSetTreeChildren`'s; every row starts closed.
    ///
    /// `createInfo` points to a valid `MimiTreeCreateInfo` and its chain;
    /// `tree` is valid for a write.
    pub mimiCreateTree: unsafe extern "C" fn(
        instance: MimiInstance,
        createInfo: *const MimiTreeCreateInfo,
        tree: *mut MimiNode,
    ) -> MimiResult,
    /// Makes a window, empty: append its content to it. It shows at the end of
    /// the turn, and the run ends when the last window is destroyed.
    ///
    /// `createInfo` points to a valid `MimiWindowCreateInfo`; `window` is valid
    /// for a write.
    pub mimiCreateWindow: unsafe extern "C" fn(
        instance: MimiInstance,
        createInfo: *const MimiWindowCreateInfo,
        window: *mut MimiNode,
    ) -> MimiResult,
    /// Destroys the instance, after `mimiRunInstance` has returned (or before
    /// it ran); another may be made then. An embedded instance may be
    /// destroyed whenever the host is done with it, but from the event
    /// callback only for `MIMI_TYPE_EVENT_DATA_INSTANCE_ENDED`: what's left
    /// of its app ends first, every node sending `NODE_DESTROYED`, and its
    /// windows close. `MIMI_NULL_HANDLE` does nothing.
    ///
    /// Plug-ins stay loaded for the process (§10), so the functions
    /// `mimiGetInstanceProcAddr` gave stay callable, but hold no instance:
    /// called after this, they're `CALL_ORDER_INVALID` until another instance
    /// is made, and then this one's nodes are `HANDLE_INVALID` to them. Ask
    /// the next instance for its own. An instance attached to a host's `Ui`
    /// doesn't own its tree: its nodes live on in the host's, and a later
    /// instance attached to the same `Ui` reaches them, so a plug-in that
    /// keeps nodes per instance checks its own record of them. Its requests
    /// still waiting are answered cancelled first, as a run's end answers them:
    /// a plug-in's `pfnCancelled` runs, then its answer goes out; then node
    /// listeners hear `NODE_DESTROYED`.
    pub mimiDestroyInstance: unsafe extern "C" fn(instance: MimiInstance) -> MimiResult,
    /// Destroys a node and everything in it. Each sends
    /// `MIMI_TYPE_EVENT_DATA_NODE_DESTROYED` once the call returns.
    /// `MIMI_NULL_HANDLE` does nothing.
    pub mimiDestroyNode: unsafe extern "C" fn(node: MimiNode) -> MimiResult,
    /// Stops a timer and lets go of it. `MIMI_NULL_HANDLE` does nothing.
    pub mimiDestroyTimer: unsafe extern "C" fn(timer: MimiTimer) -> MimiResult,
    /// Takes a node out of its parent and keeps it, in no tree, as it was
    /// made: until it's put somewhere again (`mimiAppendChildren`,
    /// `mimiInsertChild`) or destroyed. A node in no tree already is left as
    /// it is. A list's, table's or tree's rows are the library's, which
    /// takes them out as it lets them go: `VALIDATION_FAILURE`.
    pub mimiDetachNode: unsafe extern "C" fn(node: MimiNode) -> MimiResult,
    /// Sends an extension's own event to the app's callback, now: `event` is
    /// a struct of the extension's, its `type` in the extension's range, and
    /// it's the app's until the callback returns. One about a node (101 to
    /// 199 in the range) starts as `MimiEventDataNodeHeader` does, its
    /// listeners hear it first, and it's dropped if the node is gone: nothing
    /// follows a node's `NODE_DESTROYED`. A request's answer (200 to 299)
    /// goes with `mimiAnswerRequest` instead.
    ///
    /// `event` points to an event that starts with its `type` and `next`,
    /// and, if it's about a node, the node and its `userData`.
    pub mimiEmitEvent:
        unsafe extern "C" fn(instance: MimiInstance, event: *const MimiEventDataBaseHeader) -> MimiResult,
    /// A node's children, in order, by the two-call idiom.
    ///
    /// `childCountOutput` is valid for a write; `children` holds
    /// `childCapacityInput` nodes.
    pub mimiEnumerateChildren: unsafe extern "C" fn(
        node: MimiNode,
        childCapacityInput: u32,
        childCountOutput: *mut u32,
        children: *mut MimiNode,
    ) -> MimiResult,
    /// The extensions this library has, by the two-call idiom: those its
    /// crate lists, each with its version. Any thread may call it, with or
    /// without an instance. `MIMI_ERROR_INITIALIZATION_FAILED`: the library
    /// lists two extensions with one name or number.
    ///
    /// `propertyCountOutput` is valid for a write; `properties` holds
    /// `propertyCapacityInput` structs, their `type` set.
    pub mimiEnumerateInstanceExtensionProperties: unsafe extern "C" fn(
        propertyCapacityInput: u32,
        propertyCountOutput: *mut u32,
        properties: *mut MimiExtensionProperties,
    ) -> MimiResult,
    /// Gives a control keyboard focus, as a click or Tab would: a form's field
    /// left empty, say. Done at the end of the turn.
    pub mimiFocusNode: unsafe extern "C" fn(node: MimiNode) -> MimiResult,
    /// `seconds` since 1970 (UTC) written as the user's region writes dates
    /// and times, in the user's time zone, by the platform's formatter, as the
    /// app's messages write them. By the two-call idiom.
    ///
    /// `format` points to a valid `MimiDateTimeFormat`; `textCountOutput` is
    /// valid for a write; `text` holds `textCapacityInput` bytes.
    pub mimiFormatDateTime: unsafe extern "C" fn(
        instance: MimiInstance,
        seconds: f64,
        format: *const MimiDateTimeFormat,
        textCapacityInput: u32,
        textCountOutput: *mut u32,
        text: *mut c_char,
    ) -> MimiResult,
    /// `value` written as the user's region writes numbers, by the platform's
    /// formatter, as the app's messages write them: for a number outside any
    /// message (a table's size column), or an extension's. By the two-call
    /// idiom.
    ///
    /// `format` points to a valid `MimiNumberFormat`; `textCountOutput` is
    /// valid for a write; `text` holds `textCapacityInput` bytes.
    pub mimiFormatNumber: unsafe extern "C" fn(
        instance: MimiInstance,
        value: f64,
        format: *const MimiNumberFormat,
        textCapacityInput: u32,
        textCountOutput: *mut u32,
        text: *mut c_char,
    ) -> MimiResult,
    /// The node `mimiSetA11yLabelledBy` named as a node's label:
    /// `MIMI_NULL_HANDLE` for none, or once that node is gone.
    ///
    /// `label` is valid for a write.
    pub mimiGetA11yLabelledBy: unsafe extern "C" fn(node: MimiNode, label: *mut MimiNode) -> MimiResult,
    /// The role `mimiSetA11yRole` gave a node: `MIMI_A11Y_ROLE_DEFAULT` for
    /// one that has its kind's own.
    ///
    /// `role` is valid for a write.
    pub mimiGetA11yRole: unsafe extern "C" fn(node: MimiNode, role: *mut MimiA11yRole) -> MimiResult,
    /// The API version this library has: any thread may ask, with or without
    /// an instance.
    pub mimiGetApiVersion: unsafe extern "C" fn() -> MimiVersion,
    /// One of a node's flags: what `mimiSetBoolProperty` set, or the user
    /// changed since (a checkbox ticked, a window maximized). `*set`, if
    /// given, is whether the node has a value of its own; without one,
    /// `*value` is the property's default, and false where that's the
    /// platform's own.
    ///
    /// `set` is null or valid for a write; `value` is valid for a write.
    pub mimiGetBoolProperty: unsafe extern "C" fn(
        node: MimiNode,
        property: MimiBoolProperty,
        set: *mut MimiBool32,
        value: *mut MimiBool32,
    ) -> MimiResult,
    /// One of a node's colours: what `mimiSetColorProperty` set, or the user
    /// picked since (a colour well). `*set`, if given, is whether the node has
    /// a colour of its own; without one it's the platform's, and `*value` is
    /// zero.
    ///
    /// `set` is null or valid for a write; `value` is valid for a write.
    pub mimiGetColorProperty: unsafe extern "C" fn(
        node: MimiNode,
        property: MimiColorProperty,
        set: *mut MimiBool32,
        value: *mut MimiColor,
    ) -> MimiResult,
    /// One of a node's choices: what `mimiSetEnumProperty` set, a value of the
    /// enum the property names. `*set`, if given, is whether the node has a
    /// value of its own; without one, `*value` is the property's default.
    ///
    /// `set` is null or valid for a write; `value` is valid for a write.
    pub mimiGetEnumProperty: unsafe extern "C" fn(
        node: MimiNode,
        property: MimiEnumProperty,
        set: *mut MimiBool32,
        value: *mut i32,
    ) -> MimiResult,
    /// The node an event is about, with its `userData`, as `header`: for any
    /// event, so an app or binding needn't know which events name a node.
    /// `header->node` is `MIMI_NULL_HANDLE` for an event about none (and for
    /// a menu item chosen from the app's own menu bar or the tray). `header->type`
    /// is the event's. Any thread may call it.
    ///
    /// `event` points to an event the callback was given, while the callback
    /// runs; `header` is valid for a write.
    pub mimiGetEventNode:
        unsafe extern "C" fn(event: *const MimiEventDataBaseHeader, header: *mut MimiEventDataNodeHeader) -> MimiResult,
    /// The request an event answers, with its `userData` and outcome, as
    /// `header`: for any event, so an app or binding needn't know which events
    /// answer requests. `header->request` is `MIMI_NULL_HANDLE` for an event
    /// that answers none. `header->type` is the event's. Any thread may call
    /// it.
    ///
    /// `event` points to an event the callback was given, while the callback
    /// runs; `header` is valid for a write.
    pub mimiGetEventRequest: unsafe extern "C" fn(
        event: *const MimiEventDataBaseHeader,
        header: *mut MimiEventDataRequestHeader,
    ) -> MimiResult,
    /// The control with keyboard focus in a window, or `MIMI_NULL_HANDLE`.
    ///
    /// `focused` is valid for a write.
    pub mimiGetFocusedNode: unsafe extern "C" fn(window: MimiNode, focused: *mut MimiNode) -> MimiResult,
    /// A grid's tracks, by the two-call idiom: its rows' with
    /// `MIMI_LAYOUT_GRID_ROWS_BIT`, its columns' with
    /// `MIMI_LAYOUT_GRID_COLUMNS_BIT`, as `mimiSetLayout` takes them. None for
    /// a node that isn't a grid. A track of one size has it as both its least
    /// and its most.
    ///
    /// `trackCountOutput` is valid for a write; `tracks` holds
    /// `trackCapacityInput` tracks.
    pub mimiGetGridTracks: unsafe extern "C" fn(
        node: MimiNode,
        axis: MimiLayoutFlags,
        trackCapacityInput: u32,
        trackCountOutput: *mut u32,
        tracks: *mut MimiTrack,
    ) -> MimiResult,
    /// One of a node's indices: what `mimiSetIndexProperty` set, or the user
    /// chose since; -1 for none. `*set`, if given, is whether the node has a
    /// value of its own; without one, `*index` is the property's default.
    ///
    /// `set` is null or valid for a write; `index` is valid for a write.
    pub mimiGetIndexProperty: unsafe extern "C" fn(
        node: MimiNode,
        property: MimiIndexProperty,
        set: *mut MimiBool32,
        index: *mut i32,
    ) -> MimiResult,
    /// A function by name (`"mimiCreateNode"`, `"mimiCreateChartACME"`), for
    /// bindings that load the library at run time, and for extensions'
    /// functions, which a library may not have: cast it to the function's own
    /// type. With `MIMI_NULL_HANDLE`, only the functions that need no instance
    /// (`mimiCreateInstance`, `mimiGetApiVersion`,
    /// `mimiEnumerateInstanceExtensionProperties`, `mimiResultToString`,
    /// `mimiShowFatalError` and this one); with the instance, every core
    /// function and those of the extensions it enabled. Any other is
    /// `MIMI_ERROR_FUNCTION_UNSUPPORTED`, and `*function` is NULL. Any thread
    /// may call it.
    ///
    /// `name` is a NUL-terminated string; `function` is valid for a write.
    pub mimiGetInstanceProcAddr: unsafe extern "C" fn(
        instance: MimiInstance,
        name: *const c_char,
        function: *mut PFN_mimiVoidFunction,
    ) -> MimiResult,
    /// How far the instance's clock has run, in microseconds: the time its
    /// timers run by, and a plug-in's own, so they fire together. Real time
    /// in an app; in a test, the test's own clock.
    ///
    /// `microseconds` is valid for a write.
    pub mimiGetInstanceTime: unsafe extern "C" fn(instance: MimiInstance, microseconds: *mut u64) -> MimiResult,
    /// The keys a node takes, as `mimiSetKeys` set them, by the two-call
    /// idiom.
    ///
    /// `keyCountOutput` is valid for a write; `keys` holds `keyCapacityInput`
    /// shortcuts.
    pub mimiGetKeys: unsafe extern "C" fn(
        node: MimiNode,
        keyCapacityInput: u32,
        keyCountOutput: *mut u32,
        keys: *mut MimiShortcut,
    ) -> MimiResult,
    /// The app's language, a BCP 47 tag, by the two-call idiom.
    ///
    /// `languageCountOutput` is valid for a write; `language` holds
    /// `languageCapacityInput` bytes.
    pub mimiGetLanguage: unsafe extern "C" fn(
        instance: MimiInstance,
        languageCapacityInput: u32,
        languageCountOutput: *mut u32,
        language: *mut c_char,
    ) -> MimiResult,
    /// A node's layout, as `mimiSetLayout` set it and as it started: every
    /// field of `*layoutInfo` is filled, and its `mask` names them all but
    /// the grid's tracks, so the struct can be given back to `mimiSetLayout`
    /// as it is, or with a field changed. `gap` is the rows' gap. A grid's
    /// tracks are counted (`gridRowCount`, `gridColumnCount`) and their
    /// pointers NULL: `mimiGetGridTracks` gives them.
    ///
    /// `layoutInfo` points to a `MimiLayoutInfo`, its `type` set.
    pub mimiGetLayout: unsafe extern "C" fn(node: MimiNode, layoutInfo: *mut MimiLayoutInfo) -> MimiResult,
    /// Where a node was laid out, in points from its parent's top left (in a
    /// scroll view, its content's; in a tab view, its page's), as of the last
    /// layout (the end of the last turn). `mimiGetVisibleRect` says where it
    /// shows in its window.
    ///
    /// `frame` is valid for a write.
    pub mimiGetNodeFrame: unsafe extern "C" fn(node: MimiNode, frame: *mut MimiRect2Df) -> MimiResult,
    /// The instance a node belongs to, so code handed only a node (a helper
    /// that makes a child in a parent, a control made of others) needs no
    /// instance passed beside it.
    ///
    /// `instance` is valid for a write.
    pub mimiGetNodeInstance: unsafe extern "C" fn(node: MimiNode, instance: *mut MimiInstance) -> MimiResult,
    /// What a node is.
    ///
    /// `kind` is valid for a write.
    pub mimiGetNodeKind: unsafe extern "C" fn(node: MimiNode, kind: *mut MimiNodeKind) -> MimiResult,
    /// The `userData` a listener was added to `node` with: where what follows
    /// a node keeps its state, found again from the node alone, as the app
    /// finds its own in an event's `nodeUserData`. `pfnListener` is the key,
    /// so each finds only its own. `*found` says whether `node` has that
    /// listener; without it, or once the node is gone, it's false and
    /// `*userData` NULL, and nothing is said to the messenger, as
    /// `mimiIsNodeValid` says nothing: asking is how a control's functions
    /// tell their own nodes from others. Added twice, the first.
    ///
    /// `found` and `userData` are valid for writes.
    pub mimiGetNodeListenerData: unsafe extern "C" fn(
        node: MimiNode,
        pfnListener: PFN_mimiNodeListener,
        found: *mut MimiBool32,
        userData: *mut *mut c_void,
    ) -> MimiResult,
    /// One of a node's numbers: what `mimiSetNumberProperty` set, or the user
    /// changed since (a slider dragged). `*set`, if given, is whether the node
    /// has a value of its own; without one, `*value` is the property's
    /// default, and 0 where that's the platform's own.
    ///
    /// `set` is null or valid for a write; `value` is valid for a write.
    pub mimiGetNumberProperty: unsafe extern "C" fn(
        node: MimiNode,
        property: MimiNumberProperty,
        set: *mut MimiBool32,
        value: *mut f64,
    ) -> MimiResult,
    /// A node's range, as `mimiSetNumberRange` set it: `*step` is 0 for none.
    /// `*set`, if given, is whether it was set; without, each is 0 and the
    /// range is the platform's own.
    ///
    /// `set` is null or valid for a write; `min`, `max` and `step` are valid
    /// for writes.
    pub mimiGetNumberRange: unsafe extern "C" fn(
        node: MimiNode,
        set: *mut MimiBool32,
        min: *mut f64,
        max: *mut f64,
        step: *mut f64,
    ) -> MimiResult,
    /// A node's parent: `MIMI_NULL_HANDLE` for a window, a node in no tree,
    /// or a row's or cell's container while it's built (its list, table or
    /// tree places it once the build callback returns).
    ///
    /// `parent` is valid for a write.
    pub mimiGetParent: unsafe extern "C" fn(node: MimiNode, parent: *mut MimiNode) -> MimiResult,
    /// The platform's metrics now, as the instance's widgets read them.
    ///
    /// `metrics` is valid for a write.
    pub mimiGetPlatformMetrics:
        unsafe extern "C" fn(instance: MimiInstance, metrics: *mut MimiPlatformMetrics) -> MimiResult,
    /// The rows of a list, table or tree selected now, by the user or by
    /// `mimiSetRowSelection`, by the two-call idiom: those the app selected
    /// before their rows came aren't, until they come.
    ///
    /// `rowCountOutput` is valid for a write; `rows` holds `rowCapacityInput`
    /// keys.
    pub mimiGetRowSelection: unsafe extern "C" fn(
        node: MimiNode,
        rowCapacityInput: u32,
        rowCountOutput: *mut u32,
        rows: *mut MimiRowKey,
    ) -> MimiResult,
    /// A scroll view's, list's or table's scroll offset, in points.
    ///
    /// `offset` is valid for a write.
    pub mimiGetScrollOffset: unsafe extern "C" fn(node: MimiNode, offset: *mut MimiOffset2Df) -> MimiResult,
    /// One of a node's lists of strings: `*valueCount` is how many it has
    /// (0 for one never set), and the string at `index`, if there's one, is
    /// given by the two-call idiom (§8). With `index` past the last, only the
    /// count is: `*countOutput` is 0.
    ///
    /// `valueCount` and `countOutput` are valid for writes; `buffer` holds
    /// `capacityInput` bytes.
    pub mimiGetStringsProperty: unsafe extern "C" fn(
        node: MimiNode,
        property: MimiStringsProperty,
        index: u32,
        valueCount: *mut u32,
        capacityInput: u32,
        countOutput: *mut u32,
        buffer: *mut c_char,
    ) -> MimiResult,
    /// How many suggestions a field has, as `mimiSetSuggestions` set them:
    /// `mimiGetSuggestionTitle` and `mimiGetSuggestionDetail` read each.
    ///
    /// `suggestionCount` is valid for writes.
    pub mimiGetSuggestionCount: unsafe extern "C" fn(node: MimiNode, suggestionCount: *mut u32) -> MimiResult,
    /// The detail of a field's suggestion `index`, by the two-call idiom
    /// (§8): a suggestion without one has an empty one. `index` past the last
    /// is `VALIDATION_FAILURE`.
    ///
    /// `detailCountOutput` is valid for writes; `detail` holds
    /// `detailCapacityInput` bytes.
    pub mimiGetSuggestionDetail: unsafe extern "C" fn(
        node: MimiNode,
        index: u32,
        detailCapacityInput: u32,
        detailCountOutput: *mut u32,
        detail: *mut c_char,
    ) -> MimiResult,
    /// The title of a field's suggestion `index`, by the two-call idiom (§8).
    /// `index` past the last is `VALIDATION_FAILURE`.
    ///
    /// `titleCountOutput` is valid for writes; `title` holds
    /// `titleCapacityInput` bytes.
    pub mimiGetSuggestionTitle: unsafe extern "C" fn(
        node: MimiNode,
        index: u32,
        titleCapacityInput: u32,
        titleCountOutput: *mut u32,
        title: *mut c_char,
    ) -> MimiResult,
    /// Which platform an acquired surface's native surface is, so the app
    /// asks that platform's extension for its handles rather than trying
    /// each, every refusal an error to the messenger. Any thread may call it.
    ///
    /// `platform` is valid for a write.
    pub mimiGetSurfacePlatform:
        unsafe extern "C" fn(surface: MimiSurface, platform: *mut MimiSurfacePlatform) -> MimiResult,
    /// A surface's size now, kept current as the platform lays it out, for a
    /// render thread to read before each frame. Any thread may call it.
    ///
    /// `size` is valid for a write.
    pub mimiGetSurfaceSize: unsafe extern "C" fn(surface: MimiSurface, size: *mut MimiSurfaceSize) -> MimiResult,
    /// How a table is sorted now: as `mimiSetTableSort` set it, or as the
    /// user chose by its header (`TABLE_SORT_CHANGED`). `*sorted` is false
    /// while it's unsorted, as it starts, and then `*column` and `*order` say
    /// nothing.
    ///
    /// `sorted`, `column` and `order` are valid for writes.
    pub mimiGetTableSort: unsafe extern "C" fn(
        table: MimiNode,
        sorted: *mut MimiBool32,
        column: *mut u32,
        order: *mut MimiSortOrder,
    ) -> MimiResult,
    /// Where a text area's first line starts on this platform, in points from
    /// its edges: what a hint laid over it lines up with, where the platform's
    /// text area shows no placeholder.
    ///
    /// `insets` is valid for a write.
    pub mimiGetTextAreaInsets: unsafe extern "C" fn(instance: MimiInstance, insets: *mut MimiInsets) -> MimiResult,
    /// One of a node's texts, by the two-call idiom (§8): what
    /// `mimiSetTextProperty` set, or the user typed since. One never set is
    /// empty. A path is in the platform's encoding, as it's set.
    ///
    /// `countOutput` is valid for a write; `buffer` holds `capacityInput`
    /// bytes.
    pub mimiGetTextProperty: unsafe extern "C" fn(
        node: MimiNode,
        property: MimiTextProperty,
        capacityInput: u32,
        countOutput: *mut u32,
        buffer: *mut c_char,
    ) -> MimiResult,
    /// The `userData` a timer was made with, so what a repeating timer's
    /// events carry can be freed with only its handle at hand.
    ///
    /// `userData` is valid for a write.
    pub mimiGetTimerUserData: unsafe extern "C" fn(timer: MimiTimer, userData: *mut *mut c_void) -> MimiResult,
    /// The toolkit the app runs on: the one this library was built for, or of
    /// the two it was built with, the one chosen as the instance is made
    /// (`MimiToolkitSelectionInfo`); before that, the one that would be with
    /// every toolkit allowed. Any
    /// thread may ask, with or without an instance. Each platform's extension
    /// (`MIMI_ROP_appkit_native`, `…_winui_native`, `…_win32_native`,
    /// `…_gtk_native`, `…_qt_native`) is its toolkit's, and refuses its
    /// calls on another.
    pub mimiGetToolkit: unsafe extern "C" fn() -> MimiToolkit,
    /// Whether the tray icon shows: a desktop may have nowhere to show one
    /// (GNOME without its extension).
    ///
    /// `shown` is valid for a write.
    pub mimiGetTrayShown: unsafe extern "C" fn(instance: MimiInstance, shown: *mut MimiBool32) -> MimiResult,
    /// The rows open now, by the user or by `mimiSetTreeExpanded`, by the
    /// two-call idiom: a row in a closed one keeps its place among them, as
    /// `mimiSetTreeExpanded` keeps it.
    ///
    /// `rowCountOutput` is valid for a write; `rows` holds `rowCapacityInput`
    /// keys.
    pub mimiGetTreeExpanded: unsafe extern "C" fn(
        tree: MimiNode,
        rowCapacityInput: u32,
        rowCountOutput: *mut u32,
        rows: *mut MimiRowKey,
    ) -> MimiResult,
    /// The part of a node that shows, in its window's coordinates: its frame
    /// clipped by every scroll view around it and by the window. An empty
    /// rectangle if none of it shows, as on a tab view's page not chosen.
    ///
    /// `rect` is valid for a write.
    pub mimiGetVisibleRect: unsafe extern "C" fn(node: MimiNode, rect: *mut MimiRect2Df) -> MimiResult,
    /// A window's restored frame: its content size, and where the platform
    /// says it is (`*hasPosition` false where it can't tell: Wayland, GTK).
    ///
    /// `frame` and `hasPosition` are valid for writes.
    pub mimiGetWindowFrame:
        unsafe extern "C" fn(window: MimiNode, frame: *mut MimiRect2Df, hasPosition: *mut MimiBool32) -> MimiResult,
    /// A window's content size, in points.
    ///
    /// `size` is valid for a write.
    pub mimiGetWindowSize: unsafe extern "C" fn(window: MimiNode, size: *mut MimiExtent2Df) -> MimiResult,
    /// The size of the work area (the screen less the platform's bars and docks)
    /// of the screen `window` is on, or the main one for `MIMI_NULL_HANDLE`.
    ///
    /// `workArea` is valid for a write.
    pub mimiGetWorkArea:
        unsafe extern "C" fn(instance: MimiInstance, window: MimiNode, workArea: *mut MimiExtent2Df) -> MimiResult,
    /// Puts `child` in `parent` at `index`, clamped to where nodes of its sort
    /// go (see `mimiAppendChildren`), moving it from where it was.
    pub mimiInsertChild: unsafe extern "C" fn(parent: MimiNode, child: MimiNode, index: u32) -> MimiResult,
    /// Inserts rows in a list or table before the row at `index` (its row
    /// count: after the last), in order, as `mimiSetRows` with them added
    /// would: for a few rows among many, as a log or a chat adds them, only
    /// they cross. Their keys are new to it and unique.
    ///
    /// `rows` points to `rowCount` keys.
    pub mimiInsertRows:
        unsafe extern "C" fn(node: MimiNode, index: u32, rowCount: u32, rows: *const MimiRowKey) -> MimiResult,
    /// Whether `instance` enabled the extension named `extensionName`: what
    /// an extension's functions check before they do anything, as the
    /// library's own do. One this library doesn't have isn't enabled. Any
    /// thread may call it.
    ///
    /// `extensionName` is a NUL-terminated string; `enabled` is valid for a
    /// write.
    pub mimiIsExtensionEnabled: unsafe extern "C" fn(
        instance: MimiInstance,
        extensionName: *const c_char,
        enabled: *mut MimiBool32,
    ) -> MimiResult,
    /// Whether this thread is `instance`'s, the one its calls are made on:
    /// what an extension's functions check before they reach what they keep
    /// per thread, as the library's own refuse another thread
    /// (`MIMI_ERROR_WRONG_THREAD`). Any thread may call it.
    ///
    /// `isInstanceThread` is valid for a write.
    pub mimiIsInstanceThread:
        unsafe extern "C" fn(instance: MimiInstance, isInstanceThread: *mut MimiBool32) -> MimiResult,
    /// Whether `node` exists: made and not destroyed, by the app or with its
    /// window, its row or its parent. It asks quietly: the answer is the
    /// result, and nothing goes to the messenger either way, so an app can
    /// check that a node it kept (for a timer, a request's answer) is still
    /// there. `MIMI_FALSE` on another thread than the instance's, once the
    /// node is destroyed (before its `NODE_DESTROYED` too), and where no call
    /// can ask about nodes: from a tweak, a native view's `pfnCreate`, or
    /// `pfnDraw`.
    pub mimiIsNodeValid: unsafe extern "C" fn(node: MimiNode) -> MimiBool32,
    /// Writes a key code's W3C name (`"KeyW"`, `"ArrowLeft"`) into `buffer`,
    /// which holds `MIMI_MAX_KEY_CODE_STRING_SIZE` bytes, as `KeyCode::name`
    /// gives it in Rust: one this library doesn't know is `"Unidentified"`.
    /// Any thread may call it.
    ///
    /// `buffer` is null or holds `MIMI_MAX_KEY_CODE_STRING_SIZE` bytes.
    pub mimiKeyCodeToString: unsafe extern "C" fn(code: MimiKeyCode, buffer: *mut c_char) -> MimiResult,
    /// Opens a file, folder or link as the platform does;
    /// `MIMI_TYPE_EVENT_DATA_REQUEST_FINISHED` says how it went.
    ///
    /// `launchInfo` points to a valid `MimiLaunchInfo`; `request` is null or valid
    /// for a write.
    pub mimiLaunch: unsafe extern "C" fn(
        instance: MimiInstance,
        launchInfo: *const MimiLaunchInfo,
        request: *mut MimiRequest,
    ) -> MimiResult,
    /// Loads the plug-in at `path` and calls its `mimiExtensionMain`, which
    /// registers its extensions: before the instance that enables them is
    /// made. It stays loaded for the rest of the process, and loading it
    /// again does nothing. `MIMI_ERROR_FILE_ACCESS_ERROR`: the platform
    /// couldn't load it, or it has no `mimiExtensionMain`;
    /// `MIMI_ERROR_INITIALIZATION_FAILED`: its `mimiExtensionMain` failed.
    /// The library loads those in the folders of `MIMI_EXTENSION_PATH` itself
    /// (`mimiEnumerateInstanceExtensionProperties`). Any thread may call it,
    /// with or without an instance.
    ///
    /// `path` is a NUL-terminated path, and the library there is a plug-in
    /// for this API: its code runs.
    pub mimiLoadExtensionLibrary: unsafe extern "C" fn(path: *const c_char) -> MimiResult,
    /// Moves files and folders to the trash; `MIMI_TYPE_EVENT_DATA_REQUEST_FINISHED`
    /// says how it went.
    ///
    /// `trashInfo` points to a valid `MimiTrashInfo`; `request` is null or valid
    /// for a write.
    pub mimiMoveToTrash: unsafe extern "C" fn(
        instance: MimiInstance,
        trashInfo: *const MimiTrashInfo,
        request: *mut MimiRequest,
    ) -> MimiResult,
    /// Calls `pfnCallback` with `userData` on the instance's thread, soon, in
    /// turn with what `mimiPostEvent` posts: the way back to it from other
    /// threads for what isn't the app's (an extension's own threads), whose
    /// post the app's callback shouldn't get. Any thread may call it, while
    /// the instance exists and its run hasn't ended; what's posted before the
    /// run ends is called before `mimiRunInstance` returns.
    pub mimiPostCallback: unsafe extern "C" fn(
        instance: MimiInstance,
        pfnCallback: PFN_mimiPostedCallback,
        userData: *mut c_void,
    ) -> MimiResult,
    /// Sends `MIMI_TYPE_EVENT_DATA_POSTED` with `userData` on the instance's
    /// thread, soon: the way back to it from other threads. Any thread may call
    /// it, while the instance exists and its run hasn't ended; what's posted
    /// before the run ends is delivered before `mimiRunInstance` returns.
    pub mimiPostEvent: unsafe extern "C" fn(instance: MimiInstance, userData: *mut c_void) -> MimiResult,
    /// Brings a window forward and makes it the active one.
    pub mimiPresentWindow: unsafe extern "C" fn(window: MimiNode) -> MimiResult,
    /// Turns an embedded instance's platform loop from the host's own: what's
    /// ready, after waiting up to `timeoutNs` nanoseconds for something to be
    /// (0: not at all; negative: as long as it takes; in whole milliseconds,
    /// rounded up), calling the event callback from inside. `MIMI_TIMEOUT_EXPIRED` if nothing came. A
    /// platform's nested loop (a menu tracked, a live resize on macOS) keeps
    /// it from returning until that ends, the callback called meanwhile.
    /// `MIMI_ERROR_FEATURE_UNSUPPORTED` where the platform's loop can only be
    /// its own app's: a host that runs that loop calls nothing.
    pub mimiPumpEvents: unsafe extern "C" fn(instance: MimiInstance, timeoutNs: i64) -> MimiResult,
    /// Has a drawn widget drawn again, as what it shows changed: its
    /// `pfnDraw` is called before the next frame.
    pub mimiRedraw: unsafe extern "C" fn(node: MimiNode) -> MimiResult,
    /// Adds an extension to those this library has, for the rest of the
    /// process: what a plug-in does as it's loaded, before the instance that
    /// enables it is made. From then on
    /// `mimiEnumerateInstanceExtensionProperties` lists it, an instance
    /// enables it by name, and `mimiGetInstanceProcAddr` gives that instance
    /// its functions. The strings and arrays are copied.
    ///
    /// It's refused if it was written against another major of the API or a
    /// newer minor than this library's (`MIMI_ERROR_API_VERSION_UNSUPPORTED`),
    /// and if its name or its number is another extension's here
    /// (`MIMI_ERROR_LIMIT_REACHED`): two that picked one unreserved number,
    /// or one plug-in loaded twice. A tag that starts with `X` goes with a
    /// number of the unreserved range, and no other does. Any thread may call
    /// it, with or without an instance.
    ///
    /// `registrationInfo` points to a valid `MimiExtensionRegistrationInfo`.
    pub mimiRegisterExtension:
        unsafe extern "C" fn(registrationInfo: *const MimiExtensionRegistrationInfo) -> MimiResult,
    /// Releases a surface `mimiAcquireSurface` gave, once what the app made on
    /// it is gone: the native surface goes with its last holder. Any thread
    /// may call it. `MIMI_NULL_HANDLE` does nothing.
    pub mimiReleaseSurface: unsafe extern "C" fn(surface: MimiSurface) -> MimiResult,
    /// Takes away an instance listener `mimiAddInstanceListener` added, by its
    /// function and `userData`; added twice, once. One that isn't there
    /// changes nothing.
    pub mimiRemoveInstanceListener: unsafe extern "C" fn(
        instance: MimiInstance,
        pfnListener: PFN_mimiNodeListener,
        userData: *mut c_void,
    ) -> MimiResult,
    /// Removes the rows with these keys from a list or table, with their
    /// nodes, as `mimiSetRows` without them would. Each key is one of its rows.
    ///
    /// `rows` points to `rowCount` keys.
    pub mimiRemoveRows: unsafe extern "C" fn(node: MimiNode, rowCount: u32, rows: *const MimiRowKey) -> MimiResult,
    /// Takes the tray icon away. Without one, it does nothing.
    pub mimiRemoveTray: unsafe extern "C" fn(instance: MimiInstance) -> MimiResult,
    /// Asks for the clipboard's text; `MIMI_TYPE_EVENT_DATA_CLIPBOARD_TEXT_RECEIVED`
    /// has it.
    ///
    /// `request` is null or valid for a write.
    pub mimiRequestClipboardText:
        unsafe extern "C" fn(instance: MimiInstance, userData: *mut c_void, request: *mut MimiRequest) -> MimiResult,
    /// Asks the app to end once this turn is done, windows open or not:
    /// `mimiRunInstance` then returns.
    pub mimiRequestExit: unsafe extern "C" fn(instance: MimiInstance) -> MimiResult,
    /// Writes a result's name (`"MIMI_ERROR_HANDLE_INVALID"`) into `buffer`,
    /// which holds `MIMI_MAX_RESULT_STRING_SIZE` bytes. A code this library
    /// doesn't know is named `MIMI_UNKNOWN_SUCCESS_<n>` or
    /// `MIMI_UNKNOWN_FAILURE_<n>`. Any thread may call it.
    ///
    /// `buffer` is null or holds `MIMI_MAX_RESULT_STRING_SIZE` bytes.
    pub mimiResultToString: unsafe extern "C" fn(value: MimiResult, buffer: *mut c_char) -> MimiResult,
    /// Starts the platform and runs its loop until the last window is
    /// destroyed (or, with `MIMI_INSTANCE_CREATE_RUNS_WITHOUT_WINDOWS_BIT`,
    /// until `mimiRequestExit`), calling the event callback as things happen.
    /// The first event is `MIMI_TYPE_EVENT_DATA_INSTANCE_READY`: make the
    /// windows there. When it returns, every node is gone (their
    /// `MIMI_TYPE_EVENT_DATA_NODE_DESTROYED` events delivered). It runs once
    /// per instance.
    pub mimiRunInstance: unsafe extern "C" fn(instance: MimiInstance) -> MimiResult,
    /// Scrolls every scroll view, list and table around the node just enough
    /// to show it.
    pub mimiScrollIntoView: unsafe extern "C" fn(node: MimiNode) -> MimiResult,
    /// Scrolls a scroll view to this offset of its content, in points, clamped
    /// to its content as laid out: past the end is the end.
    pub mimiScrollTo: unsafe extern "C" fn(scrollView: MimiNode, offset: MimiOffset2Df) -> MimiResult,
    /// Scrolls a list, table or tree just enough to show the row with this
    /// key, shown yet or not; a key it doesn't have yet is scrolled to once it
    /// has. A tree's row inside a closed one isn't shown: open its parents.
    pub mimiScrollToRow: unsafe extern "C" fn(node: MimiNode, row: MimiRowKey) -> MimiResult,
    /// Focuses a text field or text area and selects its text from `start` to
    /// `end`, counted in characters as people see them (grapheme clusters);
    /// past its end is cut to it, so `UINT32_MAX` selects to the end. Other
    /// controls are only focused. What's typed then replaces the selection.
    /// Done at the end of the turn, so a field just made takes it once it
    /// shows.
    pub mimiSelectText: unsafe extern "C" fn(node: MimiNode, start: u32, end: u32) -> MimiResult,
    /// Names the node by another's text, as a label beside a field does: what
    /// assistive technology reads as its name. `MIMI_NULL_HANDLE` takes it
    /// away.
    pub mimiSetA11yLabelledBy: unsafe extern "C" fn(node: MimiNode, label: MimiNode) -> MimiResult,
    /// Makes the node read out as `role` to assistive technology, in place of
    /// what its widget is; `MIMI_A11Y_ROLE_DEFAULT` goes back to the widget's.
    pub mimiSetA11yRole: unsafe extern "C" fn(node: MimiNode, role: MimiA11yRole) -> MimiResult,
    /// Sets one of a node's flags.
    pub mimiSetBoolProperty:
        unsafe extern "C" fn(node: MimiNode, property: MimiBoolProperty, value: MimiBool32) -> MimiResult,
    /// Gives `parent` exactly `children`, in order, each among the nodes of
    /// its sort, as `mimiAppendChildren` places them. Those it had that aren't
    /// among them are taken out and kept, in no tree, as `mimiDetachNode`
    /// keeps them, until they're put somewhere again or destroyed; a child in
    /// another tree moves. If any can't go there, or one leaving is a row's
    /// or cell's own container, nothing changes. One call for what would take
    /// a move or a detach per child, as Rust's `Ui::set_children`: a parent is
    /// emptied with no children (`childCount` 0), and its children reordered
    /// in place.
    ///
    /// `children` points to `childCount` nodes.
    pub mimiSetChildren:
        unsafe extern "C" fn(parent: MimiNode, childCount: u32, children: *const MimiNode) -> MimiResult,
    /// Puts text on the clipboard; `MIMI_TYPE_EVENT_DATA_REQUEST_FINISHED`
    /// says whether it's there (`MIMI_REQUEST_TYPE_CLIPBOARD`), with why not
    /// in its message, for the app to tell the user as it tells of any copy
    /// that failed.
    ///
    /// `text` is a NUL-terminated string; `request` is null or valid for a
    /// write.
    pub mimiSetClipboardText: unsafe extern "C" fn(
        instance: MimiInstance,
        text: *const c_char,
        userData: *mut c_void,
        request: *mut MimiRequest,
    ) -> MimiResult,
    /// Sets one of a node's colours.
    pub mimiSetColorProperty:
        unsafe extern "C" fn(node: MimiNode, property: MimiColorProperty, value: MimiColor) -> MimiResult,
    /// Shows an image of the app's as the cursor over a GPU surface, at its
    /// scale; `hotspot` is the point that points, in points from its top left.
    /// One of the platform's own is `MIMI_ENUM_PROPERTY_CURSOR`'s.
    ///
    /// `pixels` points to a valid `MimiImagePixels`.
    pub mimiSetCursorImage:
        unsafe extern "C" fn(node: MimiNode, pixels: *const MimiImagePixels, hotspot: MimiOffset2Df) -> MimiResult,
    /// Changes a drawn widget's natural size, as its content changed.
    pub mimiSetDrawnSize: unsafe extern "C" fn(node: MimiNode, size: MimiExtent2Df) -> MimiResult,
    /// Sets one of a node's choices: `value` is of the enum `property` names.
    pub mimiSetEnumProperty: unsafe extern "C" fn(node: MimiNode, property: MimiEnumProperty, value: i32) -> MimiResult,
    /// An extension's own translations, apart from the app's, so their ids
    /// never meet: what a plug-in's text is looked up in
    /// (`mimiTranslateExtension`). Given again, they replace the last.
    ///
    /// The extension's language follows the app's: the language the app
    /// shows when the extension has it, else the first of the user's it
    /// has, then `fallbackLanguage` (NULL: the first one given). A change to the app's language, or to these, comes as
    /// `MIMI_TYPE_EVENT_DATA_LANGUAGE_CHANGED`, which an extension hears with
    /// `mimiAddInstanceListener`. They're checked as `mimiSetLocales` checks
    /// the app's. `extensionName` is an extension the instance enabled:
    /// any other is `MIMI_ERROR_EXTENSION_NOT_PRESENT`.
    ///
    /// `extensionName` is a NUL-terminated string; `locales` points to
    /// `localeCount` locales.
    pub mimiSetExtensionLocales: unsafe extern "C" fn(
        instance: MimiInstance,
        extensionName: *const c_char,
        localeCount: u32,
        locales: *const MimiLocale,
        fallbackLanguage: *const c_char,
    ) -> MimiResult,
    /// Lets a container take files and folders dropped on it from the
    /// platform's file manager, as `dropInfo` says; NULL: none. It then sends
    /// `MIMI_TYPE_EVENT_DATA_FILE_DROP_HOVER_CHANGED` and `…_FILES_DROPPED`.
    ///
    /// `dropInfo` is null or points to a valid `MimiFileDropInfo`.
    pub mimiSetFileDrop: unsafe extern "C" fn(node: MimiNode, dropInfo: *const MimiFileDropInfo) -> MimiResult,
    /// Shows pixels from memory in an image; they're copied, so `pixels` and
    /// its data may go when this returns. A file is
    /// `MIMI_TEXT_PROPERTY_IMAGE_FILE`.
    ///
    /// `pixels` points to a valid `MimiImagePixels`, whose `data` holds
    /// `height` rows of `rowPitch` bytes (the last needs only `width * 4`).
    pub mimiSetImagePixels: unsafe extern "C" fn(image: MimiNode, pixels: *const MimiImagePixels) -> MimiResult,
    /// Sets one of a node's indexes; -1 is none.
    pub mimiSetIndexProperty:
        unsafe extern "C" fn(node: MimiNode, property: MimiIndexProperty, index: i32) -> MimiResult,
    /// The keys a container takes while it, or a control in it, has keyboard
    /// focus and the focused control doesn't use them: each sends
    /// `MIMI_TYPE_EVENT_DATA_KEY_PRESSED` with its index here. On a text field
    /// or search field, the keys it takes before its own editing (the arrows,
    /// Return, Escape). None: it takes none.
    ///
    /// `keys` points to `keyCount` shortcuts.
    pub mimiSetKeys: unsafe extern "C" fn(node: MimiNode, keyCount: u32, keys: *const MimiShortcut) -> MimiResult,
    /// Shows the app in `language`, if it has translations for it, over the
    /// user's languages; NULL goes back to them.
    ///
    /// `language` is null or a NUL-terminated string.
    pub mimiSetLanguage: unsafe extern "C" fn(instance: MimiInstance, language: *const c_char) -> MimiResult,
    /// Changes the parts of a node's layout `layoutInfo.mask` names, and
    /// leaves the rest.
    ///
    /// `layoutInfo` points to a valid `MimiLayoutInfo`.
    pub mimiSetLayout: unsafe extern "C" fn(node: MimiNode, layoutInfo: *const MimiLayoutInfo) -> MimiResult,
    /// The app's translations, and the language shown when none of the user's
    /// is there (NULL: the first one given). The app's language is the first
    /// of the user's they have, or the one `mimiSetLanguage` asked for.
    /// mitsuami's own strings follow it.
    ///
    /// `locales` points to `localeCount` locales.
    pub mimiSetLocales: unsafe extern "C" fn(
        instance: MimiInstance,
        localeCount: u32,
        locales: *const MimiLocale,
        fallbackLanguage: *const c_char,
    ) -> MimiResult,
    /// Sets a node's context menu (any node) or button menu (a menu button's or
    /// a split button's). No items: none. Choosing an item sends
    /// `MIMI_TYPE_EVENT_DATA_MENU_ITEM_CHOSEN`.
    ///
    /// `items` points to `itemCount` items.
    pub mimiSetMenu: unsafe extern "C" fn(
        node: MimiNode,
        menu: MimiMenuTarget,
        itemCount: u32,
        items: *const MimiMenuItem,
    ) -> MimiResult,
    /// Sets the app's menu bar (`window` `MIMI_NULL_HANDLE`) or a window's own
    /// menus: its menus are the top-level submenus of `items`. The platform
    /// shows the app's as its menu bar (macOS's, with the roles' items in the
    /// app menu) or as it shows an app's menus, and a window's with them, in
    /// that window. Choosing an item, by a click or its shortcut, sends
    /// `MIMI_TYPE_EVENT_DATA_MENU_ITEM_CHOSEN`. Set it again to change it.
    ///
    /// `items` points to `itemCount` items.
    pub mimiSetMenuBar: unsafe extern "C" fn(
        instance: MimiInstance,
        window: MimiNode,
        itemCount: u32,
        items: *const MimiMenuItem,
    ) -> MimiResult,
    /// Sends the choices of the app's menu bar (`MIMI_MENU_TARGET_MENU_BAR`)
    /// or of the tray's menu (`MIMI_MENU_TARGET_TRAY`) to `pfnListener` from
    /// now on, and no longer to the app's callback: for menus a plug-in set,
    /// whose items the app wouldn't know. A window's menu bar's choices are
    /// the window's, which its node listeners hear. `userData` is the
    /// listener's. NULL sends them to the app's callback again.
    pub mimiSetMenuListener: unsafe extern "C" fn(
        instance: MimiInstance,
        menu: MimiMenuTarget,
        pfnListener: PFN_mimiNodeListener,
        userData: *mut c_void,
    ) -> MimiResult,
    /// Names a node for the debug messenger's messages only: a message about it
    /// carries the name in `nodeName`, and stderr's say it. NULL or empty takes
    /// the name away. It goes with the node.
    ///
    /// `name` is null or a NUL-terminated string.
    pub mimiSetNodeDebugName: unsafe extern "C" fn(node: MimiNode, name: *const c_char) -> MimiResult,
    /// Gives a node the `userData` its events carry (`nodeUserData`), in
    /// place of what it was made with: for a node made by code that had none
    /// to give, such as a plug-in's views built in Rust. NULL takes it away.
    /// The app frees what it pointed to, at `NODE_DESTROYED` as ever.
    pub mimiSetNodeUserData: unsafe extern "C" fn(node: MimiNode, userData: *mut c_void) -> MimiResult,
    /// Sets one of a node's numbers.
    pub mimiSetNumberProperty:
        unsafe extern "C" fn(node: MimiNode, property: MimiNumberProperty, value: f64) -> MimiResult,
    /// A slider's or number field's range, and its step (0: the platform's).
    /// A value past the new range moves to its nearer end, as the platform
    /// shows it, and `mimiGetNumberProperty` reads it there; a value set past
    /// the range later does the same. No `NUMBER_CHANGED` comes for it, as for
    /// any change the app makes: an app (or a binding) keeping the value
    /// clamps its own copy too.
    pub mimiSetNumberRange: unsafe extern "C" fn(node: MimiNode, min: f64, max: f64, step: f64) -> MimiResult,
    /// Sends a request's answer to `pfnListener`, and not to the app's
    /// callback: for a request that isn't the app's (a dialog or the
    /// clipboard an extension asks for), whose `userData` the app wouldn't
    /// know. Called once, with the answer the request's call names, as the
    /// app's callback would be; `userData` is the listener's, and the answer
    /// has the request's. Set it as the request is made: an answer never
    /// comes inside the call that makes it.
    pub mimiSetRequestListener: unsafe extern "C" fn(
        request: MimiRequest,
        pfnListener: PFN_mimiNodeListener,
        userData: *mut c_void,
    ) -> MimiResult,
    /// What dragging rows of a list, table or tree carries out of the app: the
    /// file or folder `paths[i]` for the row `rows[i]`. A row dragged gives a
    /// copy of its file to the file manager or another app, and a selected one
    /// carries every selected row's, as the platform drags a selection. Rows
    /// without a file don't drag out. Set again to change them; none: no row
    /// drags out. Paths are in the platform's own encoding: on Unix their
    /// bytes, on Windows WTF-8.
    ///
    /// `rows` and `paths` each point to `rowCount` items.
    pub mimiSetRowFiles: unsafe extern "C" fn(
        node: MimiNode,
        rowCount: u32,
        rows: *const MimiRowKey,
        paths: *const *const c_char,
    ) -> MimiResult,
    /// Selects the rows with these keys in a list, table or tree; none: no row
    /// is selected. Keys it doesn't have are kept until its rows next change,
    /// and selected if they come with that change. Not reported back as
    /// `ROW_SELECTION_CHANGED`, nor are selected rows the app's changes of
    /// rows take out.
    ///
    /// `rows` points to `rowCount` keys.
    pub mimiSetRowSelection: unsafe extern "C" fn(node: MimiNode, rowCount: u32, rows: *const MimiRowKey) -> MimiResult,
    /// A list's or table's rows, by key, in order: the platform builds those it
    /// shows. Keys are unique; a row whose key stays keeps its nodes.
    ///
    /// `rows` points to `rowCount` keys.
    pub mimiSetRows: unsafe extern "C" fn(node: MimiNode, rowCount: u32, rows: *const MimiRowKey) -> MimiResult,
    /// Sets a sidebar's items, in sections, in order; set them again when they
    /// change. `MIMI_INDEX_PROPERTY_SELECTED` counts items across sections,
    /// and stays as it was unless the new items don't reach it (then none is
    /// chosen), so set it too if the chosen item moved.
    ///
    /// `sections` points to `sectionCount` sections, each to its items, and
    /// each item to its menu.
    pub mimiSetSidebarSections:
        unsafe extern "C" fn(sidebar: MimiNode, sectionCount: u32, sections: *const MimiSidebarSection) -> MimiResult,
    /// Sets one of a node's lists of strings.
    ///
    /// `values` points to `valueCount` strings.
    pub mimiSetStringsProperty: unsafe extern "C" fn(
        node: MimiNode,
        property: MimiStringsProperty,
        valueCount: u32,
        values: *const *const c_char,
    ) -> MimiResult,
    /// What a search field suggests for its text: titles, and as many details
    /// (NULL, or a NULL or empty one, for none), shown under it as its platform
    /// shows a field's suggestions. None: no list. Picking one sends
    /// `MIMI_TYPE_EVENT_DATA_SUGGESTION_CHOSEN`.
    ///
    /// `titles` points to `count` strings, and `details` is null or does too.
    pub mimiSetSuggestions: unsafe extern "C" fn(
        node: MimiNode,
        count: u32,
        titles: *const *const c_char,
        details: *const *const c_char,
    ) -> MimiResult,
    /// Moves a control ahead in the Tab order: controls with a tab index come
    /// first, lowest first, then the rest in tree order. -1 takes it out again.
    pub mimiSetTabIndex: unsafe extern "C" fn(node: MimiNode, tabIndex: i32) -> MimiResult,
    /// Changes a column's title: a new language, say.
    ///
    /// `title` is a NUL-terminated string.
    pub mimiSetTableColumnTitle: unsafe extern "C" fn(table: MimiNode, column: u32, title: *const c_char) -> MimiResult,
    /// Shows a table sorted by one of its sortable columns, which way, without
    /// sorting anything: the rows are the app's to order (`mimiSetRows`). Not
    /// reported back as `TABLE_SORT_CHANGED`.
    pub mimiSetTableSort: unsafe extern "C" fn(table: MimiNode, column: u32, order: MimiSortOrder) -> MimiResult,
    /// Where a GPU surface that takes text has its caret, in points from its
    /// top left, so the platform opens an input method's candidates by it;
    /// NULL: nowhere.
    ///
    /// `rect` is null or points to a rectangle.
    pub mimiSetTextCursor: unsafe extern "C" fn(node: MimiNode, rect: *const MimiRect2Df) -> MimiResult,
    /// Sets one of a node's texts.
    ///
    /// `value` is null or a NUL-terminated string.
    pub mimiSetTextProperty:
        unsafe extern "C" fn(node: MimiNode, property: MimiTextProperty, value: *const c_char) -> MimiResult,
    /// Sends a timer's `MIMI_TYPE_EVENT_DATA_TIMER_FIRED` to `pfnListener`
    /// from now on, and no longer to the app's callback: for a timer that
    /// isn't the app's (an extension's), whose `userData` the app wouldn't
    /// know. `userData` is the listener's; the event has the timer's. It goes
    /// with the timer.
    pub mimiSetTimerListener:
        unsafe extern "C" fn(timer: MimiTimer, pfnListener: PFN_mimiNodeListener, userData: *mut c_void) -> MimiResult,
    /// Shows the app's tray icon (a status item on macOS, an icon in the
    /// notification area elsewhere), or changes it. Choosing an item of its
    /// menu sends `MIMI_TYPE_EVENT_DATA_MENU_ITEM_CHOSEN`.
    ///
    /// `trayInfo` points to a valid `MimiTrayInfo`.
    pub mimiSetTray: unsafe extern "C" fn(instance: MimiInstance, trayInfo: *const MimiTrayInfo) -> MimiResult,
    /// Sets the children of one of a tree's rows that opens, in order: when
    /// the user first opens it (`TREE_ROW_EXPANDED_CHANGED`), or before. A key
    /// that was under another row moves here; rows no longer in the tree go,
    /// with what was under them.
    ///
    /// `items` points to `itemCount` items.
    pub mimiSetTreeChildren: unsafe extern "C" fn(
        tree: MimiNode,
        parent: MimiRowKey,
        itemCount: u32,
        items: *const MimiTreeItem,
    ) -> MimiResult,
    /// Opens these rows, closing the others. A key stays while its row is in a
    /// closed one, so opening that shows it open again. Not reported back as
    /// `TREE_ROW_EXPANDED_CHANGED`.
    ///
    /// `rows` points to `rowCount` keys.
    pub mimiSetTreeExpanded: unsafe extern "C" fn(tree: MimiNode, rowCount: u32, rows: *const MimiRowKey) -> MimiResult,
    /// Sets a tree's top rows, in order. A key that was under another row
    /// moves to the top; rows no longer in the tree go, with what was under
    /// them.
    ///
    /// `items` points to `itemCount` items.
    pub mimiSetTreeRoots:
        unsafe extern "C" fn(tree: MimiNode, itemCount: u32, items: *const MimiTreeItem) -> MimiResult,
    /// Says a row's children are being read (a folder on a network share):
    /// once it has for half a second, the platform's spinner shows where the
    /// row's disclosure is, so a folder read quicker opens without one
    /// flashing. Set it back when `mimiSetTreeChildren` has them.
    pub mimiSetTreeRowLoading: unsafe extern "C" fn(tree: MimiNode, row: MimiRowKey, loading: MimiBool32) -> MimiResult,
    /// Gives an icon, or a button, an icon drawn from SVG path data
    /// (`"M4 4h16v16H4z"`), in the text's colour as the platform's own icons
    /// are. `viewBox` is the grid the path is drawn on, as an SVG file's (24
    /// by 24 for most icon sets); NULL fits the path's own bounds. NULL
    /// `pathData` takes the icon away.
    ///
    /// `pathData` is null or a NUL-terminated string; `viewBox` is null or
    /// points to a rectangle.
    pub mimiSetVectorIcon:
        unsafe extern "C" fn(node: MimiNode, pathData: *const c_char, viewBox: *const MimiRect2Df) -> MimiResult,
    /// Puts a window where a frame from `mimiGetWindowFrame` (or
    /// `MIMI_TYPE_EVENT_DATA_WINDOW_FRAME_CHANGED`) says, as an app restores
    /// its windows: the position is the platform's own, to hand back, not to
    /// compute with. Without `hasPosition`, only the size.
    pub mimiSetWindowFrame:
        unsafe extern "C" fn(window: MimiNode, frame: MimiRect2Df, hasPosition: MimiBool32) -> MimiResult,
    /// The least size the user can resize a window's content to, in points.
    pub mimiSetWindowMinSize: unsafe extern "C" fn(window: MimiNode, minSize: MimiExtent2Df) -> MimiResult,
    /// Makes a window modal, before it shows: blocking `owner` (a sheet on
    /// macOS) or, with `MIMI_MODALITY_APPLICATION` or no owner, the whole app.
    pub mimiSetWindowModal:
        unsafe extern "C" fn(window: MimiNode, owner: MimiNode, modality: MimiModality) -> MimiResult,
    /// Resizes a window's content, in points. One that follows its content's
    /// height takes only the width.
    pub mimiSetWindowSize: unsafe extern "C" fn(window: MimiNode, size: MimiExtent2Df) -> MimiResult,
    /// Shows an alert; `MIMI_TYPE_EVENT_DATA_ALERT_ANSWERED` says which button
    /// the user chose.
    ///
    /// `alertInfo` points to a valid `MimiAlertInfo`; `request` is null or
    /// valid for a write.
    pub mimiShowAlert: unsafe extern "C" fn(
        instance: MimiInstance,
        alertInfo: *const MimiAlertInfo,
        request: *mut MimiRequest,
    ) -> MimiResult,
    /// Tells the user the app can't go on, the platform's own way (a dialog
    /// where there's a screen), for errors before or outside the instance: it
    /// needs none. Call it on the main thread, or the instance's, if there's
    /// one: elsewhere AppKit can't show it and GTK and Qt would make that
    /// thread theirs, so it fails with `MIMI_ERROR_WRONG_THREAD`, the title
    /// and message written to stderr instead.
    ///
    /// `title` and `message` are NUL-terminated strings.
    pub mimiShowFatalError: unsafe extern "C" fn(title: *const c_char, message: *const c_char) -> MimiResult,
    /// Shows a notification, as the platform shows an app's;
    /// `MIMI_TYPE_EVENT_DATA_REQUEST_FINISHED` says whether it could.
    ///
    /// `notificationInfo` points to a valid `MimiNotificationInfo`; `request` is null or valid
    /// for a write.
    pub mimiShowNotification: unsafe extern "C" fn(
        instance: MimiInstance,
        notificationInfo: *const MimiNotificationInfo,
        request: *mut MimiRequest,
    ) -> MimiResult,
    /// Asks for files or folders to open; `MIMI_TYPE_EVENT_DATA_FILE_DIALOG_ANSWERED`
    /// has them.
    ///
    /// `dialogInfo` points to a valid `MimiOpenFileDialogInfo`; `request` is null or valid
    /// for a write.
    pub mimiShowOpenFileDialog: unsafe extern "C" fn(
        instance: MimiInstance,
        dialogInfo: *const MimiOpenFileDialogInfo,
        request: *mut MimiRequest,
    ) -> MimiResult,
    /// Asks where to save a file; `MIMI_TYPE_EVENT_DATA_FILE_DIALOG_ANSWERED` has
    /// the path.
    ///
    /// `dialogInfo` points to a valid `MimiSaveFileDialogInfo`; `request` is null or valid
    /// for a write.
    pub mimiShowSaveFileDialog: unsafe extern "C" fn(
        instance: MimiInstance,
        dialogInfo: *const MimiSaveFileDialogInfo,
        request: *mut MimiRequest,
    ) -> MimiResult,
    /// Tells the instance's debug messenger a message, as the library tells
    /// it its own: how an extension's function says what was wrong with a
    /// call, or warns about one. `messageSeverity` is one severity;
    /// `callbackData` has the message's id (`"ACME-CreateChart-series"`), the
    /// function it's about and its words, the result the function returns
    /// (`MIMI_SUCCESS` for a warning) and the node it's about, if any, whose
    /// `nodeName` the library fills in. Without a messenger, warnings and
    /// errors go to stderr. Any thread may call it.
    ///
    /// `callbackData` points to a valid `MimiDebugMessengerCallbackData`.
    pub mimiSubmitDebugMessage: unsafe extern "C" fn(
        instance: MimiInstance,
        messageSeverity: MimiDebugMessageSeverityFlags,
        callbackData: *const MimiDebugMessengerCallbackData,
    ) -> MimiResult,
    /// The message `id` in the app's language, with its arguments, by the
    /// two-call idiom. A message no locale has comes back as its id, and one
    /// that doesn't format as far as it does; the messenger warns of each,
    /// once.
    ///
    /// `id` is a NUL-terminated string; `args` points to `argCount` arguments;
    /// `textCountOutput` is valid for a write; `text` holds
    /// `textCapacityInput` bytes.
    pub mimiTranslate: unsafe extern "C" fn(
        instance: MimiInstance,
        id: *const c_char,
        argCount: u32,
        args: *const MimiTranslationArg,
        textCapacityInput: u32,
        textCountOutput: *mut u32,
        text: *mut c_char,
    ) -> MimiResult,
    /// The message `id` of an extension's own translations
    /// (`mimiSetExtensionLocales`), in the app's language as far as the
    /// extension has it, with its arguments, by the two-call idiom. Numbers
    /// and dates are written as the app's are. A message they don't have
    /// comes back as its id, and one that doesn't format as far as it does;
    /// the messenger warns of each, once, naming the extension. One of
    /// mitsuami's own strings they don't give is the app's. `extensionName`
    /// is an extension the instance enabled.
    ///
    /// `extensionName` and `id` are NUL-terminated strings; `args` points to
    /// `argCount` arguments; `textCountOutput` is valid for a write; `text`
    /// holds `textCapacityInput` bytes.
    pub mimiTranslateExtension: unsafe extern "C" fn(
        instance: MimiInstance,
        extensionName: *const c_char,
        id: *const c_char,
        argCount: u32,
        args: *const MimiTranslationArg,
        textCapacityInput: u32,
        textCountOutput: *mut u32,
        text: *mut c_char,
    ) -> MimiResult,
    /// Takes away the notification shown with this id, if it's still there.
    ///
    /// `id` is a NUL-terminated string.
    pub mimiWithdrawNotification: unsafe extern "C" fn(instance: MimiInstance, id: *const c_char) -> MimiResult,
}

impl Api {
    /// The core's functions, through the lookup `mimiExtensionMain` was handed
    /// (`MimiExtensionLoadInfo.pfnGetProcAddr`). The name of one the library doesn't
    /// have, if any: it's older than these declarations.
    ///
    /// # Safety
    /// `get` is a library's lookup, and the library has this API's major.
    pub unsafe fn load(get: PFN_mimiGetProcAddr) -> core::result::Result<Api, &'static CStr> {
        let get = get.ok_or(c"pfnGetProcAddr")?;
        let find = |name: &'static CStr| {
            let mut function: PFN_mimiVoidFunction = None;
            unsafe { get(MimiInstance::NULL, name.as_ptr(), &mut function) };
            function.ok_or(name)
        };
        Ok(Api {
            mimiAcquireSurface: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(node: MimiNode, surface: *mut MimiSurface) -> MimiResult,
                >(find(c"mimiAcquireSurface")?)
            },
            mimiAddInstanceListener: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        pfnListener: PFN_mimiNodeListener,
                        userData: *mut c_void,
                    ) -> MimiResult,
                >(find(c"mimiAddInstanceListener")?)
            },
            mimiAddNodeListener: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        node: MimiNode,
                        pfnListener: PFN_mimiNodeListener,
                        userData: *mut c_void,
                    ) -> MimiResult,
                >(find(c"mimiAddNodeListener")?)
            },
            mimiAnswerRequest: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(request: MimiRequest, answer: *const MimiEventDataBaseHeader) -> MimiResult,
                >(find(c"mimiAnswerRequest")?)
            },
            mimiAppendChildren: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(parent: MimiNode, childCount: u32, children: *const MimiNode) -> MimiResult,
                >(find(c"mimiAppendChildren")?)
            },
            mimiCancelRequest: unsafe {
                core::mem::transmute::<unsafe extern "C" fn(), unsafe extern "C" fn(request: MimiRequest) -> MimiResult>(
                    find(c"mimiCancelRequest")?,
                )
            },
            mimiCanvasDrawEllipse: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        canvas: MimiCanvas,
                        rect: *const MimiRect2Df,
                        color: MimiColor,
                        strokeWidth: f32,
                    ) -> MimiResult,
                >(find(c"mimiCanvasDrawEllipse")?)
            },
            mimiCanvasDrawPath: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        canvas: MimiCanvas,
                        elementCount: u32,
                        elements: *const MimiPathElement,
                        color: MimiColor,
                        strokeWidth: f32,
                    ) -> MimiResult,
                >(find(c"mimiCanvasDrawPath")?)
            },
            mimiCanvasDrawRect: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        canvas: MimiCanvas,
                        rect: *const MimiRect2Df,
                        cornerRadius: f32,
                        color: MimiColor,
                        strokeWidth: f32,
                    ) -> MimiResult,
                >(find(c"mimiCanvasDrawRect")?)
            },
            mimiCaptureWindow: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        window: MimiNode,
                        path: *const c_char,
                        userData: *mut c_void,
                        request: *mut MimiRequest,
                    ) -> MimiResult,
                >(find(c"mimiCaptureWindow")?)
            },
            mimiCenterWindow: unsafe {
                core::mem::transmute::<unsafe extern "C" fn(), unsafe extern "C" fn(window: MimiNode) -> MimiResult>(
                    find(c"mimiCenterWindow")?,
                )
            },
            mimiCountGraphemes: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(text: *const c_char, byteCount: u32, count: *mut u32) -> MimiResult,
                >(find(c"mimiCountGraphemes")?)
            },
            mimiCreateDrawn: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        createInfo: *const MimiDrawnCreateInfo,
                        drawn: *mut MimiNode,
                    ) -> MimiResult,
                >(find(c"mimiCreateDrawn")?)
            },
            mimiCreateInstance: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        createInfo: *const MimiInstanceCreateInfo,
                        instance: *mut MimiInstance,
                    ) -> MimiResult,
                >(find(c"mimiCreateInstance")?)
            },
            mimiCreateList: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        createInfo: *const MimiListCreateInfo,
                        list: *mut MimiNode,
                    ) -> MimiResult,
                >(find(c"mimiCreateList")?)
            },
            mimiCreateNode: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        createInfo: *const MimiNodeCreateInfo,
                        node: *mut MimiNode,
                    ) -> MimiResult,
                >(find(c"mimiCreateNode")?)
            },
            mimiCreateRequest: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        createInfo: *const MimiRequestCreateInfo,
                        request: *mut MimiRequest,
                    ) -> MimiResult,
                >(find(c"mimiCreateRequest")?)
            },
            mimiCreateScrollView: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        createInfo: *const MimiScrollViewCreateInfo,
                        scrollView: *mut MimiNode,
                        content: *mut MimiNode,
                    ) -> MimiResult,
                >(find(c"mimiCreateScrollView")?)
            },
            mimiCreateTable: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        createInfo: *const MimiTableCreateInfo,
                        table: *mut MimiNode,
                    ) -> MimiResult,
                >(find(c"mimiCreateTable")?)
            },
            mimiCreateTimer: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        createInfo: *const MimiTimerCreateInfo,
                        timer: *mut MimiTimer,
                    ) -> MimiResult,
                >(find(c"mimiCreateTimer")?)
            },
            mimiCreateTree: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        createInfo: *const MimiTreeCreateInfo,
                        tree: *mut MimiNode,
                    ) -> MimiResult,
                >(find(c"mimiCreateTree")?)
            },
            mimiCreateWindow: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        createInfo: *const MimiWindowCreateInfo,
                        window: *mut MimiNode,
                    ) -> MimiResult,
                >(find(c"mimiCreateWindow")?)
            },
            mimiDestroyInstance: unsafe {
                core::mem::transmute::<unsafe extern "C" fn(), unsafe extern "C" fn(instance: MimiInstance) -> MimiResult>(
                    find(c"mimiDestroyInstance")?,
                )
            },
            mimiDestroyNode: unsafe {
                core::mem::transmute::<unsafe extern "C" fn(), unsafe extern "C" fn(node: MimiNode) -> MimiResult>(
                    find(c"mimiDestroyNode")?,
                )
            },
            mimiDestroyTimer: unsafe {
                core::mem::transmute::<unsafe extern "C" fn(), unsafe extern "C" fn(timer: MimiTimer) -> MimiResult>(
                    find(c"mimiDestroyTimer")?,
                )
            },
            mimiDetachNode: unsafe {
                core::mem::transmute::<unsafe extern "C" fn(), unsafe extern "C" fn(node: MimiNode) -> MimiResult>(
                    find(c"mimiDetachNode")?,
                )
            },
            mimiEmitEvent: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(instance: MimiInstance, event: *const MimiEventDataBaseHeader) -> MimiResult,
                >(find(c"mimiEmitEvent")?)
            },
            mimiEnumerateChildren: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        node: MimiNode,
                        childCapacityInput: u32,
                        childCountOutput: *mut u32,
                        children: *mut MimiNode,
                    ) -> MimiResult,
                >(find(c"mimiEnumerateChildren")?)
            },
            mimiEnumerateInstanceExtensionProperties: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        propertyCapacityInput: u32,
                        propertyCountOutput: *mut u32,
                        properties: *mut MimiExtensionProperties,
                    ) -> MimiResult,
                >(find(c"mimiEnumerateInstanceExtensionProperties")?)
            },
            mimiFocusNode: unsafe {
                core::mem::transmute::<unsafe extern "C" fn(), unsafe extern "C" fn(node: MimiNode) -> MimiResult>(
                    find(c"mimiFocusNode")?,
                )
            },
            mimiFormatDateTime: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        seconds: f64,
                        format: *const MimiDateTimeFormat,
                        textCapacityInput: u32,
                        textCountOutput: *mut u32,
                        text: *mut c_char,
                    ) -> MimiResult,
                >(find(c"mimiFormatDateTime")?)
            },
            mimiFormatNumber: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        value: f64,
                        format: *const MimiNumberFormat,
                        textCapacityInput: u32,
                        textCountOutput: *mut u32,
                        text: *mut c_char,
                    ) -> MimiResult,
                >(find(c"mimiFormatNumber")?)
            },
            mimiGetA11yLabelledBy: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(node: MimiNode, label: *mut MimiNode) -> MimiResult,
                >(find(c"mimiGetA11yLabelledBy")?)
            },
            mimiGetA11yRole: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(node: MimiNode, role: *mut MimiA11yRole) -> MimiResult,
                >(find(c"mimiGetA11yRole")?)
            },
            mimiGetApiVersion: unsafe {
                core::mem::transmute::<unsafe extern "C" fn(), unsafe extern "C" fn() -> MimiVersion>(find(
                    c"mimiGetApiVersion",
                )?)
            },
            mimiGetBoolProperty: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        node: MimiNode,
                        property: MimiBoolProperty,
                        set: *mut MimiBool32,
                        value: *mut MimiBool32,
                    ) -> MimiResult,
                >(find(c"mimiGetBoolProperty")?)
            },
            mimiGetColorProperty: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        node: MimiNode,
                        property: MimiColorProperty,
                        set: *mut MimiBool32,
                        value: *mut MimiColor,
                    ) -> MimiResult,
                >(find(c"mimiGetColorProperty")?)
            },
            mimiGetEnumProperty: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        node: MimiNode,
                        property: MimiEnumProperty,
                        set: *mut MimiBool32,
                        value: *mut i32,
                    ) -> MimiResult,
                >(find(c"mimiGetEnumProperty")?)
            },
            mimiGetEventNode: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        event: *const MimiEventDataBaseHeader,
                        header: *mut MimiEventDataNodeHeader,
                    ) -> MimiResult,
                >(find(c"mimiGetEventNode")?)
            },
            mimiGetEventRequest: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        event: *const MimiEventDataBaseHeader,
                        header: *mut MimiEventDataRequestHeader,
                    ) -> MimiResult,
                >(find(c"mimiGetEventRequest")?)
            },
            mimiGetFocusedNode: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(window: MimiNode, focused: *mut MimiNode) -> MimiResult,
                >(find(c"mimiGetFocusedNode")?)
            },
            mimiGetGridTracks: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        node: MimiNode,
                        axis: MimiLayoutFlags,
                        trackCapacityInput: u32,
                        trackCountOutput: *mut u32,
                        tracks: *mut MimiTrack,
                    ) -> MimiResult,
                >(find(c"mimiGetGridTracks")?)
            },
            mimiGetIndexProperty: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        node: MimiNode,
                        property: MimiIndexProperty,
                        set: *mut MimiBool32,
                        index: *mut i32,
                    ) -> MimiResult,
                >(find(c"mimiGetIndexProperty")?)
            },
            mimiGetInstanceProcAddr: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        name: *const c_char,
                        function: *mut PFN_mimiVoidFunction,
                    ) -> MimiResult,
                >(find(c"mimiGetInstanceProcAddr")?)
            },
            mimiGetInstanceTime: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(instance: MimiInstance, microseconds: *mut u64) -> MimiResult,
                >(find(c"mimiGetInstanceTime")?)
            },
            mimiGetKeys: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        node: MimiNode,
                        keyCapacityInput: u32,
                        keyCountOutput: *mut u32,
                        keys: *mut MimiShortcut,
                    ) -> MimiResult,
                >(find(c"mimiGetKeys")?)
            },
            mimiGetLanguage: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        languageCapacityInput: u32,
                        languageCountOutput: *mut u32,
                        language: *mut c_char,
                    ) -> MimiResult,
                >(find(c"mimiGetLanguage")?)
            },
            mimiGetLayout: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(node: MimiNode, layoutInfo: *mut MimiLayoutInfo) -> MimiResult,
                >(find(c"mimiGetLayout")?)
            },
            mimiGetNodeFrame: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(node: MimiNode, frame: *mut MimiRect2Df) -> MimiResult,
                >(find(c"mimiGetNodeFrame")?)
            },
            mimiGetNodeInstance: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(node: MimiNode, instance: *mut MimiInstance) -> MimiResult,
                >(find(c"mimiGetNodeInstance")?)
            },
            mimiGetNodeKind: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(node: MimiNode, kind: *mut MimiNodeKind) -> MimiResult,
                >(find(c"mimiGetNodeKind")?)
            },
            mimiGetNodeListenerData: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        node: MimiNode,
                        pfnListener: PFN_mimiNodeListener,
                        found: *mut MimiBool32,
                        userData: *mut *mut c_void,
                    ) -> MimiResult,
                >(find(c"mimiGetNodeListenerData")?)
            },
            mimiGetNumberProperty: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        node: MimiNode,
                        property: MimiNumberProperty,
                        set: *mut MimiBool32,
                        value: *mut f64,
                    ) -> MimiResult,
                >(find(c"mimiGetNumberProperty")?)
            },
            mimiGetNumberRange: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        node: MimiNode,
                        set: *mut MimiBool32,
                        min: *mut f64,
                        max: *mut f64,
                        step: *mut f64,
                    ) -> MimiResult,
                >(find(c"mimiGetNumberRange")?)
            },
            mimiGetParent: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(node: MimiNode, parent: *mut MimiNode) -> MimiResult,
                >(find(c"mimiGetParent")?)
            },
            mimiGetPlatformMetrics: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(instance: MimiInstance, metrics: *mut MimiPlatformMetrics) -> MimiResult,
                >(find(c"mimiGetPlatformMetrics")?)
            },
            mimiGetRowSelection: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        node: MimiNode,
                        rowCapacityInput: u32,
                        rowCountOutput: *mut u32,
                        rows: *mut MimiRowKey,
                    ) -> MimiResult,
                >(find(c"mimiGetRowSelection")?)
            },
            mimiGetScrollOffset: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(node: MimiNode, offset: *mut MimiOffset2Df) -> MimiResult,
                >(find(c"mimiGetScrollOffset")?)
            },
            mimiGetStringsProperty: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        node: MimiNode,
                        property: MimiStringsProperty,
                        index: u32,
                        valueCount: *mut u32,
                        capacityInput: u32,
                        countOutput: *mut u32,
                        buffer: *mut c_char,
                    ) -> MimiResult,
                >(find(c"mimiGetStringsProperty")?)
            },
            mimiGetSuggestionCount: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(node: MimiNode, suggestionCount: *mut u32) -> MimiResult,
                >(find(c"mimiGetSuggestionCount")?)
            },
            mimiGetSuggestionDetail: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        node: MimiNode,
                        index: u32,
                        detailCapacityInput: u32,
                        detailCountOutput: *mut u32,
                        detail: *mut c_char,
                    ) -> MimiResult,
                >(find(c"mimiGetSuggestionDetail")?)
            },
            mimiGetSuggestionTitle: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        node: MimiNode,
                        index: u32,
                        titleCapacityInput: u32,
                        titleCountOutput: *mut u32,
                        title: *mut c_char,
                    ) -> MimiResult,
                >(find(c"mimiGetSuggestionTitle")?)
            },
            mimiGetSurfacePlatform: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(surface: MimiSurface, platform: *mut MimiSurfacePlatform) -> MimiResult,
                >(find(c"mimiGetSurfacePlatform")?)
            },
            mimiGetSurfaceSize: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(surface: MimiSurface, size: *mut MimiSurfaceSize) -> MimiResult,
                >(find(c"mimiGetSurfaceSize")?)
            },
            mimiGetTableSort: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        table: MimiNode,
                        sorted: *mut MimiBool32,
                        column: *mut u32,
                        order: *mut MimiSortOrder,
                    ) -> MimiResult,
                >(find(c"mimiGetTableSort")?)
            },
            mimiGetTextAreaInsets: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(instance: MimiInstance, insets: *mut MimiInsets) -> MimiResult,
                >(find(c"mimiGetTextAreaInsets")?)
            },
            mimiGetTextProperty: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        node: MimiNode,
                        property: MimiTextProperty,
                        capacityInput: u32,
                        countOutput: *mut u32,
                        buffer: *mut c_char,
                    ) -> MimiResult,
                >(find(c"mimiGetTextProperty")?)
            },
            mimiGetTimerUserData: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(timer: MimiTimer, userData: *mut *mut c_void) -> MimiResult,
                >(find(c"mimiGetTimerUserData")?)
            },
            mimiGetToolkit: unsafe {
                core::mem::transmute::<unsafe extern "C" fn(), unsafe extern "C" fn() -> MimiToolkit>(find(
                    c"mimiGetToolkit",
                )?)
            },
            mimiGetTrayShown: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(instance: MimiInstance, shown: *mut MimiBool32) -> MimiResult,
                >(find(c"mimiGetTrayShown")?)
            },
            mimiGetTreeExpanded: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        tree: MimiNode,
                        rowCapacityInput: u32,
                        rowCountOutput: *mut u32,
                        rows: *mut MimiRowKey,
                    ) -> MimiResult,
                >(find(c"mimiGetTreeExpanded")?)
            },
            mimiGetVisibleRect: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(node: MimiNode, rect: *mut MimiRect2Df) -> MimiResult,
                >(find(c"mimiGetVisibleRect")?)
            },
            mimiGetWindowFrame: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        window: MimiNode,
                        frame: *mut MimiRect2Df,
                        hasPosition: *mut MimiBool32,
                    ) -> MimiResult,
                >(find(c"mimiGetWindowFrame")?)
            },
            mimiGetWindowSize: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(window: MimiNode, size: *mut MimiExtent2Df) -> MimiResult,
                >(find(c"mimiGetWindowSize")?)
            },
            mimiGetWorkArea: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        window: MimiNode,
                        workArea: *mut MimiExtent2Df,
                    ) -> MimiResult,
                >(find(c"mimiGetWorkArea")?)
            },
            mimiInsertChild: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(parent: MimiNode, child: MimiNode, index: u32) -> MimiResult,
                >(find(c"mimiInsertChild")?)
            },
            mimiInsertRows: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        node: MimiNode,
                        index: u32,
                        rowCount: u32,
                        rows: *const MimiRowKey,
                    ) -> MimiResult,
                >(find(c"mimiInsertRows")?)
            },
            mimiIsExtensionEnabled: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        extensionName: *const c_char,
                        enabled: *mut MimiBool32,
                    ) -> MimiResult,
                >(find(c"mimiIsExtensionEnabled")?)
            },
            mimiIsInstanceThread: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(instance: MimiInstance, isInstanceThread: *mut MimiBool32) -> MimiResult,
                >(find(c"mimiIsInstanceThread")?)
            },
            mimiIsNodeValid: unsafe {
                core::mem::transmute::<unsafe extern "C" fn(), unsafe extern "C" fn(node: MimiNode) -> MimiBool32>(
                    find(c"mimiIsNodeValid")?,
                )
            },
            mimiKeyCodeToString: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(code: MimiKeyCode, buffer: *mut c_char) -> MimiResult,
                >(find(c"mimiKeyCodeToString")?)
            },
            mimiLaunch: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        launchInfo: *const MimiLaunchInfo,
                        request: *mut MimiRequest,
                    ) -> MimiResult,
                >(find(c"mimiLaunch")?)
            },
            mimiLoadExtensionLibrary: unsafe {
                core::mem::transmute::<unsafe extern "C" fn(), unsafe extern "C" fn(path: *const c_char) -> MimiResult>(
                    find(c"mimiLoadExtensionLibrary")?,
                )
            },
            mimiMoveToTrash: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        trashInfo: *const MimiTrashInfo,
                        request: *mut MimiRequest,
                    ) -> MimiResult,
                >(find(c"mimiMoveToTrash")?)
            },
            mimiPostCallback: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        pfnCallback: PFN_mimiPostedCallback,
                        userData: *mut c_void,
                    ) -> MimiResult,
                >(find(c"mimiPostCallback")?)
            },
            mimiPostEvent: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(instance: MimiInstance, userData: *mut c_void) -> MimiResult,
                >(find(c"mimiPostEvent")?)
            },
            mimiPresentWindow: unsafe {
                core::mem::transmute::<unsafe extern "C" fn(), unsafe extern "C" fn(window: MimiNode) -> MimiResult>(
                    find(c"mimiPresentWindow")?,
                )
            },
            mimiPumpEvents: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(instance: MimiInstance, timeoutNs: i64) -> MimiResult,
                >(find(c"mimiPumpEvents")?)
            },
            mimiRedraw: unsafe {
                core::mem::transmute::<unsafe extern "C" fn(), unsafe extern "C" fn(node: MimiNode) -> MimiResult>(
                    find(c"mimiRedraw")?,
                )
            },
            mimiRegisterExtension: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(registrationInfo: *const MimiExtensionRegistrationInfo) -> MimiResult,
                >(find(c"mimiRegisterExtension")?)
            },
            mimiReleaseSurface: unsafe {
                core::mem::transmute::<unsafe extern "C" fn(), unsafe extern "C" fn(surface: MimiSurface) -> MimiResult>(
                    find(c"mimiReleaseSurface")?,
                )
            },
            mimiRemoveInstanceListener: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        pfnListener: PFN_mimiNodeListener,
                        userData: *mut c_void,
                    ) -> MimiResult,
                >(find(c"mimiRemoveInstanceListener")?)
            },
            mimiRemoveRows: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(node: MimiNode, rowCount: u32, rows: *const MimiRowKey) -> MimiResult,
                >(find(c"mimiRemoveRows")?)
            },
            mimiRemoveTray: unsafe {
                core::mem::transmute::<unsafe extern "C" fn(), unsafe extern "C" fn(instance: MimiInstance) -> MimiResult>(
                    find(c"mimiRemoveTray")?,
                )
            },
            mimiRequestClipboardText: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        userData: *mut c_void,
                        request: *mut MimiRequest,
                    ) -> MimiResult,
                >(find(c"mimiRequestClipboardText")?)
            },
            mimiRequestExit: unsafe {
                core::mem::transmute::<unsafe extern "C" fn(), unsafe extern "C" fn(instance: MimiInstance) -> MimiResult>(
                    find(c"mimiRequestExit")?,
                )
            },
            mimiResultToString: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(value: MimiResult, buffer: *mut c_char) -> MimiResult,
                >(find(c"mimiResultToString")?)
            },
            mimiRunInstance: unsafe {
                core::mem::transmute::<unsafe extern "C" fn(), unsafe extern "C" fn(instance: MimiInstance) -> MimiResult>(
                    find(c"mimiRunInstance")?,
                )
            },
            mimiScrollIntoView: unsafe {
                core::mem::transmute::<unsafe extern "C" fn(), unsafe extern "C" fn(node: MimiNode) -> MimiResult>(
                    find(c"mimiScrollIntoView")?,
                )
            },
            mimiScrollTo: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(scrollView: MimiNode, offset: MimiOffset2Df) -> MimiResult,
                >(find(c"mimiScrollTo")?)
            },
            mimiScrollToRow: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(node: MimiNode, row: MimiRowKey) -> MimiResult,
                >(find(c"mimiScrollToRow")?)
            },
            mimiSelectText: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(node: MimiNode, start: u32, end: u32) -> MimiResult,
                >(find(c"mimiSelectText")?)
            },
            mimiSetA11yLabelledBy: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(node: MimiNode, label: MimiNode) -> MimiResult,
                >(find(c"mimiSetA11yLabelledBy")?)
            },
            mimiSetA11yRole: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(node: MimiNode, role: MimiA11yRole) -> MimiResult,
                >(find(c"mimiSetA11yRole")?)
            },
            mimiSetBoolProperty: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(node: MimiNode, property: MimiBoolProperty, value: MimiBool32) -> MimiResult,
                >(find(c"mimiSetBoolProperty")?)
            },
            mimiSetChildren: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(parent: MimiNode, childCount: u32, children: *const MimiNode) -> MimiResult,
                >(find(c"mimiSetChildren")?)
            },
            mimiSetClipboardText: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        text: *const c_char,
                        userData: *mut c_void,
                        request: *mut MimiRequest,
                    ) -> MimiResult,
                >(find(c"mimiSetClipboardText")?)
            },
            mimiSetColorProperty: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(node: MimiNode, property: MimiColorProperty, value: MimiColor) -> MimiResult,
                >(find(c"mimiSetColorProperty")?)
            },
            mimiSetCursorImage: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        node: MimiNode,
                        pixels: *const MimiImagePixels,
                        hotspot: MimiOffset2Df,
                    ) -> MimiResult,
                >(find(c"mimiSetCursorImage")?)
            },
            mimiSetDrawnSize: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(node: MimiNode, size: MimiExtent2Df) -> MimiResult,
                >(find(c"mimiSetDrawnSize")?)
            },
            mimiSetEnumProperty: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(node: MimiNode, property: MimiEnumProperty, value: i32) -> MimiResult,
                >(find(c"mimiSetEnumProperty")?)
            },
            mimiSetExtensionLocales: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        extensionName: *const c_char,
                        localeCount: u32,
                        locales: *const MimiLocale,
                        fallbackLanguage: *const c_char,
                    ) -> MimiResult,
                >(find(c"mimiSetExtensionLocales")?)
            },
            mimiSetFileDrop: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(node: MimiNode, dropInfo: *const MimiFileDropInfo) -> MimiResult,
                >(find(c"mimiSetFileDrop")?)
            },
            mimiSetImagePixels: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(image: MimiNode, pixels: *const MimiImagePixels) -> MimiResult,
                >(find(c"mimiSetImagePixels")?)
            },
            mimiSetIndexProperty: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(node: MimiNode, property: MimiIndexProperty, index: i32) -> MimiResult,
                >(find(c"mimiSetIndexProperty")?)
            },
            mimiSetKeys: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(node: MimiNode, keyCount: u32, keys: *const MimiShortcut) -> MimiResult,
                >(find(c"mimiSetKeys")?)
            },
            mimiSetLanguage: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(instance: MimiInstance, language: *const c_char) -> MimiResult,
                >(find(c"mimiSetLanguage")?)
            },
            mimiSetLayout: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(node: MimiNode, layoutInfo: *const MimiLayoutInfo) -> MimiResult,
                >(find(c"mimiSetLayout")?)
            },
            mimiSetLocales: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        localeCount: u32,
                        locales: *const MimiLocale,
                        fallbackLanguage: *const c_char,
                    ) -> MimiResult,
                >(find(c"mimiSetLocales")?)
            },
            mimiSetMenu: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        node: MimiNode,
                        menu: MimiMenuTarget,
                        itemCount: u32,
                        items: *const MimiMenuItem,
                    ) -> MimiResult,
                >(find(c"mimiSetMenu")?)
            },
            mimiSetMenuBar: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        window: MimiNode,
                        itemCount: u32,
                        items: *const MimiMenuItem,
                    ) -> MimiResult,
                >(find(c"mimiSetMenuBar")?)
            },
            mimiSetMenuListener: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        menu: MimiMenuTarget,
                        pfnListener: PFN_mimiNodeListener,
                        userData: *mut c_void,
                    ) -> MimiResult,
                >(find(c"mimiSetMenuListener")?)
            },
            mimiSetNodeDebugName: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(node: MimiNode, name: *const c_char) -> MimiResult,
                >(find(c"mimiSetNodeDebugName")?)
            },
            mimiSetNodeUserData: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(node: MimiNode, userData: *mut c_void) -> MimiResult,
                >(find(c"mimiSetNodeUserData")?)
            },
            mimiSetNumberProperty: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(node: MimiNode, property: MimiNumberProperty, value: f64) -> MimiResult,
                >(find(c"mimiSetNumberProperty")?)
            },
            mimiSetNumberRange: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(node: MimiNode, min: f64, max: f64, step: f64) -> MimiResult,
                >(find(c"mimiSetNumberRange")?)
            },
            mimiSetRequestListener: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        request: MimiRequest,
                        pfnListener: PFN_mimiNodeListener,
                        userData: *mut c_void,
                    ) -> MimiResult,
                >(find(c"mimiSetRequestListener")?)
            },
            mimiSetRowFiles: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        node: MimiNode,
                        rowCount: u32,
                        rows: *const MimiRowKey,
                        paths: *const *const c_char,
                    ) -> MimiResult,
                >(find(c"mimiSetRowFiles")?)
            },
            mimiSetRowSelection: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(node: MimiNode, rowCount: u32, rows: *const MimiRowKey) -> MimiResult,
                >(find(c"mimiSetRowSelection")?)
            },
            mimiSetRows: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(node: MimiNode, rowCount: u32, rows: *const MimiRowKey) -> MimiResult,
                >(find(c"mimiSetRows")?)
            },
            mimiSetSidebarSections: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        sidebar: MimiNode,
                        sectionCount: u32,
                        sections: *const MimiSidebarSection,
                    ) -> MimiResult,
                >(find(c"mimiSetSidebarSections")?)
            },
            mimiSetStringsProperty: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        node: MimiNode,
                        property: MimiStringsProperty,
                        valueCount: u32,
                        values: *const *const c_char,
                    ) -> MimiResult,
                >(find(c"mimiSetStringsProperty")?)
            },
            mimiSetSuggestions: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        node: MimiNode,
                        count: u32,
                        titles: *const *const c_char,
                        details: *const *const c_char,
                    ) -> MimiResult,
                >(find(c"mimiSetSuggestions")?)
            },
            mimiSetTabIndex: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(node: MimiNode, tabIndex: i32) -> MimiResult,
                >(find(c"mimiSetTabIndex")?)
            },
            mimiSetTableColumnTitle: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(table: MimiNode, column: u32, title: *const c_char) -> MimiResult,
                >(find(c"mimiSetTableColumnTitle")?)
            },
            mimiSetTableSort: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(table: MimiNode, column: u32, order: MimiSortOrder) -> MimiResult,
                >(find(c"mimiSetTableSort")?)
            },
            mimiSetTextCursor: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(node: MimiNode, rect: *const MimiRect2Df) -> MimiResult,
                >(find(c"mimiSetTextCursor")?)
            },
            mimiSetTextProperty: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        node: MimiNode,
                        property: MimiTextProperty,
                        value: *const c_char,
                    ) -> MimiResult,
                >(find(c"mimiSetTextProperty")?)
            },
            mimiSetTimerListener: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        timer: MimiTimer,
                        pfnListener: PFN_mimiNodeListener,
                        userData: *mut c_void,
                    ) -> MimiResult,
                >(find(c"mimiSetTimerListener")?)
            },
            mimiSetTray: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(instance: MimiInstance, trayInfo: *const MimiTrayInfo) -> MimiResult,
                >(find(c"mimiSetTray")?)
            },
            mimiSetTreeChildren: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        tree: MimiNode,
                        parent: MimiRowKey,
                        itemCount: u32,
                        items: *const MimiTreeItem,
                    ) -> MimiResult,
                >(find(c"mimiSetTreeChildren")?)
            },
            mimiSetTreeExpanded: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(tree: MimiNode, rowCount: u32, rows: *const MimiRowKey) -> MimiResult,
                >(find(c"mimiSetTreeExpanded")?)
            },
            mimiSetTreeRoots: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(tree: MimiNode, itemCount: u32, items: *const MimiTreeItem) -> MimiResult,
                >(find(c"mimiSetTreeRoots")?)
            },
            mimiSetTreeRowLoading: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(tree: MimiNode, row: MimiRowKey, loading: MimiBool32) -> MimiResult,
                >(find(c"mimiSetTreeRowLoading")?)
            },
            mimiSetVectorIcon: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        node: MimiNode,
                        pathData: *const c_char,
                        viewBox: *const MimiRect2Df,
                    ) -> MimiResult,
                >(find(c"mimiSetVectorIcon")?)
            },
            mimiSetWindowFrame: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(window: MimiNode, frame: MimiRect2Df, hasPosition: MimiBool32) -> MimiResult,
                >(find(c"mimiSetWindowFrame")?)
            },
            mimiSetWindowMinSize: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(window: MimiNode, minSize: MimiExtent2Df) -> MimiResult,
                >(find(c"mimiSetWindowMinSize")?)
            },
            mimiSetWindowModal: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(window: MimiNode, owner: MimiNode, modality: MimiModality) -> MimiResult,
                >(find(c"mimiSetWindowModal")?)
            },
            mimiSetWindowSize: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(window: MimiNode, size: MimiExtent2Df) -> MimiResult,
                >(find(c"mimiSetWindowSize")?)
            },
            mimiShowAlert: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        alertInfo: *const MimiAlertInfo,
                        request: *mut MimiRequest,
                    ) -> MimiResult,
                >(find(c"mimiShowAlert")?)
            },
            mimiShowFatalError: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(title: *const c_char, message: *const c_char) -> MimiResult,
                >(find(c"mimiShowFatalError")?)
            },
            mimiShowNotification: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        notificationInfo: *const MimiNotificationInfo,
                        request: *mut MimiRequest,
                    ) -> MimiResult,
                >(find(c"mimiShowNotification")?)
            },
            mimiShowOpenFileDialog: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        dialogInfo: *const MimiOpenFileDialogInfo,
                        request: *mut MimiRequest,
                    ) -> MimiResult,
                >(find(c"mimiShowOpenFileDialog")?)
            },
            mimiShowSaveFileDialog: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        dialogInfo: *const MimiSaveFileDialogInfo,
                        request: *mut MimiRequest,
                    ) -> MimiResult,
                >(find(c"mimiShowSaveFileDialog")?)
            },
            mimiSubmitDebugMessage: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        messageSeverity: MimiDebugMessageSeverityFlags,
                        callbackData: *const MimiDebugMessengerCallbackData,
                    ) -> MimiResult,
                >(find(c"mimiSubmitDebugMessage")?)
            },
            mimiTranslate: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        id: *const c_char,
                        argCount: u32,
                        args: *const MimiTranslationArg,
                        textCapacityInput: u32,
                        textCountOutput: *mut u32,
                        text: *mut c_char,
                    ) -> MimiResult,
                >(find(c"mimiTranslate")?)
            },
            mimiTranslateExtension: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        extensionName: *const c_char,
                        id: *const c_char,
                        argCount: u32,
                        args: *const MimiTranslationArg,
                        textCapacityInput: u32,
                        textCountOutput: *mut u32,
                        text: *mut c_char,
                    ) -> MimiResult,
                >(find(c"mimiTranslateExtension")?)
            },
            mimiWithdrawNotification: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(instance: MimiInstance, id: *const c_char) -> MimiResult,
                >(find(c"mimiWithdrawNotification")?)
            },
        })
    }
}
