/* mitsuami's C API. Generated from the crate's Rust source by mitsuami-ffi-gen:
 * don't edit. */

#ifndef MITSUAMI_H
#define MITSUAMI_H

#include <stddef.h>
#include <stdint.h>

#if defined(_WIN32) && !defined(MIMI_STATIC)
#define MIMI_API __declspec(dllimport)
#else
#define MIMI_API
#endif

/** A version, as `MimiVersion` holds it: 16 bits of major, 16 of minor, 32 of
 * patch. */
#define MIMI_MAKE_VERSION(major, minor, patch) \
  ((((uint64_t)(major) & 0xffffULL) << 48) |   \
   (((uint64_t)(minor) & 0xffffULL) << 32) |   \
   ((uint64_t)(patch) & 0xffffffffULL))
#define MIMI_VERSION_MAJOR(version) \
  ((uint16_t)(((uint64_t)(version) >> 48) & 0xffffULL))
#define MIMI_VERSION_MINOR(version) \
  ((uint16_t)(((uint64_t)(version) >> 32) & 0xffffULL))
#define MIMI_VERSION_PATCH(version) \
  ((uint32_t)((uint64_t)(version) & 0xffffffffULL))
/** The API this header declares: what `MimiApplicationInfo.apiVersion` takes.
 */
#define MIMI_CURRENT_API_VERSION MIMI_MAKE_VERSION(1, 0, 0)

/** Whether a `MimiResult` succeeded (`MIMI_SUCCESS` or a positive code) or
 * failed. */
#define MIMI_SUCCEEDED(result) ((result) >= 0)
#define MIMI_FAILED(result) ((result) < 0)
#define MIMI_UNQUALIFIED_SUCCESS(result) ((result) == 0)

/* Handles: on 64-bit targets each is its own pointer type, so the compiler
   tells them apart; under it is an id, never an address. */
#if !defined(MIMI_DEFINE_HANDLE)
#if defined(__LP64__) || defined(_WIN64) ||                            \
    (defined(__x86_64__) && !defined(__ILP32__)) || defined(_M_X64) || \
    defined(__ia64) || defined(_M_IA64) || defined(__aarch64__) ||     \
    defined(_M_ARM64) || defined(__powerpc64__)
#define MIMI_DEFINE_HANDLE(object) typedef struct object##_T* object;
#else
#define MIMI_DEFINE_HANDLE(object) typedef uint64_t object;
#endif
#endif

#if !defined(MIMI_NULL_HANDLE)
#if defined(__cplusplus) && \
    ((defined(_MSVC_LANG) && _MSVC_LANG >= 201103L) || __cplusplus >= 201103L)
#define MIMI_NULL_HANDLE nullptr
#else
#define MIMI_NULL_HANDLE 0
#endif
#endif

#if defined(__cplusplus)
extern "C" {
#endif

/**
 * A row's key: the app's, unique among a list's, table's or tree's rows.
 */
typedef uint64_t MimiRowKey;

/**
 * A boolean, 32 bits as Vulkan's and OpenXR's are, so bindings don't
 * guess C's `bool`. 0 is false and any other value true, as in C's own
 * tests; the library only ever writes `MIMI_TRUE` or `MIMI_FALSE`.
 */
typedef uint32_t MimiBool32;

/**
 * A version: `MIMI_MAKE_VERSION(major, minor, patch)`.
 */
typedef uint64_t MimiVersion;

typedef uint64_t MimiFlags64;

/**
 * The size of `MimiExtensionProperties.extensionName`.
 */
#define MIMI_MAX_EXTENSION_NAME_SIZE ((size_t)128)
/**
 * The numbers of extensions nobody reserved: one in the works, or an
 * app's own. Their tag starts with `X` (`MIMI_XBTV_editor`), which no
 * reserved tag does, and they're picked without asking: two that picked
 * the same can't both be registered.
 */
#define MIMI_ADHOC_EXTENSION_NUMBER_FIRST ((uint32_t)10000)
/**
 * The last number of the range `MIMI_ADHOC_EXTENSION_NUMBER_FIRST`
 * starts.
 */
#define MIMI_ADHOC_EXTENSION_NUMBER_LAST ((uint32_t)20000)
/**
 * The size of the buffer `mimiResultToString` writes.
 */
#define MIMI_MAX_RESULT_STRING_SIZE ((size_t)64)
/**
 * How large a key code's name is, with its NUL: what
 * `mimiKeyCodeToString`'s buffer holds.
 */
#define MIMI_MAX_KEY_CODE_STRING_SIZE ((size_t)32)
#define MIMI_TRUE ((MimiBool32)1)
#define MIMI_FALSE ((MimiBool32)0)

/**
 * A canvas while a draw callback runs: `MIMI_DEFINE_HANDLE`, gone when the
 * callback returns.
 * Belongs to a `MimiInstance`, destroyed with it.
 */
MIMI_DEFINE_HANDLE(MimiCanvas)

/**
 * A GPU surface's native surface, acquired by the app: `MIMI_DEFINE_HANDLE`.
 * It keeps the native surface alive, after its node is gone too, until
 * `mimiReleaseSurface`, so what the app made on it never outlives it. Any
 * thread may use it.
 * Belongs to a `MimiInstance`, destroyed with it.
 */
MIMI_DEFINE_HANDLE(MimiSurface)

/**
 * The instance: the app. `MIMI_DEFINE_HANDLE` in the header, so each
 * handle type is its own pointer type on 64-bit targets; under it is an
 * id, never an address.
 */
MIMI_DEFINE_HANDLE(MimiInstance)

/**
 * A node: a widget or a window. Its id is never reused, so a destroyed
 * node's handle is `MIMI_ERROR_HANDLE_INVALID`, never another node.
 * Belongs to a `MimiInstance`, destroyed with it.
 */
MIMI_DEFINE_HANDLE(MimiNode)

/**
 * A timer: made by `mimiCreateTimer`, ended only by `mimiDestroyTimer` (a
 * one-shot timer stops once it has fired) or with the instance.
 * Belongs to a `MimiInstance`, destroyed with it.
 */
MIMI_DEFINE_HANDLE(MimiTimer)

/**
 * A one-shot request while it waits for its answer: made by the call
 * that asks (`mimiShowAlert`…), ended by the event that answers it, which
 * names it. `mimiCancelRequest` hurries that answer, as cancelled.
 * Belongs to a `MimiInstance`, destroyed with it.
 */
MIMI_DEFINE_HANDLE(MimiRequest)

/**
 * What assistive technology asked of a drawn widget.
 */
typedef int32_t MimiDrawnAction;
enum {
  MIMI_DRAWN_ACTION_ACTIVATE = 1,
  MIMI_DRAWN_ACTION_INCREMENT = 2,
  MIMI_DRAWN_ACTION_DECREMENT = 3,
  MIMI_DRAWN_ACTION_SET_VALUE = 4
};

/**
 * A press of the pointer's primary button, or its release.
 */
typedef int32_t MimiPointerKind;
enum { MIMI_POINTER_KIND_DOWN = 1, MIMI_POINTER_KIND_UP = 2 };

/**
 * A step of a path, with the points it takes: none for `CLOSE`, `points[0]`
 * for `MOVE_TO` and `LINE_TO`, all three for `CUBIC_TO` (two controls,
 * then the end).
 */
typedef int32_t MimiPathVerb;
enum {
  MIMI_PATH_VERB_MOVE_TO = 1,
  MIMI_PATH_VERB_LINE_TO = 2,
  MIMI_PATH_VERB_CUBIC_TO = 3,
  MIMI_PATH_VERB_CLOSE = 4
};

/**
 * The toolkit a library shows its UI with: what an app picks the
 * platform's own strings by, such as icons' names (an SF Symbol, a
 * symbolic theme icon, a Breeze icon, a Segoe Fluent Icons glyph). Fixed
 * as the library was built, or, for a library built with both of a
 * platform's toolkits (mitsuami's `gtk-kde`, `win32-fallback`), chosen as
 * the app starts, as Rust's `toolkit()` says and `platform!`'s toolkit
 * arms follow.
 */
typedef int32_t MimiToolkit;
enum {
  /**
   * AppKit, on macOS.
   */
  MIMI_TOOLKIT_APPKIT = 1,
  /**
   * WinUI 3, on Windows.
   */
  MIMI_TOOLKIT_WINUI = 2,
  /**
   * GTK 4 and libadwaita, on Linux.
   */
  MIMI_TOOLKIT_GTK = 3,
  /**
   * Qt Quick and Kirigami, on Linux: a build with mitsuami's `kde` feature,
   * or `gtk-kde` in a KDE Plasma session.
   */
  MIMI_TOOLKIT_QT = 4,
  /**
   * The classic Win32 controls, on Windows: a build with mitsuami's `win32`
   * feature, or `win32-fallback` where the Windows App Runtime can't join
   * the process. Its native extension is `MIMI_ROP_win32_native`.
   */
  MIMI_TOOLKIT_WIN32 = 5
};

/**
 * What a translation's argument is.
 */
typedef int32_t MimiTranslationArgType;
enum {
  MIMI_TRANSLATION_ARG_TYPE_STRING = 0,
  /**
   * A number, formatted for the language.
   */
  MIMI_TRANSLATION_ARG_TYPE_NUMBER = 1,
  /**
   * A moment, `number` seconds since 1970 (UTC), for Fluent's `DATETIME`.
   */
  MIMI_TRANSLATION_ARG_TYPE_DATE = 2,
  /**
   * No value: a selector's default variant, an empty placeable.
   */
  MIMI_TRANSLATION_ARG_TYPE_NONE = 3
};

/**
 * How a number is written.
 */
typedef int32_t MimiNumberStyle;
enum {
  MIMI_NUMBER_STYLE_DECIMAL = 0,
  /**
   * The value times 100, with the region's percent sign.
   */
  MIMI_NUMBER_STYLE_PERCENT = 1,
  /**
   * An amount of `MimiNumberFormat.currency`.
   */
  MIMI_NUMBER_STYLE_CURRENCY = 2
};

/**
 * How a currency is named next to its amount.
 */
typedef int32_t MimiCurrencyDisplay;
enum {
  /**
   * Its symbol (€), where the region has one.
   */
  MIMI_CURRENCY_DISPLAY_SYMBOL = 0,
  /**
   * Its code (EUR).
   */
  MIMI_CURRENCY_DISPLAY_CODE = 1,
  /**
   * Its name (euros), where the platform has one.
   */
  MIMI_CURRENCY_DISPLAY_NAME = 2
};

/**
 * How long a date or a time is written, from the shortest (`9/29/26`,
 * `3:04 PM`) to the longest (`Tuesday, September 29, 2026`).
 */
typedef int32_t MimiDateTimeStyle;
enum {
  /**
   * Not shown.
   */
  MIMI_DATE_TIME_STYLE_NONE = 0,
  MIMI_DATE_TIME_STYLE_SHORT = 1,
  MIMI_DATE_TIME_STYLE_MEDIUM = 2,
  MIMI_DATE_TIME_STYLE_LONG = 3,
  MIMI_DATE_TIME_STYLE_FULL = 4
};

/**
 * How a length is measured.
 */
typedef int32_t MimiLengthUnit;
enum {
  /**
   * As the layout decides: a zeroed length is auto.
   */
  MIMI_LENGTH_UNIT_AUTO = 0,
  /**
   * Points.
   */
  MIMI_LENGTH_UNIT_POINTS = 1,
  /**
   * One of the platform's spacings: `value` is a `MimiSpacing`.
   */
  MIMI_LENGTH_UNIT_SPACING = 2,
  /**
   * A percentage of the container's.
   */
  MIMI_LENGTH_UNIT_PERCENT = 3,
  /**
   * The node's font size.
   */
  MIMI_LENGTH_UNIT_EM = 4,
  /**
   * The platform's body font size.
   */
  MIMI_LENGTH_UNIT_REM = 5,
  /**
   * The node's natural size: a list's least or most size, as high as its
   * rows.
   */
  MIMI_LENGTH_UNIT_MAX_CONTENT = 6,
  /**
   * A fraction of a grid's free space: grid tracks only.
   */
  MIMI_LENGTH_UNIT_FR = 7,
  /**
   * A percentage of the window's content's width.
   */
  MIMI_LENGTH_UNIT_VW = 8,
  /**
   * A percentage of the window's content's height.
   */
  MIMI_LENGTH_UNIT_VH = 9,
  /**
   * A percentage of the window's content's smaller side.
   */
  MIMI_LENGTH_UNIT_VMIN = 10,
  /**
   * A percentage of the window's content's larger side.
   */
  MIMI_LENGTH_UNIT_VMAX = 11,
  /**
   * Its content's least size: grid tracks only, as both a track's least and
   * its most.
   */
  MIMI_LENGTH_UNIT_MIN_CONTENT = 12
};

/**
 * The platform's own spacings, which follow its design: a length's
 * `value` with `MIMI_LENGTH_UNIT_SPACING`.
 */
typedef int32_t MimiSpacing;
enum {
  MIMI_SPACING_NONE = 0,
  MIMI_SPACING_XS = 1,
  MIMI_SPACING_SM = 2,
  MIMI_SPACING_MD = 3,
  MIMI_SPACING_LG = 4,
  MIMI_SPACING_XL = 5,
  /**
   * A level of indentation, as the platform's forms indent.
   */
  MIMI_SPACING_INDENT = 6
};

/**
 * Which way a container lays out its children.
 */
typedef int32_t MimiLayoutDirection;
enum {
  MIMI_LAYOUT_DIRECTION_COLUMN = 0,
  MIMI_LAYOUT_DIRECTION_ROW = 1,
  /**
   * A row from its end: the first child at the end of the text's
   * direction.
   */
  MIMI_LAYOUT_DIRECTION_ROW_REVERSE = 2,
  /**
   * A column from the bottom: the first child last.
   */
  MIMI_LAYOUT_DIRECTION_COLUMN_REVERSE = 3
};

/**
 * Where children go across a container (`alignItems`), or one child
 * (`alignSelf`).
 */
typedef int32_t MimiAlign;
enum {
  /**
   * The container's own: stretch, for a child its container's.
   */
  MIMI_ALIGN_AUTO = 0,
  MIMI_ALIGN_START = 1,
  MIMI_ALIGN_END = 2,
  MIMI_ALIGN_CENTER = 3,
  MIMI_ALIGN_STRETCH = 4,
  MIMI_ALIGN_BASELINE = 5
};

/**
 * Where children go along a container, and the room between them.
 */
typedef int32_t MimiJustify;
enum {
  /**
   * At the start.
   */
  MIMI_JUSTIFY_AUTO = 0,
  MIMI_JUSTIFY_START = 1,
  MIMI_JUSTIFY_END = 2,
  MIMI_JUSTIFY_CENTER = 3,
  MIMI_JUSTIFY_STRETCH = 4,
  MIMI_JUSTIFY_SPACE_BETWEEN = 5,
  MIMI_JUSTIFY_SPACE_AROUND = 6,
  MIMI_JUSTIFY_SPACE_EVENLY = 7
};

/**
 * How a container lays out its children.
 */
typedef int32_t MimiDisplay;
enum {
  /**
   * In a row or a column (`direction`).
   */
  MIMI_DISPLAY_FLEX = 0,
  /**
   * In a grid's tracks (`gridRows`, `gridColumns`).
   */
  MIMI_DISPLAY_GRID = 1,
  /**
   * One below the other, each as wide as the container, as a page's
   * paragraphs.
   */
  MIMI_DISPLAY_BLOCK = 2
};

/**
 * How a node is placed.
 */
typedef int32_t MimiPosition;
enum {
  /**
   * In the flow, moved by `inset`.
   */
  MIMI_POSITION_RELATIVE = 0,
  /**
   * Out of the flow, `inset` from its container's edges.
   */
  MIMI_POSITION_ABSOLUTE = 1
};

/**
 * What a menu item is, in a flat list: a submenu is its
 * `SUBMENU_BEGIN` (its title), its items, and its `SUBMENU_END`.
 * Submenus go 16 deep at most.
 */
typedef int32_t MimiMenuItemKind;
enum {
  MIMI_MENU_ITEM_KIND_ITEM = 0,
  MIMI_MENU_ITEM_KIND_SEPARATOR = 1,
  MIMI_MENU_ITEM_KIND_SUBMENU_BEGIN = 2,
  MIMI_MENU_ITEM_KIND_SUBMENU_END = 3
};

/**
 * A menu item's mark.
 */
typedef int32_t MimiMenuCheck;
enum {
  MIMI_MENU_CHECK_NONE = 0,
  MIMI_MENU_CHECK_CHECKBOX_OFF = 1,
  MIMI_MENU_CHECK_CHECKBOX_ON = 2,
  MIMI_MENU_CHECK_RADIO_OFF = 3,
  MIMI_MENU_CHECK_RADIO_ON = 4
};

/**
 * An item every app has, which a platform may move to a place of its own
 * (macOS's app menu). Menu bars only.
 */
typedef int32_t MimiMenuRole;
enum {
  MIMI_MENU_ROLE_NONE = 0,
  MIMI_MENU_ROLE_ABOUT = 1,
  MIMI_MENU_ROLE_SETTINGS = 2,
  MIMI_MENU_ROLE_QUIT = 3
};

/**
 * Which menu: what `mimiSetMenu` sets and what a chosen item came from.
 */
typedef int32_t MimiMenuTarget;
enum {
  /**
   * A node's context menu, shown on the platform's own gestures.
   */
  MIMI_MENU_TARGET_CONTEXT_MENU = 1,
  /**
   * A menu button's or split button's menu.
   */
  MIMI_MENU_TARGET_BUTTON_MENU = 2,
  /**
   * The app's or a window's menu bar.
   */
  MIMI_MENU_TARGET_MENU_BAR = 3,
  /**
   * The tray icon's menu.
   */
  MIMI_MENU_TARGET_TRAY = 4,
  /**
   * The menu of one of a sidebar's items (`MimiSidebarItem.menuItems`),
   * chosen from the sidebar: apart from the sidebar's own context menu.
   * Set with the sidebar's sections, not by `mimiSetMenu`.
   */
  MIMI_MENU_TARGET_SIDEBAR_ITEM = 5
};

/**
 * What a node is.
 */
typedef int32_t MimiNodeKind;
enum {
  /**
   * A box that lays out its children: a column unless its layout says
   * otherwise.
   */
  MIMI_NODE_KIND_CONTAINER = 1,
  MIMI_NODE_KIND_TEXT = 2,
  MIMI_NODE_KIND_BUTTON = 3,
  MIMI_NODE_KIND_TOGGLE_BUTTON = 4,
  MIMI_NODE_KIND_MENU_BUTTON = 5,
  MIMI_NODE_KIND_SPLIT_BUTTON = 6,
  MIMI_NODE_KIND_TEXT_INPUT = 7,
  MIMI_NODE_KIND_PASSWORD_INPUT = 8,
  MIMI_NODE_KIND_SEARCH_INPUT = 9,
  MIMI_NODE_KIND_TEXT_AREA = 10,
  MIMI_NODE_KIND_CHECKBOX = 11,
  MIMI_NODE_KIND_SWITCH = 12,
  /**
   * A drop-down: one of its options is always chosen.
   */
  MIMI_NODE_KIND_SELECT = 13,
  MIMI_NODE_KIND_RADIO_GROUP = 14,
  MIMI_NODE_KIND_SLIDER = 15,
  MIMI_NODE_KIND_NUMBER_INPUT = 16,
  MIMI_NODE_KIND_COLOR_WELL = 17,
  MIMI_NODE_KIND_PROGRESS = 18,
  MIMI_NODE_KIND_SPINNER = 19,
  MIMI_NODE_KIND_SEPARATOR = 20,
  MIMI_NODE_KIND_IMAGE = 21,
  /**
   * An icon from the platform's own set, by name, or a vector icon.
   */
  MIMI_NODE_KIND_ICON = 22,
  /**
   * A file's or folder's icon, as the platform's file manager shows it.
   */
  MIMI_NODE_KIND_FILE_ICON = 23,
  /**
   * A titled box around related controls: a column.
   */
  MIMI_NODE_KIND_GROUP = 24,
  /**
   * Two panes the user resizes: its two children, side by side, or one over
   * the other with `MIMI_ENUM_PROPERTY_ORIENTATION`. The first is as long as
   * `MIMI_NUMBER_PROPERTY_VALUE` (its content's, until it's set), and the
   * second takes the rest. A pane's least width (or height) in its layout
   * is as far as the divider goes. A pane left less room than its content
   * is cut off at the divider, on every platform; for it to scroll instead,
   * make it a list or put it in a scroll view.
   */
  MIMI_NODE_KIND_SPLIT = 25,
  /**
   * A tab view: each child container is a page.
   */
  MIMI_NODE_KIND_TABS = 26,
  /**
   * A document tab strip: its titles are its tabs.
   */
  MIMI_NODE_KIND_DOCUMENT_TABS = 27,
  /**
   * A container shown over the content, anchored to its parent.
   */
  MIMI_NODE_KIND_POPOVER = 28,
  /**
   * A container in a window's toolbar.
   */
  MIMI_NODE_KIND_TOOLBAR_ITEM = 29,
  /**
   * A window's sidebar.
   */
  MIMI_NODE_KIND_SIDEBAR = 30,
  /**
   * A surface the app draws on with its own GPU API.
   */
  MIMI_NODE_KIND_GPU_SURFACE = 31,
  /**
   * Made by `mimiCreateWindow`.
   */
  MIMI_NODE_KIND_WINDOW = 32,
  /**
   * Made by `mimiCreateScrollView`.
   */
  MIMI_NODE_KIND_SCROLL_VIEW = 33,
  MIMI_NODE_KIND_LIST = 34,
  MIMI_NODE_KIND_TABLE = 35,
  MIMI_NODE_KIND_TREE = 36,
  /**
   * A widget the app draws.
   */
  MIMI_NODE_KIND_DRAWN = 37,
  /**
   * A view the app made with the platform's own toolkit.
   */
  MIMI_NODE_KIND_NATIVE_VIEW = 38,
  /**
   * A group of nodes laid out as its parent's own children, never shown
   * itself: what a binding's control flow (a part shown or not, a list of
   * views) keeps its nodes in, so changing them changes the parent's in
   * place. `mimiCreateNode` makes it; it takes no properties.
   */
  MIMI_NODE_KIND_FRAGMENT = 39
};

/**
 * Which way a scroll view scrolls.
 */
typedef int32_t MimiScrollAxes;
enum {
  MIMI_SCROLL_AXES_VERTICAL = 0,
  MIMI_SCROLL_AXES_HORIZONTAL = 1,
  MIMI_SCROLL_AXES_BOTH = 2
};

/**
 * A node's text that `mimiSetTextProperty` sets.
 */
typedef int32_t MimiTextProperty;
enum {
  /**
   * A text's text.
   */
  MIMI_TEXT_PROPERTY_TEXT = 1,
  /**
   * A button's caption; a checkbox's or a switch's label; for controls
   * that show none, the name assistive technology reads.
   */
  MIMI_TEXT_PROPERTY_LABEL = 2,
  /**
   * A window's or a group's title.
   */
  MIMI_TEXT_PROPERTY_TITLE = 3,
  /**
   * A text field's text.
   */
  MIMI_TEXT_PROPERTY_VALUE = 4,
  /**
   * What a text field shows while it's empty.
   */
  MIMI_TEXT_PROPERTY_PLACEHOLDER = 5,
  /**
   * What the platform shows by the pointer when it rests on a control.
   */
  MIMI_TEXT_PROPERTY_TOOLTIP = 6,
  /**
   * An icon's name in the platform's own set: an SF Symbol, a themed icon,
   * a Segoe Fluent Icons glyph.
   */
  MIMI_TEXT_PROPERTY_ICON = 7,
  /**
   * What's wrong with a text field's text; empty: nothing.
   */
  MIMI_TEXT_PROPERTY_ERROR = 8,
  /**
   * The file or folder a file icon shows the icon of: a path in the
   * platform's own encoding (on Unix its bytes, on Windows WTF-8). An empty
   * one names nothing, and is refused.
   */
  MIMI_TEXT_PROPERTY_FILE = 9,
  /**
   * What tests find the node by.
   */
  MIMI_TEXT_PROPERTY_TEST_ID = 10,
  /**
   * The name assistive technology reads.
   */
  MIMI_TEXT_PROPERTY_A11Y_LABEL = 11,
  /**
   * More about the node, read after its name: what a field is for.
   */
  MIMI_TEXT_PROPERTY_A11Y_DESCRIPTION = 12,
  /**
   * Its value as read out ("3 of 5", "50%"), for a control composed of
   * others; empty: the widget's own.
   */
  MIMI_TEXT_PROPERTY_A11Y_VALUE = 13,
  /**
   * The image file an image shows, decoded by the platform: PNG and JPEG
   * everywhere, other formats where the platform reads them. It's read when
   * set; set it again to read a file that changed. Pixels in memory are
   * `mimiSetImagePixels`'. A path in the platform's own encoding (on Unix
   * its bytes, on Windows WTF-8).
   */
  MIMI_TEXT_PROPERTY_IMAGE_FILE = 14
};

/**
 * A node's flag that `mimiSetBoolProperty` sets.
 */
typedef int32_t MimiBoolProperty;
enum {
  /**
   * It takes input (nodes are enabled unless set false).
   */
  MIMI_BOOL_PROPERTY_ENABLED = 1,
  /**
   * A checkbox, a switch or a toggle button is on.
   */
  MIMI_BOOL_PROPERTY_CHECKED = 2,
  /**
   * Document tabs' close buttons (and the platform's close keys).
   */
  MIMI_BOOL_PROPERTY_TABS_CLOSABLE = 3,
  /**
   * Document tabs the user can drag to another place.
   */
  MIMI_BOOL_PROPERTY_TABS_REORDERABLE = 4,
  /**
   * Document tabs' new-tab button.
   */
  MIMI_BOOL_PROPERTY_NEW_TAB_BUTTON = 5,
  /**
   * A button shows only its icon; its caption stays its name.
   */
  MIMI_BOOL_PROPERTY_ICON_ONLY = 6,
  /**
   * A container that's its window's header: on macOS a strip in the title
   * bar, under the title, spanning the window; elsewhere the content's top.
   */
  MIMI_BOOL_PROPERTY_HEADER = 7,
  /**
   * A container reports `MIMI_TYPE_EVENT_DATA_CLICKED` when it, or a label
   * or icon inside it, is clicked (a control inside keeps its clicks).
   * Pointers only.
   */
  MIMI_BOOL_PROPERTY_CLICKABLE = 8,
  /**
   * A container that's a pane down its window's side that navigates: on
   * WinUI under tabs in the title bar, on the chosen tab's layer.
   */
  MIMI_BOOL_PROPERTY_SIDEBAR_PANE = 9,
  /**
   * A text the user can select and copy. Set it before the text is in a
   * window: a platform may not change it afterwards.
   */
  MIMI_BOOL_PROPERTY_SELECTABLE = 10,
  /**
   * A popover is shown by its parent.
   */
  MIMI_BOOL_PROPERTY_POPOVER_SHOWN = 11,
  /**
   * A search field searches on Return (and when cleared), not as the user
   * types.
   */
  MIMI_BOOL_PROPERTY_SEARCH_ON_RETURN = 12,
  /**
   * A container the pointer passes through, with everything in it, to
   * what's under it.
   */
  MIMI_BOOL_PROPERTY_CLICK_THROUGH = 13,
  /**
   * A text field or text area shows its text, which can be selected, but
   * not edited.
   */
  MIMI_BOOL_PROPERTY_READ_ONLY = 14,
  /**
   * A text area's lines wrap to its width (they do unless set false).
   */
  MIMI_BOOL_PROPERTY_LINE_WRAP = 15,
  /**
   * A text area keeps its end in view as its text is set: a log.
   */
  MIMI_BOOL_PROPERTY_FOLLOWS_END = 16,
  /**
   * A container reports the pointer coming over it, or anything inside it,
   * and leaving (`MIMI_TYPE_EVENT_DATA_HOVER_CHANGED`).
   */
  MIMI_BOOL_PROPERTY_REPORTS_HOVER = 17,
  /**
   * A sidebar is shown beside the window's content, or hidden, as the
   * platform hides one.
   */
  MIMI_BOOL_PROPERTY_SIDEBAR_SHOWN = 18,
  /**
   * A checkbox shows the mixed state (some of what it stands for is on),
   * over `CHECKED`. A click leaves it wherever the platform lands; the app
   * clears it then.
   */
  MIMI_BOOL_PROPERTY_MIXED = 19,
  /**
   * A number field goes from its maximum to its minimum when stepped past
   * it, and back. Unset, the platform's: AppKit's stepper wraps, GTK's,
   * Qt's and WinUI's stop. Numbers typed past an end are clamped.
   */
  MIMI_BOOL_PROPERTY_WRAP_AROUND = 20,
  /**
   * A text in italics.
   */
  MIMI_BOOL_PROPERTY_ITALIC = 21,
  /**
   * A spinner spins. Stopped, it shows nothing but keeps its place.
   */
  MIMI_BOOL_PROPERTY_RUNNING = 22,
  /**
   * A scroll view shows its scroll bars, as the platform shows them (it does
   * unless set false). Without them it still scrolls.
   */
  MIMI_BOOL_PROPERTY_SCROLL_BARS = 23,
  /**
   * A container reports `MIMI_TYPE_EVENT_DATA_DOUBLE_CLICKED` when it, or a
   * label inside it, is double-clicked. Pointers only.
   */
  MIMI_BOOL_PROPERTY_DOUBLE_CLICKABLE = 24,
  /**
   * A file icon shows a preview of what's in the file, where the platform
   * makes one.
   */
  MIMI_BOOL_PROPERTY_THUMBNAIL = 25,
  /**
   * A window fills its screen, the platform's own way.
   */
  MIMI_BOOL_PROPERTY_FULL_SCREEN = 26,
  /**
   * A window fills its screen's work area, as the platform's maximize (on
   * macOS, zoom) does.
   */
  MIMI_BOOL_PROPERTY_MAXIMIZED = 27,
  /**
   * The user can resize a window (they can unless set false).
   */
  MIMI_BOOL_PROPERTY_RESIZABLE = 28,
  /**
   * Leaves the node, and what's in it, out of what assistive technology
   * reads: decoration, or the parts of a control composed of others.
   */
  MIMI_BOOL_PROPERTY_A11Y_HIDDEN = 29,
  /**
   * The node sends `MIMI_TYPE_EVENT_DATA_NODE_RESIZED` as its laid-out size
   * changes, and once when this is set.
   */
  MIMI_BOOL_PROPERTY_REPORTS_SIZE = 30,
  /**
   * The node's context menu is built each time it opens: the platform
   * opening it sends `MIMI_TYPE_EVENT_DATA_MENU_OPENING`, and the menu the app
   * sets with `mimiSetMenu` then is the one shown (it depends on what's
   * selected or under the pointer then).
   */
  MIMI_BOOL_PROPERTY_BUILDS_CONTEXT_MENU = 31,
  /**
   * As `BUILDS_CONTEXT_MENU`, for a menu button's menu (a split button's is
   * set, not built: AppKit's and WinUI's build theirs before showing).
   */
  MIMI_BOOL_PROPERTY_BUILDS_BUTTON_MENU = 32,
  /**
   * A GPU surface takes focus, keys and the pointer, reporting them as
   * `MIMI_TYPE_EVENT_DATA_SURFACE_*` input events.
   */
  MIMI_BOOL_PROPERTY_TAKES_INPUT = 33,
  /**
   * A GPU surface hides and holds the cursor, reporting its moves as
   * `SURFACE_MOTION`; the platform may end it (`POINTER_LOCK_ENDED`).
   */
  MIMI_BOOL_PROPERTY_POINTER_LOCK = 34,
  /**
   * A GPU surface takes every key, the system's shortcuts too as far as the
   * platform lets an app, while it has focus (`KEYBOARD_GRAB_ENDED`).
   */
  MIMI_BOOL_PROPERTY_KEYBOARD_GRAB = 35,
  /**
   * A GPU surface that takes input takes text as a text field does: keys
   * report what they type, and input methods compose in it.
   */
  MIMI_BOOL_PROPERTY_TEXT_INPUT = 36,
  /**
   * While a GPU surface takes text, whether the platform's input methods
   * compose in it; on unless set false.
   */
  MIMI_BOOL_PROPERTY_INPUT_METHOD = 37,
  /**
   * Where what the app presents isn't opaque, the window's backdrop shows
   * through the GPU surface (AppKit's vibrancy).
   */
  MIMI_BOOL_PROPERTY_TRANSPARENT = 38
};

/**
 * A node's number that `mimiSetNumberProperty` sets.
 */
typedef int32_t MimiNumberProperty;
enum {
  /**
   * A progress bar's, a slider's or a number field's value; a split's first
   * pane's length, in points. A slider's or number field's is kept within
   * its range (`mimiSetNumberRange`).
   */
  MIMI_NUMBER_PROPERTY_VALUE = 1,
  /**
   * An icon's size, in points.
   */
  MIMI_NUMBER_PROPERTY_ICON_SIZE = 2,
  /**
   * A text's most lines, the last cut off with the platform's ellipsis; 0
   * shows them all.
   */
  MIMI_NUMBER_PROPERTY_MAX_LINES = 3,
  /**
   * How many lines tall a text area is at its natural size; it scrolls past
   * them.
   */
  MIMI_NUMBER_PROPERTY_LINES = 4,
  /**
   * How far along a progress bar is, from 0 to 1 (clamped); NaN or a
   * negative value: not known, an indeterminate bar the platform animates.
   */
  MIMI_NUMBER_PROPERTY_PROGRESS = 5
};

/**
 * A node's choice that `mimiSetEnumProperty` sets: its value is of the
 * enum each names.
 */
typedef int32_t MimiEnumProperty;
enum {
  /**
   * A `MimiTextStyle`.
   */
  MIMI_ENUM_PROPERTY_TEXT_STYLE = 1,
  /**
   * A `MimiFontWeight`.
   */
  MIMI_ENUM_PROPERTY_FONT_WEIGHT = 2,
  /**
   * A `MimiTextAlign`.
   */
  MIMI_ENUM_PROPERTY_TEXT_ALIGN = 3,
  /**
   * A `MimiTextDirection`.
   */
  MIMI_ENUM_PROPERTY_TEXT_DIRECTION = 4,
  /**
   * A `MimiTruncation`.
   */
  MIMI_ENUM_PROPERTY_TRUNCATION = 5,
  /**
   * A `MimiButtonRole`.
   */
  MIMI_ENUM_PROPERTY_BUTTON_ROLE = 6,
  /**
   * A `MimiButtonStyle`.
   */
  MIMI_ENUM_PROPERTY_BUTTON_STYLE = 7,
  /**
   * A `MimiInputPurpose`.
   */
  MIMI_ENUM_PROPERTY_INPUT_PURPOSE = 8,
  /**
   * A `MimiOrientation`.
   */
  MIMI_ENUM_PROPERTY_ORIENTATION = 9,
  /**
   * A `MimiTabsStyle`.
   */
  MIMI_ENUM_PROPERTY_TABS_STYLE = 10,
  /**
   * A `MimiDocumentTabsStyle`.
   */
  MIMI_ENUM_PROPERTY_DOCUMENT_TABS_STYLE = 11,
  /**
   * A `MimiHeaderEdge`.
   */
  MIMI_ENUM_PROPERTY_HEADER_EDGE = 12,
  /**
   * A `MimiSelectionMode`.
   */
  MIMI_ENUM_PROPERTY_SELECTION_MODE = 13,
  /**
   * A `MimiListStyle`.
   */
  MIMI_ENUM_PROPERTY_LIST_STYLE = 14,
  /**
   * A `MimiFileLookup`.
   */
  MIMI_ENUM_PROPERTY_FILE_LOOKUP = 15,
  /**
   * A `MimiImageFit`.
   */
  MIMI_ENUM_PROPERTY_IMAGE_FIT = 16,
  /**
   * A `MimiPlacement`: windows only.
   */
  MIMI_ENUM_PROPERTY_PLACEMENT = 17,
  /**
   * A GPU surface's cursor: `MimiCursor`. An image of the app's is
   * `mimiSetCursorImage`'s.
   */
  MIMI_ENUM_PROPERTY_CURSOR = 18,
  /**
   * Which way a scroll view scrolls: `MimiScrollAxes`, as it was made
   * (`mimiCreateScrollView`) or set since.
   */
  MIMI_ENUM_PROPERTY_SCROLL_AXES = 19
};

/**
 * A text's style, from the platform's type scale.
 */
typedef int32_t MimiTextStyle;
enum {
  MIMI_TEXT_STYLE_BODY = 0,
  MIMI_TEXT_STYLE_LARGE_TITLE = 1,
  MIMI_TEXT_STYLE_TITLE = 2,
  MIMI_TEXT_STYLE_HEADLINE = 3,
  MIMI_TEXT_STYLE_CALLOUT = 4,
  MIMI_TEXT_STYLE_CAPTION = 5,
  MIMI_TEXT_STYLE_MONOSPACE = 6
};

typedef int32_t MimiFontWeight;
enum {
  MIMI_FONT_WEIGHT_REGULAR = 0,
  MIMI_FONT_WEIGHT_MEDIUM = 1,
  MIMI_FONT_WEIGHT_SEMIBOLD = 2,
  MIMI_FONT_WEIGHT_BOLD = 3
};

/**
 * Where a text's lines go, by its direction.
 */
typedef int32_t MimiTextAlign;
enum {
  MIMI_TEXT_ALIGN_START = 0,
  MIMI_TEXT_ALIGN_CENTER = 1,
  MIMI_TEXT_ALIGN_END = 2
};

/**
 * Which way text runs, and so where `start` and `end` are.
 */
typedef int32_t MimiTextDirection;
enum {
  /**
   * Its container's, and at the top, the app's language's.
   */
  MIMI_TEXT_DIRECTION_INHERIT = 0,
  MIMI_TEXT_DIRECTION_LTR = 1,
  MIMI_TEXT_DIRECTION_RTL = 2
};

/**
 * Where a text too long for its room is cut, with the platform's ellipsis.
 */
typedef int32_t MimiTruncation;
enum {
  MIMI_TRUNCATION_END = 0,
  MIMI_TRUNCATION_START = 1,
  MIMI_TRUNCATION_MIDDLE = 2
};

/**
 * What a button does in its window.
 */
typedef int32_t MimiButtonRole;
enum {
  MIMI_BUTTON_ROLE_NORMAL = 0,
  /**
   * Return presses it.
   */
  MIMI_BUTTON_ROLE_DEFAULT = 1,
  /**
   * Escape presses it.
   */
  MIMI_BUTTON_ROLE_CANCEL = 2,
  /**
   * It deletes or discards: the platform marks it so.
   */
  MIMI_BUTTON_ROLE_DESTRUCTIVE = 3
};

typedef int32_t MimiButtonStyle;
enum {
  MIMI_BUTTON_STYLE_AUTOMATIC = 0,
  MIMI_BUTTON_STYLE_BORDERED = 1,
  MIMI_BUTTON_STYLE_BORDERLESS = 2,
  MIMI_BUTTON_STYLE_PROMINENT = 3
};

/**
 * What a text field is for, so the platform offers the right keyboard and
 * autofill.
 */
typedef int32_t MimiInputPurpose;
enum {
  MIMI_INPUT_PURPOSE_TEXT = 0,
  MIMI_INPUT_PURPOSE_EMAIL = 1,
  MIMI_INPUT_PURPOSE_URL = 2,
  MIMI_INPUT_PURPOSE_PHONE = 3
};

/**
 * A split's, a slider's or a separator's direction.
 */
typedef int32_t MimiOrientation;
enum { MIMI_ORIENTATION_HORIZONTAL = 0, MIMI_ORIENTATION_VERTICAL = 1 };

typedef int32_t MimiTabsStyle;
enum {
  MIMI_TABS_STYLE_AUTOMATIC = 0,
  MIMI_TABS_STYLE_TAB_BAR = 1,
  MIMI_TABS_STYLE_NAVIGATION = 2
};

typedef int32_t MimiDocumentTabsStyle;
enum {
  MIMI_DOCUMENT_TABS_STYLE_AUTOMATIC = 0,
  MIMI_DOCUMENT_TABS_STYLE_STRIP = 1,
  MIMI_DOCUMENT_TABS_STYLE_WINDOW = 2,
  MIMI_DOCUMENT_TABS_STYLE_TITLE_ROW = 3
};

/**
 * The line under a window's header.
 */
typedef int32_t MimiHeaderEdge;
enum {
  MIMI_HEADER_EDGE_AUTOMATIC = 0,
  MIMI_HEADER_EDGE_SOFT = 1,
  MIMI_HEADER_EDGE_HARD = 2
};

typedef int32_t MimiSelectionMode;
enum {
  MIMI_SELECTION_MODE_NONE = 0,
  MIMI_SELECTION_MODE_SINGLE = 1,
  MIMI_SELECTION_MODE_MULTIPLE = 2
};

typedef int32_t MimiListStyle;
enum {
  MIMI_LIST_STYLE_AUTOMATIC = 0,
  MIMI_LIST_STYLE_PLAIN = 1,
  MIMI_LIST_STYLE_FRAMED = 2
};

/**
 * Where a file icon's icon comes from.
 */
typedef int32_t MimiFileLookup;
enum {
  /**
   * The file itself, on disk.
   */
  MIMI_FILE_LOOKUP_DISK = 0,
  /**
   * Its name's extension: for files that aren't there.
   */
  MIMI_FILE_LOOKUP_FILE_NAME = 1,
  /**
   * A folder's icon.
   */
  MIMI_FILE_LOOKUP_FOLDER = 2
};

/**
 * How an image fills its box.
 */
typedef int32_t MimiImageFit;
enum {
  /**
   * Whole, its aspect kept.
   */
  MIMI_IMAGE_FIT_CONTAIN = 0,
  MIMI_IMAGE_FIT_STRETCH = 1
};

/**
 * Where a window first shows.
 */
typedef int32_t MimiPlacement;
enum {
  /**
   * Where the platform puts new windows.
   */
  MIMI_PLACEMENT_SYSTEM = 0,
  MIMI_PLACEMENT_CENTERED = 1
};

/**
 * The cursor over a GPU surface: the platform's own, by what it means. A
 * platform with none for one shows its arrow.
 */
typedef int32_t MimiCursor;
enum {
  /**
   * The platform's own: the arrow.
   */
  MIMI_CURSOR_DEFAULT = 0,
  /**
   * None: the pointer still moves, unseen (a machine that draws its own).
   */
  MIMI_CURSOR_HIDDEN = 1,
  /**
   * The I-beam, over text.
   */
  MIMI_CURSOR_TEXT = 2,
  /**
   * Busy: nothing can be done.
   */
  MIMI_CURSOR_WAIT = 3,
  /**
   * Busy, but it can still be used.
   */
  MIMI_CURSOR_PROGRESS = 4,
  /**
   * A link: the pointing hand.
   */
  MIMI_CURSOR_POINTER = 5,
  MIMI_CURSOR_CROSSHAIR = 6,
  MIMI_CURSOR_NOT_ALLOWED = 7,
  MIMI_CURSOR_HELP = 8,
  MIMI_CURSOR_MOVE = 9,
  MIMI_CURSOR_RESIZE_NORTH_SOUTH = 10,
  MIMI_CURSOR_RESIZE_EAST_WEST = 11,
  MIMI_CURSOR_RESIZE_NORTH_WEST_SOUTH_EAST = 12,
  MIMI_CURSOR_RESIZE_NORTH_EAST_SOUTH_WEST = 13
};

/**
 * A node's colour that `mimiSetColorProperty` sets.
 */
typedef int32_t MimiColorProperty;
enum {
  /**
   * A text's or an icon's colour; an icon in full colour keeps its own.
   */
  MIMI_COLOR_PROPERTY_TEXT = 1,
  /**
   * A colour well's colour: fixed, its alpha ignored.
   */
  MIMI_COLOR_PROPERTY_COLOR_WELL = 2
};

/**
 * One of the platform's own colours, which follow dark mode, high
 * contrast and the accent.
 */
typedef int32_t MimiSemanticColor;
enum {
  /**
   * Not one: the colour's fixed `r`, `g`, `b`, `a`.
   */
  MIMI_SEMANTIC_COLOR_NONE = 0,
  MIMI_SEMANTIC_COLOR_LABEL = 1,
  MIMI_SEMANTIC_COLOR_SECONDARY_LABEL = 2,
  MIMI_SEMANTIC_COLOR_PLACEHOLDER = 3,
  MIMI_SEMANTIC_COLOR_ACCENT = 4,
  /**
   * Text and icons on the accent colour.
   */
  MIMI_SEMANTIC_COLOR_ON_ACCENT = 5,
  MIMI_SEMANTIC_COLOR_SEPARATOR = 6,
  MIMI_SEMANTIC_COLOR_CONTROL_BACKGROUND = 7,
  MIMI_SEMANTIC_COLOR_WINDOW_BACKGROUND = 8,
  MIMI_SEMANTIC_COLOR_ERROR = 9,
  MIMI_SEMANTIC_COLOR_WARNING = 10,
  MIMI_SEMANTIC_COLOR_SUCCESS = 11
};

/**
 * A node's list of strings that `mimiSetStringsProperty` sets.
 */
typedef int32_t MimiStringsProperty;
enum {
  /**
   * A tab view's or document tabs' titles, in order: one per page for a tab
   * view (those past its pages wait for theirs).
   */
  MIMI_STRINGS_PROPERTY_TAB_TITLES = 1,
  /**
   * A drop-down's or radio group's options, in order.
   */
  MIMI_STRINGS_PROPERTY_OPTIONS = 2,
  /**
   * A tab view's icons, a name in the platform's own set per tab, in order
   * (an empty one: none), where the platform's tabs show one.
   */
  MIMI_STRINGS_PROPERTY_TAB_ICONS = 3
};

/**
 * A node's index that `mimiSetIndexProperty` sets.
 */
typedef int32_t MimiIndexProperty;
enum {
  /**
   * The chosen option, tab, document tab or sidebar item; none (-1) only
   * where the platform can show none (a sidebar can,
   * though GTK chooses its first item as the window shows, which the app
   * hears as the user's choice: `SELECTION_CHANGED`).
   */
  MIMI_INDEX_PROPERTY_SELECTED = 1
};

/**
 * A key on the keyboard, for shortcuts.
 */
typedef int32_t MimiKey;
enum {
  /**
   * The key that types `MimiShortcut.character`.
   */
  MIMI_KEY_CHARACTER = 0,
  MIMI_KEY_ENTER = 1,
  MIMI_KEY_ESCAPE = 2,
  MIMI_KEY_TAB = 3,
  /**
   * The key that deletes backwards: Delete (⌫) on Apple keyboards.
   */
  MIMI_KEY_BACKSPACE = 4,
  /**
   * The key that deletes forwards.
   */
  MIMI_KEY_DELETE = 5,
  MIMI_KEY_UP = 6,
  MIMI_KEY_DOWN = 7,
  MIMI_KEY_LEFT = 8,
  MIMI_KEY_RIGHT = 9,
  MIMI_KEY_HOME = 10,
  MIMI_KEY_END = 11,
  MIMI_KEY_PAGE_UP = 12,
  MIMI_KEY_PAGE_DOWN = 13,
  /**
   * A function key: `MimiShortcut.character` is its number (1 for F1).
   */
  MIMI_KEY_FUNCTION = 14
};

/**
 * What a node is to assistive technology, for `mimiSetA11yRole`: a
 * container composed of other controls can read out as one control.
 */
typedef int32_t MimiA11yRole;
enum {
  /**
   * The widget's own.
   */
  MIMI_A11Y_ROLE_DEFAULT = 0,
  /**
   * Nothing: read out as part of what's around it.
   */
  MIMI_A11Y_ROLE_NONE = 1,
  MIMI_A11Y_ROLE_WINDOW = 2,
  MIMI_A11Y_ROLE_GROUP = 3,
  MIMI_A11Y_ROLE_STATIC_TEXT = 4,
  MIMI_A11Y_ROLE_HEADING = 5,
  MIMI_A11Y_ROLE_BUTTON = 6,
  MIMI_A11Y_ROLE_TOGGLE_BUTTON = 7,
  MIMI_A11Y_ROLE_MENU_BUTTON = 8,
  MIMI_A11Y_ROLE_TEXT_FIELD = 9,
  MIMI_A11Y_ROLE_SEARCH_FIELD = 10,
  MIMI_A11Y_ROLE_TEXT_AREA = 11,
  MIMI_A11Y_ROLE_CHECKBOX = 12,
  MIMI_A11Y_ROLE_SWITCH = 13,
  MIMI_A11Y_ROLE_RADIO_GROUP = 14,
  MIMI_A11Y_ROLE_RADIO_BUTTON = 15,
  MIMI_A11Y_ROLE_COMBO_BOX = 16,
  MIMI_A11Y_ROLE_PROGRESS_BAR = 17,
  MIMI_A11Y_ROLE_IMAGE = 18,
  MIMI_A11Y_ROLE_SEPARATOR = 19,
  MIMI_A11Y_ROLE_SLIDER = 20,
  MIMI_A11Y_ROLE_SPIN_BUTTON = 21,
  MIMI_A11Y_ROLE_COLOR_WELL = 22,
  MIMI_A11Y_ROLE_LIST = 23,
  MIMI_A11Y_ROLE_LIST_ITEM = 24,
  MIMI_A11Y_ROLE_TABLE = 25,
  MIMI_A11Y_ROLE_COLUMN_HEADER = 26,
  MIMI_A11Y_ROLE_ROW = 27,
  MIMI_A11Y_ROLE_CELL = 28,
  MIMI_A11Y_ROLE_TREE = 29,
  MIMI_A11Y_ROLE_TREE_ITEM = 30,
  MIMI_A11Y_ROLE_SCROLL_AREA = 31,
  MIMI_A11Y_ROLE_TAB_GROUP = 32,
  MIMI_A11Y_ROLE_TAB = 33,
  MIMI_A11Y_ROLE_TAB_LIST = 34
};

/**
 * How a request ended.
 */
typedef int32_t MimiRequestOutcome;
enum {
  /**
   * Done: the answer has what was asked for.
   */
  MIMI_REQUEST_OUTCOME_COMPLETED = 0,
  /**
   * The user cancelled, the app did (`mimiCancelRequest`), or the instance
   * ended before the platform answered.
   */
  MIMI_REQUEST_OUTCOME_CANCELLED = 1,
  /**
   * The platform can't do it here (no notification server, no trash).
   */
  MIMI_REQUEST_OUTCOME_UNAVAILABLE = 2,
  /**
   * It failed: the event's message says why.
   */
  MIMI_REQUEST_OUTCOME_FAILED = 3
};

/**
 * Which request a `MIMI_TYPE_EVENT_DATA_REQUEST_FINISHED` answers.
 */
typedef int32_t MimiRequestType;
enum {
  MIMI_REQUEST_TYPE_LAUNCH = 1,
  MIMI_REQUEST_TYPE_TRASH = 2,
  MIMI_REQUEST_TYPE_NOTIFICATION = 3,
  MIMI_REQUEST_TYPE_CAPTURE = 4,
  /**
   * `mimiSetClipboardText`.
   */
  MIMI_REQUEST_TYPE_CLIPBOARD = 5
};

/**
 * How serious an alert is.
 */
typedef int32_t MimiAlertStyle;
enum {
  MIMI_ALERT_STYLE_INFO = 0,
  MIMI_ALERT_STYLE_WARNING = 1,
  MIMI_ALERT_STYLE_CRITICAL = 2
};

/**
 * What `mimiLaunch` opens.
 */
typedef int32_t MimiLaunchTarget;
enum {
  /**
   * A file or folder, in the app the platform opens it with: `target` is a
   * path in the platform's own encoding (on Unix its bytes, on Windows
   * WTF-8).
   */
  MIMI_LAUNCH_TARGET_PATH = 0,
  /**
   * A link, in the user's browser or the app for its scheme.
   */
  MIMI_LAUNCH_TARGET_URL = 1
};

/**
 * What a call did. `MIMI_SUCCESS` and the positive codes succeeded; the
 * negative ones failed and changed nothing. `MIMI_SUCCEEDED(r)` and
 * `MIMI_FAILED(r)` test them; the debug messenger says why one failed.
 */
typedef int32_t MimiResult;
enum {
  MIMI_SUCCESS = 0,
  /**
   * `mimiPumpEvents` waited its whole timeout and nothing happened.
   */
  MIMI_TIMEOUT_EXPIRED = 1,
  /**
   * An argument is wrong: a NULL that can't be, a struct of the wrong type,
   * a value out of its range, a string that isn't UTF-8.
   */
  MIMI_ERROR_VALIDATION_FAILURE = -1,
  /**
   * Something went wrong inside the library or the platform.
   */
  MIMI_ERROR_RUNTIME_FAILURE = -2,
  /**
   * A handle is `MIMI_NULL_HANDLE`, or names something destroyed.
   */
  MIMI_ERROR_HANDLE_INVALID = -3,
  /**
   * Called on another thread than the instance's.
   */
  MIMI_ERROR_WRONG_THREAD = -4,
  /**
   * Called when it can't be: before the instance runs, from a callback
   * that rules it out.
   */
  MIMI_ERROR_CALL_ORDER_INVALID = -5,
  /**
   * The buffer given to a two-call function is too small.
   */
  MIMI_ERROR_SIZE_INSUFFICIENT = -6,
  /**
   * Not on this platform, or not in this mode.
   */
  MIMI_ERROR_FEATURE_UNSUPPORTED = -7,
  /**
   * An extension asked for isn't in this library.
   */
  MIMI_ERROR_EXTENSION_NOT_PRESENT = -8,
  /**
   * The function's extension wasn't enabled.
   */
  MIMI_ERROR_FUNCTION_UNSUPPORTED = -9,
  /**
   * The app was written for an API version this library doesn't have.
   */
  MIMI_ERROR_API_VERSION_UNSUPPORTED = -10,
  /**
   * There already is one, of something there's one of.
   */
  MIMI_ERROR_LIMIT_REACHED = -11,
  /**
   * A file couldn't be read or written.
   */
  MIMI_ERROR_FILE_ACCESS_ERROR = -12,
  /**
   * The platform couldn't start.
   */
  MIMI_ERROR_INITIALIZATION_FAILED = -13
};

/**
 * Where rows dragged within a list or tree were dropped.
 */
typedef int32_t MimiRowDrop;
enum {
  /**
   * Onto `targetRow`.
   */
  MIMI_ROW_DROP_ONTO_ROW = 0,
  /**
   * Between rows, before `targetRow`.
   */
  MIMI_ROW_DROP_BEFORE_ROW = 1,
  /**
   * After the last row; `targetRow` is 0.
   */
  MIMI_ROW_DROP_AT_END = 2
};

/**
 * Which platform's native surface a GPU surface is: which platform
 * extension's getter gives its handles (`mimiGetWaylandSurfaceROP`…).
 */
typedef int32_t MimiSurfacePlatform;
enum {
  /**
   * One this library doesn't name.
   */
  MIMI_SURFACE_PLATFORM_UNKNOWN = 0,
  MIMI_SURFACE_PLATFORM_WAYLAND = 1,
  MIMI_SURFACE_PLATFORM_XCB = 2,
  MIMI_SURFACE_PLATFORM_XLIB = 3,
  MIMI_SURFACE_PLATFORM_APPKIT = 4,
  MIMI_SURFACE_PLATFORM_WIN32 = 5
};

/**
 * A key by where it is on the keyboard, whatever the layout says it types:
 * the W3C UI Events `code` names (`KEY_A` is the key right of Caps Lock,
 * also on an AZERTY keyboard).
 */
typedef int32_t MimiKeyCode;
enum {
  /**
   * A key without a name here: the event's `nativeCode` says which.
   */
  MIMI_KEY_CODE_UNIDENTIFIED = 0,
  MIMI_KEY_CODE_KEY_A = 1,
  MIMI_KEY_CODE_KEY_B = 2,
  MIMI_KEY_CODE_KEY_C = 3,
  MIMI_KEY_CODE_KEY_D = 4,
  MIMI_KEY_CODE_KEY_E = 5,
  MIMI_KEY_CODE_KEY_F = 6,
  MIMI_KEY_CODE_KEY_G = 7,
  MIMI_KEY_CODE_KEY_H = 8,
  MIMI_KEY_CODE_KEY_I = 9,
  MIMI_KEY_CODE_KEY_J = 10,
  MIMI_KEY_CODE_KEY_K = 11,
  MIMI_KEY_CODE_KEY_L = 12,
  MIMI_KEY_CODE_KEY_M = 13,
  MIMI_KEY_CODE_KEY_N = 14,
  MIMI_KEY_CODE_KEY_O = 15,
  MIMI_KEY_CODE_KEY_P = 16,
  MIMI_KEY_CODE_KEY_Q = 17,
  MIMI_KEY_CODE_KEY_R = 18,
  MIMI_KEY_CODE_KEY_S = 19,
  MIMI_KEY_CODE_KEY_T = 20,
  MIMI_KEY_CODE_KEY_U = 21,
  MIMI_KEY_CODE_KEY_V = 22,
  MIMI_KEY_CODE_KEY_W = 23,
  MIMI_KEY_CODE_KEY_X = 24,
  MIMI_KEY_CODE_KEY_Y = 25,
  MIMI_KEY_CODE_KEY_Z = 26,
  MIMI_KEY_CODE_DIGIT_0 = 27,
  MIMI_KEY_CODE_DIGIT_1 = 28,
  MIMI_KEY_CODE_DIGIT_2 = 29,
  MIMI_KEY_CODE_DIGIT_3 = 30,
  MIMI_KEY_CODE_DIGIT_4 = 31,
  MIMI_KEY_CODE_DIGIT_5 = 32,
  MIMI_KEY_CODE_DIGIT_6 = 33,
  MIMI_KEY_CODE_DIGIT_7 = 34,
  MIMI_KEY_CODE_DIGIT_8 = 35,
  MIMI_KEY_CODE_DIGIT_9 = 36,
  MIMI_KEY_CODE_BACKQUOTE = 37,
  MIMI_KEY_CODE_MINUS = 38,
  MIMI_KEY_CODE_EQUAL = 39,
  MIMI_KEY_CODE_BRACKET_LEFT = 40,
  MIMI_KEY_CODE_BRACKET_RIGHT = 41,
  MIMI_KEY_CODE_BACKSLASH = 42,
  MIMI_KEY_CODE_SEMICOLON = 43,
  MIMI_KEY_CODE_QUOTE = 44,
  MIMI_KEY_CODE_COMMA = 45,
  MIMI_KEY_CODE_PERIOD = 46,
  MIMI_KEY_CODE_SLASH = 47,
  MIMI_KEY_CODE_INTL_BACKSLASH = 48,
  MIMI_KEY_CODE_INTL_RO = 49,
  MIMI_KEY_CODE_INTL_YEN = 50,
  MIMI_KEY_CODE_ESCAPE = 51,
  MIMI_KEY_CODE_TAB = 52,
  MIMI_KEY_CODE_CAPS_LOCK = 53,
  MIMI_KEY_CODE_BACKSPACE = 54,
  MIMI_KEY_CODE_ENTER = 55,
  MIMI_KEY_CODE_SPACE = 56,
  MIMI_KEY_CODE_SHIFT_LEFT = 57,
  MIMI_KEY_CODE_SHIFT_RIGHT = 58,
  MIMI_KEY_CODE_CONTROL_LEFT = 59,
  MIMI_KEY_CODE_CONTROL_RIGHT = 60,
  MIMI_KEY_CODE_ALT_LEFT = 61,
  MIMI_KEY_CODE_ALT_RIGHT = 62,
  MIMI_KEY_CODE_META_LEFT = 63,
  MIMI_KEY_CODE_META_RIGHT = 64,
  MIMI_KEY_CODE_CONTEXT_MENU = 65,
  MIMI_KEY_CODE_INSERT = 66,
  MIMI_KEY_CODE_DELETE = 67,
  MIMI_KEY_CODE_HOME = 68,
  MIMI_KEY_CODE_END = 69,
  MIMI_KEY_CODE_PAGE_UP = 70,
  MIMI_KEY_CODE_PAGE_DOWN = 71,
  MIMI_KEY_CODE_ARROW_UP = 72,
  MIMI_KEY_CODE_ARROW_DOWN = 73,
  MIMI_KEY_CODE_ARROW_LEFT = 74,
  MIMI_KEY_CODE_ARROW_RIGHT = 75,
  MIMI_KEY_CODE_PRINT_SCREEN = 76,
  MIMI_KEY_CODE_SCROLL_LOCK = 77,
  MIMI_KEY_CODE_PAUSE = 78,
  MIMI_KEY_CODE_NUM_LOCK = 79,
  MIMI_KEY_CODE_NUMPAD_0 = 80,
  MIMI_KEY_CODE_NUMPAD_1 = 81,
  MIMI_KEY_CODE_NUMPAD_2 = 82,
  MIMI_KEY_CODE_NUMPAD_3 = 83,
  MIMI_KEY_CODE_NUMPAD_4 = 84,
  MIMI_KEY_CODE_NUMPAD_5 = 85,
  MIMI_KEY_CODE_NUMPAD_6 = 86,
  MIMI_KEY_CODE_NUMPAD_7 = 87,
  MIMI_KEY_CODE_NUMPAD_8 = 88,
  MIMI_KEY_CODE_NUMPAD_9 = 89,
  MIMI_KEY_CODE_NUMPAD_DIVIDE = 90,
  MIMI_KEY_CODE_NUMPAD_MULTIPLY = 91,
  MIMI_KEY_CODE_NUMPAD_SUBTRACT = 92,
  MIMI_KEY_CODE_NUMPAD_ADD = 93,
  MIMI_KEY_CODE_NUMPAD_ENTER = 94,
  MIMI_KEY_CODE_NUMPAD_DECIMAL = 95,
  MIMI_KEY_CODE_NUMPAD_EQUAL = 96,
  MIMI_KEY_CODE_NUMPAD_COMMA = 97,
  MIMI_KEY_CODE_KANA_MODE = 98,
  MIMI_KEY_CODE_LANG_1 = 99,
  MIMI_KEY_CODE_LANG_2 = 100,
  MIMI_KEY_CODE_CONVERT = 101,
  MIMI_KEY_CODE_NON_CONVERT = 102,
  MIMI_KEY_CODE_F1 = 103,
  MIMI_KEY_CODE_F2 = 104,
  MIMI_KEY_CODE_F3 = 105,
  MIMI_KEY_CODE_F4 = 106,
  MIMI_KEY_CODE_F5 = 107,
  MIMI_KEY_CODE_F6 = 108,
  MIMI_KEY_CODE_F7 = 109,
  MIMI_KEY_CODE_F8 = 110,
  MIMI_KEY_CODE_F9 = 111,
  MIMI_KEY_CODE_F10 = 112,
  MIMI_KEY_CODE_F11 = 113,
  MIMI_KEY_CODE_F12 = 114,
  MIMI_KEY_CODE_F13 = 115,
  MIMI_KEY_CODE_F14 = 116,
  MIMI_KEY_CODE_F15 = 117,
  MIMI_KEY_CODE_F16 = 118,
  MIMI_KEY_CODE_F17 = 119,
  MIMI_KEY_CODE_F18 = 120,
  MIMI_KEY_CODE_F19 = 121,
  MIMI_KEY_CODE_F20 = 122,
  MIMI_KEY_CODE_F21 = 123,
  MIMI_KEY_CODE_F22 = 124,
  MIMI_KEY_CODE_F23 = 125,
  MIMI_KEY_CODE_F24 = 126
};

/**
 * A pointer button, as the platform names it: the primary one is the
 * left one for right-handed users.
 */
typedef int32_t MimiMouseButton;
enum {
  MIMI_MOUSE_BUTTON_PRIMARY = 1,
  MIMI_MOUSE_BUTTON_SECONDARY = 2,
  MIMI_MOUSE_BUTTON_MIDDLE = 3,
  MIMI_MOUSE_BUTTON_BACK = 4,
  MIMI_MOUSE_BUTTON_FORWARD = 5,
  /**
   * Another: the event's `otherButton` is the platform's number for it.
   */
  MIMI_MOUSE_BUTTON_OTHER = 6
};

/**
 * How far a scroll went.
 */
typedef int32_t MimiScrollUnit;
enum {
  /**
   * A wheel's notches (fractions, for high-resolution wheels).
   */
  MIMI_SCROLL_UNIT_LINES = 1,
  /**
   * A trackpad's (or a precise wheel's) distance, in points.
   */
  MIMI_SCROLL_UNIT_POINTS = 2
};

/**
 * Which way a table is sorted.
 */
typedef int32_t MimiSortOrder;
enum {
  MIMI_SORT_ORDER_ASCENDING = 0,
  MIMI_SORT_ORDER_DESCENDING = 1,
  /**
   * Unsorted, as a table starts: `mimiSetTableSort`'s column is passed over.
   */
  MIMI_SORT_ORDER_NONE = 2
};

/**
 * What a struct is: every struct the app and the library exchange starts
 * with its type and a `next` pointer for structs chained on it.
 */
typedef int32_t MimiStructureType;
enum {
  MIMI_TYPE_UNKNOWN = 0,
  MIMI_TYPE_INSTANCE_CREATE_INFO = 1,
  MIMI_TYPE_DEBUG_MESSENGER_CREATE_INFO = 2,
  MIMI_TYPE_DEBUG_MESSENGER_CALLBACK_DATA = 3,
  MIMI_TYPE_EXTENSION_PROPERTIES = 4,
  MIMI_TYPE_EXTENSION_REGISTRATION_INFO = 5,
  MIMI_TYPE_REQUEST_CREATE_INFO = 6,
  MIMI_TYPE_EXTENSION_LOAD_INFO = 7,
  MIMI_TYPE_TOOLKIT_SELECTION_INFO = 8,
  MIMI_TYPE_NODE_CREATE_INFO = 10,
  MIMI_TYPE_WINDOW_CREATE_INFO = 11,
  MIMI_TYPE_SCROLL_VIEW_CREATE_INFO = 12,
  MIMI_TYPE_LAYOUT_INFO = 13,
  MIMI_TYPE_ALERT_INFO = 20,
  MIMI_TYPE_OPEN_FILE_DIALOG_INFO = 21,
  MIMI_TYPE_SAVE_FILE_DIALOG_INFO = 22,
  MIMI_TYPE_LAUNCH_INFO = 23,
  MIMI_TYPE_TRASH_INFO = 24,
  MIMI_TYPE_NOTIFICATION_INFO = 25,
  MIMI_TYPE_TIMER_CREATE_INFO = 26,
  MIMI_TYPE_TRAY_INFO = 27,
  MIMI_TYPE_FILE_DROP_INFO = 28,
  MIMI_TYPE_MENU_ITEM = 29,
  MIMI_TYPE_SIDEBAR_SECTION = 32,
  MIMI_TYPE_SIDEBAR_ITEM = 33,
  MIMI_TYPE_IMAGE_PIXELS = 34,
  MIMI_TYPE_LIST_CREATE_INFO = 35,
  MIMI_TYPE_TABLE_COLUMN = 36,
  MIMI_TYPE_TABLE_CREATE_INFO = 37,
  MIMI_TYPE_TREE_ITEM = 38,
  MIMI_TYPE_TREE_CREATE_INFO = 39,
  MIMI_TYPE_DRAWN_CREATE_INFO = 40,
  MIMI_TYPE_PLATFORM_METRICS = 41,
  MIMI_TYPE_NUMBER_FORMAT = 42,
  MIMI_TYPE_DATE_TIME_FORMAT = 43,
  MIMI_TYPE_ALERT_BUTTON = 30,
  MIMI_TYPE_FILE_FILTER = 31,
  MIMI_TYPE_EVENT_DATA_INSTANCE_READY = 100,
  MIMI_TYPE_EVENT_DATA_NODE_DESTROYED = 101,
  MIMI_TYPE_EVENT_DATA_CLICKED = 102,
  MIMI_TYPE_EVENT_DATA_DOUBLE_CLICKED = 103,
  MIMI_TYPE_EVENT_DATA_TEXT_CHANGED = 104,
  MIMI_TYPE_EVENT_DATA_TOGGLED = 105,
  MIMI_TYPE_EVENT_DATA_NUMBER_CHANGED = 106,
  MIMI_TYPE_EVENT_DATA_SELECTION_CHANGED = 107,
  MIMI_TYPE_EVENT_DATA_COLOR_CHANGED = 108,
  MIMI_TYPE_EVENT_DATA_SUBMITTED = 109,
  MIMI_TYPE_EVENT_DATA_SEARCHED = 110,
  MIMI_TYPE_EVENT_DATA_SUGGESTION_CHOSEN = 111,
  MIMI_TYPE_EVENT_DATA_FOCUS_CHANGED = 112,
  MIMI_TYPE_EVENT_DATA_HOVER_CHANGED = 113,
  MIMI_TYPE_EVENT_DATA_KEY_PRESSED = 114,
  MIMI_TYPE_EVENT_DATA_SCROLLED = 115,
  MIMI_TYPE_EVENT_DATA_POPOVER_SHOWN_CHANGED = 116,
  MIMI_TYPE_EVENT_DATA_TAB_CLOSE_REQUESTED = 117,
  MIMI_TYPE_EVENT_DATA_TAB_MOVED = 118,
  MIMI_TYPE_EVENT_DATA_NEW_TAB_REQUESTED = 119,
  MIMI_TYPE_EVENT_DATA_WINDOW_CLOSE_REQUESTED = 120,
  MIMI_TYPE_EVENT_DATA_WINDOW_RESIZED = 121,
  MIMI_TYPE_EVENT_DATA_WINDOW_ACTIVE_CHANGED = 122,
  MIMI_TYPE_EVENT_DATA_WINDOW_FULL_SCREEN_CHANGED = 123,
  MIMI_TYPE_EVENT_DATA_WINDOW_MAXIMIZED_CHANGED = 124,
  MIMI_TYPE_EVENT_DATA_WINDOW_FRAME_CHANGED = 125,
  MIMI_TYPE_EVENT_DATA_NODE_RESIZED = 126,
  MIMI_TYPE_EVENT_DATA_MENU_ITEM_CHOSEN = 127,
  MIMI_TYPE_EVENT_DATA_MENU_OPENING = 128,
  MIMI_TYPE_EVENT_DATA_FILES_DROPPED = 129,
  MIMI_TYPE_EVENT_DATA_FILE_DROP_HOVER_CHANGED = 130,
  MIMI_TYPE_EVENT_DATA_SIDEBAR_SHOWN_CHANGED = 131,
  MIMI_TYPE_EVENT_DATA_SIDEBAR_ITEM_ACTIVATED = 132,
  MIMI_TYPE_EVENT_DATA_ROW_SELECTION_CHANGED = 133,
  MIMI_TYPE_EVENT_DATA_ROW_ACTIVATED = 134,
  MIMI_TYPE_EVENT_DATA_ROWS_MOVED = 135,
  MIMI_TYPE_EVENT_DATA_TABLE_SORT_CHANGED = 136,
  MIMI_TYPE_EVENT_DATA_TREE_ROW_EXPANDED_CHANGED = 137,
  MIMI_TYPE_EVENT_DATA_DRAWN_POINTER = 138,
  MIMI_TYPE_EVENT_DATA_DRAWN_ACTION = 139,
  MIMI_TYPE_EVENT_DATA_SURFACE_READY = 140,
  MIMI_TYPE_EVENT_DATA_SURFACE_RESIZED = 141,
  MIMI_TYPE_EVENT_DATA_SURFACE_KEY = 142,
  MIMI_TYPE_EVENT_DATA_SURFACE_TEXT = 143,
  MIMI_TYPE_EVENT_DATA_SURFACE_PREEDIT = 144,
  MIMI_TYPE_EVENT_DATA_SURFACE_DELETE_SURROUNDING = 145,
  MIMI_TYPE_EVENT_DATA_SURFACE_POINTER_MOVED = 146,
  MIMI_TYPE_EVENT_DATA_SURFACE_POINTER_LEFT = 147,
  MIMI_TYPE_EVENT_DATA_SURFACE_BUTTON = 148,
  MIMI_TYPE_EVENT_DATA_SURFACE_SCROLL = 149,
  MIMI_TYPE_EVENT_DATA_SURFACE_MOTION = 150,
  MIMI_TYPE_EVENT_DATA_SURFACE_RAW_MOTION = 151,
  MIMI_TYPE_EVENT_DATA_POINTER_LOCK_ENDED = 152,
  MIMI_TYPE_EVENT_DATA_KEYBOARD_GRAB_ENDED = 153,
  MIMI_TYPE_EVENT_DATA_ALERT_ANSWERED = 200,
  MIMI_TYPE_EVENT_DATA_FILE_DIALOG_ANSWERED = 201,
  MIMI_TYPE_EVENT_DATA_CLIPBOARD_TEXT_RECEIVED = 202,
  MIMI_TYPE_EVENT_DATA_REQUEST_FINISHED = 203,
  MIMI_TYPE_EVENT_DATA_TIMER_FIRED = 300,
  MIMI_TYPE_EVENT_DATA_POSTED = 301,
  MIMI_TYPE_EVENT_DATA_LANGUAGE_CHANGED = 302,
  MIMI_TYPE_EVENT_DATA_NOTIFICATION_ACTIVATED = 303,
  MIMI_TYPE_EVENT_DATA_REOPENED = 304,
  MIMI_TYPE_EVENT_DATA_INSTANCE_ENDED = 305
};

/**
 * How a window's size follows its content.
 */
typedef int32_t MimiWindowSizing;
enum {
  /**
   * `size.width` wide, and as tall as its content when it shows: the
   * default, as Rust's `Window` is.
   */
  MIMI_WINDOW_SIZING_FIT_CONTENT_HEIGHT = 0,
  /**
   * `size` is its content's size; the user may resize it.
   */
  MIMI_WINDOW_SIZING_FIXED = 1,
  /**
   * `size.width` wide, and as tall as its content, always, as a dialog.
   */
  MIMI_WINDOW_SIZING_FOLLOW_CONTENT_HEIGHT = 2,
  /**
   * As `FOLLOW_CONTENT_HEIGHT` until the user resizes it.
   */
  MIMI_WINDOW_SIZING_FOLLOW_CONTENT_HEIGHT_UNTIL_RESIZED = 3,
  /**
   * `size` is a fraction of the screen's work area, each side above 0 and
   * at most 1.
   */
  MIMI_WINDOW_SIZING_SCREEN_FRACTION = 4
};

/**
 * Whom a modal window blocks.
 */
typedef int32_t MimiModality;
enum {
  /**
   * The owner window: a sheet on macOS. Without an owner, the app.
   */
  MIMI_MODALITY_OWNER = 0,
  /**
   * The whole app.
   */
  MIMI_MODALITY_APPLICATION = 1
};

/**
 * The accessibility actions a drawn widget takes, each sent as
 * `MIMI_TYPE_EVENT_DATA_DRAWN_ACTION`.
 */
typedef MimiFlags64 MimiDrawnActionFlags;
/**
 * Its primary action: press, toggle.
 */
#define MIMI_DRAWN_ACTION_ACTIVATE_BIT ((MimiDrawnActionFlags)0x1)
/**
 * Step its value up or down: a slider, a rating.
 */
#define MIMI_DRAWN_ACTION_INCREMENT_BIT ((MimiDrawnActionFlags)0x2)
#define MIMI_DRAWN_ACTION_DECREMENT_BIT ((MimiDrawnActionFlags)0x4)
/**
 * Set its value to a text assistive technology gives.
 */
#define MIMI_DRAWN_ACTION_SET_VALUE_BIT ((MimiDrawnActionFlags)0x8)

/**
 * `MimiDrawnCreateInfo`'s flags: none yet.
 */
typedef MimiFlags64 MimiDrawnCreateFlags;

/**
 * How the instance starts.
 */
typedef MimiFlags64 MimiInstanceCreateFlags;
/**
 * One process per app id and user session: launching it again hands the
 * launch to the running one, and the new one ends.
 */
#define MIMI_INSTANCE_CREATE_SINGLE_INSTANCE_BIT ((MimiInstanceCreateFlags)0x1)
/**
 * It keeps running while no window is open, until `mimiRequestExit`.
 */
#define MIMI_INSTANCE_CREATE_RUNS_WITHOUT_WINDOWS_BIT \
  ((MimiInstanceCreateFlags)0x2)
/**
 * The host owns the loop: the platform starts as the instance is made,
 * and the host's loop turns it, the platform's own (a GTK, Qt or AppKit
 * app hosting the windows) or its code through `mimiPumpEvents`.
 * `mimiRunInstance` isn't called. Not with
 * `MIMI_INSTANCE_CREATE_SINGLE_INSTANCE_BIT`: the host's app is the
 * instance. As a run does, it ends when its last window goes, and at
 * once if it has none when `INSTANCE_READY`'s callback returns: a host
 * that makes its windows later, or only shows dialogs or a tray, adds
 * `MIMI_INSTANCE_CREATE_RUNS_WITHOUT_WINDOWS_BIT` and ends it with
 * `mimiRequestExit` or `mimiDestroyInstance`.
 */
#define MIMI_INSTANCE_CREATE_EMBEDDED_BIT ((MimiInstanceCreateFlags)0x4)

/**
 * How serious a message is; as flags, which ones the messenger hears.
 */
typedef MimiFlags64 MimiDebugMessageSeverityFlags;
#define MIMI_DEBUG_MESSAGE_SEVERITY_VERBOSE_BIT \
  ((MimiDebugMessageSeverityFlags)0x1)
#define MIMI_DEBUG_MESSAGE_SEVERITY_INFO_BIT \
  ((MimiDebugMessageSeverityFlags)0x10)
#define MIMI_DEBUG_MESSAGE_SEVERITY_WARNING_BIT \
  ((MimiDebugMessageSeverityFlags)0x100)
/**
 * A call failed.
 */
#define MIMI_DEBUG_MESSAGE_SEVERITY_ERROR_BIT \
  ((MimiDebugMessageSeverityFlags)0x1000)

/**
 * Toolkits, as flags: which an app may run on.
 */
typedef MimiFlags64 MimiToolkitFlags;
#define MIMI_TOOLKIT_APPKIT_BIT ((MimiToolkitFlags)0x1)
#define MIMI_TOOLKIT_WINUI_BIT ((MimiToolkitFlags)0x2)
#define MIMI_TOOLKIT_GTK_BIT ((MimiToolkitFlags)0x4)
#define MIMI_TOOLKIT_QT_BIT ((MimiToolkitFlags)0x8)
#define MIMI_TOOLKIT_WIN32_BIT ((MimiToolkitFlags)0x10)

/**
 * Which of `MimiNumberFormat`'s fields are given: those left out are the
 * default, as Fluent's `NUMBER()` options left out are. Other bits are
 * refused, so a field added later is never read by mistake.
 */
typedef MimiFlags64 MimiNumberFormatFlags;
#define MIMI_NUMBER_FORMAT_STYLE_BIT ((MimiNumberFormatFlags)0x1)
#define MIMI_NUMBER_FORMAT_USE_GROUPING_BIT ((MimiNumberFormatFlags)0x2)
#define MIMI_NUMBER_FORMAT_MINIMUM_INTEGER_DIGITS_BIT \
  ((MimiNumberFormatFlags)0x4)
#define MIMI_NUMBER_FORMAT_MINIMUM_FRACTION_DIGITS_BIT \
  ((MimiNumberFormatFlags)0x8)
#define MIMI_NUMBER_FORMAT_MAXIMUM_FRACTION_DIGITS_BIT \
  ((MimiNumberFormatFlags)0x10)
#define MIMI_NUMBER_FORMAT_MINIMUM_SIGNIFICANT_DIGITS_BIT \
  ((MimiNumberFormatFlags)0x20)
#define MIMI_NUMBER_FORMAT_MAXIMUM_SIGNIFICANT_DIGITS_BIT \
  ((MimiNumberFormatFlags)0x40)

/**
 * Reserved: 0.
 */
typedef MimiFlags64 MimiDateTimeFormatFlags;

/**
 * Which of a `MimiLayoutInfo`'s fields to apply.
 */
typedef MimiFlags64 MimiLayoutFlags;
#define MIMI_LAYOUT_DIRECTION_BIT ((MimiLayoutFlags)0x1)
#define MIMI_LAYOUT_WRAP_BIT ((MimiLayoutFlags)0x2)
/**
 * `gap` between rows and between columns.
 */
#define MIMI_LAYOUT_GAP_BIT ((MimiLayoutFlags)0x4)
#define MIMI_LAYOUT_ROW_GAP_BIT ((MimiLayoutFlags)0x8)
#define MIMI_LAYOUT_COLUMN_GAP_BIT ((MimiLayoutFlags)0x10)
#define MIMI_LAYOUT_PADDING_BIT ((MimiLayoutFlags)0x20)
#define MIMI_LAYOUT_MARGIN_BIT ((MimiLayoutFlags)0x40)
#define MIMI_LAYOUT_WIDTH_BIT ((MimiLayoutFlags)0x80)
#define MIMI_LAYOUT_HEIGHT_BIT ((MimiLayoutFlags)0x100)
#define MIMI_LAYOUT_MIN_WIDTH_BIT ((MimiLayoutFlags)0x200)
#define MIMI_LAYOUT_MIN_HEIGHT_BIT ((MimiLayoutFlags)0x400)
#define MIMI_LAYOUT_MAX_WIDTH_BIT ((MimiLayoutFlags)0x800)
#define MIMI_LAYOUT_MAX_HEIGHT_BIT ((MimiLayoutFlags)0x1000)
#define MIMI_LAYOUT_BASIS_BIT ((MimiLayoutFlags)0x2000)
#define MIMI_LAYOUT_GROW_BIT ((MimiLayoutFlags)0x4000)
#define MIMI_LAYOUT_SHRINK_BIT ((MimiLayoutFlags)0x8000)
#define MIMI_LAYOUT_ALIGN_ITEMS_BIT ((MimiLayoutFlags)0x10000)
#define MIMI_LAYOUT_ALIGN_SELF_BIT ((MimiLayoutFlags)0x20000)
#define MIMI_LAYOUT_JUSTIFY_CONTENT_BIT ((MimiLayoutFlags)0x40000)
/**
 * `position` and `inset`.
 */
#define MIMI_LAYOUT_POSITION_BIT ((MimiLayoutFlags)0x80000)
/**
 * `gridRowCount` and `gridRows`: makes it a grid.
 */
#define MIMI_LAYOUT_GRID_ROWS_BIT ((MimiLayoutFlags)0x100000)
/**
 * `gridColumnCount` and `gridColumns`: makes it a grid.
 */
#define MIMI_LAYOUT_GRID_COLUMNS_BIT ((MimiLayoutFlags)0x200000)
/**
 * `hidden`: a hidden node takes no room, and keeps its layout for when it
 * shows again.
 */
#define MIMI_LAYOUT_HIDDEN_BIT ((MimiLayoutFlags)0x400000)
/**
 * `gridRow`: the grid rows a child of a grid takes.
 */
#define MIMI_LAYOUT_GRID_ROW_BIT ((MimiLayoutFlags)0x800000)
/**
 * `gridColumn`: the grid columns a child of a grid takes.
 */
#define MIMI_LAYOUT_GRID_COLUMN_BIT ((MimiLayoutFlags)0x1000000)
/**
 * `aspectRatio`: its width over its height, kept as it's laid out.
 */
#define MIMI_LAYOUT_ASPECT_RATIO_BIT ((MimiLayoutFlags)0x2000000)
/**
 * `justifySelf`: where a grid's child sits across its cell.
 */
#define MIMI_LAYOUT_JUSTIFY_SELF_BIT ((MimiLayoutFlags)0x4000000)
/**
 * `display`: a flex box, a grid or a block.
 */
#define MIMI_LAYOUT_DISPLAY_BIT ((MimiLayoutFlags)0x8000000)
/**
 * `alignContent`: where a wrapped flex box's lines go across it.
 */
#define MIMI_LAYOUT_ALIGN_CONTENT_BIT ((MimiLayoutFlags)0x10000000)

/**
 * `MimiTrayInfo`'s flags: none yet.
 */
typedef MimiFlags64 MimiTrayFlags;

/**
 * What a node takes dropped on it.
 */
typedef MimiFlags64 MimiFileDropFlags;
#define MIMI_FILE_DROP_FOLDERS_BIT ((MimiFileDropFlags)0x1)
/**
 * Any file, whatever its extension.
 */
#define MIMI_FILE_DROP_ANY_FILE_BIT ((MimiFileDropFlags)0x2)

/**
 * `MimiNodeCreateInfo`'s flags: none yet.
 */
typedef MimiFlags64 MimiNodeCreateFlags;

/**
 * `MimiScrollViewCreateInfo`'s flags: none yet.
 */
typedef MimiFlags64 MimiScrollViewCreateFlags;

/**
 * `MimiExtensionRegistrationInfo`'s flags: none yet.
 */
typedef MimiFlags64 MimiExtensionRegistrationFlags;

/**
 * The modifiers a shortcut holds down: a new modifier is a new bit.
 */
typedef MimiFlags64 MimiShortcutModifierFlags;
/**
 * ⌘ on macOS, Ctrl elsewhere.
 */
#define MIMI_SHORTCUT_MODIFIER_PRIMARY_BIT ((MimiShortcutModifierFlags)0x1)
#define MIMI_SHORTCUT_MODIFIER_SHIFT_BIT ((MimiShortcutModifierFlags)0x2)
/**
 * ⌥ on macOS, Alt elsewhere.
 */
#define MIMI_SHORTCUT_MODIFIER_ALT_BIT ((MimiShortcutModifierFlags)0x4)

/**
 * `MimiAlertInfo`'s flags: none yet.
 */
typedef MimiFlags64 MimiAlertFlags;

/**
 * How an open dialog asks.
 */
typedef MimiFlags64 MimiOpenFileDialogFlags;
/**
 * Folders, not files.
 */
#define MIMI_OPEN_FILE_DIALOG_FOLDERS_BIT ((MimiOpenFileDialogFlags)0x1)
/**
 * More than one.
 */
#define MIMI_OPEN_FILE_DIALOG_MULTIPLE_BIT ((MimiOpenFileDialogFlags)0x2)

/**
 * `MimiSaveFileDialogInfo`'s flags: none yet.
 */
typedef MimiFlags64 MimiSaveFileDialogFlags;

/**
 * `MimiLaunchInfo`'s flags: none yet.
 */
typedef MimiFlags64 MimiLaunchFlags;

/**
 * `MimiTrashInfo`'s flags: none yet.
 */
typedef MimiFlags64 MimiTrashFlags;

/**
 * `MimiNotificationInfo`'s flags: none yet.
 */
typedef MimiFlags64 MimiNotificationFlags;

/**
 * `MimiRequestCreateInfo`'s flags: none yet.
 */
typedef MimiFlags64 MimiRequestCreateFlags;

/**
 * Where a list's or tree's rows can be dragged to, within it.
 */
typedef MimiFlags64 MimiRowMoveFlags;
/**
 * Onto another row (into a folder, say).
 */
#define MIMI_ROW_MOVE_ONTO_ROWS_BIT ((MimiRowMoveFlags)0x1)
/**
 * Between rows (to reorder them).
 */
#define MIMI_ROW_MOVE_BETWEEN_ROWS_BIT ((MimiRowMoveFlags)0x2)

/**
 * How a list, table or tree is made beyond its rows: the bits of its
 * create info's `flags`.
 */
typedef MimiFlags64 MimiRowsCreateFlags;
/**
 * Rows that come, go or move just take their places, with no animation:
 * for rows set again whole (a refresh), which the platform would animate
 * each time. Only WinUI's lists animate rows (sliding and fading in); the
 * other platforms' show them so already. On WinUI it's a tweak of the
 * list's (`mitsuami::winui::without_item_animations`), which a tweak the
 * app sets on it (`mimiSetWinUiTweakROP`) replaces.
 */
#define MIMI_ROWS_CREATE_NO_ROW_ANIMATIONS_BIT ((MimiRowsCreateFlags)0x1)

/**
 * The modifier keys held with an input event. `META` is Command on macOS,
 * the Super (Windows) key elsewhere.
 */
typedef MimiFlags64 MimiKeyModifierFlags;
#define MIMI_KEY_MODIFIER_SHIFT_BIT ((MimiKeyModifierFlags)0x1)
#define MIMI_KEY_MODIFIER_CONTROL_BIT ((MimiKeyModifierFlags)0x2)
#define MIMI_KEY_MODIFIER_ALT_BIT ((MimiKeyModifierFlags)0x4)
#define MIMI_KEY_MODIFIER_META_BIT ((MimiKeyModifierFlags)0x8)

/**
 * What a table's column does.
 */
typedef MimiFlags64 MimiTableColumnFlags;
/**
 * It takes the room the table has past its columns' widths, shared with
 * the other columns that do: a file's name, say.
 */
#define MIMI_TABLE_COLUMN_EXPAND_BIT ((MimiTableColumnFlags)0x1)
/**
 * Its cells fill their row, without the platform's padding: as wide as
 * the column and as high as the row (a commit graph whose lines join from
 * row to row).
 */
#define MIMI_TABLE_COLUMN_FILLS_ROW_BIT ((MimiTableColumnFlags)0x2)
/**
 * Pressing its header sorts the table by it:
 * `MIMI_TYPE_EVENT_DATA_TABLE_SORT_CHANGED`.
 */
#define MIMI_TABLE_COLUMN_SORTABLE_BIT ((MimiTableColumnFlags)0x4)

/**
 * How a timer runs.
 */
typedef MimiFlags64 MimiTimerCreateFlags;
/**
 * It fires every interval until destroyed, not once.
 */
#define MIMI_TIMER_CREATE_REPEAT_BIT ((MimiTimerCreateFlags)0x1)

/**
 * What a tree's row does.
 */
typedef MimiFlags64 MimiTreeItemFlags;
/**
 * It opens (a folder, empty or with children not read yet), with the
 * platform's disclosure; without, it never does (a file).
 */
#define MIMI_TREE_ITEM_OPENS_BIT ((MimiTreeItemFlags)0x1)

/**
 * How a window is made.
 */
typedef MimiFlags64 MimiWindowCreateFlags;
/**
 * The window goes as soon as the user asks to close it, instead of staying
 * until the app destroys it.
 */
#define MIMI_WINDOW_CREATE_DESTROY_ON_CLOSE_BIT ((MimiWindowCreateFlags)0x1)

typedef struct MimiDrawnCreateInfo MimiDrawnCreateInfo;
typedef struct MimiEventDataDrawnPointer MimiEventDataDrawnPointer;
typedef struct MimiEventDataDrawnAction MimiEventDataDrawnAction;
typedef struct MimiPathElement MimiPathElement;
typedef struct MimiEventDataBaseHeader MimiEventDataBaseHeader;
typedef struct MimiEventDataInstanceReady MimiEventDataInstanceReady;
typedef struct MimiEventDataInstanceEnded MimiEventDataInstanceEnded;
typedef struct MimiEventDataNodeHeader MimiEventDataNodeHeader;
typedef struct MimiEventDataRequestHeader MimiEventDataRequestHeader;
typedef struct MimiEventDataNodeDestroyed MimiEventDataNodeDestroyed;
typedef struct MimiEventDataClicked MimiEventDataClicked;
typedef struct MimiEventDataDoubleClicked MimiEventDataDoubleClicked;
typedef struct MimiEventDataTextChanged MimiEventDataTextChanged;
typedef struct MimiEventDataToggled MimiEventDataToggled;
typedef struct MimiEventDataNumberChanged MimiEventDataNumberChanged;
typedef struct MimiEventDataSelectionChanged MimiEventDataSelectionChanged;
typedef struct MimiEventDataColorChanged MimiEventDataColorChanged;
typedef struct MimiEventDataSubmitted MimiEventDataSubmitted;
typedef struct MimiEventDataSearched MimiEventDataSearched;
typedef struct MimiEventDataSuggestionChosen MimiEventDataSuggestionChosen;
typedef struct MimiEventDataFocusChanged MimiEventDataFocusChanged;
typedef struct MimiEventDataHoverChanged MimiEventDataHoverChanged;
typedef struct MimiEventDataKeyPressed MimiEventDataKeyPressed;
typedef struct MimiEventDataScrolled MimiEventDataScrolled;
typedef struct MimiEventDataPopoverShownChanged
    MimiEventDataPopoverShownChanged;
typedef struct MimiEventDataTabCloseRequested MimiEventDataTabCloseRequested;
typedef struct MimiEventDataTabMoved MimiEventDataTabMoved;
typedef struct MimiEventDataNewTabRequested MimiEventDataNewTabRequested;
typedef struct MimiEventDataWindowCloseRequested
    MimiEventDataWindowCloseRequested;
typedef struct MimiEventDataWindowResized MimiEventDataWindowResized;
typedef struct MimiEventDataWindowActiveChanged
    MimiEventDataWindowActiveChanged;
typedef struct MimiEventDataWindowFullScreenChanged
    MimiEventDataWindowFullScreenChanged;
typedef struct MimiEventDataWindowMaximizedChanged
    MimiEventDataWindowMaximizedChanged;
typedef struct MimiEventDataWindowFrameChanged MimiEventDataWindowFrameChanged;
typedef struct MimiEventDataNodeResized MimiEventDataNodeResized;
typedef struct MimiEventDataMenuItemChosen MimiEventDataMenuItemChosen;
typedef struct MimiEventDataMenuOpening MimiEventDataMenuOpening;
typedef struct MimiEventDataFilesDropped MimiEventDataFilesDropped;
typedef struct MimiEventDataFileDropHoverChanged
    MimiEventDataFileDropHoverChanged;
typedef struct MimiEventDataSidebarShownChanged
    MimiEventDataSidebarShownChanged;
typedef struct MimiEventDataSidebarItemActivated
    MimiEventDataSidebarItemActivated;
typedef struct MimiEventDataAlertAnswered MimiEventDataAlertAnswered;
typedef struct MimiEventDataFileDialogAnswered MimiEventDataFileDialogAnswered;
typedef struct MimiEventDataClipboardTextReceived
    MimiEventDataClipboardTextReceived;
typedef struct MimiEventDataRequestFinished MimiEventDataRequestFinished;
typedef struct MimiEventDataTimerFired MimiEventDataTimerFired;
typedef struct MimiEventDataPosted MimiEventDataPosted;
typedef struct MimiEventDataLanguageChanged MimiEventDataLanguageChanged;
typedef struct MimiEventDataNotificationActivated
    MimiEventDataNotificationActivated;
typedef struct MimiEventDataReopened MimiEventDataReopened;
typedef struct MimiImagePixels MimiImagePixels;
typedef struct MimiApplicationInfo MimiApplicationInfo;
typedef struct MimiInstanceCreateInfo MimiInstanceCreateInfo;
typedef struct MimiDebugMessengerCallbackData MimiDebugMessengerCallbackData;
typedef struct MimiDebugMessengerCreateInfo MimiDebugMessengerCreateInfo;
typedef struct MimiToolkitSelectionInfo MimiToolkitSelectionInfo;
typedef struct MimiExtensionProperties MimiExtensionProperties;
typedef struct MimiLocale MimiLocale;
typedef struct MimiTranslationArg MimiTranslationArg;
typedef struct MimiNumberFormat MimiNumberFormat;
typedef struct MimiDateTimeFormat MimiDateTimeFormat;
typedef struct MimiLength MimiLength;
typedef struct MimiEdges MimiEdges;
typedef struct MimiTrack MimiTrack;
typedef struct MimiGridPlacement MimiGridPlacement;
typedef struct MimiLayoutInfo MimiLayoutInfo;
typedef struct MimiListCreateInfo MimiListCreateInfo;
typedef struct MimiMenuItem MimiMenuItem;
typedef struct MimiTrayInfo MimiTrayInfo;
typedef struct MimiFileDropInfo MimiFileDropInfo;
typedef struct MimiNodeCreateInfo MimiNodeCreateInfo;
typedef struct MimiScrollViewCreateInfo MimiScrollViewCreateInfo;
typedef struct MimiExtensionFunction MimiExtensionFunction;
typedef struct MimiExtensionRegistrationInfo MimiExtensionRegistrationInfo;
typedef struct MimiExtensionLoadInfo MimiExtensionLoadInfo;
typedef struct MimiColor MimiColor;
typedef struct MimiShortcut MimiShortcut;
typedef struct MimiInsets MimiInsets;
typedef struct MimiPlatformMetrics MimiPlatformMetrics;
typedef struct MimiAlertButton MimiAlertButton;
typedef struct MimiAlertInfo MimiAlertInfo;
typedef struct MimiFileFilter MimiFileFilter;
typedef struct MimiOpenFileDialogInfo MimiOpenFileDialogInfo;
typedef struct MimiSaveFileDialogInfo MimiSaveFileDialogInfo;
typedef struct MimiLaunchInfo MimiLaunchInfo;
typedef struct MimiTrashInfo MimiTrashInfo;
typedef struct MimiNotificationInfo MimiNotificationInfo;
typedef struct MimiRequestCreateInfo MimiRequestCreateInfo;
typedef struct MimiEventDataRowSelectionChanged
    MimiEventDataRowSelectionChanged;
typedef struct MimiEventDataRowActivated MimiEventDataRowActivated;
typedef struct MimiEventDataRowsMoved MimiEventDataRowsMoved;
typedef struct MimiSidebarItem MimiSidebarItem;
typedef struct MimiSidebarSection MimiSidebarSection;
typedef struct MimiSurfaceSize MimiSurfaceSize;
typedef struct MimiEventDataSurfaceReady MimiEventDataSurfaceReady;
typedef struct MimiEventDataSurfaceResized MimiEventDataSurfaceResized;
typedef struct MimiEventDataSurfaceKey MimiEventDataSurfaceKey;
typedef struct MimiEventDataSurfaceText MimiEventDataSurfaceText;
typedef struct MimiEventDataSurfacePreedit MimiEventDataSurfacePreedit;
typedef struct MimiEventDataSurfaceDeleteSurrounding
    MimiEventDataSurfaceDeleteSurrounding;
typedef struct MimiEventDataSurfacePointerMoved
    MimiEventDataSurfacePointerMoved;
typedef struct MimiEventDataSurfacePointerLeft MimiEventDataSurfacePointerLeft;
typedef struct MimiEventDataSurfaceButton MimiEventDataSurfaceButton;
typedef struct MimiEventDataSurfaceScroll MimiEventDataSurfaceScroll;
typedef struct MimiEventDataSurfaceMotion MimiEventDataSurfaceMotion;
typedef struct MimiEventDataSurfaceRawMotion MimiEventDataSurfaceRawMotion;
typedef struct MimiEventDataPointerLockEnded MimiEventDataPointerLockEnded;
typedef struct MimiEventDataKeyboardGrabEnded MimiEventDataKeyboardGrabEnded;
typedef struct MimiTableColumn MimiTableColumn;
typedef struct MimiTableCreateInfo MimiTableCreateInfo;
typedef struct MimiEventDataTableSortChanged MimiEventDataTableSortChanged;
typedef struct MimiTimerCreateInfo MimiTimerCreateInfo;
typedef struct MimiTreeItem MimiTreeItem;
typedef struct MimiTreeCreateInfo MimiTreeCreateInfo;
typedef struct MimiEventDataTreeRowExpandedChanged
    MimiEventDataTreeRowExpandedChanged;
typedef struct MimiBaseInStructure MimiBaseInStructure;
typedef struct MimiExtent2Df MimiExtent2Df;
typedef struct MimiOffset2Df MimiOffset2Df;
typedef struct MimiRect2Df MimiRect2Df;
typedef struct MimiWindowCreateInfo MimiWindowCreateInfo;

/**
 * Draws a drawn widget, at `size`, onto `canvas` with `mimiCanvas*` calls,
 * the only calls it may make: others fail with
 * `MIMI_ERROR_CALL_ORDER_INVALID`. Called whenever the platform needs a
 * frame: its size or the platform's look changed, or `mimiRedraw` asked.
 * `userData` is the widget's.
 */
typedef void (*PFN_mimiDrawCallback)(MimiNode node, MimiCanvas canvas,
                                     MimiExtent2Df size, void* userData);

/**
 * A node's listener, called with each event about a node before the
 * app's callback is: what made a control out of nodes (an extension)
 * follows them with it, as the app follows its own with `userData`. It
 * may make the calls the event callback may. Strings and arrays in the
 * event live until it returns.
 */
typedef void (*PFN_mimiNodeListener)(const MimiEventDataBaseHeader* event,
                                     void* userData);

/**
 * Called with each event, on the instance's thread: see
 * `MimiEventDataBaseHeader`. The event and what it points to live until
 * it returns.
 */
typedef void (*PFN_mimiEventCallback)(const MimiEventDataBaseHeader* event,
                                      void* userData);

/**
 * Called with each message, on whichever thread the call it's about was
 * made: it must make no `mimi*` calls.
 */
typedef void (*PFN_mimiDebugMessengerCallback)(
    MimiDebugMessageSeverityFlags messageSeverity,
    const MimiDebugMessengerCallbackData* callbackData, void* userData);

/**
 * Any function, type-erased, as `mimiGetInstanceProcAddr` gives it: cast
 * it to the function's own `PFN_`.
 */
typedef void (*PFN_mimiVoidFunction)(void);

/**
 * Builds a row's content as the platform shows it: make nodes in `row`
 * (as `parent`), which is the list's own container for it, and set their
 * properties. Calls that change rows, destroy nodes, turn the loop or
 * end the instance fail with `MIMI_ERROR_CALL_ORDER_INVALID`, and so does
 * putting the list, or what holds it, in the row. `row` stays the list's:
 * it can't be destroyed or moved. It has no parent yet: the list places
 * it once the callback returns, so `mimiGetParent` gives
 * `MIMI_NULL_HANDLE` for it here; `list` is its list. When the platform
 * lets the row go, it and everything in it are destroyed, each node
 * sending `NODE_DESTROYED`. `userData` is the list's.
 */
typedef void (*PFN_mimiBuildRowCallback)(MimiNode list, MimiNode row,
                                         MimiRowKey key, void* userData);

/**
 * Called as an instance that enabled a plug-in's extension ends
 * (`MimiExtensionRegistrationInfo::pfnInstanceEnding`).
 */
typedef void (*PFN_mimiInstanceEnding)(MimiInstance instance);

/**
 * A function by name, as `mimiGetInstanceProcAddr` gives one, for a
 * plug-in: with `MIMI_NULL_HANDLE` it gives every core function, not
 * only those that need no instance, as a plug-in is loaded before there
 * is one and its functions are called with nothing but a node. With an
 * instance, those and the functions of the extensions it enabled.
 */
typedef MimiResult (*PFN_mimiGetProcAddr)(MimiInstance instance,
                                          const char* name,
                                          PFN_mimiVoidFunction* function);

/**
 * What a plug-in's library exports as `mimiExtensionMain`: called once
 * as the library is loaded. It keeps `loadInfo->pfnGetProcAddr`
 * and calls `mimiRegisterExtension` for each extension it holds. What it
 * returns but `MIMI_SUCCESS` fails the load. `loadInfo` lives until it
 * returns.
 */
typedef MimiResult (*PFN_mimiExtensionMain)(
    const MimiExtensionLoadInfo* loadInfo);

/**
 * Called when a request `mimiCreateRequest` made is cancelled (by the
 * app, the end of its node, or of the instance), before its cancelled
 * answer is sent: what waits for it stops. It must not answer it.
 */
typedef void (*PFN_mimiRequestCancelled)(MimiRequest request,
                                         void* extensionData);

/**
 * Builds a cell's content as the platform shows its row, as
 * `PFN_mimiBuildRowCallback` builds a list's row: `cell` is the table's
 * own container for it, and `column` its column's index. `userData` is
 * the table's.
 */
typedef void (*PFN_mimiBuildCellCallback)(MimiNode table, MimiNode cell,
                                          MimiRowKey key, uint32_t column,
                                          void* userData);

/**
 * Called on the instance's thread with what `mimiPostCallback` was
 * given. It may make the calls the event callback may.
 */
typedef void (*PFN_mimiPostedCallback)(void* userData);

/**
 * A size, in points.
 */
struct MimiExtent2Df {
  float width;
  float height;
};

/**
 * What `mimiCreateDrawn` makes. Chain a `MimiLayoutInfo` on `next` to lay it
 * out from the start.
 */
struct MimiDrawnCreateInfo {
  MimiStructureType type;
  const void* next;
  /**
   * Reserved: 0.
   */
  MimiDrawnCreateFlags flags;
  MimiNode parent;
  /**
   * Given back in its events and to `pfnDraw`.
   */
  void* userData;
  /**
   * Its natural size, in points, which its layout may change.
   */
  MimiExtent2Df size;
  /**
   * The accessibility actions it takes. Its role, label and value are
   * any node's: `mimiSetA11yRole`, `MIMI_TEXT_PROPERTY_A11Y_*`.
   */
  MimiDrawnActionFlags actionFlags;
  /**
   * Required.
   */
  PFN_mimiDrawCallback pfnDraw;
};

/**
 * A position, in points.
 */
struct MimiOffset2Df {
  float x;
  float y;
};

/**
 * The pointer's primary button went down or up on a drawn widget:
 * `position` is in its own points, from its top left.
 */
struct MimiEventDataDrawnPointer {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
  MimiPointerKind kind;
  MimiOffset2Df position;
};

/**
 * Assistive technology asked a drawn widget for one of the actions it
 * takes: `value` is the text for `MIMI_DRAWN_ACTION_SET_VALUE`, NULL
 * otherwise, and lives until the callback returns.
 */
struct MimiEventDataDrawnAction {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
  MimiDrawnAction action;
  const char* value;
};

/**
 * One step of a path, in the widget's points.
 */
struct MimiPathElement {
  MimiPathVerb verb;
  MimiOffset2Df points[3];
};

/**
 * What every event starts with: switch on `type`, then cast to the event's
 * own struct (`MIMI_TYPE_EVENT_DATA_CLICKED`: `MimiEventDataClicked`).
 */
struct MimiEventDataBaseHeader {
  MimiStructureType type;
  const void* next;
};

/**
 * The instance has started: make the windows. The first event.
 */
struct MimiEventDataInstanceReady {
  MimiStructureType type;
  const void* next;
  MimiInstance instance;
};

/**
 * An embedded instance's app is done: its last window closed, or
 * `mimiRequestExit`. Every node has sent `NODE_DESTROYED` and its other
 * calls fail now: destroy it, which may be done in this callback. The
 * last event. A running instance's end is `mimiRunInstance` returning.
 */
struct MimiEventDataInstanceEnded {
  MimiStructureType type;
  const void* next;
  MimiInstance instance;
};

/**
 * How every event about a node starts: after `type` and `next`, the node
 * and its `userData` (what it was made with, or what `mimiSetNodeUserData`
 * set since). `mimiGetEventNode` gives it for any
 * event, so an app that keeps an object per node sends each event to its
 * object without a case per event type.
 */
struct MimiEventDataNodeHeader {
  MimiStructureType type;
  const void* next;
  /**
   * The node the event is about; `MIMI_NULL_HANDLE` in an event about
   * none.
   */
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
};

/**
 * How every answer to a request starts: after `type` and `next`, the
 * request, the `userData` it was made with, and how it ended.
 * `mimiGetEventRequest` gives it for any event, so an app or binding that
 * keeps what waits for each request finds it without a case per answer,
 * an extension's answers too.
 */
struct MimiEventDataRequestHeader {
  MimiStructureType type;
  const void* next;
  /**
   * The request answered; `MIMI_NULL_HANDLE` in an event that answers
   * none.
   */
  MimiRequest request;
  /**
   * The `userData` the request was made with.
   */
  void* userData;
  MimiRequestOutcome outcome;
};

/**
 * A node is gone: destroyed by the app, with its parent, or with the
 * instance. The last event that names it: free its `nodeUserData`
 * here. It comes after the call or the turn that destroyed it, and once
 * a node is destroyed it's the only event about it the app gets.
 */
struct MimiEventDataNodeDestroyed {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
  /**
   * The instance it was of, which `mimiGetNodeInstance` can't give for
   * a node that's gone: for undoing what the node's code set on it (a
   * menu bar, a tray).
   */
  MimiInstance instance;
};

/**
 * A button, a toggle button or a container that reports clicks
 * (`MIMI_BOOL_PROPERTY_CLICKABLE`) was clicked.
 */
struct MimiEventDataClicked {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
};

/**
 * A container that reports it (`MIMI_BOOL_PROPERTY_DOUBLE_CLICKABLE`)
 * was double-clicked.
 */
struct MimiEventDataDoubleClicked {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
};

/**
 * The user changed a text field's text.
 */
struct MimiEventDataTextChanged {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
  const char* text;
};

/**
 * The user turned a checkbox, a switch or a toggle button on or off.
 */
struct MimiEventDataToggled {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
  MimiBool32 checked;
};

/**
 * The user changed a slider's or a number field's value.
 */
struct MimiEventDataNumberChanged {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
  double value;
};

/**
 * The user chose an option of a drop-down or a radio group, a tab, a
 * document tab, or a sidebar's item: `index` is which (a sidebar's counts
 * its items across its sections). Not sent for the app's own
 * `MIMI_INDEX_PROPERTY_SELECTED`. A sidebar with no item chosen when its
 * window shows may send it for its first item on GTK, which focuses a
 * window's first control as it shows it, and a list that takes focus
 * selects the row focus lands on, as the user's choice: the app hears it
 * as one.
 */
struct MimiEventDataSelectionChanged {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
  uint32_t index;
};

/**
 * A colour: one of the platform's (`semantic`), or a fixed one.
 */
struct MimiColor {
  MimiSemanticColor semantic;
  uint8_t r;
  uint8_t g;
  uint8_t b;
  uint8_t a;
};

/**
 * The user chose a colour in a colour well.
 */
struct MimiEventDataColorChanged {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
  MimiColor color;
};

/**
 * Return in a text field.
 */
struct MimiEventDataSubmitted {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
};

/**
 * A search field searches, when its platform does: `text` is what for.
 */
struct MimiEventDataSearched {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
  const char* text;
};

/**
 * The user picked a search field's suggestion: `index` is which.
 */
struct MimiEventDataSuggestionChosen {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
  uint32_t index;
};

/**
 * The node took the keyboard focus, or lost it.
 */
struct MimiEventDataFocusChanged {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
  MimiBool32 focused;
};

/**
 * The pointer came over a container that reports it
 * (`MIMI_BOOL_PROPERTY_REPORTS_HOVER`), or left.
 */
struct MimiEventDataHoverChanged {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
  MimiBool32 hovered;
};

/**
 * A key the node takes (`mimiSetKeys`) was pressed: `index` is its
 * place in the list the app gave.
 */
struct MimiEventDataKeyPressed {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
  uint32_t index;
};

/**
 * A scroll view's offset changed, by the user or `mimiScrollTo`.
 */
struct MimiEventDataScrolled {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
  MimiOffset2Df offset;
};

/**
 * The user dismissed a popover (a click outside it, Escape), or it
 * showed.
 */
struct MimiEventDataPopoverShownChanged {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
  MimiBool32 shown;
};

/**
 * The user asked to close a document tab: `index` is which. It stays
 * until the app takes it away.
 */
struct MimiEventDataTabCloseRequested {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
  uint32_t index;
};

/**
 * The user moved a document tab from `fromIndex` to `toIndex`. It's
 * shown there already, and the titles and the chosen tab follow.
 */
struct MimiEventDataTabMoved {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
  uint32_t fromIndex;
  uint32_t toIndex;
};

/**
 * The user asked for a new document tab.
 */
struct MimiEventDataNewTabRequested {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
};

/**
 * The user asked to close a window: its close button, Escape on a
 * modal one, quitting. It stays until the app destroys it, unless it
 * was made with `MIMI_WINDOW_CREATE_DESTROY_ON_CLOSE_BIT`.
 */
struct MimiEventDataWindowCloseRequested {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
};

/**
 * A window's content was resized, by the user or the platform.
 */
struct MimiEventDataWindowResized {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
  MimiExtent2Df size;
};

/**
 * A window became the active one, taking keys, or stopped being it.
 */
struct MimiEventDataWindowActiveChanged {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
  MimiBool32 active;
};

/**
 * The user or the platform put a window in full screen or took it
 * out; not sent for the app's own `MIMI_BOOL_PROPERTY_FULL_SCREEN`.
 */
struct MimiEventDataWindowFullScreenChanged {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
  MimiBool32 fullScreen;
};

/**
 * The user or the platform maximized a window or restored it; not sent
 * for the app's own `MIMI_BOOL_PROPERTY_MAXIMIZED`.
 */
struct MimiEventDataWindowMaximizedChanged {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
  MimiBool32 maximized;
};

/**
 * A rectangle, in points.
 */
struct MimiRect2Df {
  MimiOffset2Df offset;
  MimiExtent2Df extent;
};

/**
 * A window's restored frame changed, as it showed or as the user moved
 * or resized it: what `mimiGetWindowFrame` gives.
 */
struct MimiEventDataWindowFrameChanged {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
  MimiRect2Df frame;
  MimiBool32 hasPosition;
};

/**
 * A node that reports it (`MIMI_BOOL_PROPERTY_REPORTS_SIZE`) was laid out at
 * another size: sent once when the property is set, then on each change.
 */
struct MimiEventDataNodeResized {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
  MimiExtent2Df size;
};

/**
 * The user chose a menu item: by a click or its shortcut. `node` is the node
 * whose context menu or button menu it was, the sidebar whose item's, the
 * window whose menu bar, or `MIMI_NULL_HANDLE` for the app's menu bar and
 * the tray. `menu` says which of them: each has its own ids.
 */
struct MimiEventDataMenuItemChosen {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
  MimiMenuTarget menu;
  /**
   * The `id` the item was given.
   */
  uint32_t itemId;
};

/**
 * A menu the app builds as it opens (`MIMI_BOOL_PROPERTY_BUILDS_CONTEXT_MENU`,
 * `…_BUTTON_MENU`) is opening: set it with `mimiSetMenu` before returning, and
 * that's the menu shown.
 */
struct MimiEventDataMenuOpening {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
  MimiMenuTarget menu;
};

/**
 * Files or folders were dropped on a node that takes them (`mimiSetFileDrop`).
 * The paths live until the callback returns.
 */
struct MimiEventDataFilesDropped {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
  uint32_t pathCount;
  /**
   * Paths in the platform's own encoding, not necessarily UTF-8: on
   * Unix their bytes, on Windows WTF-8.
   */
  const char* const* paths;
};

/**
 * Files the node takes are over it, or have left.
 */
struct MimiEventDataFileDropHoverChanged {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
  MimiBool32 hovering;
};

/**
 * The user showed or hid a window's sidebar (where the platform lets them,
 * a toggle or a drag); not sent for the app's own
 * `MIMI_BOOL_PROPERTY_SIDEBAR_SHOWN`.
 */
struct MimiEventDataSidebarShownChanged {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
  MimiBool32 shown;
};

/**
 * The user activated a sidebar's item (a double-click, or Return) where
 * the platform's sidebars have it: `index` counts its items across its
 * sections. Choosing one is `MIMI_TYPE_EVENT_DATA_SELECTION_CHANGED`.
 */
struct MimiEventDataSidebarItemActivated {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
  uint32_t index;
};

/**
 * An alert was answered: `buttonIndex` is the button chosen. With
 * `MIMI_REQUEST_OUTCOME_CANCELLED` (cancelled by the app, or the instance
 * ended first), it's 0.
 */
struct MimiEventDataAlertAnswered {
  MimiStructureType type;
  const void* next;
  /**
   * The request answered: its handle ends with this event.
   */
  MimiRequest request;
  /**
   * The `userData` the request was made with.
   */
  void* userData;
  MimiRequestOutcome outcome;
  uint32_t buttonIndex;
};

/**
 * An open or save dialog was answered: the paths chosen, none if the user
 * cancelled (`MIMI_REQUEST_OUTCOME_CANCELLED`). They live until the callback
 * returns.
 */
struct MimiEventDataFileDialogAnswered {
  MimiStructureType type;
  const void* next;
  /**
   * The request answered: its handle ends with this event.
   */
  MimiRequest request;
  /**
   * The `userData` the request was made with.
   */
  void* userData;
  MimiRequestOutcome outcome;
  uint32_t pathCount;
  /**
   * Paths in the platform's own encoding, not necessarily UTF-8: on
   * Unix their bytes, on Windows WTF-8.
   */
  const char* const* paths;
};

/**
 * The clipboard's text, as `mimiRequestClipboardText` asked: NULL if it holds
 * none.
 */
struct MimiEventDataClipboardTextReceived {
  MimiStructureType type;
  const void* next;
  /**
   * The request answered: its handle ends with this event.
   */
  MimiRequest request;
  /**
   * The `userData` the request was made with.
   */
  void* userData;
  MimiRequestOutcome outcome;
  const char* text;
};

/**
 * A launch, a move to the trash, a notification or a capture is done:
 * `outcome` says how, and with `MIMI_REQUEST_OUTCOME_FAILED`, `message` why.
 */
struct MimiEventDataRequestFinished {
  MimiStructureType type;
  const void* next;
  /**
   * The request answered: its handle ends with this event.
   */
  MimiRequest request;
  /**
   * The `userData` the request was made with.
   */
  void* userData;
  /**
   * How it went.
   */
  MimiRequestOutcome outcome;
  /**
   * Which kind of request it was.
   */
  MimiRequestType requestType;
  /**
   * With `MIMI_REQUEST_OUTCOME_FAILED`, why; else NULL.
   */
  const char* message;
};

/**
 * A timer's time came.
 */
struct MimiEventDataTimerFired {
  MimiStructureType type;
  const void* next;
  MimiTimer timer;
  /**
   * The `userData` the timer was made with.
   */
  void* userData;
};

/**
 * What `mimiPostEvent` posted, from whichever thread, now on the instance's.
 */
struct MimiEventDataPosted {
  MimiStructureType type;
  const void* next;
  /**
   * The `userData` it was posted with.
   */
  void* userData;
};

/**
 * The app's language changed, or its translations did: translate what's
 * shown again. `language` is a BCP 47 tag.
 */
struct MimiEventDataLanguageChanged {
  MimiStructureType type;
  const void* next;
  const char* language;
};

/**
 * The user clicked a notification the app showed: `id` is the id it was shown
 * with.
 */
struct MimiEventDataNotificationActivated {
  MimiStructureType type;
  const void* next;
  const char* id;
};

/**
 * The app was launched again while it runs as a single instance
 * (`MIMI_INSTANCE_CREATE_SINGLE_INSTANCE_BIT`), or asked to open files: the
 * new launch's arguments and the files, which live until the callback returns.
 */
struct MimiEventDataReopened {
  MimiStructureType type;
  const void* next;
  uint32_t argumentCount;
  /**
   * In the platform's own encoding, as paths are, not necessarily
   * UTF-8: a file's name in an argument needn't be (on Unix their
   * bytes, on Windows WTF-8). Text, not paths: a binding gives them as
   * its language gives a program's own arguments, as they are.
   */
  const char* const* arguments;
  uint32_t fileCount;
  /**
   * Paths in the platform's own encoding, not necessarily UTF-8: on
   * Unix their bytes, on Windows WTF-8.
   */
  const char* const* files;
  /**
   * The folder the new launch was started in, which relative files and
   * arguments are from; NULL where the platform doesn't say.
   */
  const char* workingDirectory;
};

/**
 * Pixels in memory for `mimiSetImagePixels`: straight (not premultiplied)
 * RGBA8, top row first.
 */
struct MimiImagePixels {
  MimiStructureType type;
  const void* next;
  uint32_t width;
  uint32_t height;
  /**
   * Bytes from one row's start to the next's; 0: `width * 4`, rows
   * packed. More skips the rest of each row, so a part of a larger
   * image needs no copy.
   */
  uint32_t rowPitch;
  /**
   * Pixels to a point; 0: 1. An image made at its window's scale
   * factor is shown pixel for pixel.
   */
  float scale;
  const uint8_t* data;
};

/**
 * The app, as the platform knows it.
 */
struct MimiApplicationInfo {
  /**
   * Its id, reverse-DNS (`com.example.App`); NULL: none.
   */
  const char* id;
  /**
   * Its name, as the platform shows it; NULL: the executable's.
   */
  const char* name;
  /**
   * The API version the app was written for: `MIMI_CURRENT_API_VERSION`.
   */
  MimiVersion apiVersion;
};

/**
 * What `mimiCreateInstance` makes. Chain a `MimiDebugMessengerCreateInfo`
 * on `next` to hear about errors, creating the instance's own included.
 */
struct MimiInstanceCreateInfo {
  MimiStructureType type;
  const void* next;
  MimiInstanceCreateFlags flags;
  MimiApplicationInfo applicationInfo;
  /**
   * Its icon in the user's icon theme, by name, as Linux apps give
   * theirs; `iconFile` where there's no theme. NULL: none.
   */
  const char* iconName;
  /**
   * Its icon, an image file. NULL: none.
   */
  const char* iconFile;
  uint32_t enabledExtensionCount;
  const char* const* enabledExtensionNames;
  /**
   * Hears every event, as it happens: required. Events reach the app
   * only this way, in every mode.
   */
  PFN_mimiEventCallback pfnEventCallback;
  /**
   * Passed to `pfnEventCallback`.
   */
  void* userData;
};

/**
 * A message, for the messenger's callback. It and its strings live until
 * the callback returns.
 */
struct MimiDebugMessengerCallbackData {
  MimiStructureType type;
  const void* next;
  /**
   * What was found, which never changes meaning while the words of
   * `message` may: `"MIMI-SetTextProperty-kind"`. Silence a message, or
   * assert on one in a test, by its id.
   */
  const char* messageId;
  /**
   * The function the message is about (`"mimiCreateNode"`).
   */
  const char* functionName;
  const char* message;
  /**
   * What the function returned: `MIMI_SUCCESS` for a warning.
   */
  MimiResult result;
  /**
   * The node the message is about; `MIMI_NULL_HANDLE`: none.
   */
  MimiNode node;
  /**
   * That node's name, from `mimiSetNodeDebugName`; NULL: none.
   */
  const char* nodeName;
};

/**
 * Where the library's messages go, for the instance's life; chained on
 * `MimiInstanceCreateInfo`. Without one, warnings and errors go to stderr.
 */
struct MimiDebugMessengerCreateInfo {
  MimiStructureType type;
  const void* next;
  /**
   * Which severities it hears; 0: warnings and errors.
   */
  MimiDebugMessageSeverityFlags messageSeverities;
  PFN_mimiDebugMessengerCallback pfnUserCallback;
  void* userData;
};

/**
 * The toolkits the app may run on, chained on `MimiInstanceCreateInfo`:
 * for a library built with both of a platform's (`gtk-kde`,
 * `win32-fallback`) whose app doesn't work well on one. The toolkit is
 * chosen among them as the instance is made, and `MITSUAMI_BACKEND`
 * naming another is ignored, with a warning. A platform's only toolkit,
 * macOS's or a build's, must be among them too: list every platform's
 * the app ships on. Without it, or with none set, any.
 */
struct MimiToolkitSelectionInfo {
  MimiStructureType type;
  const void* next;
  MimiToolkitFlags allowedToolkits;
};

/**
 * An extension this library has.
 */
struct MimiExtensionProperties {
  MimiStructureType type;
  void* next;
  char extensionName[MIMI_MAX_EXTENSION_NAME_SIZE];
  uint32_t extensionVersion;
};

/**
 * A language's translations: Fluent source, as in a `.ftl` file.
 */
struct MimiLocale {
  /**
   * Its BCP 47 tag (`en-US`, `pt-BR`).
   */
  const char* language;
  const char* source;
};

/**
 * A translation's argument: `{ $name }` in the Fluent message.
 */
struct MimiTranslationArg {
  const char* name;
  MimiTranslationArgType argType;
  /**
   * For `MIMI_TRANSLATION_ARG_TYPE_STRING`.
   */
  const char* string;
  /**
   * For `NUMBER` and `DATE`.
   */
  double number;
};

/**
 * How `mimiFormatNumber` writes a number: Fluent's `NUMBER()` options,
 * which are ECMAScript `Intl.NumberFormat`'s. Each platform does what its
 * own formatter can of them. A mask of 0 is a plain decimal, grouped.
 */
struct MimiNumberFormat {
  MimiStructureType type;
  const void* next;
  MimiNumberFormatFlags mask;
  MimiNumberStyle style;
  /**
   * For `MIMI_NUMBER_STYLE_CURRENCY`: its ISO 4217 code (`EUR`).
   */
  const char* currency;
  MimiCurrencyDisplay currencyDisplay;
  /**
   * Separators between groups of digits, where the region has them.
   */
  MimiBool32 useGrouping;
  /**
   * 1 to 21.
   */
  uint32_t minimumIntegerDigits;
  /**
   * 0 to 100, no more than the maximum. The fraction digits left out
   * are the style's own (a decimal's 0 to 3, a currency's cents), which
   * the defaults here are a decimal's.
   */
  uint32_t minimumFractionDigits;
  /**
   * 0 to 100.
   */
  uint32_t maximumFractionDigits;
  /**
   * 1 to 21, no more than the maximum: significant digits, in place of
   * the fraction digits when either is given.
   */
  uint32_t minimumSignificantDigits;
  /**
   * 1 to 21.
   */
  uint32_t maximumSignificantDigits;
};

/**
 * How `mimiFormatDateTime` writes a moment: Fluent's `DATETIME()`
 * `dateStyle` and `timeStyle`. Each platform maps them to the styles it
 * has. Neither: the date, short.
 */
struct MimiDateTimeFormat {
  MimiStructureType type;
  const void* next;
  MimiDateTimeFormatFlags flags;
  MimiDateTimeStyle dateStyle;
  MimiDateTimeStyle timeStyle;
};

/**
 * A length: `mimiLengthPoints(8)`, `mimiLengthSpacing(MIMI_SPACING_MD)`.
 */
struct MimiLength {
  MimiLengthUnit unit;
  float value;
};

/**
 * Each side of a box, by where text starts and ends, so they follow the
 * text's direction.
 */
struct MimiEdges {
  MimiLength top;
  MimiLength end;
  MimiLength bottom;
  MimiLength start;
};

/**
 * A grid track's size: between `min` and `max`. `{fr, fr}` is a plain
 * `1fr`.
 */
struct MimiTrack {
  MimiLength min;
  MimiLength max;
};

/**
 * Where a grid's child goes along one of its axes, as CSS's `grid-row`
 * and `grid-column`: from line `start` (1 is the first; a negative one
 * counts from the end; 0: where the grid's flow puts it), across `span`
 * tracks (0: one).
 */
struct MimiGridPlacement {
  int32_t start;
  uint32_t span;
};

/**
 * Part of a node's layout: the fields `mask` names, as flexbox and CSS
 * grid have them. Fields it doesn't name are left as they were, and
 * aren't read. Chained on a `MimiNodeCreateInfo`, the node is made with
 * it.
 */
struct MimiLayoutInfo {
  MimiStructureType type;
  const void* next;
  MimiLayoutFlags mask;
  MimiLayoutDirection direction;
  MimiBool32 wrap;
  MimiLength gap;
  MimiLength rowGap;
  MimiLength columnGap;
  MimiEdges padding;
  MimiEdges margin;
  MimiLength width;
  MimiLength height;
  MimiLength minWidth;
  MimiLength minHeight;
  MimiLength maxWidth;
  MimiLength maxHeight;
  MimiLength basis;
  /**
   * How much of the free space it takes; nodes start at 0.
   */
  float grow;
  /**
   * How much it gives up when space is short; nodes start at 1.
   */
  float shrink;
  MimiAlign alignItems;
  MimiAlign alignSelf;
  MimiJustify justifyContent;
  MimiPosition position;
  MimiEdges inset;
  /**
   * A node is a grid while it has tracks, its rows' or its columns':
   * none for both makes it a flex box again.
   */
  uint32_t gridRowCount;
  const MimiTrack* gridRows;
  uint32_t gridColumnCount;
  const MimiTrack* gridColumns;
  MimiBool32 hidden;
  MimiGridPlacement gridRow;
  MimiGridPlacement gridColumn;
  /**
   * Its width over its height (16/9: 1.78), which a side the layout
   * leaves free follows; 0: none.
   */
  float aspectRatio;
  /**
   * In a grid's cell, where it sits along the row (`alignSelf` is
   * along the column).
   */
  MimiAlign justifySelf;
  /**
   * How it lays out its children. Setting a grid's tracks makes it a
   * grid too, and none left a flex box again.
   */
  MimiDisplay display;
  /**
   * Where a wrapped flex box's lines go across it, and the room between
   * them.
   */
  MimiJustify alignContent;
};

/**
 * What `mimiCreateList` makes. Chain a `MimiLayoutInfo` on `next` to lay it
 * out from the start.
 */
struct MimiListCreateInfo {
  MimiStructureType type;
  const void* next;
  /**
   * The node it's appended to as it's made; `MIMI_NULL_HANDLE`: in no
   * tree yet.
   */
  MimiNode parent;
  /**
   * Given back in its events and to `pfnBuildRow`.
   */
  void* userData;
  /**
   * Where the user can drag rows within it; 0: rows don't move.
   */
  MimiRowMoveFlags moveFlags;
  /**
   * `MIMI_ROWS_CREATE_*` bits.
   */
  MimiRowsCreateFlags flags;
  /**
   * How high its rows are, about, in points, for the platform to size
   * its scroll bar and scroll far without building the rows between
   * (a history of thousands); 0: the platform's guess.
   */
  float estimatedRowHeight;
  /**
   * Required.
   */
  PFN_mimiBuildRowCallback pfnBuildRow;
};

/**
 * A key and its modifiers. Complete by definition, so it has no `type`:
 * a modifier to come is a bit in `modifiers`.
 */
struct MimiShortcut {
  MimiKey key;
  /**
   * The character, for `MIMI_KEY_CHARACTER` (a Unicode code point); the
   * number, for `MIMI_KEY_FUNCTION`.
   */
  uint32_t character;
  MimiShortcutModifierFlags modifiers;
};

/**
 * One entry of a menu, in a flat list. It has a `type` and `next`, as
 * every struct that describes something does, so an item can grow (an
 * icon) by a struct chained on it.
 */
struct MimiMenuItem {
  MimiStructureType type;
  const void* next;
  /**
   * An item's or a submenu's title.
   */
  const char* title;
  MimiMenuItemKind kind;
  /**
   * What choosing the item reports, in `MIMI_TYPE_EVENT_DATA_MENU_ITEM_CHOSEN`.
   */
  uint32_t id;
  MimiMenuCheck check;
  MimiMenuRole role;
  /**
   * Its shortcut, shown in the menu (in a menu bar it also chooses the
   * item); a zeroed one (`MIMI_KEY_CHARACTER`, character 0) is none.
   */
  MimiShortcut shortcut;
  MimiBool32 disabled;
};

/**
 * The tray icon: `mimiSetTray`.
 */
struct MimiTrayInfo {
  MimiStructureType type;
  const void* next;
  /**
   * Reserved: 0.
   */
  MimiTrayFlags flags;
  const char* title;
  /**
   * Its icon in the user's icon theme, by name; `iconFile` where there's
   * no theme.
   */
  const char* iconName;
  const char* iconFile;
  const char* tooltip;
  uint32_t itemCount;
  const MimiMenuItem* items;
  /**
   * The bytes of an image file (PNG everywhere, others where the
   * platform reads them), as the app embeds it, for `iconFile`'s place.
   */
  uint32_t iconDataSize;
  const uint8_t* iconData;
  /**
   * An image for dark backgrounds, where the platform wants one (a
   * file); `darkIconData` its bytes. Neither: the icon above everywhere.
   */
  const char* darkIconFile;
  uint32_t darkIconDataSize;
  const uint8_t* darkIconData;
};

/**
 * What a container takes dropped on it from the platform's file manager.
 */
struct MimiFileDropInfo {
  MimiStructureType type;
  const void* next;
  MimiFileDropFlags flags;
  /**
   * Files with these extensions (without the dot), unless
   * `MIMI_FILE_DROP_ANY_FILE_BIT` takes any.
   */
  uint32_t extensionCount;
  const char* const* extensions;
};

/**
 * What `mimiCreateNode` makes. Chain a `MimiLayoutInfo` on `next` to lay it
 * out from the start, and give it a `parent` to put it in its place: a
 * tree built top-down takes one call per node.
 */
struct MimiNodeCreateInfo {
  MimiStructureType type;
  const void* next;
  /**
   * Reserved: 0.
   */
  MimiNodeCreateFlags flags;
  MimiNodeKind kind;
  /**
   * The node it's appended to as it's made, as `mimiAppendChildren`
   * would; `MIMI_NULL_HANDLE`: in no tree yet.
   */
  MimiNode parent;
  /**
   * Given back in its events.
   */
  void* userData;
  /**
   * Its text, for kinds that have one: a text's text; a button's, a
   * checkbox's or a switch's label; a text field's
   * value; a group's title; an icon's name in the platform's set; a file
   * icon's file. NULL for other kinds.
   */
  const char* text;
};

/**
 * What `mimiCreateScrollView` makes: the scroll view and its content.
 */
struct MimiScrollViewCreateInfo {
  MimiStructureType type;
  const void* next;
  /**
   * Reserved: 0.
   */
  MimiScrollViewCreateFlags flags;
  MimiScrollAxes axes;
  /**
   * The node the scroll view is appended to as it's made;
   * `MIMI_NULL_HANDLE`: in no tree yet.
   */
  MimiNode parent;
  /**
   * Given back in the scroll view's events.
   */
  void* userData;
  /**
   * Given back in its content's events.
   */
  void* contentUserData;
};

/**
 * A function an extension adds, as `mimiGetInstanceProcAddr` gives it to
 * an instance that enabled the extension.
 */
struct MimiExtensionFunction {
  /**
   * Its name, ending in the extension's tag (`"mimiCreateChartACME"`).
   */
  const char* name;
  PFN_mimiVoidFunction pfnFunction;
};

/**
 * What `mimiRegisterExtension` registers: an extension a plug-in holds.
 */
struct MimiExtensionRegistrationInfo {
  MimiStructureType type;
  const void* next;
  /**
   * Reserved: 0.
   */
  MimiExtensionRegistrationFlags flags;
  /**
   * The API version the plug-in was written against
   * (`MIMI_CURRENT_API_VERSION`): the newest it calls.
   */
  MimiVersion apiVersion;
  /**
   * `MIMI_<TAG>_<name>`, as the registry reserves it, or with a tag
   * that starts with `X` for a number nobody reserved.
   */
  const char* extensionName;
  /**
   * Its own version, which `mimiEnumerateInstanceExtensionProperties`
   * gives.
   */
  uint32_t extensionVersion;
  /**
   * Its number: its values are `1000000000 + (number - 1) * 1000` and
   * the 999 after. The one the registry reserved for its name, or one
   * of `MIMI_ADHOC_EXTENSION_NUMBER_FIRST` to `…_LAST`.
   */
  uint32_t extensionNumber;
  uint32_t requiredExtensionCount;
  /**
   * The extensions that must be enabled with it.
   */
  const char* const* requiredExtensionNames;
  uint32_t functionCount;
  const MimiExtensionFunction* functions;
  uint32_t usedExtensionCount;
  /**
   * The extensions it builds on where the library has them, which an
   * instance that enables it enables with it: what differs by
   * platform (a GPU surface's handles), so the app needn't know which.
   * One the library hasn't is passed over.
   */
  const char* const* usedExtensionNames;
  /**
   * Called as each instance that enabled it ends, by its run ending or
   * by `mimiDestroyInstance`, once: before the library answers its
   * waiting requests and tells its node listeners their nodes ended,
   * so the plug-in can let go of what it keeps for that instance. Its
   * calls still work then.
   */
  PFN_mimiInstanceEnding pfnInstanceEnding;
};

/**
 * What a plug-in's `mimiExtensionMain` is given: the library that loads
 * it.
 */
struct MimiExtensionLoadInfo {
  MimiStructureType type;
  const void* next;
  /**
   * The library's API version (`mimiGetApiVersion`): a plug-in that
   * needs a newer one fails its load.
   */
  MimiVersion apiVersion;
  /**
   * How the plug-in gets the API's functions. It links no `mimi*`
   * function: it gets each through this, so it works in any library
   * that has the API, whatever its name.
   */
  PFN_mimiGetProcAddr pfnGetProcAddr;
};

/**
 * Distances in from each side of a box, in points, by where text starts
 * and ends.
 */
struct MimiInsets {
  float top;
  float end;
  float bottom;
  float start;
};

/**
 * What the platform sizes and shows things by now, as the Rust API's
 * widgets read it: for what the app draws or lays out itself to match
 * (a drawn widget as tall as a line of body text). Font sizes are in
 * points, the scale in pixels to a point. The app sets `type`; what's
 * chained on `next` is filled in too, as metrics come.
 */
struct MimiPlatformMetrics {
  MimiStructureType type;
  void* next;
  float scaleFactor;
  /**
   * Each text style's font size: `MIMI_TEXT_STYLE_BODY`'s, and so on.
   */
  float bodySize;
  float largeTitleSize;
  float titleSize;
  float headlineSize;
  float calloutSize;
  float captionSize;
  float monospaceSize;
  /**
   * The user's settings: dark mode, more contrast, less motion.
   */
  MimiBool32 darkMode;
  MimiBool32 highContrast;
  MimiBool32 reducedMotion;
  /**
   * The spacing scale, in points: what `MIMI_LENGTH_UNIT_SPACING`'s
   * `MIMI_SPACING_XS` to `MIMI_SPACING_XL`, and `MIMI_SPACING_INDENT`,
   * are on this platform.
   */
  float spacingXs;
  float spacingSm;
  float spacingMd;
  float spacingLg;
  float spacingXl;
  float spacingIndent;
  /**
   * Where a tab view, a group without a title, one with a title and a
   * text area put their content, from their edges, in points; `start`
   * is the left.
   */
  MimiInsets tabInsets;
  MimiInsets groupInsets;
  MimiInsets titledGroupInsets;
  MimiInsets textAreaInsets;
  /**
   * A split's divider's thickness, in points.
   */
  float splitDivider;
};

/**
 * One of an alert's buttons.
 */
struct MimiAlertButton {
  MimiStructureType type;
  const void* next;
  const char* title;
  /**
   * It destroys something (Delete): drawn so where the platform's alerts
   * draw one. At most one button is.
   */
  MimiBool32 destructive;
};

/**
 * What `mimiShowAlert` shows.
 */
struct MimiAlertInfo {
  MimiStructureType type;
  const void* next;
  /**
   * Reserved: 0.
   */
  MimiAlertFlags flags;
  /**
   * The window it shows on; `MIMI_NULL_HANDLE`: the focused one.
   */
  MimiNode window;
  /**
   * Given back in its answer.
   */
  void* userData;
  const char* title;
  const char* message;
  MimiAlertStyle style;
  /**
   * In order of importance, the first the default. None: the platform's
   * OK.
   */
  uint32_t buttonCount;
  const MimiAlertButton* buttons;
};

/**
 * A kind of file a dialog offers: its name, and its extensions (without
 * the dot); none: every file, as an "All files" choice.
 */
struct MimiFileFilter {
  MimiStructureType type;
  const void* next;
  const char* name;
  uint32_t extensionCount;
  const char* const* extensions;
};

/**
 * What `mimiShowOpenFileDialog` asks for.
 */
struct MimiOpenFileDialogInfo {
  MimiStructureType type;
  const void* next;
  MimiNode window;
  void* userData;
  MimiOpenFileDialogFlags flags;
  const char* title;
  /**
   * Where it starts, if it's there: a path in the platform's own
   * encoding (on Unix its bytes, on Windows WTF-8).
   */
  const char* startFolder;
  /**
   * The kinds of file it offers, the first chosen to start with.
   */
  uint32_t filterCount;
  const MimiFileFilter* filters;
};

/**
 * What `mimiShowSaveFileDialog` asks for.
 */
struct MimiSaveFileDialogInfo {
  MimiStructureType type;
  const void* next;
  /**
   * Reserved: 0.
   */
  MimiSaveFileDialogFlags flags;
  MimiNode window;
  void* userData;
  const char* title;
  /**
   * The name it suggests.
   */
  const char* name;
  /**
   * Where it starts, if it's there: a path in the platform's own
   * encoding (on Unix its bytes, on Windows WTF-8).
   */
  const char* startFolder;
  /**
   * The kinds of file it offers to save as, the first chosen to start
   * with.
   */
  uint32_t filterCount;
  const MimiFileFilter* filters;
};

/**
 * What `mimiLaunch` opens.
 */
struct MimiLaunchInfo {
  MimiStructureType type;
  const void* next;
  /**
   * Reserved: 0.
   */
  MimiLaunchFlags flags;
  MimiNode window;
  void* userData;
  MimiLaunchTarget targetType;
  const char* target;
};

/**
 * What `mimiMoveToTrash` moves.
 */
struct MimiTrashInfo {
  MimiStructureType type;
  const void* next;
  /**
   * Reserved: 0.
   */
  MimiTrashFlags flags;
  MimiNode window;
  void* userData;
  uint32_t pathCount;
  /**
   * Paths in the platform's own encoding: on Unix their bytes, on
   * Windows WTF-8.
   */
  const char* const* paths;
};

/**
 * What `mimiShowNotification` shows.
 */
struct MimiNotificationInfo {
  MimiStructureType type;
  const void* next;
  /**
   * Reserved: 0.
   */
  MimiNotificationFlags flags;
  void* userData;
  /**
   * What it's known by: showing another with the same id replaces it,
   * `mimiWithdrawNotification` takes it away, and a click on it sends
   * `MIMI_TYPE_EVENT_DATA_NOTIFICATION_ACTIVATED` with it.
   */
  const char* id;
  const char* title;
  const char* body;
};

/**
 * What `mimiCreateRequest` makes: a request of an extension's, answered
 * by an event of its own.
 */
struct MimiRequestCreateInfo {
  MimiStructureType type;
  const void* next;
  /**
   * Reserved: 0.
   */
  MimiRequestCreateFlags flags;
  /**
   * The node the request is about: destroyed, the request is
   * cancelled. `MIMI_NULL_HANDLE`: none.
   */
  MimiNode node;
  /**
   * The app's, given back in the answer.
   */
  void* userData;
  /**
   * The answer's `type`: an event of the extension's, 200 to 299 in
   * its range.
   */
  MimiStructureType answerType;
  /**
   * The answer's size in bytes: a cancelled answer is that many, zero
   * after its header (`MimiEventDataRequestHeader`).
   */
  uint32_t answerSize;
  PFN_mimiRequestCancelled pfnCancelled;
  /**
   * Given to `pfnCancelled`.
   */
  void* extensionData;
};

/**
 * The user changed which rows are selected: all of them, in the order of
 * the rows. The keys live until the callback returns. Not sent for the
 * app's own `mimiSetRowSelection`, nor for selected rows its changes of
 * rows take out.
 */
struct MimiEventDataRowSelectionChanged {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
  uint32_t rowCount;
  const MimiRowKey* rows;
};

/**
 * The user activated a row: a double-click, or Return.
 */
struct MimiEventDataRowActivated {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
  MimiRowKey row;
};

/**
 * The user dragged rows within a list or tree that lets them, and dropped
 * them: the rows (the selection, when a selected row was dragged), in the
 * order they're shown, and where. Nothing moved: the app moves its rows,
 * or leaves them. The keys live until the callback returns.
 */
struct MimiEventDataRowsMoved {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
  uint32_t rowCount;
  const MimiRowKey* rows;
  MimiRowDrop drop;
  MimiRowKey targetRow;
};

/**
 * One item of a sidebar.
 */
struct MimiSidebarItem {
  MimiStructureType type;
  const void* next;
  const char* title;
  /**
   * Its icon in the platform's own set (an SF Symbol, a symbolic theme
   * icon, a Segoe Fluent Icons glyph); NULL or empty: none.
   */
  const char* icon;
  /**
   * A second line under the title, in the platform's secondary style;
   * NULL or empty: none.
   */
  const char* subtitle;
  /**
   * Its context menu (none: no menu), shown the platform's way on the
   * item. Choosing an item sends `MIMI_TYPE_EVENT_DATA_MENU_ITEM_CHOSEN`
   * from the sidebar, with `MIMI_MENU_TARGET_SIDEBAR_ITEM`: ids are
   * unique across its items, and apart from the sidebar's own context
   * menu's.
   */
  uint32_t menuItemCount;
  const MimiMenuItem* menuItems;
};

/**
 * A group of a sidebar's items, under a heading unless its title is NULL
 * or empty.
 */
struct MimiSidebarSection {
  MimiStructureType type;
  const void* next;
  const char* title;
  uint32_t itemCount;
  const MimiSidebarItem* items;
};

/**
 * How large a GPU surface is, in the physical pixels a GPU surface on it
 * is configured with, and their scale (pixels to a point). Empty until
 * it's laid out.
 */
struct MimiSurfaceSize {
  uint32_t width;
  uint32_t height;
  float scale;
};

/**
 * The surface exists: get its native handles (through its platform's
 * surface extension) and make the app's GPU surface on it. Sent once,
 * before any `SURFACE_RESIZED`; its size may still be empty.
 */
struct MimiEventDataSurfaceReady {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
  MimiSurfaceSize size;
};

/**
 * The surface's size in pixels, or its scale, changed: configure the GPU
 * surface for it. `mimiGetSurfaceSize` gives it on any thread too.
 */
struct MimiEventDataSurfaceResized {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
  MimiSurfaceSize size;
};

/**
 * A key went down, or up, while a surface that takes input had focus. On
 * one that takes text, a key an input method takes for its composition
 * isn't reported: it's the input method's, as in a text field.
 */
struct MimiEventDataSurfaceKey {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
  MimiKeyCode keyCode;
  /**
   * The platform's own code for the key: a macOS virtual key code, a
   * Linux evdev code, a Windows scan code (`0xE0` in the high byte for
   * extended keys).
   */
  uint32_t nativeCode;
  MimiBool32 pressed;
  /**
   * The platform's own repeat of a key held down.
   */
  MimiBool32 repeat;
  MimiKeyModifierFlags modifiers;
  /**
   * On a surface that takes text, what the key typed, with Shift, Caps
   * Lock, AltGr or Option and a dead key composed in; NULL for a key
   * that types nothing, a release, or a surface that doesn't take text.
   * It lives until the callback returns.
   */
  const char* text;
  /**
   * The character the key types with no modifiers held, in the
   * keyboard's layout (what a shortcut names it by), as a Unicode code
   * point; 0 for a key that types none.
   */
  uint32_t unmodified;
};

/**
 * On a surface that takes text, text an input method committed, which no
 * single key typed. It lives until the callback returns.
 */
struct MimiEventDataSurfaceText {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
  const char* text;
};

/**
 * On a surface that takes text, an input method's composition in
 * progress, for the app to draw at its caret: the platform can't show it
 * on a surface that's the app's to draw. Empty when the composition ends.
 * `cursor` is where its own caret is, in bytes into `text`; -1: none.
 */
struct MimiEventDataSurfacePreedit {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
  const char* text;
  int32_t cursor;
};

/**
 * On a surface that takes text, an input method takes back text around
 * the app's caret, `before` and `after` it, in characters, which the app
 * deletes before what comes next.
 */
struct MimiEventDataSurfaceDeleteSurrounding {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
  uint32_t before;
  uint32_t after;
};

/**
 * The pointer moved over the surface (anywhere, while a button is held),
 * in points from its top left. Not sent while the pointer is locked.
 */
struct MimiEventDataSurfacePointerMoved {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
  MimiOffset2Df position;
  MimiKeyModifierFlags modifiers;
};

/**
 * The pointer left the surface.
 */
struct MimiEventDataSurfacePointerLeft {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
};

/**
 * A pointer button went down or up at `position`, in points from the
 * surface's top left.
 */
struct MimiEventDataSurfaceButton {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
  MimiMouseButton button;
  /**
   * For `MIMI_MOUSE_BUTTON_OTHER`, the platform's number for it.
   */
  uint32_t otherButton;
  MimiBool32 pressed;
  MimiOffset2Df position;
  MimiKeyModifierFlags modifiers;
};

/**
 * The wheel turned, or a trackpad scrolled. Positive: towards the end
 * (down, right), with the user's scrolling direction applied.
 */
struct MimiEventDataSurfaceScroll {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
  MimiScrollUnit unit;
  MimiOffset2Df delta;
  MimiKeyModifierFlags modifiers;
};

/**
 * While the pointer is locked: how far it moved, in points, accelerated
 * as the cursor would be.
 */
struct MimiEventDataSurfaceMotion {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
  MimiOffset2Df delta;
};

/**
 * While the pointer is locked: how far the mouse moved, in the device's
 * own counts, before the host's acceleration, sent with `SURFACE_MOTION`
 * for an app that applies its own (a game's camera).
 */
struct MimiEventDataSurfaceRawMotion {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
  MimiOffset2Df delta;
};

/**
 * The platform ended the surface's pointer lock (the user pressed its key
 * for it, another app took the pointer): `MIMI_BOOL_PROPERTY_POINTER_LOCK`
 * is false now.
 */
struct MimiEventDataPointerLockEnded {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
};

/**
 * The platform ended the surface's keyboard grab (it lost focus):
 * `MIMI_BOOL_PROPERTY_KEYBOARD_GRAB` is false now.
 */
struct MimiEventDataKeyboardGrabEnded {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
};

/**
 * One of a table's columns.
 */
struct MimiTableColumn {
  MimiStructureType type;
  const void* next;
  /**
   * Its header's title; `mimiSetTableColumnTitle` changes it.
   */
  const char* title;
  /**
   * How wide it starts, in points; 0: as wide as the platform makes a
   * column. The user can resize it, as the platform lets them.
   */
  float width;
  MimiTableColumnFlags flags;
};

/**
 * What `mimiCreateTable` makes. Chain a `MimiLayoutInfo` on `next` to lay
 * it out from the start.
 */
struct MimiTableCreateInfo {
  MimiStructureType type;
  const void* next;
  MimiNode parent;
  /**
   * Given back in its events and to `pfnBuildCell`.
   */
  void* userData;
  /**
   * `MIMI_ROWS_CREATE_*` bits.
   */
  MimiRowsCreateFlags flags;
  /**
   * How high its rows are, about, in points, for the platform to size
   * its scroll bar and scroll far without building the rows between
   * (a history of thousands); 0: the platform's guess.
   */
  float estimatedRowHeight;
  /**
   * Its columns, in order: one or more.
   */
  uint32_t columnCount;
  const MimiTableColumn* columns;
  /**
   * Required.
   */
  PFN_mimiBuildCellCallback pfnBuildCell;
};

/**
 * The user sorted a table by one of its sortable columns, or the other
 * way round: the app sorts its rows (`mimiSetRows`) to match. Not sent for
 * the app's own `mimiSetTableSort`.
 */
struct MimiEventDataTableSortChanged {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
  uint32_t column;
  MimiSortOrder order;
};

/**
 * What `mimiCreateTimer` makes.
 */
struct MimiTimerCreateInfo {
  MimiStructureType type;
  const void* next;
  MimiTimerCreateFlags flags;
  /**
   * How long until it fires, in milliseconds; 0: at the next turn. A
   * repeating timer's is at least 1: at 0 it would fire every turn, and
   * the loop would never rest.
   */
  uint32_t intervalMilliseconds;
  /**
   * Given back in its `MIMI_TYPE_EVENT_DATA_TIMER_FIRED` events.
   */
  void* userData;
};

/**
 * One of a tree's rows, among its parent's.
 */
struct MimiTreeItem {
  MimiStructureType type;
  const void* next;
  /**
   * Its key, unique in the tree.
   */
  MimiRowKey key;
  MimiTreeItemFlags flags;
};

/**
 * What `mimiCreateTree` makes. Chain a `MimiLayoutInfo` on `next` to lay it
 * out from the start.
 */
struct MimiTreeCreateInfo {
  MimiStructureType type;
  const void* next;
  MimiNode parent;
  /**
   * Given back in its events and to `pfnBuildRow`.
   */
  void* userData;
  /**
   * Where the user can drag rows within it: onto a row (into a folder),
   * between rows (among a folder's rows); 0: rows don't move.
   */
  MimiRowMoveFlags moveFlags;
  /**
   * `MIMI_ROWS_CREATE_*` bits.
   */
  MimiRowsCreateFlags flags;
  /**
   * How high its rows are, about, in points, for the platform to size
   * its scroll bar and scroll far without building the rows between
   * (a history of thousands); 0: the platform's guess.
   */
  float estimatedRowHeight;
  /**
   * Required. The row's own container is what the platform indents.
   */
  PFN_mimiBuildRowCallback pfnBuildRow;
};

/**
 * The user opened or closed a row (its disclosure, the platform's keys,
 * assistive technology): read its children then, if they aren't yet. Not
 * sent for the app's own `mimiSetTreeExpanded`.
 */
struct MimiEventDataTreeRowExpandedChanged {
  MimiStructureType type;
  const void* next;
  MimiNode node;
  /**
   * The node's `userData`: what it was made with, or what
   * `mimiSetNodeUserData` set since.
   */
  void* nodeUserData;
  MimiRowKey row;
  MimiBool32 expanded;
};

/**
 * What every struct the app passes in starts with: for walking `next`
 * chains.
 */
struct MimiBaseInStructure {
  MimiStructureType type;
  const MimiBaseInStructure* next;
};

/**
 * What `mimiCreateWindow` makes. It shows at the end of the turn it's
 * made in, with its content.
 */
struct MimiWindowCreateInfo {
  MimiStructureType type;
  const void* next;
  MimiWindowCreateFlags flags;
  /**
   * Given back in its events.
   */
  void* userData;
  const char* title;
  /**
   * Its content's size, in points, as `sizing` says. A width of 0 is
   * 480, Rust's `Window`'s; a height of 0 is the content's, unless the
   * size is fixed. Left zero, with `sizing`, the window is 480 wide and
   * as tall as its content, as Rust's is.
   */
  MimiExtent2Df size;
  MimiWindowSizing sizing;
};

typedef MimiResult (*PFN_mimiCreateDrawn)(MimiInstance instance,
                                          const MimiDrawnCreateInfo* createInfo,
                                          MimiNode* drawn);
typedef MimiResult (*PFN_mimiSetDrawnSize)(MimiNode node, MimiExtent2Df size);
typedef MimiResult (*PFN_mimiRedraw)(MimiNode node);
typedef MimiResult (*PFN_mimiCanvasDrawRect)(MimiCanvas canvas,
                                             const MimiRect2Df* rect,
                                             float cornerRadius,
                                             MimiColor color,
                                             float strokeWidth);
typedef MimiResult (*PFN_mimiCanvasDrawEllipse)(MimiCanvas canvas,
                                                const MimiRect2Df* rect,
                                                MimiColor color,
                                                float strokeWidth);
typedef MimiResult (*PFN_mimiCanvasDrawPath)(MimiCanvas canvas,
                                             uint32_t elementCount,
                                             const MimiPathElement* elements,
                                             MimiColor color,
                                             float strokeWidth);
typedef MimiResult (*PFN_mimiGetEventNode)(const MimiEventDataBaseHeader* event,
                                           MimiEventDataNodeHeader* header);
typedef MimiResult (*PFN_mimiGetEventRequest)(
    const MimiEventDataBaseHeader* event, MimiEventDataRequestHeader* header);
typedef MimiResult (*PFN_mimiGetNodeListenerData)(
    MimiNode node, PFN_mimiNodeListener pfnListener, MimiBool32* found,
    void** userData);
typedef MimiResult (*PFN_mimiAddInstanceListener)(
    MimiInstance instance, PFN_mimiNodeListener pfnListener, void* userData);
typedef MimiResult (*PFN_mimiRemoveInstanceListener)(
    MimiInstance instance, PFN_mimiNodeListener pfnListener, void* userData);
typedef MimiResult (*PFN_mimiAddNodeListener)(MimiNode node,
                                              PFN_mimiNodeListener pfnListener,
                                              void* userData);
typedef MimiResult (*PFN_mimiGetTextProperty)(MimiNode node,
                                              MimiTextProperty property,
                                              uint32_t capacityInput,
                                              uint32_t* countOutput,
                                              char* buffer);
typedef MimiResult (*PFN_mimiGetBoolProperty)(MimiNode node,
                                              MimiBoolProperty property,
                                              MimiBool32* set,
                                              MimiBool32* value);
typedef MimiResult (*PFN_mimiGetNumberProperty)(MimiNode node,
                                                MimiNumberProperty property,
                                                MimiBool32* set, double* value);
typedef MimiResult (*PFN_mimiGetNumberRange)(MimiNode node, MimiBool32* set,
                                             double* min, double* max,
                                             double* step);
typedef MimiResult (*PFN_mimiGetEnumProperty)(MimiNode node,
                                              MimiEnumProperty property,
                                              MimiBool32* set, int32_t* value);
typedef MimiResult (*PFN_mimiGetColorProperty)(MimiNode node,
                                               MimiColorProperty property,
                                               MimiBool32* set,
                                               MimiColor* value);
typedef MimiResult (*PFN_mimiGetStringsProperty)(
    MimiNode node, MimiStringsProperty property, uint32_t index,
    uint32_t* valueCount, uint32_t capacityInput, uint32_t* countOutput,
    char* buffer);
typedef MimiResult (*PFN_mimiGetIndexProperty)(MimiNode node,
                                               MimiIndexProperty property,
                                               MimiBool32* set, int32_t* index);
typedef MimiResult (*PFN_mimiGetLayout)(MimiNode node,
                                        MimiLayoutInfo* layoutInfo);
typedef MimiResult (*PFN_mimiGetGridTracks)(MimiNode node, MimiLayoutFlags axis,
                                            uint32_t trackCapacityInput,
                                            uint32_t* trackCountOutput,
                                            MimiTrack* tracks);
typedef MimiResult (*PFN_mimiGetSuggestionCount)(MimiNode node,
                                                 uint32_t* suggestionCount);
typedef MimiResult (*PFN_mimiGetSuggestionTitle)(MimiNode node, uint32_t index,
                                                 uint32_t titleCapacityInput,
                                                 uint32_t* titleCountOutput,
                                                 char* title);
typedef MimiResult (*PFN_mimiGetSuggestionDetail)(MimiNode node, uint32_t index,
                                                  uint32_t detailCapacityInput,
                                                  uint32_t* detailCountOutput,
                                                  char* detail);
typedef MimiResult (*PFN_mimiGetKeys)(MimiNode node, uint32_t keyCapacityInput,
                                      uint32_t* keyCountOutput,
                                      MimiShortcut* keys);
typedef MimiResult (*PFN_mimiGetA11yRole)(MimiNode node, MimiA11yRole* role);
typedef MimiResult (*PFN_mimiGetA11yLabelledBy)(MimiNode node, MimiNode* label);
typedef MimiResult (*PFN_mimiSetImagePixels)(MimiNode image,
                                             const MimiImagePixels* pixels);
typedef MimiResult (*PFN_mimiSetVectorIcon)(MimiNode node, const char* pathData,
                                            const MimiRect2Df* viewBox);
typedef MimiVersion (*PFN_mimiGetApiVersion)(void);
typedef MimiToolkit (*PFN_mimiGetToolkit)(void);
typedef MimiResult (*PFN_mimiEnumerateInstanceExtensionProperties)(
    uint32_t propertyCapacityInput, uint32_t* propertyCountOutput,
    MimiExtensionProperties* properties);
typedef MimiResult (*PFN_mimiGetInstanceProcAddr)(
    MimiInstance instance, const char* name, PFN_mimiVoidFunction* function);
typedef MimiResult (*PFN_mimiCreateInstance)(
    const MimiInstanceCreateInfo* createInfo, MimiInstance* instance);
typedef MimiResult (*PFN_mimiPumpEvents)(MimiInstance instance,
                                         int64_t timeoutNs);
typedef MimiResult (*PFN_mimiRunInstance)(MimiInstance instance);
typedef MimiResult (*PFN_mimiRequestExit)(MimiInstance instance);
typedef MimiResult (*PFN_mimiDestroyInstance)(MimiInstance instance);
typedef MimiResult (*PFN_mimiSetLocales)(MimiInstance instance,
                                         uint32_t localeCount,
                                         const MimiLocale* locales,
                                         const char* fallbackLanguage);
typedef MimiResult (*PFN_mimiSetExtensionLocales)(MimiInstance instance,
                                                  const char* extensionName,
                                                  uint32_t localeCount,
                                                  const MimiLocale* locales,
                                                  const char* fallbackLanguage);
typedef MimiResult (*PFN_mimiSetLanguage)(MimiInstance instance,
                                          const char* language);
typedef MimiResult (*PFN_mimiGetLanguage)(MimiInstance instance,
                                          uint32_t languageCapacityInput,
                                          uint32_t* languageCountOutput,
                                          char* language);
typedef MimiResult (*PFN_mimiTranslate)(MimiInstance instance, const char* id,
                                        uint32_t argCount,
                                        const MimiTranslationArg* args,
                                        uint32_t textCapacityInput,
                                        uint32_t* textCountOutput, char* text);
typedef MimiResult (*PFN_mimiTranslateExtension)(
    MimiInstance instance, const char* extensionName, const char* id,
    uint32_t argCount, const MimiTranslationArg* args,
    uint32_t textCapacityInput, uint32_t* textCountOutput, char* text);
typedef MimiResult (*PFN_mimiFormatNumber)(MimiInstance instance, double value,
                                           const MimiNumberFormat* format,
                                           uint32_t textCapacityInput,
                                           uint32_t* textCountOutput,
                                           char* text);
typedef MimiResult (*PFN_mimiFormatDateTime)(
    MimiInstance instance, double seconds, const MimiDateTimeFormat* format,
    uint32_t textCapacityInput, uint32_t* textCountOutput, char* text);
typedef MimiResult (*PFN_mimiSetLayout)(MimiNode node,
                                        const MimiLayoutInfo* layoutInfo);
typedef MimiResult (*PFN_mimiGetNodeFrame)(MimiNode node, MimiRect2Df* frame);
typedef MimiResult (*PFN_mimiCreateList)(MimiInstance instance,
                                         const MimiListCreateInfo* createInfo,
                                         MimiNode* list);
typedef MimiResult (*PFN_mimiSetRows)(MimiNode node, uint32_t rowCount,
                                      const MimiRowKey* rows);
typedef MimiResult (*PFN_mimiInsertRows)(MimiNode node, uint32_t index,
                                         uint32_t rowCount,
                                         const MimiRowKey* rows);
typedef MimiResult (*PFN_mimiRemoveRows)(MimiNode node, uint32_t rowCount,
                                         const MimiRowKey* rows);
typedef MimiResult (*PFN_mimiSetMenu)(MimiNode node, MimiMenuTarget menu,
                                      uint32_t itemCount,
                                      const MimiMenuItem* items);
typedef MimiResult (*PFN_mimiSetMenuBar)(MimiInstance instance, MimiNode window,
                                         uint32_t itemCount,
                                         const MimiMenuItem* items);
typedef MimiResult (*PFN_mimiSetMenuListener)(MimiInstance instance,
                                              MimiMenuTarget menu,
                                              PFN_mimiNodeListener pfnListener,
                                              void* userData);
typedef MimiResult (*PFN_mimiSetTray)(MimiInstance instance,
                                      const MimiTrayInfo* trayInfo);
typedef MimiResult (*PFN_mimiRemoveTray)(MimiInstance instance);
typedef MimiResult (*PFN_mimiGetTrayShown)(MimiInstance instance,
                                           MimiBool32* shown);
typedef MimiResult (*PFN_mimiSetFileDrop)(MimiNode node,
                                          const MimiFileDropInfo* dropInfo);
typedef MimiResult (*PFN_mimiCreateNode)(MimiInstance instance,
                                         const MimiNodeCreateInfo* createInfo,
                                         MimiNode* node);
typedef MimiResult (*PFN_mimiCreateScrollView)(
    MimiInstance instance, const MimiScrollViewCreateInfo* createInfo,
    MimiNode* scrollView, MimiNode* content);
typedef MimiResult (*PFN_mimiSetNodeUserData)(MimiNode node, void* userData);
typedef MimiResult (*PFN_mimiSetNodeDebugName)(MimiNode node, const char* name);
typedef MimiResult (*PFN_mimiDestroyNode)(MimiNode node);
typedef MimiResult (*PFN_mimiAppendChildren)(MimiNode parent,
                                             uint32_t childCount,
                                             const MimiNode* children);
typedef MimiResult (*PFN_mimiSetChildren)(MimiNode parent, uint32_t childCount,
                                          const MimiNode* children);
typedef MimiResult (*PFN_mimiInsertChild)(MimiNode parent, MimiNode child,
                                          uint32_t index);
typedef MimiResult (*PFN_mimiDetachNode)(MimiNode node);
typedef MimiResult (*PFN_mimiGetParent)(MimiNode node, MimiNode* parent);
typedef MimiResult (*PFN_mimiEnumerateChildren)(MimiNode node,
                                                uint32_t childCapacityInput,
                                                uint32_t* childCountOutput,
                                                MimiNode* children);
typedef MimiBool32 (*PFN_mimiIsNodeValid)(MimiNode node);
typedef MimiResult (*PFN_mimiGetNodeInstance)(MimiNode node,
                                              MimiInstance* instance);
typedef MimiResult (*PFN_mimiGetNodeKind)(MimiNode node, MimiNodeKind* kind);
typedef MimiResult (*PFN_mimiRegisterExtension)(
    const MimiExtensionRegistrationInfo* registrationInfo);
typedef MimiResult (*PFN_mimiIsExtensionEnabled)(MimiInstance instance,
                                                 const char* extensionName,
                                                 MimiBool32* enabled);
typedef MimiResult (*PFN_mimiIsInstanceThread)(MimiInstance instance,
                                               MimiBool32* isInstanceThread);
typedef MimiResult (*PFN_mimiSubmitDebugMessage)(
    MimiInstance instance, MimiDebugMessageSeverityFlags messageSeverity,
    const MimiDebugMessengerCallbackData* callbackData);
typedef MimiResult (*PFN_mimiEmitEvent)(MimiInstance instance,
                                        const MimiEventDataBaseHeader* event);
typedef MimiResult (*PFN_mimiLoadExtensionLibrary)(const char* path);
typedef MimiResult (*PFN_mimiSetTextProperty)(MimiNode node,
                                              MimiTextProperty property,
                                              const char* value);
typedef MimiResult (*PFN_mimiSetBoolProperty)(MimiNode node,
                                              MimiBoolProperty property,
                                              MimiBool32 value);
typedef MimiResult (*PFN_mimiSetNumberProperty)(MimiNode node,
                                                MimiNumberProperty property,
                                                double value);
typedef MimiResult (*PFN_mimiSetNumberRange)(MimiNode node, double min,
                                             double max, double step);
typedef MimiResult (*PFN_mimiSetEnumProperty)(MimiNode node,
                                              MimiEnumProperty property,
                                              int32_t value);
typedef MimiResult (*PFN_mimiSetColorProperty)(MimiNode node,
                                               MimiColorProperty property,
                                               MimiColor value);
typedef MimiResult (*PFN_mimiSetStringsProperty)(MimiNode node,
                                                 MimiStringsProperty property,
                                                 uint32_t valueCount,
                                                 const char* const* values);
typedef MimiResult (*PFN_mimiSetIndexProperty)(MimiNode node,
                                               MimiIndexProperty property,
                                               int32_t index);
typedef MimiResult (*PFN_mimiSetSuggestions)(MimiNode node, uint32_t count,
                                             const char* const* titles,
                                             const char* const* details);
typedef MimiResult (*PFN_mimiSetKeys)(MimiNode node, uint32_t keyCount,
                                      const MimiShortcut* keys);
typedef MimiResult (*PFN_mimiSetA11yRole)(MimiNode node, MimiA11yRole role);
typedef MimiResult (*PFN_mimiSetA11yLabelledBy)(MimiNode node, MimiNode label);
typedef MimiResult (*PFN_mimiFocusNode)(MimiNode node);
typedef MimiResult (*PFN_mimiGetFocusedNode)(MimiNode window,
                                             MimiNode* focused);
typedef MimiResult (*PFN_mimiGetPlatformMetrics)(MimiInstance instance,
                                                 MimiPlatformMetrics* metrics);
typedef MimiResult (*PFN_mimiCountGraphemes)(const char* text,
                                             uint32_t byteCount,
                                             uint32_t* count);
typedef MimiResult (*PFN_mimiSelectText)(MimiNode node, uint32_t start,
                                         uint32_t end);
typedef MimiResult (*PFN_mimiSetTabIndex)(MimiNode node, int32_t tabIndex);
typedef MimiResult (*PFN_mimiScrollIntoView)(MimiNode node);
typedef MimiResult (*PFN_mimiScrollTo)(MimiNode scrollView,
                                       MimiOffset2Df offset);
typedef MimiResult (*PFN_mimiGetScrollOffset)(MimiNode node,
                                              MimiOffset2Df* offset);
typedef MimiResult (*PFN_mimiGetVisibleRect)(MimiNode node, MimiRect2Df* rect);
typedef MimiResult (*PFN_mimiGetTextAreaInsets)(MimiInstance instance,
                                                MimiInsets* insets);
typedef MimiResult (*PFN_mimiShowAlert)(MimiInstance instance,
                                        const MimiAlertInfo* alertInfo,
                                        MimiRequest* request);
typedef MimiResult (*PFN_mimiCancelRequest)(MimiRequest request);
typedef MimiResult (*PFN_mimiShowOpenFileDialog)(
    MimiInstance instance, const MimiOpenFileDialogInfo* dialogInfo,
    MimiRequest* request);
typedef MimiResult (*PFN_mimiShowSaveFileDialog)(
    MimiInstance instance, const MimiSaveFileDialogInfo* dialogInfo,
    MimiRequest* request);
typedef MimiResult (*PFN_mimiSetClipboardText)(MimiInstance instance,
                                               const char* text, void* userData,
                                               MimiRequest* request);
typedef MimiResult (*PFN_mimiRequestClipboardText)(MimiInstance instance,
                                                   void* userData,
                                                   MimiRequest* request);
typedef MimiResult (*PFN_mimiLaunch)(MimiInstance instance,
                                     const MimiLaunchInfo* launchInfo,
                                     MimiRequest* request);
typedef MimiResult (*PFN_mimiMoveToTrash)(MimiInstance instance,
                                          const MimiTrashInfo* trashInfo,
                                          MimiRequest* request);
typedef MimiResult (*PFN_mimiShowNotification)(
    MimiInstance instance, const MimiNotificationInfo* notificationInfo,
    MimiRequest* request);
typedef MimiResult (*PFN_mimiWithdrawNotification)(MimiInstance instance,
                                                   const char* id);
typedef MimiResult (*PFN_mimiCaptureWindow)(MimiNode window, const char* path,
                                            void* userData,
                                            MimiRequest* request);
typedef MimiResult (*PFN_mimiShowFatalError)(const char* title,
                                             const char* message);
typedef MimiResult (*PFN_mimiCreateRequest)(
    MimiInstance instance, const MimiRequestCreateInfo* createInfo,
    MimiRequest* request);
typedef MimiResult (*PFN_mimiAnswerRequest)(
    MimiRequest request, const MimiEventDataBaseHeader* answer);
typedef MimiResult (*PFN_mimiSetRequestListener)(
    MimiRequest request, PFN_mimiNodeListener pfnListener, void* userData);
typedef MimiResult (*PFN_mimiResultToString)(
    MimiResult value, char buffer[MIMI_MAX_RESULT_STRING_SIZE]);
typedef MimiResult (*PFN_mimiSetRowSelection)(MimiNode node, uint32_t rowCount,
                                              const MimiRowKey* rows);
typedef MimiResult (*PFN_mimiGetRowSelection)(MimiNode node,
                                              uint32_t rowCapacityInput,
                                              uint32_t* rowCountOutput,
                                              MimiRowKey* rows);
typedef MimiResult (*PFN_mimiScrollToRow)(MimiNode node, MimiRowKey row);
typedef MimiResult (*PFN_mimiSetRowFiles)(MimiNode node, uint32_t rowCount,
                                          const MimiRowKey* rows,
                                          const char* const* paths);
typedef MimiResult (*PFN_mimiSetSidebarSections)(
    MimiNode sidebar, uint32_t sectionCount,
    const MimiSidebarSection* sections);
typedef MimiResult (*PFN_mimiAcquireSurface)(MimiNode node,
                                             MimiSurface* surface);
typedef MimiResult (*PFN_mimiReleaseSurface)(MimiSurface surface);
typedef MimiResult (*PFN_mimiGetSurfaceSize)(MimiSurface surface,
                                             MimiSurfaceSize* size);
typedef MimiResult (*PFN_mimiGetSurfacePlatform)(MimiSurface surface,
                                                 MimiSurfacePlatform* platform);
typedef MimiResult (*PFN_mimiKeyCodeToString)(
    MimiKeyCode code, char buffer[MIMI_MAX_KEY_CODE_STRING_SIZE]);
typedef MimiResult (*PFN_mimiSetCursorImage)(MimiNode node,
                                             const MimiImagePixels* pixels,
                                             MimiOffset2Df hotspot);
typedef MimiResult (*PFN_mimiSetTextCursor)(MimiNode node,
                                            const MimiRect2Df* rect);
typedef MimiResult (*PFN_mimiCreateTable)(MimiInstance instance,
                                          const MimiTableCreateInfo* createInfo,
                                          MimiNode* table);
typedef MimiResult (*PFN_mimiSetTableSort)(MimiNode table, uint32_t column,
                                           MimiSortOrder order);
typedef MimiResult (*PFN_mimiGetTableSort)(MimiNode table, MimiBool32* sorted,
                                           uint32_t* column,
                                           MimiSortOrder* order);
typedef MimiResult (*PFN_mimiSetTableColumnTitle)(MimiNode table,
                                                  uint32_t column,
                                                  const char* title);
typedef MimiResult (*PFN_mimiCreateTimer)(MimiInstance instance,
                                          const MimiTimerCreateInfo* createInfo,
                                          MimiTimer* timer);
typedef MimiResult (*PFN_mimiGetTimerUserData)(MimiTimer timer,
                                               void** userData);
typedef MimiResult (*PFN_mimiDestroyTimer)(MimiTimer timer);
typedef MimiResult (*PFN_mimiPostEvent)(MimiInstance instance, void* userData);
typedef MimiResult (*PFN_mimiPostCallback)(MimiInstance instance,
                                           PFN_mimiPostedCallback pfnCallback,
                                           void* userData);
typedef MimiResult (*PFN_mimiSetTimerListener)(MimiTimer timer,
                                               PFN_mimiNodeListener pfnListener,
                                               void* userData);
typedef MimiResult (*PFN_mimiGetInstanceTime)(MimiInstance instance,
                                              uint64_t* microseconds);
typedef MimiResult (*PFN_mimiCreateTree)(MimiInstance instance,
                                         const MimiTreeCreateInfo* createInfo,
                                         MimiNode* tree);
typedef MimiResult (*PFN_mimiSetTreeRoots)(MimiNode tree, uint32_t itemCount,
                                           const MimiTreeItem* items);
typedef MimiResult (*PFN_mimiSetTreeChildren)(MimiNode tree, MimiRowKey parent,
                                              uint32_t itemCount,
                                              const MimiTreeItem* items);
typedef MimiResult (*PFN_mimiSetTreeRowLoading)(MimiNode tree, MimiRowKey row,
                                                MimiBool32 loading);
typedef MimiResult (*PFN_mimiGetTreeExpanded)(MimiNode tree,
                                              uint32_t rowCapacityInput,
                                              uint32_t* rowCountOutput,
                                              MimiRowKey* rows);
typedef MimiResult (*PFN_mimiSetTreeExpanded)(MimiNode tree, uint32_t rowCount,
                                              const MimiRowKey* rows);
typedef MimiResult (*PFN_mimiCreateWindow)(
    MimiInstance instance, const MimiWindowCreateInfo* createInfo,
    MimiNode* window);
typedef MimiResult (*PFN_mimiSetWindowSize)(MimiNode window,
                                            MimiExtent2Df size);
typedef MimiResult (*PFN_mimiGetWindowSize)(MimiNode window,
                                            MimiExtent2Df* size);
typedef MimiResult (*PFN_mimiSetWindowMinSize)(MimiNode window,
                                               MimiExtent2Df minSize);
typedef MimiResult (*PFN_mimiSetWindowFrame)(MimiNode window, MimiRect2Df frame,
                                             MimiBool32 hasPosition);
typedef MimiResult (*PFN_mimiGetWindowFrame)(MimiNode window,
                                             MimiRect2Df* frame,
                                             MimiBool32* hasPosition);
typedef MimiResult (*PFN_mimiPresentWindow)(MimiNode window);
typedef MimiResult (*PFN_mimiCenterWindow)(MimiNode window);
typedef MimiResult (*PFN_mimiGetWorkArea)(MimiInstance instance,
                                          MimiNode window,
                                          MimiExtent2Df* workArea);
typedef MimiResult (*PFN_mimiSetWindowModal)(MimiNode window, MimiNode owner,
                                             MimiModality modality);

/**
 * Makes a drawn widget: a control the app draws, measured at `size`,
 * redrawn as the platform needs (`pfnDraw`), and told what the pointer
 * (`DRAWN_POINTER`) and assistive technology (`DRAWN_ACTION`) do.
 *
 * `createInfo` points to a valid `MimiDrawnCreateInfo` and its chain;
 * `drawn` is valid for a write.
 */
MIMI_API MimiResult mimiCreateDrawn(MimiInstance instance,
                                    const MimiDrawnCreateInfo* createInfo,
                                    MimiNode* drawn);

/**
 * Changes a drawn widget's natural size, as its content changed.
 */
MIMI_API MimiResult mimiSetDrawnSize(MimiNode node, MimiExtent2Df size);

/**
 * Has a drawn widget drawn again, as what it shows changed: its
 * `pfnDraw` is called before the next frame.
 */
MIMI_API MimiResult mimiRedraw(MimiNode node);

/**
 * Draws a rectangle, its corners rounded `cornerRadius`: filled in
 * `color`, or with `strokeWidth` above 0, its outline that wide.
 *
 * `rect` points to a rectangle.
 */
MIMI_API MimiResult mimiCanvasDrawRect(MimiCanvas canvas,
                                       const MimiRect2Df* rect,
                                       float cornerRadius, MimiColor color,
                                       float strokeWidth);

/**
 * Draws the ellipse inside `rect`, filled or its outline, as
 * `mimiCanvasDrawRect` does.
 *
 * `rect` points to a rectangle.
 */
MIMI_API MimiResult mimiCanvasDrawEllipse(MimiCanvas canvas,
                                          const MimiRect2Df* rect,
                                          MimiColor color, float strokeWidth);

/**
 * Draws a path of lines and curves, filled or its outline, as
 * `mimiCanvasDrawRect` does. It starts with `MIMI_PATH_VERB_MOVE_TO`.
 *
 * `elements` points to `elementCount` elements.
 */
MIMI_API MimiResult mimiCanvasDrawPath(MimiCanvas canvas, uint32_t elementCount,
                                       const MimiPathElement* elements,
                                       MimiColor color, float strokeWidth);

/**
 * The node an event is about, with its `userData`, as `header`: for any
 * event, so an app or binding needn't know which events name a node.
 * `header->node` is `MIMI_NULL_HANDLE` for an event about none (and for
 * a menu item chosen from the app's own menu bar or the tray). `header->type`
 * is the event's. Any thread may call it.
 *
 * `event` points to an event the callback was given, while the callback
 * runs; `header` is valid for a write.
 */
MIMI_API MimiResult mimiGetEventNode(const MimiEventDataBaseHeader* event,
                                     MimiEventDataNodeHeader* header);

/**
 * The request an event answers, with its `userData` and outcome, as
 * `header`: for any event, so an app or binding needn't know which events
 * answer requests. `header->request` is `MIMI_NULL_HANDLE` for an event
 * that answers none. `header->type` is the event's. Any thread may call
 * it.
 *
 * `event` points to an event the callback was given, while the callback
 * runs; `header` is valid for a write.
 */
MIMI_API MimiResult mimiGetEventRequest(const MimiEventDataBaseHeader* event,
                                        MimiEventDataRequestHeader* header);

/**
 * The `userData` a listener was added to `node` with: where what follows
 * a node keeps its state, found again from the node alone, as the app
 * finds its own in an event's `nodeUserData`. `pfnListener` is the key,
 * so each finds only its own. `*found` says whether `node` has that
 * listener; without it, or once the node is gone, it's false and
 * `*userData` NULL, and nothing is said to the messenger, as
 * `mimiIsNodeValid` says nothing: asking is how a control's functions
 * tell their own nodes from others. Added twice, the first.
 *
 * `found` and `userData` are valid for writes.
 */
MIMI_API MimiResult mimiGetNodeListenerData(MimiNode node,
                                            PFN_mimiNodeListener pfnListener,
                                            MimiBool32* found, void** userData);

/**
 * Calls `pfnListener` with each of the instance's events that's about no
 * node (a notification clicked, the app launched again, its language
 * changed), before the app's callback, which hears them too: for a
 * plug-in, whose views hear what the app hears. Events a listener takes
 * in the app's place (a request's answer, a timer's, the app's menus'
 * choices with `mimiSetMenuListener`) aren't these. `userData` is the
 * listener's; `mimiRemoveInstanceListener` takes it away.
 */
MIMI_API MimiResult mimiAddInstanceListener(MimiInstance instance,
                                            PFN_mimiNodeListener pfnListener,
                                            void* userData);

/**
 * Takes away an instance listener `mimiAddInstanceListener` added, by its
 * function and `userData`; added twice, once. One that isn't there
 * changes nothing.
 */
MIMI_API MimiResult mimiRemoveInstanceListener(MimiInstance instance,
                                               PFN_mimiNodeListener pfnListener,
                                               void* userData);

/**
 * Calls `pfnListener` with each event about `node` from now on, before
 * the app's callback gets it, `MIMI_TYPE_EVENT_DATA_NODE_DESTROYED`
 * last: for extensions, whose controls are made of nodes the app hears
 * from too. `userData` is the listener's own; the node's stays the
 * app's. A node has as many listeners as were added, called in that
 * order, and they go with it: there's no removing one. A listener hears
 * an event; it can't keep it from the app.
 */
MIMI_API MimiResult mimiAddNodeListener(MimiNode node,
                                        PFN_mimiNodeListener pfnListener,
                                        void* userData);

/**
 * One of a node's texts, by the two-call idiom (§8): what
 * `mimiSetTextProperty` set, or the user typed since. One never set is
 * empty. A path is in the platform's encoding, as it's set.
 *
 * `countOutput` is valid for a write; `buffer` holds `capacityInput`
 * bytes.
 */
MIMI_API MimiResult mimiGetTextProperty(MimiNode node,
                                        MimiTextProperty property,
                                        uint32_t capacityInput,
                                        uint32_t* countOutput, char* buffer);

/**
 * One of a node's flags: what `mimiSetBoolProperty` set, or the user
 * changed since (a checkbox ticked, a window maximized). `*set`, if
 * given, is whether the node has a value of its own; without one,
 * `*value` is the property's default, and false where that's the
 * platform's own.
 *
 * `set` is null or valid for a write; `value` is valid for a write.
 */
MIMI_API MimiResult mimiGetBoolProperty(MimiNode node,
                                        MimiBoolProperty property,
                                        MimiBool32* set, MimiBool32* value);

/**
 * One of a node's numbers: what `mimiSetNumberProperty` set, or the user
 * changed since (a slider dragged). `*set`, if given, is whether the node
 * has a value of its own; without one, `*value` is the property's
 * default, and 0 where that's the platform's own.
 *
 * `set` is null or valid for a write; `value` is valid for a write.
 */
MIMI_API MimiResult mimiGetNumberProperty(MimiNode node,
                                          MimiNumberProperty property,
                                          MimiBool32* set, double* value);

/**
 * A node's range, as `mimiSetNumberRange` set it: `*step` is 0 for none.
 * `*set`, if given, is whether it was set; without, each is 0 and the
 * range is the platform's own.
 *
 * `set` is null or valid for a write; `min`, `max` and `step` are valid
 * for writes.
 */
MIMI_API MimiResult mimiGetNumberRange(MimiNode node, MimiBool32* set,
                                       double* min, double* max, double* step);

/**
 * One of a node's choices: what `mimiSetEnumProperty` set, a value of the
 * enum the property names. `*set`, if given, is whether the node has a
 * value of its own; without one, `*value` is the property's default.
 *
 * `set` is null or valid for a write; `value` is valid for a write.
 */
MIMI_API MimiResult mimiGetEnumProperty(MimiNode node,
                                        MimiEnumProperty property,
                                        MimiBool32* set, int32_t* value);

/**
 * One of a node's colours: what `mimiSetColorProperty` set, or the user
 * picked since (a colour well). `*set`, if given, is whether the node has
 * a colour of its own; without one it's the platform's, and `*value` is
 * zero.
 *
 * `set` is null or valid for a write; `value` is valid for a write.
 */
MIMI_API MimiResult mimiGetColorProperty(MimiNode node,
                                         MimiColorProperty property,
                                         MimiBool32* set, MimiColor* value);

/**
 * One of a node's lists of strings: `*valueCount` is how many it has
 * (0 for one never set), and the string at `index`, if there's one, is
 * given by the two-call idiom (§8). With `index` past the last, only the
 * count is: `*countOutput` is 0.
 *
 * `valueCount` and `countOutput` are valid for writes; `buffer` holds
 * `capacityInput` bytes.
 */
MIMI_API MimiResult mimiGetStringsProperty(MimiNode node,
                                           MimiStringsProperty property,
                                           uint32_t index, uint32_t* valueCount,
                                           uint32_t capacityInput,
                                           uint32_t* countOutput, char* buffer);

/**
 * One of a node's indices: what `mimiSetIndexProperty` set, or the user
 * chose since; -1 for none. `*set`, if given, is whether the node has a
 * value of its own; without one, `*index` is the property's default.
 *
 * `set` is null or valid for a write; `index` is valid for a write.
 */
MIMI_API MimiResult mimiGetIndexProperty(MimiNode node,
                                         MimiIndexProperty property,
                                         MimiBool32* set, int32_t* index);

/**
 * A node's layout, as `mimiSetLayout` set it and as it started: every
 * field of `*layoutInfo` is filled, and its `mask` names them all but
 * the grid's tracks, so the struct can be given back to `mimiSetLayout`
 * as it is, or with a field changed. `gap` is the rows' gap. A grid's
 * tracks are counted (`gridRowCount`, `gridColumnCount`) and their
 * pointers NULL: `mimiGetGridTracks` gives them.
 *
 * `layoutInfo` points to a `MimiLayoutInfo`, its `type` set.
 */
MIMI_API MimiResult mimiGetLayout(MimiNode node, MimiLayoutInfo* layoutInfo);

/**
 * A grid's tracks, by the two-call idiom: its rows' with
 * `MIMI_LAYOUT_GRID_ROWS_BIT`, its columns' with
 * `MIMI_LAYOUT_GRID_COLUMNS_BIT`, as `mimiSetLayout` takes them. None for
 * a node that isn't a grid. A track of one size has it as both its least
 * and its most.
 *
 * `trackCountOutput` is valid for a write; `tracks` holds
 * `trackCapacityInput` tracks.
 */
MIMI_API MimiResult mimiGetGridTracks(MimiNode node, MimiLayoutFlags axis,
                                      uint32_t trackCapacityInput,
                                      uint32_t* trackCountOutput,
                                      MimiTrack* tracks);

/**
 * How many suggestions a field has, as `mimiSetSuggestions` set them:
 * `mimiGetSuggestionTitle` and `mimiGetSuggestionDetail` read each.
 *
 * `suggestionCount` is valid for writes.
 */
MIMI_API MimiResult mimiGetSuggestionCount(MimiNode node,
                                           uint32_t* suggestionCount);

/**
 * The title of a field's suggestion `index`, by the two-call idiom (§8).
 * `index` past the last is `VALIDATION_FAILURE`.
 *
 * `titleCountOutput` is valid for writes; `title` holds
 * `titleCapacityInput` bytes.
 */
MIMI_API MimiResult mimiGetSuggestionTitle(MimiNode node, uint32_t index,
                                           uint32_t titleCapacityInput,
                                           uint32_t* titleCountOutput,
                                           char* title);

/**
 * The detail of a field's suggestion `index`, by the two-call idiom
 * (§8): a suggestion without one has an empty one. `index` past the last
 * is `VALIDATION_FAILURE`.
 *
 * `detailCountOutput` is valid for writes; `detail` holds
 * `detailCapacityInput` bytes.
 */
MIMI_API MimiResult mimiGetSuggestionDetail(MimiNode node, uint32_t index,
                                            uint32_t detailCapacityInput,
                                            uint32_t* detailCountOutput,
                                            char* detail);

/**
 * The keys a node takes, as `mimiSetKeys` set them, by the two-call
 * idiom.
 *
 * `keyCountOutput` is valid for a write; `keys` holds `keyCapacityInput`
 * shortcuts.
 */
MIMI_API MimiResult mimiGetKeys(MimiNode node, uint32_t keyCapacityInput,
                                uint32_t* keyCountOutput, MimiShortcut* keys);

/**
 * The role `mimiSetA11yRole` gave a node: `MIMI_A11Y_ROLE_DEFAULT` for
 * one that has its kind's own.
 *
 * `role` is valid for a write.
 */
MIMI_API MimiResult mimiGetA11yRole(MimiNode node, MimiA11yRole* role);

/**
 * The node `mimiSetA11yLabelledBy` named as a node's label:
 * `MIMI_NULL_HANDLE` for none, or once that node is gone.
 *
 * `label` is valid for a write.
 */
MIMI_API MimiResult mimiGetA11yLabelledBy(MimiNode node, MimiNode* label);

/**
 * Shows pixels from memory in an image; they're copied, so `pixels` and
 * its data may go when this returns. A file is
 * `MIMI_TEXT_PROPERTY_IMAGE_FILE`.
 *
 * `pixels` points to a valid `MimiImagePixels`, whose `data` holds
 * `height` rows of `rowPitch` bytes (the last needs only `width * 4`).
 */
MIMI_API MimiResult mimiSetImagePixels(MimiNode image,
                                       const MimiImagePixels* pixels);

/**
 * Gives an icon, or a button, an icon drawn from SVG path data
 * (`"M4 4h16v16H4z"`), in the text's colour as the platform's own icons
 * are. `viewBox` is the grid the path is drawn on, as an SVG file's (24
 * by 24 for most icon sets); NULL fits the path's own bounds. NULL
 * `pathData` takes the icon away.
 *
 * `pathData` is null or a NUL-terminated string; `viewBox` is null or
 * points to a rectangle.
 */
MIMI_API MimiResult mimiSetVectorIcon(MimiNode node, const char* pathData,
                                      const MimiRect2Df* viewBox);

/**
 * The API version this library has: any thread may ask, with or without
 * an instance.
 */
MIMI_API MimiVersion mimiGetApiVersion(void);

/**
 * The toolkit the app runs on: the one this library was built for, or of
 * the two it was built with, the one chosen as the instance is made
 * (`MimiToolkitSelectionInfo`); before that, the one that would be with
 * every toolkit allowed. Any
 * thread may ask, with or without an instance. Each platform's extension
 * (`MIMI_ROP_appkit_native`, `…_winui_native`, `…_win32_native`,
 * `…_gtk_native`, `…_qt_native`) is its toolkit's, and refuses its
 * calls on another.
 */
MIMI_API MimiToolkit mimiGetToolkit(void);

/**
 * The extensions this library has, by the two-call idiom: those its
 * crate lists, each with its version. Any thread may call it, with or
 * without an instance. `MIMI_ERROR_INITIALIZATION_FAILED`: the library
 * lists two extensions with one name or number.
 *
 * `propertyCountOutput` is valid for a write; `properties` holds
 * `propertyCapacityInput` structs, their `type` set.
 */
MIMI_API MimiResult mimiEnumerateInstanceExtensionProperties(
    uint32_t propertyCapacityInput, uint32_t* propertyCountOutput,
    MimiExtensionProperties* properties);

/**
 * A function by name (`"mimiCreateNode"`, `"mimiCreateChartACME"`), for
 * bindings that load the library at run time, and for extensions'
 * functions, which a library may not have: cast it to the function's own
 * type. With `MIMI_NULL_HANDLE`, only the functions that need no instance
 * (`mimiCreateInstance`, `mimiGetApiVersion`,
 * `mimiEnumerateInstanceExtensionProperties`, `mimiResultToString`,
 * `mimiShowFatalError` and this one); with the instance, every core
 * function and those of the extensions it enabled. Any other is
 * `MIMI_ERROR_FUNCTION_UNSUPPORTED`, and `*function` is NULL. Any thread
 * may call it.
 *
 * `name` is a NUL-terminated string; `function` is valid for a write.
 */
MIMI_API MimiResult mimiGetInstanceProcAddr(MimiInstance instance,
                                            const char* name,
                                            PFN_mimiVoidFunction* function);

/**
 * Makes the instance: checks the app's API version and the extensions it
 * enables, and keeps how it runs. It doesn't start the platform:
 * `mimiRunInstance` does. One instance at a time; the thread that makes
 * it is the one every other call is made on (the main thread, as macOS
 * requires). `MIMI_ERROR_INITIALIZATION_FAILED`: the library lists two
 * extensions with one name or number. It settles the toolkit the app runs
 * on, among those a chained `MimiToolkitSelectionInfo` allows:
 * `MIMI_ERROR_FEATURE_UNSUPPORTED` where none of them can run (only WinUI
 * allowed, and no Windows App Runtime) or the library has none of them,
 * and where the platform's loop can't be a host's (embedded on WinUI).
 *
 * `createInfo` points to a valid `MimiInstanceCreateInfo`; `instance` is
 * valid for a write.
 */
MIMI_API MimiResult mimiCreateInstance(const MimiInstanceCreateInfo* createInfo,
                                       MimiInstance* instance);

/**
 * Turns an embedded instance's platform loop from the host's own: what's
 * ready, after waiting up to `timeoutNs` nanoseconds for something to be
 * (0: not at all; negative: as long as it takes; in whole milliseconds,
 * rounded up), calling the event callback from inside. `MIMI_TIMEOUT_EXPIRED`
 * if nothing came. A platform's nested loop (a menu tracked, a live resize on
 * macOS) keeps it from returning until that ends, the callback called
 * meanwhile. `MIMI_ERROR_FEATURE_UNSUPPORTED` where the platform's loop can
 * only be its own app's: a host that runs that loop calls nothing.
 */
MIMI_API MimiResult mimiPumpEvents(MimiInstance instance, int64_t timeoutNs);

/**
 * Starts the platform and runs its loop until the last window is
 * destroyed (or, with `MIMI_INSTANCE_CREATE_RUNS_WITHOUT_WINDOWS_BIT`,
 * until `mimiRequestExit`), calling the event callback as things happen.
 * The first event is `MIMI_TYPE_EVENT_DATA_INSTANCE_READY`: make the
 * windows there. When it returns, every node is gone (their
 * `MIMI_TYPE_EVENT_DATA_NODE_DESTROYED` events delivered). It runs once
 * per instance.
 */
MIMI_API MimiResult mimiRunInstance(MimiInstance instance);

/**
 * Asks the app to end once this turn is done, windows open or not:
 * `mimiRunInstance` then returns.
 */
MIMI_API MimiResult mimiRequestExit(MimiInstance instance);

/**
 * Destroys the instance, after `mimiRunInstance` has returned (or before
 * it ran); another may be made then. An embedded instance may be
 * destroyed whenever the host is done with it, but from the event
 * callback only for `MIMI_TYPE_EVENT_DATA_INSTANCE_ENDED`: what's left
 * of its app ends first, every node sending `NODE_DESTROYED`, and its
 * windows close. `MIMI_NULL_HANDLE` does nothing.
 *
 * Plug-ins stay loaded for the process (§10), so the functions
 * `mimiGetInstanceProcAddr` gave stay callable, but hold no instance:
 * called after this, they're `CALL_ORDER_INVALID` until another instance
 * is made, and then this one's nodes are `HANDLE_INVALID` to them. Ask
 * the next instance for its own. An instance attached to a host's `Ui`
 * doesn't own its tree: its nodes live on in the host's, and a later
 * instance attached to the same `Ui` reaches them, so a plug-in that
 * keeps nodes per instance checks its own record of them. Its requests
 * still waiting are answered cancelled first, as a run's end answers them:
 * a plug-in's `pfnCancelled` runs, then its answer goes out; then node
 * listeners hear `NODE_DESTROYED`.
 */
MIMI_API MimiResult mimiDestroyInstance(MimiInstance instance);

/**
 * The app's translations, and the language shown when none of the user's
 * is there (NULL: the first one given). The app's language is the first
 * of the user's they have, or the one `mimiSetLanguage` asked for.
 * mitsuami's own strings follow it.
 *
 * `locales` points to `localeCount` locales.
 */
MIMI_API MimiResult mimiSetLocales(MimiInstance instance, uint32_t localeCount,
                                   const MimiLocale* locales,
                                   const char* fallbackLanguage);

/**
 * An extension's own translations, apart from the app's, so their ids
 * never meet: what a plug-in's text is looked up in
 * (`mimiTranslateExtension`). Given again, they replace the last.
 *
 * The extension's language follows the app's: the language the app
 * shows when the extension has it, else the first of the user's it
 * has, then `fallbackLanguage` (NULL: the first one given). A change to the
 * app's language, or to these, comes as
 * `MIMI_TYPE_EVENT_DATA_LANGUAGE_CHANGED`, which an extension hears with
 * `mimiAddInstanceListener`. They're checked as `mimiSetLocales` checks
 * the app's. `extensionName` is an extension the instance enabled:
 * any other is `MIMI_ERROR_EXTENSION_NOT_PRESENT`.
 *
 * `extensionName` is a NUL-terminated string; `locales` points to
 * `localeCount` locales.
 */
MIMI_API MimiResult mimiSetExtensionLocales(MimiInstance instance,
                                            const char* extensionName,
                                            uint32_t localeCount,
                                            const MimiLocale* locales,
                                            const char* fallbackLanguage);

/**
 * Shows the app in `language`, if it has translations for it, over the
 * user's languages; NULL goes back to them.
 *
 * `language` is null or a NUL-terminated string.
 */
MIMI_API MimiResult mimiSetLanguage(MimiInstance instance,
                                    const char* language);

/**
 * The app's language, a BCP 47 tag, by the two-call idiom.
 *
 * `languageCountOutput` is valid for a write; `language` holds
 * `languageCapacityInput` bytes.
 */
MIMI_API MimiResult mimiGetLanguage(MimiInstance instance,
                                    uint32_t languageCapacityInput,
                                    uint32_t* languageCountOutput,
                                    char* language);

/**
 * The message `id` in the app's language, with its arguments, by the
 * two-call idiom. A message no locale has comes back as its id, and one
 * that doesn't format as far as it does; the messenger warns of each,
 * once.
 *
 * `id` is a NUL-terminated string; `args` points to `argCount` arguments;
 * `textCountOutput` is valid for a write; `text` holds
 * `textCapacityInput` bytes.
 */
MIMI_API MimiResult mimiTranslate(MimiInstance instance, const char* id,
                                  uint32_t argCount,
                                  const MimiTranslationArg* args,
                                  uint32_t textCapacityInput,
                                  uint32_t* textCountOutput, char* text);

/**
 * The message `id` of an extension's own translations
 * (`mimiSetExtensionLocales`), in the app's language as far as the
 * extension has it, with its arguments, by the two-call idiom. Numbers
 * and dates are written as the app's are. A message they don't have
 * comes back as its id, and one that doesn't format as far as it does;
 * the messenger warns of each, once, naming the extension. One of
 * mitsuami's own strings they don't give is the app's. `extensionName`
 * is an extension the instance enabled.
 *
 * `extensionName` and `id` are NUL-terminated strings; `args` points to
 * `argCount` arguments; `textCountOutput` is valid for a write; `text`
 * holds `textCapacityInput` bytes.
 */
MIMI_API MimiResult mimiTranslateExtension(
    MimiInstance instance, const char* extensionName, const char* id,
    uint32_t argCount, const MimiTranslationArg* args,
    uint32_t textCapacityInput, uint32_t* textCountOutput, char* text);

/**
 * `value` written as the user's region writes numbers, by the platform's
 * formatter, as the app's messages write them: for a number outside any
 * message (a table's size column), or an extension's. By the two-call
 * idiom.
 *
 * `format` points to a valid `MimiNumberFormat`; `textCountOutput` is
 * valid for a write; `text` holds `textCapacityInput` bytes.
 */
MIMI_API MimiResult mimiFormatNumber(MimiInstance instance, double value,
                                     const MimiNumberFormat* format,
                                     uint32_t textCapacityInput,
                                     uint32_t* textCountOutput, char* text);

/**
 * `seconds` since 1970 (UTC) written as the user's region writes dates
 * and times, in the user's time zone, by the platform's formatter, as the
 * app's messages write them. By the two-call idiom.
 *
 * `format` points to a valid `MimiDateTimeFormat`; `textCountOutput` is
 * valid for a write; `text` holds `textCapacityInput` bytes.
 */
MIMI_API MimiResult mimiFormatDateTime(MimiInstance instance, double seconds,
                                       const MimiDateTimeFormat* format,
                                       uint32_t textCapacityInput,
                                       uint32_t* textCountOutput, char* text);

/**
 * Changes the parts of a node's layout `layoutInfo.mask` names, and
 * leaves the rest.
 *
 * `layoutInfo` points to a valid `MimiLayoutInfo`.
 */
MIMI_API MimiResult mimiSetLayout(MimiNode node,
                                  const MimiLayoutInfo* layoutInfo);

/**
 * Where a node was laid out, in points from its parent's top left (in a
 * scroll view, its content's; in a tab view, its page's), as of the last
 * layout (the end of the last turn). `mimiGetVisibleRect` says where it
 * shows in its window.
 *
 * `frame` is valid for a write.
 */
MIMI_API MimiResult mimiGetNodeFrame(MimiNode node, MimiRect2Df* frame);

/**
 * Makes a list: the platform's own list control, which scrolls,
 * recycles and draws its rows, and has the app build each (with
 * `pfnBuildRow`) only as it shows it. Its rows are `mimiSetRows`' keys;
 * it selects one row at a time unless `MIMI_ENUM_PROPERTY_SELECTION_MODE`
 * says otherwise.
 *
 * `createInfo` points to a valid `MimiListCreateInfo` and its chain;
 * `list` is valid for a write.
 */
MIMI_API MimiResult mimiCreateList(MimiInstance instance,
                                   const MimiListCreateInfo* createInfo,
                                   MimiNode* list);

/**
 * A list's or table's rows, by key, in order: the platform builds those it
 * shows. Keys are unique; a row whose key stays keeps its nodes.
 *
 * `rows` points to `rowCount` keys.
 */
MIMI_API MimiResult mimiSetRows(MimiNode node, uint32_t rowCount,
                                const MimiRowKey* rows);

/**
 * Inserts rows in a list or table before the row at `index` (its row
 * count: after the last), in order, as `mimiSetRows` with them added
 * would: for a few rows among many, as a log or a chat adds them, only
 * they cross. Their keys are new to it and unique.
 *
 * `rows` points to `rowCount` keys.
 */
MIMI_API MimiResult mimiInsertRows(MimiNode node, uint32_t index,
                                   uint32_t rowCount, const MimiRowKey* rows);

/**
 * Removes the rows with these keys from a list or table, with their
 * nodes, as `mimiSetRows` without them would. Each key is one of its rows.
 *
 * `rows` points to `rowCount` keys.
 */
MIMI_API MimiResult mimiRemoveRows(MimiNode node, uint32_t rowCount,
                                   const MimiRowKey* rows);

/**
 * Sets a node's context menu (any node) or button menu (a menu button's or
 * a split button's). No items: none. Choosing an item sends
 * `MIMI_TYPE_EVENT_DATA_MENU_ITEM_CHOSEN`.
 *
 * `items` points to `itemCount` items.
 */
MIMI_API MimiResult mimiSetMenu(MimiNode node, MimiMenuTarget menu,
                                uint32_t itemCount, const MimiMenuItem* items);

/**
 * Sets the app's menu bar (`window` `MIMI_NULL_HANDLE`) or a window's own
 * menus: its menus are the top-level submenus of `items`. The platform
 * shows the app's as its menu bar (macOS's, with the roles' items in the
 * app menu) or as it shows an app's menus, and a window's with them, in
 * that window. Choosing an item, by a click or its shortcut, sends
 * `MIMI_TYPE_EVENT_DATA_MENU_ITEM_CHOSEN`. Set it again to change it.
 *
 * `items` points to `itemCount` items.
 */
MIMI_API MimiResult mimiSetMenuBar(MimiInstance instance, MimiNode window,
                                   uint32_t itemCount,
                                   const MimiMenuItem* items);

/**
 * Sends the choices of the app's menu bar (`MIMI_MENU_TARGET_MENU_BAR`)
 * or of the tray's menu (`MIMI_MENU_TARGET_TRAY`) to `pfnListener` from
 * now on, and no longer to the app's callback: for menus a plug-in set,
 * whose items the app wouldn't know. A window's menu bar's choices are
 * the window's, which its node listeners hear. `userData` is the
 * listener's. NULL sends them to the app's callback again.
 */
MIMI_API MimiResult mimiSetMenuListener(MimiInstance instance,
                                        MimiMenuTarget menu,
                                        PFN_mimiNodeListener pfnListener,
                                        void* userData);

/**
 * Shows the app's tray icon (a status item on macOS, an icon in the
 * notification area elsewhere), or changes it. Choosing an item of its
 * menu sends `MIMI_TYPE_EVENT_DATA_MENU_ITEM_CHOSEN`.
 *
 * `trayInfo` points to a valid `MimiTrayInfo`.
 */
MIMI_API MimiResult mimiSetTray(MimiInstance instance,
                                const MimiTrayInfo* trayInfo);

/**
 * Takes the tray icon away. Without one, it does nothing.
 */
MIMI_API MimiResult mimiRemoveTray(MimiInstance instance);

/**
 * Whether the tray icon shows: a desktop may have nowhere to show one
 * (GNOME without its extension).
 *
 * `shown` is valid for a write.
 */
MIMI_API MimiResult mimiGetTrayShown(MimiInstance instance, MimiBool32* shown);

/**
 * Lets a container take files and folders dropped on it from the
 * platform's file manager, as `dropInfo` says; NULL: none. It then sends
 * `MIMI_TYPE_EVENT_DATA_FILE_DROP_HOVER_CHANGED` and `…_FILES_DROPPED`.
 *
 * `dropInfo` is null or points to a valid `MimiFileDropInfo`.
 */
MIMI_API MimiResult mimiSetFileDrop(MimiNode node,
                                    const MimiFileDropInfo* dropInfo);

/**
 * Makes a node, last in `createInfo->parent` or in no tree yet. If it
 * can't go in that parent, nothing is made. Windows, scroll views, lists,
 * tables, trees, drawn widgets and native views have their own
 * `mimiCreate*`.
 *
 * `createInfo` points to a valid `MimiNodeCreateInfo` and its chain;
 * `node` is valid for a write.
 */
MIMI_API MimiResult mimiCreateNode(MimiInstance instance,
                                   const MimiNodeCreateInfo* createInfo,
                                   MimiNode* node);

/**
 * Makes a scroll view along `axes`, last in `createInfo->parent` or in no
 * tree yet, and the container it scrolls: append to `*content`. The content
 * keeps its natural length along the scrolling axes and stretches across the
 * other; it's a column unless it scrolls only sideways.
 *
 * `createInfo` points to a valid `MimiScrollViewCreateInfo`; `scrollView`
 * and `content` are valid for writes.
 */
MIMI_API MimiResult mimiCreateScrollView(
    MimiInstance instance, const MimiScrollViewCreateInfo* createInfo,
    MimiNode* scrollView, MimiNode* content);

/**
 * Gives a node the `userData` its events carry (`nodeUserData`), in
 * place of what it was made with: for a node made by code that had none
 * to give, such as a plug-in's views built in Rust. NULL takes it away.
 * The app frees what it pointed to, at `NODE_DESTROYED` as ever.
 */
MIMI_API MimiResult mimiSetNodeUserData(MimiNode node, void* userData);

/**
 * Names a node for the debug messenger's messages only: a message about it
 * carries the name in `nodeName`, and stderr's say it. NULL or empty takes
 * the name away. It goes with the node.
 *
 * `name` is null or a NUL-terminated string.
 */
MIMI_API MimiResult mimiSetNodeDebugName(MimiNode node, const char* name);

/**
 * Destroys a node and everything in it. Each sends
 * `MIMI_TYPE_EVENT_DATA_NODE_DESTROYED` once the call returns.
 * `MIMI_NULL_HANDLE` does nothing.
 */
MIMI_API MimiResult mimiDestroyNode(MimiNode node);

/**
 * Puts `children` last in `parent`, in order, each among the nodes of its
 * sort: a window's content first, then its toolbar items and its sidebar;
 * a container's content, then its popovers. A child already in a tree
 * moves. If any can't go there, none moves.
 *
 * `children` points to `childCount` nodes.
 */
MIMI_API MimiResult mimiAppendChildren(MimiNode parent, uint32_t childCount,
                                       const MimiNode* children);

/**
 * Gives `parent` exactly `children`, in order, each among the nodes of
 * its sort, as `mimiAppendChildren` places them. Those it had that aren't
 * among them are taken out and kept, in no tree, as `mimiDetachNode`
 * keeps them, until they're put somewhere again or destroyed; a child in
 * another tree moves. If any can't go there, or one leaving is a row's
 * or cell's own container, nothing changes. One call for what would take
 * a move or a detach per child, as Rust's `Ui::set_children`: a parent is
 * emptied with no children (`childCount` 0), and its children reordered
 * in place.
 *
 * `children` points to `childCount` nodes.
 */
MIMI_API MimiResult mimiSetChildren(MimiNode parent, uint32_t childCount,
                                    const MimiNode* children);

/**
 * Puts `child` in `parent` at `index`, clamped to where nodes of its sort
 * go (see `mimiAppendChildren`), moving it from where it was.
 */
MIMI_API MimiResult mimiInsertChild(MimiNode parent, MimiNode child,
                                    uint32_t index);

/**
 * Takes a node out of its parent and keeps it, in no tree, as it was
 * made: until it's put somewhere again (`mimiAppendChildren`,
 * `mimiInsertChild`) or destroyed. A node in no tree already is left as
 * it is. A list's, table's or tree's rows are the library's, which
 * takes them out as it lets them go: `VALIDATION_FAILURE`.
 */
MIMI_API MimiResult mimiDetachNode(MimiNode node);

/**
 * A node's parent: `MIMI_NULL_HANDLE` for a window, a node in no tree,
 * or a row's or cell's container while it's built (its list, table or
 * tree places it once the build callback returns).
 *
 * `parent` is valid for a write.
 */
MIMI_API MimiResult mimiGetParent(MimiNode node, MimiNode* parent);

/**
 * A node's children, in order, by the two-call idiom.
 *
 * `childCountOutput` is valid for a write; `children` holds
 * `childCapacityInput` nodes.
 */
MIMI_API MimiResult mimiEnumerateChildren(MimiNode node,
                                          uint32_t childCapacityInput,
                                          uint32_t* childCountOutput,
                                          MimiNode* children);

/**
 * Whether `node` exists: made and not destroyed, by the app or with its
 * window, its row or its parent. It asks quietly: the answer is the
 * result, and nothing goes to the messenger either way, so an app can
 * check that a node it kept (for a timer, a request's answer) is still
 * there. `MIMI_FALSE` on another thread than the instance's, once the
 * node is destroyed (before its `NODE_DESTROYED` too), and where no call
 * can ask about nodes: from a tweak, a native view's `pfnCreate`, or
 * `pfnDraw`.
 */
MIMI_API MimiBool32 mimiIsNodeValid(MimiNode node);

/**
 * The instance a node belongs to, so code handed only a node (a helper
 * that makes a child in a parent, a control made of others) needs no
 * instance passed beside it.
 *
 * `instance` is valid for a write.
 */
MIMI_API MimiResult mimiGetNodeInstance(MimiNode node, MimiInstance* instance);

/**
 * What a node is.
 *
 * `kind` is valid for a write.
 */
MIMI_API MimiResult mimiGetNodeKind(MimiNode node, MimiNodeKind* kind);

/**
 * Adds an extension to those this library has, for the rest of the
 * process: what a plug-in does as it's loaded, before the instance that
 * enables it is made. From then on
 * `mimiEnumerateInstanceExtensionProperties` lists it, an instance
 * enables it by name, and `mimiGetInstanceProcAddr` gives that instance
 * its functions. The strings and arrays are copied.
 *
 * It's refused if it was written against another major of the API or a
 * newer minor than this library's (`MIMI_ERROR_API_VERSION_UNSUPPORTED`),
 * and if its name or its number is another extension's here
 * (`MIMI_ERROR_LIMIT_REACHED`): two that picked one unreserved number,
 * or one plug-in loaded twice. A tag that starts with `X` goes with a
 * number of the unreserved range, and no other does. Any thread may call
 * it, with or without an instance.
 *
 * `registrationInfo` points to a valid `MimiExtensionRegistrationInfo`.
 */
MIMI_API MimiResult
mimiRegisterExtension(const MimiExtensionRegistrationInfo* registrationInfo);

/**
 * Whether `instance` enabled the extension named `extensionName`: what
 * an extension's functions check before they do anything, as the
 * library's own do. One this library doesn't have isn't enabled. Any
 * thread may call it.
 *
 * `extensionName` is a NUL-terminated string; `enabled` is valid for a
 * write.
 */
MIMI_API MimiResult mimiIsExtensionEnabled(MimiInstance instance,
                                           const char* extensionName,
                                           MimiBool32* enabled);

/**
 * Whether this thread is `instance`'s, the one its calls are made on:
 * what an extension's functions check before they reach what they keep
 * per thread, as the library's own refuse another thread
 * (`MIMI_ERROR_WRONG_THREAD`). Any thread may call it.
 *
 * `isInstanceThread` is valid for a write.
 */
MIMI_API MimiResult mimiIsInstanceThread(MimiInstance instance,
                                         MimiBool32* isInstanceThread);

/**
 * Tells the instance's debug messenger a message, as the library tells
 * it its own: how an extension's function says what was wrong with a
 * call, or warns about one. `messageSeverity` is one severity;
 * `callbackData` has the message's id (`"ACME-CreateChart-series"`), the
 * function it's about and its words, the result the function returns
 * (`MIMI_SUCCESS` for a warning) and the node it's about, if any, whose
 * `nodeName` the library fills in. Without a messenger, warnings and
 * errors go to stderr. Any thread may call it.
 *
 * `callbackData` points to a valid `MimiDebugMessengerCallbackData`.
 */
MIMI_API MimiResult mimiSubmitDebugMessage(
    MimiInstance instance, MimiDebugMessageSeverityFlags messageSeverity,
    const MimiDebugMessengerCallbackData* callbackData);

/**
 * Sends an extension's own event to the app's callback, now: `event` is
 * a struct of the extension's, its `type` in the extension's range, and
 * it's the app's until the callback returns. One about a node (101 to
 * 199 in the range) starts as `MimiEventDataNodeHeader` does, its
 * listeners hear it first, and it's dropped if the node is gone: nothing
 * follows a node's `NODE_DESTROYED`. A request's answer (200 to 299)
 * goes with `mimiAnswerRequest` instead.
 *
 * `event` points to an event that starts with its `type` and `next`,
 * and, if it's about a node, the node and its `userData`.
 */
MIMI_API MimiResult mimiEmitEvent(MimiInstance instance,
                                  const MimiEventDataBaseHeader* event);

/**
 * Loads the plug-in at `path` and calls its `mimiExtensionMain`, which
 * registers its extensions: before the instance that enables them is
 * made. It stays loaded for the rest of the process, and loading it
 * again does nothing. `MIMI_ERROR_FILE_ACCESS_ERROR`: the platform
 * couldn't load it, or it has no `mimiExtensionMain`;
 * `MIMI_ERROR_INITIALIZATION_FAILED`: its `mimiExtensionMain` failed.
 * The library loads those in the folders of `MIMI_EXTENSION_PATH` itself
 * (`mimiEnumerateInstanceExtensionProperties`). Any thread may call it,
 * with or without an instance.
 *
 * `path` is a NUL-terminated path, and the library there is a plug-in
 * for this API: its code runs.
 */
MIMI_API MimiResult mimiLoadExtensionLibrary(const char* path);

/**
 * Sets one of a node's texts.
 *
 * `value` is null or a NUL-terminated string.
 */
MIMI_API MimiResult mimiSetTextProperty(MimiNode node,
                                        MimiTextProperty property,
                                        const char* value);

/**
 * Sets one of a node's flags.
 */
MIMI_API MimiResult mimiSetBoolProperty(MimiNode node,
                                        MimiBoolProperty property,
                                        MimiBool32 value);

/**
 * Sets one of a node's numbers.
 */
MIMI_API MimiResult mimiSetNumberProperty(MimiNode node,
                                          MimiNumberProperty property,
                                          double value);

/**
 * A slider's or number field's range, and its step (0: the platform's).
 * A value past the new range moves to its nearer end, as the platform
 * shows it, and `mimiGetNumberProperty` reads it there; a value set past
 * the range later does the same. No `NUMBER_CHANGED` comes for it, as for
 * any change the app makes: an app (or a binding) keeping the value
 * clamps its own copy too.
 */
MIMI_API MimiResult mimiSetNumberRange(MimiNode node, double min, double max,
                                       double step);

/**
 * Sets one of a node's choices: `value` is of the enum `property` names.
 */
MIMI_API MimiResult mimiSetEnumProperty(MimiNode node,
                                        MimiEnumProperty property,
                                        int32_t value);

/**
 * Sets one of a node's colours.
 */
MIMI_API MimiResult mimiSetColorProperty(MimiNode node,
                                         MimiColorProperty property,
                                         MimiColor value);

/**
 * Sets one of a node's lists of strings.
 *
 * `values` points to `valueCount` strings.
 */
MIMI_API MimiResult mimiSetStringsProperty(MimiNode node,
                                           MimiStringsProperty property,
                                           uint32_t valueCount,
                                           const char* const* values);

/**
 * Sets one of a node's indexes; -1 is none.
 */
MIMI_API MimiResult mimiSetIndexProperty(MimiNode node,
                                         MimiIndexProperty property,
                                         int32_t index);

/**
 * What a search field suggests for its text: titles, and as many details
 * (NULL, or a NULL or empty one, for none), shown under it as its platform
 * shows a field's suggestions. None: no list. Picking one sends
 * `MIMI_TYPE_EVENT_DATA_SUGGESTION_CHOSEN`.
 *
 * `titles` points to `count` strings, and `details` is null or does too.
 */
MIMI_API MimiResult mimiSetSuggestions(MimiNode node, uint32_t count,
                                       const char* const* titles,
                                       const char* const* details);

/**
 * The keys a container takes while it, or a control in it, has keyboard
 * focus and the focused control doesn't use them: each sends
 * `MIMI_TYPE_EVENT_DATA_KEY_PRESSED` with its index here. On a text field
 * or search field, the keys it takes before its own editing (the arrows,
 * Return, Escape). None: it takes none.
 *
 * `keys` points to `keyCount` shortcuts.
 */
MIMI_API MimiResult mimiSetKeys(MimiNode node, uint32_t keyCount,
                                const MimiShortcut* keys);

/**
 * Makes the node read out as `role` to assistive technology, in place of
 * what its widget is; `MIMI_A11Y_ROLE_DEFAULT` goes back to the widget's.
 */
MIMI_API MimiResult mimiSetA11yRole(MimiNode node, MimiA11yRole role);

/**
 * Names the node by another's text, as a label beside a field does: what
 * assistive technology reads as its name. `MIMI_NULL_HANDLE` takes it
 * away.
 */
MIMI_API MimiResult mimiSetA11yLabelledBy(MimiNode node, MimiNode label);

/**
 * Gives a control keyboard focus, as a click or Tab would: a form's field
 * left empty, say. Done at the end of the turn.
 */
MIMI_API MimiResult mimiFocusNode(MimiNode node);

/**
 * The control with keyboard focus in a window, or `MIMI_NULL_HANDLE`.
 *
 * `focused` is valid for a write.
 */
MIMI_API MimiResult mimiGetFocusedNode(MimiNode window, MimiNode* focused);

/**
 * The platform's metrics now, as the instance's widgets read them.
 *
 * `metrics` is valid for a write.
 */
MIMI_API MimiResult mimiGetPlatformMetrics(MimiInstance instance,
                                           MimiPlatformMetrics* metrics);

/**
 * How many graphemes (characters as people see them, what
 * `mimiSelectText` counts) the first `byteCount` bytes of `text` hold:
 * with the bytes up to a place in the text, its place in graphemes,
 * which C can't count alone (a flag, an emoji of several, an accent
 * combined). The bytes are UTF-8, and end between characters.
 *
 * `text` holds `byteCount` bytes; `count` is valid for a write.
 */
MIMI_API MimiResult mimiCountGraphemes(const char* text, uint32_t byteCount,
                                       uint32_t* count);

/**
 * Focuses a text field or text area and selects its text from `start` to
 * `end`, counted in characters as people see them (grapheme clusters);
 * past its end is cut to it, so `UINT32_MAX` selects to the end. Other
 * controls are only focused. What's typed then replaces the selection.
 * Done at the end of the turn, so a field just made takes it once it
 * shows.
 */
MIMI_API MimiResult mimiSelectText(MimiNode node, uint32_t start, uint32_t end);

/**
 * Moves a control ahead in the Tab order: controls with a tab index come
 * first, lowest first, then the rest in tree order. -1 takes it out again.
 */
MIMI_API MimiResult mimiSetTabIndex(MimiNode node, int32_t tabIndex);

/**
 * Scrolls every scroll view, list and table around the node just enough
 * to show it.
 */
MIMI_API MimiResult mimiScrollIntoView(MimiNode node);

/**
 * Scrolls a scroll view to this offset of its content, in points, clamped
 * to its content as laid out: past the end is the end.
 */
MIMI_API MimiResult mimiScrollTo(MimiNode scrollView, MimiOffset2Df offset);

/**
 * A scroll view's, list's or table's scroll offset, in points.
 *
 * `offset` is valid for a write.
 */
MIMI_API MimiResult mimiGetScrollOffset(MimiNode node, MimiOffset2Df* offset);

/**
 * The part of a node that shows, in its window's coordinates: its frame
 * clipped by every scroll view around it and by the window. An empty
 * rectangle if none of it shows, as on a tab view's page not chosen.
 *
 * `rect` is valid for a write.
 */
MIMI_API MimiResult mimiGetVisibleRect(MimiNode node, MimiRect2Df* rect);

/**
 * Where a text area's first line starts on this platform, in points from
 * its edges: what a hint laid over it lines up with, where the platform's
 * text area shows no placeholder.
 *
 * `insets` is valid for a write.
 */
MIMI_API MimiResult mimiGetTextAreaInsets(MimiInstance instance,
                                          MimiInsets* insets);

/**
 * Shows an alert; `MIMI_TYPE_EVENT_DATA_ALERT_ANSWERED` says which button
 * the user chose.
 *
 * `alertInfo` points to a valid `MimiAlertInfo`; `request` is null or
 * valid for a write.
 */
MIMI_API MimiResult mimiShowAlert(MimiInstance instance,
                                  const MimiAlertInfo* alertInfo,
                                  MimiRequest* request);

/**
 * Cancels a request that's still waiting: its answer comes after this
 * call, as `MIMI_REQUEST_OUTCOME_CANCELLED`, and whatever the platform
 * answers later goes nowhere. Cancelling it again before that answer does
 * nothing; after it, the handle is gone (`MIMI_ERROR_HANDLE_INVALID`).
 *
 * An alert or a dialog it shows is taken down; the clipboard and the
 * others are no longer waited for.
 */
MIMI_API MimiResult mimiCancelRequest(MimiRequest request);

/**
 * Asks for files or folders to open;
 * `MIMI_TYPE_EVENT_DATA_FILE_DIALOG_ANSWERED` has them.
 *
 * `dialogInfo` points to a valid `MimiOpenFileDialogInfo`; `request` is null or
 * valid for a write.
 */
MIMI_API MimiResult mimiShowOpenFileDialog(
    MimiInstance instance, const MimiOpenFileDialogInfo* dialogInfo,
    MimiRequest* request);

/**
 * Asks where to save a file; `MIMI_TYPE_EVENT_DATA_FILE_DIALOG_ANSWERED` has
 * the path.
 *
 * `dialogInfo` points to a valid `MimiSaveFileDialogInfo`; `request` is null or
 * valid for a write.
 */
MIMI_API MimiResult mimiShowSaveFileDialog(
    MimiInstance instance, const MimiSaveFileDialogInfo* dialogInfo,
    MimiRequest* request);

/**
 * Puts text on the clipboard; `MIMI_TYPE_EVENT_DATA_REQUEST_FINISHED`
 * says whether it's there (`MIMI_REQUEST_TYPE_CLIPBOARD`), with why not
 * in its message, for the app to tell the user as it tells of any copy
 * that failed.
 *
 * `text` is a NUL-terminated string; `request` is null or valid for a
 * write.
 */
MIMI_API MimiResult mimiSetClipboardText(MimiInstance instance,
                                         const char* text, void* userData,
                                         MimiRequest* request);

/**
 * Asks for the clipboard's text; `MIMI_TYPE_EVENT_DATA_CLIPBOARD_TEXT_RECEIVED`
 * has it.
 *
 * `request` is null or valid for a write.
 */
MIMI_API MimiResult mimiRequestClipboardText(MimiInstance instance,
                                             void* userData,
                                             MimiRequest* request);

/**
 * Opens a file, folder or link as the platform does;
 * `MIMI_TYPE_EVENT_DATA_REQUEST_FINISHED` says how it went.
 *
 * `launchInfo` points to a valid `MimiLaunchInfo`; `request` is null or valid
 * for a write.
 */
MIMI_API MimiResult mimiLaunch(MimiInstance instance,
                               const MimiLaunchInfo* launchInfo,
                               MimiRequest* request);

/**
 * Moves files and folders to the trash; `MIMI_TYPE_EVENT_DATA_REQUEST_FINISHED`
 * says how it went.
 *
 * `trashInfo` points to a valid `MimiTrashInfo`; `request` is null or valid
 * for a write.
 */
MIMI_API MimiResult mimiMoveToTrash(MimiInstance instance,
                                    const MimiTrashInfo* trashInfo,
                                    MimiRequest* request);

/**
 * Shows a notification, as the platform shows an app's;
 * `MIMI_TYPE_EVENT_DATA_REQUEST_FINISHED` says whether it could.
 *
 * `notificationInfo` points to a valid `MimiNotificationInfo`; `request` is
 * null or valid for a write.
 */
MIMI_API MimiResult mimiShowNotification(
    MimiInstance instance, const MimiNotificationInfo* notificationInfo,
    MimiRequest* request);

/**
 * Takes away the notification shown with this id, if it's still there.
 *
 * `id` is a NUL-terminated string.
 */
MIMI_API MimiResult mimiWithdrawNotification(MimiInstance instance,
                                             const char* id);

/**
 * Captures a window's content as the platform draws it, offscreen, and
 * writes it to `path` (in the platform's own encoding: on Unix its bytes,
 * on Windows WTF-8) as a PNG in pixels (the window's scale), for tests
 * and tools; `MIMI_TYPE_EVENT_DATA_REQUEST_FINISHED` says how it went.
 * It has the toolkit's widgets, not what a GPU surface's renderer draws:
 * on Wayland a surface is a subsurface the toolkit doesn't draw, and
 * elsewhere it's the platform's to include.
 *
 * `path` is a NUL-terminated string; `request` is null or valid for a
 * write.
 */
MIMI_API MimiResult mimiCaptureWindow(MimiNode window, const char* path,
                                      void* userData, MimiRequest* request);

/**
 * Tells the user the app can't go on, the platform's own way (a dialog
 * where there's a screen), for errors before or outside the instance: it
 * needs none. Call it on the main thread, or the instance's, if there's
 * one: elsewhere AppKit can't show it and GTK and Qt would make that
 * thread theirs, so it fails with `MIMI_ERROR_WRONG_THREAD`, the title
 * and message written to stderr instead.
 *
 * `title` and `message` are NUL-terminated strings.
 */
MIMI_API MimiResult mimiShowFatalError(const char* title, const char* message);

/**
 * Makes a request for an extension's call, as the core's alerts and
 * dialogs are (the app may cancel it, and exactly one answer comes): the
 * extension gives `*request` to the app, and answers it with
 * `mimiAnswerRequest` when it has what was asked for. If it's cancelled
 * first, by the app (`mimiCancelRequest`), the end of
 * `createInfo->node` or of the instance, the library calls
 * `pfnCancelled`, then sends the answer itself: `answerSize` bytes,
 * zero but for its header, whose outcome is
 * `MIMI_REQUEST_OUTCOME_CANCELLED`. An answer the extension sends after
 * that goes nowhere.
 *
 * `createInfo` points to a valid `MimiRequestCreateInfo`; `request` is
 * valid for a write.
 */
MIMI_API MimiResult mimiCreateRequest(MimiInstance instance,
                                      const MimiRequestCreateInfo* createInfo,
                                      MimiRequest* request);

/**
 * Answers a request `mimiCreateRequest` made: sends `answer`, an event
 * of the extension's that starts as `MimiEventDataRequestHeader` does
 * (its `type` the request's `answerType`, its `request` this one, the
 * `userData` the request was made with, and how it ended), to the app's
 * callback, now. It's the app's until the callback returns. After it
 * the request's handle is gone. One already cancelled has had its
 * answer, or is about to: this one goes nowhere, and the call succeeds.
 *
 * `answer` points to an event that starts as
 * `MimiEventDataRequestHeader` does.
 */
MIMI_API MimiResult mimiAnswerRequest(MimiRequest request,
                                      const MimiEventDataBaseHeader* answer);

/**
 * Sends a request's answer to `pfnListener`, and not to the app's
 * callback: for a request that isn't the app's (a dialog or the
 * clipboard an extension asks for), whose `userData` the app wouldn't
 * know. Called once, with the answer the request's call names, as the
 * app's callback would be; `userData` is the listener's, and the answer
 * has the request's. Set it as the request is made: an answer never
 * comes inside the call that makes it.
 */
MIMI_API MimiResult mimiSetRequestListener(MimiRequest request,
                                           PFN_mimiNodeListener pfnListener,
                                           void* userData);

/**
 * Writes a result's name (`"MIMI_ERROR_HANDLE_INVALID"`) into `buffer`,
 * which holds `MIMI_MAX_RESULT_STRING_SIZE` bytes. A code this library
 * doesn't know is named `MIMI_UNKNOWN_SUCCESS_<n>` or
 * `MIMI_UNKNOWN_FAILURE_<n>`. Any thread may call it.
 *
 * `buffer` is null or holds `MIMI_MAX_RESULT_STRING_SIZE` bytes.
 */
MIMI_API MimiResult
mimiResultToString(MimiResult value, char buffer[MIMI_MAX_RESULT_STRING_SIZE]);

/**
 * Selects the rows with these keys in a list, table or tree; none: no row
 * is selected. Keys it doesn't have are kept until its rows next change,
 * and selected if they come with that change. Not reported back as
 * `ROW_SELECTION_CHANGED`, nor are selected rows the app's changes of
 * rows take out.
 *
 * `rows` points to `rowCount` keys.
 */
MIMI_API MimiResult mimiSetRowSelection(MimiNode node, uint32_t rowCount,
                                        const MimiRowKey* rows);

/**
 * The rows of a list, table or tree selected now, by the user or by
 * `mimiSetRowSelection`, by the two-call idiom: those the app selected
 * before their rows came aren't, until they come.
 *
 * `rowCountOutput` is valid for a write; `rows` holds `rowCapacityInput`
 * keys.
 */
MIMI_API MimiResult mimiGetRowSelection(MimiNode node,
                                        uint32_t rowCapacityInput,
                                        uint32_t* rowCountOutput,
                                        MimiRowKey* rows);

/**
 * Scrolls a list, table or tree just enough to show the row with this
 * key, shown yet or not; a key it doesn't have yet is scrolled to once it
 * has. A tree's row inside a closed one isn't shown: open its parents.
 */
MIMI_API MimiResult mimiScrollToRow(MimiNode node, MimiRowKey row);

/**
 * What dragging rows of a list, table or tree carries out of the app: the
 * file or folder `paths[i]` for the row `rows[i]`. A row dragged gives a
 * copy of its file to the file manager or another app, and a selected one
 * carries every selected row's, as the platform drags a selection. Rows
 * without a file don't drag out. Set again to change them; none: no row
 * drags out. Paths are in the platform's own encoding: on Unix their
 * bytes, on Windows WTF-8.
 *
 * `rows` and `paths` each point to `rowCount` items.
 */
MIMI_API MimiResult mimiSetRowFiles(MimiNode node, uint32_t rowCount,
                                    const MimiRowKey* rows,
                                    const char* const* paths);

/**
 * Sets a sidebar's items, in sections, in order; set them again when they
 * change. `MIMI_INDEX_PROPERTY_SELECTED` counts items across sections,
 * and stays as it was unless the new items don't reach it (then none is
 * chosen), so set it too if the chosen item moved.
 *
 * `sections` points to `sectionCount` sections, each to its items, and
 * each item to its menu.
 */
MIMI_API MimiResult mimiSetSidebarSections(MimiNode sidebar,
                                           uint32_t sectionCount,
                                           const MimiSidebarSection* sections);

/**
 * Acquires a GPU surface's native surface, once it's ready
 * (`SURFACE_READY`), for the app's render thread: it keeps the native
 * surface alive until `mimiReleaseSurface`, after the node or the
 * instance is gone too.
 * Any thread may call it.
 *
 * `surface` is valid for a write.
 */
MIMI_API MimiResult mimiAcquireSurface(MimiNode node, MimiSurface* surface);

/**
 * Releases a surface `mimiAcquireSurface` gave, once what the app made on
 * it is gone: the native surface goes with its last holder. Any thread
 * may call it. `MIMI_NULL_HANDLE` does nothing.
 */
MIMI_API MimiResult mimiReleaseSurface(MimiSurface surface);

/**
 * A surface's size now, kept current as the platform lays it out, for a
 * render thread to read before each frame. Any thread may call it.
 *
 * `size` is valid for a write.
 */
MIMI_API MimiResult mimiGetSurfaceSize(MimiSurface surface,
                                       MimiSurfaceSize* size);

/**
 * Which platform an acquired surface's native surface is, so the app
 * asks that platform's extension for its handles rather than trying
 * each, every refusal an error to the messenger. Any thread may call it.
 *
 * `platform` is valid for a write.
 */
MIMI_API MimiResult mimiGetSurfacePlatform(MimiSurface surface,
                                           MimiSurfacePlatform* platform);

/**
 * Writes a key code's W3C name (`"KeyW"`, `"ArrowLeft"`) into `buffer`,
 * which holds `MIMI_MAX_KEY_CODE_STRING_SIZE` bytes, as `KeyCode::name`
 * gives it in Rust: one this library doesn't know is `"Unidentified"`.
 * Any thread may call it.
 *
 * `buffer` is null or holds `MIMI_MAX_KEY_CODE_STRING_SIZE` bytes.
 */
MIMI_API MimiResult mimiKeyCodeToString(
    MimiKeyCode code, char buffer[MIMI_MAX_KEY_CODE_STRING_SIZE]);

/**
 * Shows an image of the app's as the cursor over a GPU surface, at its
 * scale; `hotspot` is the point that points, in points from its top left.
 * One of the platform's own is `MIMI_ENUM_PROPERTY_CURSOR`'s.
 *
 * `pixels` points to a valid `MimiImagePixels`.
 */
MIMI_API MimiResult mimiSetCursorImage(MimiNode node,
                                       const MimiImagePixels* pixels,
                                       MimiOffset2Df hotspot);

/**
 * Where a GPU surface that takes text has its caret, in points from its
 * top left, so the platform opens an input method's candidates by it;
 * NULL: nowhere.
 *
 * `rect` is null or points to a rectangle.
 */
MIMI_API MimiResult mimiSetTextCursor(MimiNode node, const MimiRect2Df* rect);

/**
 * Makes a table: the platform's own table control, with a header over its
 * columns, which has the app build a row's cells (with `pfnBuildCell`)
 * only as it shows the row. Its rows are `mimiSetRows`' keys; it selects
 * one row at a time unless `MIMI_ENUM_PROPERTY_SELECTION_MODE` says
 * otherwise. It starts unsorted.
 *
 * `createInfo` points to a valid `MimiTableCreateInfo`, its columns and
 * its chain; `table` is valid for a write.
 */
MIMI_API MimiResult mimiCreateTable(MimiInstance instance,
                                    const MimiTableCreateInfo* createInfo,
                                    MimiNode* table);

/**
 * Shows a table sorted by one of its sortable columns, which way, without
 * sorting anything: the rows are the app's to order (`mimiSetRows`). Not
 * reported back as `TABLE_SORT_CHANGED`.
 */
MIMI_API MimiResult mimiSetTableSort(MimiNode table, uint32_t column,
                                     MimiSortOrder order);

/**
 * How a table is sorted now: as `mimiSetTableSort` set it, or as the
 * user chose by its header (`TABLE_SORT_CHANGED`). `*sorted` is false
 * while it's unsorted, as it starts, and then `*column` and `*order` say
 * nothing.
 *
 * `sorted`, `column` and `order` are valid for writes.
 */
MIMI_API MimiResult mimiGetTableSort(MimiNode table, MimiBool32* sorted,
                                     uint32_t* column, MimiSortOrder* order);

/**
 * Changes a column's title: a new language, say.
 *
 * `title` is a NUL-terminated string.
 */
MIMI_API MimiResult mimiSetTableColumnTitle(MimiNode table, uint32_t column,
                                            const char* title);

/**
 * Makes a timer, running from now: it sends
 * `MIMI_TYPE_EVENT_DATA_TIMER_FIRED` when its time comes, and again each
 * interval if it repeats. It's the app's until `mimiDestroyTimer`: a
 * one-shot timer stops once it has fired.
 *
 * `createInfo` points to a valid `MimiTimerCreateInfo`; `timer` is valid
 * for a write.
 */
MIMI_API MimiResult mimiCreateTimer(MimiInstance instance,
                                    const MimiTimerCreateInfo* createInfo,
                                    MimiTimer* timer);

/**
 * The `userData` a timer was made with, so what a repeating timer's
 * events carry can be freed with only its handle at hand.
 *
 * `userData` is valid for a write.
 */
MIMI_API MimiResult mimiGetTimerUserData(MimiTimer timer, void** userData);

/**
 * Stops a timer and lets go of it. `MIMI_NULL_HANDLE` does nothing.
 */
MIMI_API MimiResult mimiDestroyTimer(MimiTimer timer);

/**
 * Sends `MIMI_TYPE_EVENT_DATA_POSTED` with `userData` on the instance's
 * thread, soon: the way back to it from other threads. Any thread may call
 * it, while the instance exists and its run hasn't ended; what's posted
 * before the run ends is delivered before `mimiRunInstance` returns.
 */
MIMI_API MimiResult mimiPostEvent(MimiInstance instance, void* userData);

/**
 * Calls `pfnCallback` with `userData` on the instance's thread, soon, in
 * turn with what `mimiPostEvent` posts: the way back to it from other
 * threads for what isn't the app's (an extension's own threads), whose
 * post the app's callback shouldn't get. Any thread may call it, while
 * the instance exists and its run hasn't ended; what's posted before the
 * run ends is called before `mimiRunInstance` returns.
 */
MIMI_API MimiResult mimiPostCallback(MimiInstance instance,
                                     PFN_mimiPostedCallback pfnCallback,
                                     void* userData);

/**
 * Sends a timer's `MIMI_TYPE_EVENT_DATA_TIMER_FIRED` to `pfnListener`
 * from now on, and no longer to the app's callback: for a timer that
 * isn't the app's (an extension's), whose `userData` the app wouldn't
 * know. `userData` is the listener's; the event has the timer's. It goes
 * with the timer.
 */
MIMI_API MimiResult mimiSetTimerListener(MimiTimer timer,
                                         PFN_mimiNodeListener pfnListener,
                                         void* userData);

/**
 * How far the instance's clock has run, in microseconds: the time its
 * timers run by, and a plug-in's own, so they fire together. Real time
 * in an app; in a test, the test's own clock.
 *
 * `microseconds` is valid for a write.
 */
MIMI_API MimiResult mimiGetInstanceTime(MimiInstance instance,
                                        uint64_t* microseconds);

/**
 * Makes a tree: the platform's own tree control, which draws disclosures,
 * indents the levels, and has the app build each row (with
 * `pfnBuildRow`) only as it shows it. Its rows are `mimiSetTreeRoots`' and
 * `mimiSetTreeChildren`'s; every row starts closed.
 *
 * `createInfo` points to a valid `MimiTreeCreateInfo` and its chain;
 * `tree` is valid for a write.
 */
MIMI_API MimiResult mimiCreateTree(MimiInstance instance,
                                   const MimiTreeCreateInfo* createInfo,
                                   MimiNode* tree);

/**
 * Sets a tree's top rows, in order. A key that was under another row
 * moves to the top; rows no longer in the tree go, with what was under
 * them.
 *
 * `items` points to `itemCount` items.
 */
MIMI_API MimiResult mimiSetTreeRoots(MimiNode tree, uint32_t itemCount,
                                     const MimiTreeItem* items);

/**
 * Sets the children of one of a tree's rows that opens, in order: when
 * the user first opens it (`TREE_ROW_EXPANDED_CHANGED`), or before. A key
 * that was under another row moves here; rows no longer in the tree go,
 * with what was under them.
 *
 * `items` points to `itemCount` items.
 */
MIMI_API MimiResult mimiSetTreeChildren(MimiNode tree, MimiRowKey parent,
                                        uint32_t itemCount,
                                        const MimiTreeItem* items);

/**
 * Says a row's children are being read (a folder on a network share):
 * once it has for half a second, the platform's spinner shows where the
 * row's disclosure is, so a folder read quicker opens without one
 * flashing. Set it back when `mimiSetTreeChildren` has them.
 */
MIMI_API MimiResult mimiSetTreeRowLoading(MimiNode tree, MimiRowKey row,
                                          MimiBool32 loading);

/**
 * The rows open now, by the user or by `mimiSetTreeExpanded`, by the
 * two-call idiom: a row in a closed one keeps its place among them, as
 * `mimiSetTreeExpanded` keeps it.
 *
 * `rowCountOutput` is valid for a write; `rows` holds `rowCapacityInput`
 * keys.
 */
MIMI_API MimiResult mimiGetTreeExpanded(MimiNode tree,
                                        uint32_t rowCapacityInput,
                                        uint32_t* rowCountOutput,
                                        MimiRowKey* rows);

/**
 * Opens these rows, closing the others. A key stays while its row is in a
 * closed one, so opening that shows it open again. Not reported back as
 * `TREE_ROW_EXPANDED_CHANGED`.
 *
 * `rows` points to `rowCount` keys.
 */
MIMI_API MimiResult mimiSetTreeExpanded(MimiNode tree, uint32_t rowCount,
                                        const MimiRowKey* rows);

/**
 * Makes a window, empty: append its content to it. It shows at the end of
 * the turn, and the run ends when the last window is destroyed.
 *
 * `createInfo` points to a valid `MimiWindowCreateInfo`; `window` is valid
 * for a write.
 */
MIMI_API MimiResult mimiCreateWindow(MimiInstance instance,
                                     const MimiWindowCreateInfo* createInfo,
                                     MimiNode* window);

/**
 * Resizes a window's content, in points. One that follows its content's
 * height takes only the width.
 */
MIMI_API MimiResult mimiSetWindowSize(MimiNode window, MimiExtent2Df size);

/**
 * A window's content size, in points.
 *
 * `size` is valid for a write.
 */
MIMI_API MimiResult mimiGetWindowSize(MimiNode window, MimiExtent2Df* size);

/**
 * The least size the user can resize a window's content to, in points.
 */
MIMI_API MimiResult mimiSetWindowMinSize(MimiNode window,
                                         MimiExtent2Df minSize);

/**
 * Puts a window where a frame from `mimiGetWindowFrame` (or
 * `MIMI_TYPE_EVENT_DATA_WINDOW_FRAME_CHANGED`) says, as an app restores
 * its windows: the position is the platform's own, to hand back, not to
 * compute with. Without `hasPosition`, only the size.
 */
MIMI_API MimiResult mimiSetWindowFrame(MimiNode window, MimiRect2Df frame,
                                       MimiBool32 hasPosition);

/**
 * A window's restored frame: its content size, and where the platform
 * says it is (`*hasPosition` false where it can't tell: Wayland, GTK).
 *
 * `frame` and `hasPosition` are valid for writes.
 */
MIMI_API MimiResult mimiGetWindowFrame(MimiNode window, MimiRect2Df* frame,
                                       MimiBool32* hasPosition);

/**
 * Brings a window forward and makes it the active one.
 */
MIMI_API MimiResult mimiPresentWindow(MimiNode window);

/**
 * Centres a window on its screen.
 */
MIMI_API MimiResult mimiCenterWindow(MimiNode window);

/**
 * The size of the work area (the screen less the platform's bars and docks)
 * of the screen `window` is on, or the main one for `MIMI_NULL_HANDLE`.
 *
 * `workArea` is valid for a write.
 */
MIMI_API MimiResult mimiGetWorkArea(MimiInstance instance, MimiNode window,
                                    MimiExtent2Df* workArea);

/**
 * Makes a window modal, before it shows: blocking `owner` (a sheet on
 * macOS) or, with `MIMI_MODALITY_APPLICATION` or no owner, the whole app.
 */
MIMI_API MimiResult mimiSetWindowModal(MimiNode window, MimiNode owner,
                                       MimiModality modality);

#if defined(__cplusplus)
#define MIMI_INLINE inline
#else
#define MIMI_INLINE static inline
#endif

/** A length in points. */
MIMI_INLINE MimiLength mimiLengthPoints(float points) {
  MimiLength length;
  length.unit = MIMI_LENGTH_UNIT_POINTS;
  length.value = points;
  return length;
}

/** One of the platform's spacings. */
MIMI_INLINE MimiLength mimiLengthSpacing(MimiSpacing spacing) {
  MimiLength length;
  length.unit = MIMI_LENGTH_UNIT_SPACING;
  length.value = (float)spacing;
  return length;
}

/** A percentage of the container's length. */
MIMI_INLINE MimiLength mimiLengthPercent(float percent) {
  MimiLength length;
  length.unit = MIMI_LENGTH_UNIT_PERCENT;
  length.value = percent;
  return length;
}

/** A fraction of a grid's free space. */
MIMI_INLINE MimiLength mimiLengthFr(float fraction) {
  MimiLength length;
  length.unit = MIMI_LENGTH_UNIT_FR;
  length.value = fraction;
  return length;
}

/** A length in the node's font size. */
MIMI_INLINE MimiLength mimiLengthEm(float em) {
  MimiLength length;
  length.unit = MIMI_LENGTH_UNIT_EM;
  length.value = em;
  return length;
}

/** A length in the platform's body font size. */
MIMI_INLINE MimiLength mimiLengthRem(float rem) {
  MimiLength length;
  length.unit = MIMI_LENGTH_UNIT_REM;
  length.value = rem;
  return length;
}

/** The node's natural size. */
MIMI_INLINE MimiLength mimiLengthMaxContent(void) {
  MimiLength length;
  length.unit = MIMI_LENGTH_UNIT_MAX_CONTENT;
  length.value = 0;
  return length;
}

/** Its content's least size: grid tracks only. */
MIMI_INLINE MimiLength mimiLengthMinContent(void) {
  MimiLength length;
  length.unit = MIMI_LENGTH_UNIT_MIN_CONTENT;
  length.value = 0;
  return length;
}

/** A percentage of the window's content's width. */
MIMI_INLINE MimiLength mimiLengthVw(float percent) {
  MimiLength length;
  length.unit = MIMI_LENGTH_UNIT_VW;
  length.value = percent;
  return length;
}

/** A percentage of the window's content's height. */
MIMI_INLINE MimiLength mimiLengthVh(float percent) {
  MimiLength length;
  length.unit = MIMI_LENGTH_UNIT_VH;
  length.value = percent;
  return length;
}

/** A percentage of the window's content's smaller side. */
MIMI_INLINE MimiLength mimiLengthVmin(float percent) {
  MimiLength length;
  length.unit = MIMI_LENGTH_UNIT_VMIN;
  length.value = percent;
  return length;
}

/** A percentage of the window's content's larger side. */
MIMI_INLINE MimiLength mimiLengthVmax(float percent) {
  MimiLength length;
  length.unit = MIMI_LENGTH_UNIT_VMAX;
  length.value = percent;
  return length;
}

/** The same length on every side. */
MIMI_INLINE MimiEdges mimiEdgesAll(MimiLength length) {
  MimiEdges edges;
  edges.top = length;
  edges.end = length;
  edges.bottom = length;
  edges.start = length;
  return edges;
}

/** A fixed colour. */
MIMI_INLINE MimiColor mimiColorRgba(uint8_t r, uint8_t g, uint8_t b,
                                    uint8_t a) {
  MimiColor color;
  color.semantic = MIMI_SEMANTIC_COLOR_NONE;
  color.r = r;
  color.g = g;
  color.b = b;
  color.a = a;
  return color;
}

/** One of the platform's own colours. */
MIMI_INLINE MimiColor mimiColorSemantic(MimiSemanticColor semantic) {
  MimiColor color;
  color.semantic = semantic;
  color.r = 0;
  color.g = 0;
  color.b = 0;
  color.a = 0;
  return color;
}

#if defined(__cplusplus)
} /* extern "C" */
#endif

#endif /* MITSUAMI_H */
