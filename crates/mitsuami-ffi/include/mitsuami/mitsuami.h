/* mitsuami's C ABI. Generated from mitsuami-ffi's source by its tests/header.rs: don't edit. */

#ifndef MITSUAMI_H
#define MITSUAMI_H
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#if defined(_WIN32) && !defined(MITSUAMI_STATIC)
#define MITSUAMI_API __declspec(dllimport)
#else
#define MITSUAMI_API
#endif

enum MitsuamiKey
#if defined(__cplusplus) || __STDC_VERSION__ >= 202311L
  : uint32_t
#endif // defined(__cplusplus) || __STDC_VERSION__ >= 202311L
 {
  MITSUAMI_KEY_CHAR = 0,
  MITSUAMI_KEY_ENTER = 1,
  MITSUAMI_KEY_ESCAPE = 2,
  MITSUAMI_KEY_TAB = 3,
  /**
   * The key that deletes backwards: Delete (⌫) on Apple keyboards.
   */
  MITSUAMI_KEY_BACKSPACE = 4,
  /**
   * The key that deletes forwards.
   */
  MITSUAMI_KEY_DELETE = 5,
  MITSUAMI_KEY_UP = 6,
  MITSUAMI_KEY_DOWN = 7,
  MITSUAMI_KEY_LEFT = 8,
  MITSUAMI_KEY_RIGHT = 9,
  MITSUAMI_KEY_HOME = 10,
  MITSUAMI_KEY_END = 11,
  MITSUAMI_KEY_PAGE_UP = 12,
  MITSUAMI_KEY_PAGE_DOWN = 13,
  MITSUAMI_KEY_F = 14,
};
#ifndef __cplusplus
#if __STDC_VERSION__ >= 202311L
typedef enum MitsuamiKey MitsuamiKey;
#else
typedef uint32_t MitsuamiKey;
#endif // __STDC_VERSION__ >= 202311L
#endif // __cplusplus

/**
 * The accessibility actions a drawn widget takes, or-ed: each comes as an
 * `A11yAction` event with its bit.
 */
enum MitsuamiDrawnAction
#if defined(__cplusplus) || __STDC_VERSION__ >= 202311L
  : uint32_t
#endif // defined(__cplusplus) || __STDC_VERSION__ >= 202311L
 {
  MITSUAMI_DRAWN_ACTION_ACTIVATE = 1,
  /**
   * `text` has the value, as read out.
   */
  MITSUAMI_DRAWN_ACTION_SET_VALUE = 2,
  MITSUAMI_DRAWN_ACTION_INCREMENT = 4,
  MITSUAMI_DRAWN_ACTION_DECREMENT = 8,
};
#ifndef __cplusplus
#if __STDC_VERSION__ >= 202311L
typedef enum MitsuamiDrawnAction MitsuamiDrawnAction;
#else
typedef uint32_t MitsuamiDrawnAction;
#endif // __STDC_VERSION__ >= 202311L
#endif // __cplusplus

enum MitsuamiEventKind
#if defined(__cplusplus) || __STDC_VERSION__ >= 202311L
  : uint32_t
#endif // defined(__cplusplus) || __STDC_VERSION__ >= 202311L
 {
  MITSUAMI_EVENT_KIND_CLICK = 0,
  /**
   * The user changed the value; `value` has it.
   */
  MITSUAMI_EVENT_KIND_CHANGED = 1,
  /**
   * Return in a text field.
   */
  MITSUAMI_EVENT_KIND_SUBMIT = 2,
  MITSUAMI_EVENT_KIND_FOCUS_IN = 3,
  MITSUAMI_EVENT_KIND_FOCUS_OUT = 4,
  /**
   * The user asked to close a window, which then closes.
   */
  MITSUAMI_EVENT_KIND_CLOSE_REQUESTED = 5,
  /**
   * A search field searches, when its platform does: `value` has the
   * text.
   */
  MITSUAMI_EVENT_KIND_SEARCH = 6,
  /**
   * The user asked to close a document tab: `index` is which. It stays
   * until the app takes it away.
   */
  MITSUAMI_EVENT_KIND_TAB_CLOSE_REQUESTED = 7,
  /**
   * The user moved a document tab from `index` to `to`. It's shown there
   * already, and the titles and chosen index follow.
   */
  MITSUAMI_EVENT_KIND_TAB_MOVED = 8,
  /**
   * The user asked for a new document tab.
   */
  MITSUAMI_EVENT_KIND_NEW_TAB_REQUESTED = 9,
  /**
   * The user chose a context menu's item: `index` is its id.
   */
  MITSUAMI_EVENT_KIND_CONTEXT_MENU_ITEM = 10,
  /**
   * Files a node takes are over it (`flag`), or have left.
   */
  MITSUAMI_EVENT_KIND_DROP_HOVER = 11,
  /**
   * Files were dropped on a node that takes them: `text` has their
   * paths, each ended by a NUL.
   */
  MITSUAMI_EVENT_KIND_FILES_DROPPED = 12,
  /**
   * The primary button went down (`flag`) or up on a drawn widget, at
   * `x`, `y` in its coordinates.
   */
  MITSUAMI_EVENT_KIND_POINTER = 13,
  /**
   * Assistive technology (or a test) acted on a drawn widget: `index`
   * is the `MitsuamiDrawnAction` bit, `text` a value it set.
   */
  MITSUAMI_EVENT_KIND_A11Y_ACTION = 14,
  /**
   * The user chose a menu button's item: `index` is its id.
   */
  MITSUAMI_EVENT_KIND_MENU_ITEM = 15,
  /**
   * The user dismissed a popover (a click outside, Escape): `flag` is
   * false.
   */
  MITSUAMI_EVENT_KIND_POPOVER_SHOWN_CHANGED = 16,
  /**
   * The user picked a search field's suggestion: `index` is which.
   */
  MITSUAMI_EVENT_KIND_SUGGESTION_CHOSEN = 17,
  /**
   * A key the node takes (`mitsuami_set_keys`) was pressed: `index` is
   * its place in the list the app gave.
   */
  MITSUAMI_EVENT_KIND_KEY = 18,
  /**
   * The pointer came over a container that reports it (`flag`), or
   * left.
   */
  MITSUAMI_EVENT_KIND_HOVER = 19,
  /**
   * The user showed or hid a sidebar (`flag`), the platform's way: its
   * toggle, its divider dragged away.
   */
  MITSUAMI_EVENT_KIND_SIDEBAR_SHOWN_CHANGED = 20,
  /**
   * The user activated a sidebar's item (a double-click, Return), after
   * choosing it: `index` is which, counting across sections.
   */
  MITSUAMI_EVENT_KIND_SIDEBAR_ITEM_ACTIVATED = 21,
  /**
   * A scroll view's offset changed, by the user or `mitsuami_scroll_to`:
   * `x` and `y` are where its content is scrolled to.
   */
  MITSUAMI_EVENT_KIND_SCROLLED = 22,
  /**
   * A container that reports it (`DoubleClick`) was double-clicked.
   */
  MITSUAMI_EVENT_KIND_DOUBLE_CLICK = 23,
  /**
   * A window's content was resized, by the user or the platform: `x` and
   * `y` are its new width and height, in points.
   */
  MITSUAMI_EVENT_KIND_WINDOW_RESIZED = 24,
  /**
   * A window became the active one, taking keys (`flag`), or stopped
   * being it.
   */
  MITSUAMI_EVENT_KIND_WINDOW_ACTIVE_CHANGED = 25,
  /**
   * The user put a window in full screen (`flag`) or took it out, or the
   * platform did; not reported for the app's own `FullScreen`.
   */
  MITSUAMI_EVENT_KIND_FULL_SCREEN_CHANGED = 26,
  /**
   * The user maximized a window (`flag`) or restored it, or the platform
   * did; not reported for the app's own `Maximized`.
   */
  MITSUAMI_EVENT_KIND_MAXIMIZED_CHANGED = 27,
  /**
   * A GPU surface's native surface exists: `index` is its handle, for
   * `mitsuami_surface_handles` and `mitsuami_surface_size` from any
   * thread, until `mitsuami_surface_release`. Reported once, before any
   * `SurfaceResized`.
   */
  MITSUAMI_EVENT_KIND_SURFACE_READY = 28,
  /**
   * A GPU surface's size in pixels changed (`x` by `y`), or its scale
   * (`number`, pixels to a point).
   */
  MITSUAMI_EVENT_KIND_SURFACE_RESIZED = 29,
  /**
   * Keys or the pointer on a GPU surface that takes input:
   * `surface_input` has them.
   */
  MITSUAMI_EVENT_KIND_SURFACE_INPUT = 30,
  /**
   * The platform ended a GPU surface's pointer lock, or couldn't make
   * it.
   */
  MITSUAMI_EVENT_KIND_POINTER_LOCK_ENDED = 31,
  /**
   * The platform ended a GPU surface's keyboard grab, or couldn't make
   * it.
   */
  MITSUAMI_EVENT_KIND_KEYBOARD_GRAB_ENDED = 32,
  /**
   * A window's restored frame changed, as it showed or as the user moved
   * or resized it: `mitsuami_window_frame` has it.
   */
  MITSUAMI_EVENT_KIND_FRAME_CHANGED = 33,
};
#ifndef __cplusplus
#if __STDC_VERSION__ >= 202311L
typedef enum MitsuamiEventKind MitsuamiEventKind;
#else
typedef uint32_t MitsuamiEventKind;
#endif // __STDC_VERSION__ >= 202311L
#endif // __cplusplus

enum MitsuamiValueKind
#if defined(__cplusplus) || __STDC_VERSION__ >= 202311L
  : uint32_t
#endif // defined(__cplusplus) || __STDC_VERSION__ >= 202311L
 {
  MITSUAMI_VALUE_KIND_NONE = 0,
  MITSUAMI_VALUE_KIND_TEXT = 1,
  MITSUAMI_VALUE_KIND_BOOL = 2,
  MITSUAMI_VALUE_KIND_NUMBER = 3,
  MITSUAMI_VALUE_KIND_INDEX = 4,
  /**
   * A colour well's colour, as `0xRRGGBB` in `index`.
   */
  MITSUAMI_VALUE_KIND_COLOR = 5,
};
#ifndef __cplusplus
#if __STDC_VERSION__ >= 202311L
typedef enum MitsuamiValueKind MitsuamiValueKind;
#else
typedef uint32_t MitsuamiValueKind;
#endif // __STDC_VERSION__ >= 202311L
#endif // __cplusplus

/**
 * The widgets the C ABI makes so far.
 */
enum MitsuamiKind
#if defined(__cplusplus) || __STDC_VERSION__ >= 202311L
  : uint32_t
#endif // defined(__cplusplus) || __STDC_VERSION__ >= 202311L
 {
  MITSUAMI_KIND_CONTAINER = 0,
  MITSUAMI_KIND_TEXT = 1,
  MITSUAMI_KIND_BUTTON = 2,
  MITSUAMI_KIND_TOGGLE_BUTTON = 3,
  MITSUAMI_KIND_CHECKBOX = 4,
  MITSUAMI_KIND_SWITCH = 5,
  MITSUAMI_KIND_TEXT_INPUT = 6,
  MITSUAMI_KIND_PASSWORD_INPUT = 7,
  MITSUAMI_KIND_SEARCH_INPUT = 8,
  MITSUAMI_KIND_TEXT_AREA = 9,
  MITSUAMI_KIND_SEPARATOR = 10,
  MITSUAMI_KIND_SPINNER = 11,
  MITSUAMI_KIND_PROGRESS = 12,
  /**
   * Tabs for the documents an app has open, as data: the app shows the
   * chosen one itself.
   */
  MITSUAMI_KIND_DOCUMENT_TABS = 13,
  /**
   * The platform's drop-down: one of its options is always chosen.
   */
  MITSUAMI_KIND_SELECT = 14,
  /**
   * An icon: a name in the platform's own set, or the app's own.
   */
  MITSUAMI_KIND_ICON = 15,
  /**
   * Two panes, its two children, with a divider the user drags: the
   * first pane's length is its `Number`, reported as `Changed` when the
   * user moves it; a pane's least width (or height) stops it.
   */
  MITSUAMI_KIND_SPLIT = 16,
  /**
   * The platform's tab view: its children are its pages, titled by its
   * `TabTitles`, the shown one its `SelectedIndex`, reported as
   * `Changed` when the user picks another.
   */
  MITSUAMI_KIND_TABS = 17,
  /**
   * The platform's image view, showing pixels the app gives it
   * (`mitsuami_set_image`).
   */
  MITSUAMI_KIND_IMAGE = 18,
  /**
   * The platform's button that opens a menu of actions
   * (`mitsuami_set_menu`), with a `Button`'s caption, icon and style.
   */
  MITSUAMI_KIND_MENU_BUTTON = 19,
  /**
   * The platform's popover, shown by its parent (a container) while
   * its `PopoverShown`; the user dismisses it (`PopoverShownChanged`).
   */
  MITSUAMI_KIND_POPOVER = 20,
  /**
   * The platform's radio buttons, one per option: its `Options`, the
   * chosen one its `SelectedIndex` (none when negative), reported as
   * `Changed` when the user picks another.
   */
  MITSUAMI_KIND_RADIO_GROUP = 21,
  /**
   * The platform's button with a menu of other actions beside its own
   * (`mitsuami_set_menu`): a `Button`'s caption, icon, style and
   * `Click`.
   */
  MITSUAMI_KIND_SPLIT_BUTTON = 22,
  /**
   * The platform's slider: its `Number` in its range
   * (`mitsuami_set_range`), reported as `Changed` when the user moves it.
   */
  MITSUAMI_KIND_SLIDER = 23,
  /**
   * The platform's field for a whole number, with buttons that step it:
   * its `Number` in its range, reported as `Changed`.
   */
  MITSUAMI_KIND_NUMBER_INPUT = 24,
  /**
   * The platform's colour well: its colour (`mitsuami_set_color`'s
   * `ColorValue`, fixed and opaque), reported as `Changed` with a
   * `Color` value when the user picks another.
   */
  MITSUAMI_KIND_COLOR_WELL = 25,
  /**
   * A file's or folder's own icon, as the platform's file manager shows
   * it: its `File` (`mitsuami_set_text`), in a square of its
   * `IconSize`, 16 points unless set; by name (its `FileLookup`), the
   * icon of the name's type, or a plain folder's, with nothing read.
   */
  MITSUAMI_KIND_FILE_ICON = 26,
  /**
   * The window's sidebar, as macOS's System Settings and GNOME's
   * Settings have: append it to the window itself
   * (`mitsuami_append_child(window, sidebar)`), not to its content,
   * which is what's beside it. Its items are
   * `mitsuami_sidebar_set_sections`'s; the chosen one is its
   * `SelectedIndex`, counting across sections (none when negative),
   * reported as `Changed` when the user picks another. The platform
   * draws and sizes it, and collapses it in a narrow window.
   */
  MITSUAMI_KIND_SIDEBAR = 27,
  /**
   * The platform's box around related content, under a heading if its
   * `Title` isn't empty: a column of its children, as a container's.
   */
  MITSUAMI_KIND_GROUP = 28,
  /**
   * A host for one item of its window's toolbar, the bar across the top
   * that shows the window's title (the unified NSToolbar, GTK's header
   * bar, a CommandBar on WinUI, Kirigami's page toolbar): append what
   * it shows to it, and it to the window, after the content. What's in
   * it is laid out at its natural size; the platform places it, at the
   * bar's trailing end. Destroy it to take it away.
   */
  MITSUAMI_KIND_TOOLBAR_ITEM = 29,
  /**
   * A native surface the app presents to with its own GPU API (Vulkan,
   * Metal, Direct3D, OpenGL), from any thread: it reports
   * `SurfaceReady` once the native surface exists, then its size in
   * pixels as `SurfaceResized`. See `mitsuami_surface_handles`.
   */
  MITSUAMI_KIND_GPU_SURFACE = 30,
};
#ifndef __cplusplus
#if __STDC_VERSION__ >= 202311L
typedef enum MitsuamiKind MitsuamiKind;
#else
typedef uint32_t MitsuamiKind;
#endif // __STDC_VERSION__ >= 202311L
#endif // __cplusplus

/**
 * How a window's content size is given, for `mitsuami_create_window_sized`.
 */
enum MitsuamiWindowSize
#if defined(__cplusplus) || __STDC_VERSION__ >= 202311L
  : uint32_t
#endif // defined(__cplusplus) || __STDC_VERSION__ >= 202311L
 {
  /**
   * `width` × `height`.
   */
  MITSUAMI_WINDOW_SIZE_FIXED = 0,
  /**
   * `width`, and the content's height at its first layout, so the window
   * fits what each platform's controls add up to; an ordinary window
   * after that.
   */
  MITSUAMI_WINDOW_SIZE_FIT_HEIGHT = 1,
  /**
   * `width`, and the content's height as it changes: the user resizes
   * only its width (GTK: not at all).
   */
  MITSUAMI_WINDOW_SIZE_FOLLOW_HEIGHT = 2,
  /**
   * As `FollowHeight` until the user or `mitsuami_set_window_size`
   * changes its height.
   */
  MITSUAMI_WINDOW_SIZE_FOLLOW_HEIGHT_UNTIL_RESIZED = 3,
  /**
   * `width` and `height` as fractions (`0.0`–`1.0`) of the work area of
   * the screen it opens on.
   */
  MITSUAMI_WINDOW_SIZE_SCREEN = 4,
};
#ifndef __cplusplus
#if __STDC_VERSION__ >= 202311L
typedef enum MitsuamiWindowSize MitsuamiWindowSize;
#else
typedef uint32_t MitsuamiWindowSize;
#endif // __STDC_VERSION__ >= 202311L
#endif // __cplusplus

enum MitsuamiTextProp
#if defined(__cplusplus) || __STDC_VERSION__ >= 202311L
  : uint32_t
#endif // defined(__cplusplus) || __STDC_VERSION__ >= 202311L
 {
  /**
   * A `Text`'s text.
   */
  MITSUAMI_TEXT_PROP_TEXT = 0,
  /**
   * A button's caption, a checkbox's or a switch's label.
   */
  MITSUAMI_TEXT_PROP_LABEL = 1,
  /**
   * A window's title.
   */
  MITSUAMI_TEXT_PROP_TITLE = 2,
  /**
   * A text field's text.
   */
  MITSUAMI_TEXT_PROP_VALUE = 3,
  MITSUAMI_TEXT_PROP_PLACEHOLDER = 4,
  /**
   * The name assistive technology reads.
   */
  MITSUAMI_TEXT_PROP_A11Y_LABEL = 5,
  /**
   * What the platform shows by the pointer when it rests on a control.
   */
  MITSUAMI_TEXT_PROP_TOOLTIP = 6,
  /**
   * An icon's name in the platform's own set: an SF Symbol, a themed
   * icon, a Segoe Fluent Icons glyph.
   */
  MITSUAMI_TEXT_PROP_ICON = 7,
  /**
   * What tests find the node by (`by_test_id`).
   */
  MITSUAMI_TEXT_PROP_TEST_ID = 8,
  /**
   * What's wrong with a text field's text; empty: nothing.
   */
  MITSUAMI_TEXT_PROP_ERROR = 9,
  /**
   * The file or folder a file icon shows the icon of.
   */
  MITSUAMI_TEXT_PROP_FILE = 10,
  /**
   * More about the node, read after its name: what a field is for.
   */
  MITSUAMI_TEXT_PROP_A11Y_DESCRIPTION = 11,
  /**
   * Its value as read out ("3 of 5", "50%"), for a control composed of
   * others; empty: the widget's own.
   */
  MITSUAMI_TEXT_PROP_A11Y_VALUE = 12,
};
#ifndef __cplusplus
#if __STDC_VERSION__ >= 202311L
typedef enum MitsuamiTextProp MitsuamiTextProp;
#else
typedef uint32_t MitsuamiTextProp;
#endif // __STDC_VERSION__ >= 202311L
#endif // __cplusplus

enum MitsuamiBoolProp
#if defined(__cplusplus) || __STDC_VERSION__ >= 202311L
  : uint32_t
#endif // defined(__cplusplus) || __STDC_VERSION__ >= 202311L
 {
  MITSUAMI_BOOL_PROP_ENABLED = 0,
  MITSUAMI_BOOL_PROP_CHECKED = 1,
  /**
   * Document tabs' close buttons (and the platform's close keys).
   */
  MITSUAMI_BOOL_PROP_TABS_CLOSABLE = 2,
  /**
   * Document tabs the user can drag to another place.
   */
  MITSUAMI_BOOL_PROP_TABS_REORDERABLE = 3,
  /**
   * Document tabs' new-tab button.
   */
  MITSUAMI_BOOL_PROP_NEW_TAB_BUTTON = 4,
  /**
   * A button shows only its icon; its caption stays its name.
   */
  MITSUAMI_BOOL_PROP_ICON_ONLY = 5,
  /**
   * A container that's its window's header: on macOS a strip in the
   * title bar, under the title, spanning the window; elsewhere the
   * content's top, as it is.
   */
  MITSUAMI_BOOL_PROP_HEADER = 6,
  /**
   * A container reports `Click` when it, or a label or icon inside it,
   * is clicked (a control inside keeps its clicks): a header opening its
   * section. Pointers only.
   */
  MITSUAMI_BOOL_PROP_CLICKABLE = 7,
  /**
   * A container that's a pane down its window's side that navigates:
   * on WinUI under tabs in the title bar, on the chosen tab's layer.
   */
  MITSUAMI_BOOL_PROP_SIDEBAR_PANE = 8,
  /**
   * A text the user can select and copy. Set before it's in a window:
   * a platform may not change it afterwards (Qt's is another item).
   */
  MITSUAMI_BOOL_PROP_SELECTABLE = 9,
  /**
   * A popover is shown by its parent.
   */
  MITSUAMI_BOOL_PROP_POPOVER_SHOWN = 10,
  /**
   * A search field searches on Return (and when cleared), not as the
   * user types.
   */
  MITSUAMI_BOOL_PROP_SEARCH_ON_RETURN = 11,
  /**
   * A container the pointer passes through, with everything in it, to
   * what's under it.
   */
  MITSUAMI_BOOL_PROP_CLICK_THROUGH = 12,
  /**
   * A text field or text area shows its text, which can be selected,
   * but not edited.
   */
  MITSUAMI_BOOL_PROP_READ_ONLY = 13,
  /**
   * A text area's lines wrap to its width (they do unless set false).
   */
  MITSUAMI_BOOL_PROP_LINE_WRAP = 14,
  /**
   * A text area keeps its end in view as its text is set, while it's
   * there: a log.
   */
  MITSUAMI_BOOL_PROP_FOLLOWS_END = 15,
  /**
   * A container reports the pointer coming over it, or anything inside
   * it, and leaving (`Hover`): a row's buttons that show on hover.
   */
  MITSUAMI_BOOL_PROP_HOVER = 16,
  /**
   * A sidebar is shown beside the window's content, or hidden, as the
   * platform hides one. The user can change it too
   * (`SidebarShownChanged`). Where the platform's sidebar can't be
   * hidden in a wide window (GTK), it's the page shown in a narrow one.
   */
  MITSUAMI_BOOL_PROP_SIDEBAR_SHOWN = 17,
  /**
   * A checkbox shows the mixed state (some of what it stands for is on),
   * over `Checked`. A click leaves it wherever the platform lands, and
   * reports `Changed`; the app clears it then.
   */
  MITSUAMI_BOOL_PROP_MIXED = 18,
  /**
   * A number field goes from its maximum to its minimum when stepped
   * past it, and back.
   */
  MITSUAMI_BOOL_PROP_WRAP_AROUND = 19,
  /**
   * A text in italics.
   */
  MITSUAMI_BOOL_PROP_ITALIC = 20,
  /**
   * A spinner spins. Stopped, it shows nothing but keeps its place.
   */
  MITSUAMI_BOOL_PROP_RUNNING = 21,
  /**
   * A scroll view shows its scroll bars, as the platform shows them (it
   * does unless set false). Without them it still scrolls.
   */
  MITSUAMI_BOOL_PROP_SCROLL_BARS = 22,
  /**
   * A container reports `DoubleClick` when it, or a label inside it, is
   * double-clicked (a control inside keeps its clicks): a name renamed
   * in place. Pointers only.
   */
  MITSUAMI_BOOL_PROP_DOUBLE_CLICK = 23,
  /**
   * A file icon shows a preview of what's in the file (a picture, a
   * PDF), where the platform makes one, and its icon elsewhere.
   */
  MITSUAMI_BOOL_PROP_THUMBNAIL = 24,
  /**
   * A window fills its screen, the platform's own way (a Space of its
   * own on macOS). The user can change it too (`FullScreenChanged`).
   */
  MITSUAMI_BOOL_PROP_FULL_SCREEN = 25,
  /**
   * A window fills its screen's working area, as the platform's maximize
   * (on macOS, zoom) does. The user can change it too
   * (`MaximizedChanged`).
   */
  MITSUAMI_BOOL_PROP_MAXIMIZED = 26,
  /**
   * The user can resize a window (they can unless set false).
   */
  MITSUAMI_BOOL_PROP_RESIZABLE = 27,
  /**
   * A GPU surface takes keys and the pointer (`SurfaceInput`): it takes
   * focus from a click and from Tab.
   */
  MITSUAMI_BOOL_PROP_TAKES_INPUT = 28,
  /**
   * A GPU surface holds the pointer, hidden, its moves reported as
   * `Motion`, while its window is the active one (`PointerLockEnded`).
   */
  MITSUAMI_BOOL_PROP_POINTER_LOCK = 29,
  /**
   * A GPU surface takes every key while it has focus, the system's
   * shortcuts too where the platform lets it (`KeyboardGrabEnded`).
   */
  MITSUAMI_BOOL_PROP_KEYBOARD_GRAB = 30,
  /**
   * A GPU surface that takes input takes text too: its keys report what
   * they type, and input methods are on while it has focus.
   */
  MITSUAMI_BOOL_PROP_TEXT_INPUT = 31,
  /**
   * The platform's input methods are on while a GPU surface takes text
   * (they are unless set false).
   */
  MITSUAMI_BOOL_PROP_INPUT_METHOD = 32,
  /**
   * A GPU surface lets the window's backdrop show where what the app
   * presents isn't opaque.
   */
  MITSUAMI_BOOL_PROP_TRANSPARENT = 33,
  /**
   * Leaves the node, and what's in it, out of what assistive technology
   * reads: decoration, or the parts of a control composed of others.
   */
  MITSUAMI_BOOL_PROP_A11Y_HIDDEN = 34,
};
#ifndef __cplusplus
#if __STDC_VERSION__ >= 202311L
typedef enum MitsuamiBoolProp MitsuamiBoolProp;
#else
typedef uint32_t MitsuamiBoolProp;
#endif // __STDC_VERSION__ >= 202311L
#endif // __cplusplus

enum MitsuamiNumberProp
#if defined(__cplusplus) || __STDC_VERSION__ >= 202311L
  : uint32_t
#endif // defined(__cplusplus) || __STDC_VERSION__ >= 202311L
 {
  /**
   * A progress bar's, a slider's or a number field's value; a split's
   * first pane's length, in points.
   */
  MITSUAMI_NUMBER_PROP_NUMBER = 0,
  /**
   * A list's guess at its rows' height, for rows not built yet.
   */
  MITSUAMI_NUMBER_PROP_ESTIMATED_ROW_HEIGHT = 1,
  /**
   * An icon's size, in points.
   */
  MITSUAMI_NUMBER_PROP_ICON_SIZE = 2,
  /**
   * A text's most lines, the last cut off with the platform's ellipsis;
   * 0 shows them all.
   */
  MITSUAMI_NUMBER_PROP_MAX_LINES = 3,
  /**
   * How many lines tall a text area is at its natural size; it scrolls
   * past them.
   */
  MITSUAMI_NUMBER_PROP_LINES = 4,
  /**
   * How far along a progress bar is, from 0 to 1 (clamped); NaN or a
   * negative value: not known, an indeterminate bar the platform
   * animates.
   */
  MITSUAMI_NUMBER_PROP_PROGRESS = 5,
};
#ifndef __cplusplus
#if __STDC_VERSION__ >= 202311L
typedef enum MitsuamiNumberProp MitsuamiNumberProp;
#else
typedef uint32_t MitsuamiNumberProp;
#endif // __STDC_VERSION__ >= 202311L
#endif // __cplusplus

enum MitsuamiColorProp
#if defined(__cplusplus) || __STDC_VERSION__ >= 202311L
  : uint32_t
#endif // defined(__cplusplus) || __STDC_VERSION__ >= 202311L
 {
  /**
   * A text's or an icon's colour; an icon in full colour keeps its own.
   */
  MITSUAMI_COLOR_PROP_TEXT_COLOR = 0,
  /**
   * A colour well's colour: fixed, its alpha ignored.
   */
  MITSUAMI_COLOR_PROP_COLOR_VALUE = 1,
};
#ifndef __cplusplus
#if __STDC_VERSION__ >= 202311L
typedef enum MitsuamiColorProp MitsuamiColorProp;
#else
typedef uint32_t MitsuamiColorProp;
#endif // __STDC_VERSION__ >= 202311L
#endif // __cplusplus

enum MitsuamiStringsProp
#if defined(__cplusplus) || __STDC_VERSION__ >= 202311L
  : uint32_t
#endif // defined(__cplusplus) || __STDC_VERSION__ >= 202311L
 {
  /**
   * Tabs' or document tabs' titles, in order.
   */
  MITSUAMI_STRINGS_PROP_TAB_TITLES = 0,
  /**
   * A drop-down's options, in order.
   */
  MITSUAMI_STRINGS_PROP_OPTIONS = 1,
  /**
   * Tabs' icons, a name in the platform's own set per tab, in order (an
   * empty one: none), where the platform's tabs show one.
   */
  MITSUAMI_STRINGS_PROP_TAB_ICONS = 2,
};
#ifndef __cplusplus
#if __STDC_VERSION__ >= 202311L
typedef enum MitsuamiStringsProp MitsuamiStringsProp;
#else
typedef uint32_t MitsuamiStringsProp;
#endif // __STDC_VERSION__ >= 202311L
#endif // __cplusplus

enum MitsuamiIndexProp
#if defined(__cplusplus) || __STDC_VERSION__ >= 202311L
  : uint32_t
#endif // defined(__cplusplus) || __STDC_VERSION__ >= 202311L
 {
  /**
   * The chosen document tab, option, item or tab.
   */
  MITSUAMI_INDEX_PROP_SELECTED_INDEX = 0,
};
#ifndef __cplusplus
#if __STDC_VERSION__ >= 202311L
typedef enum MitsuamiIndexProp MitsuamiIndexProp;
#else
typedef uint32_t MitsuamiIndexProp;
#endif // __STDC_VERSION__ >= 202311L
#endif // __cplusplus

enum MitsuamiEnumProp
#if defined(__cplusplus) || __STDC_VERSION__ >= 202311L
  : uint32_t
#endif // defined(__cplusplus) || __STDC_VERSION__ >= 202311L
 {
  /**
   * `LargeTitle`, `Title`, `Headline`, `Body`, `Callout`, `Caption`,
   * `Monospace`: 0 to 6.
   */
  MITSUAMI_ENUM_PROP_TEXT_STYLE = 0,
  /**
   * `Normal`, `Default`, `Cancel`, `Destructive`: 0 to 3.
   */
  MITSUAMI_ENUM_PROP_BUTTON_ROLE = 1,
  /**
   * `Automatic`, `Bordered`, `Borderless`, `Prominent`: 0 to 3.
   */
  MITSUAMI_ENUM_PROP_BUTTON_STYLE = 2,
  /**
   * A list's: `None`, `Single`, `Multiple`, 0 to 2.
   */
  MITSUAMI_ENUM_PROP_SELECTION_MODE = 3,
  /**
   * A list's: `Automatic`, `Plain`, `Framed`, 0 to 2.
   */
  MITSUAMI_ENUM_PROP_LIST_STYLE = 4,
  /**
   * Document tabs': `Automatic`, `Strip`, `Window`, `TitleRow`, 0 to 3.
   */
  MITSUAMI_ENUM_PROP_DOCUMENT_TABS_STYLE = 5,
  /**
   * How a header meets what scrolls under it: `Automatic`, `Soft`,
   * `Hard`, 0 to 2 (macOS 26.1 and later).
   */
  MITSUAMI_ENUM_PROP_HEADER_EDGE = 6,
  /**
   * A split's: `Horizontal` (side by side), `Vertical`, 0 to 1.
   */
  MITSUAMI_ENUM_PROP_ORIENTATION = 7,
  /**
   * A text's, over its style's: `Regular`, `Medium`, `Semibold`,
   * `Bold`, 0 to 3.
   */
  MITSUAMI_ENUM_PROP_FONT_WEIGHT = 8,
  /**
   * Tabs', where the platform has more than one way to show them:
   * `Automatic`, `TabBar`, `Navigation`, 0 to 2.
   */
  MITSUAMI_ENUM_PROP_TABS_STYLE = 9,
  /**
   * Where a file icon gets its icon: `Disk`, `FileName`, `Folder`, 0
   * to 2. By name, nothing is read.
   */
  MITSUAMI_ENUM_PROP_FILE_LOOKUP = 10,
  /**
   * Where a text cut off at its line limit (`MaxLines`) puts its
   * ellipsis: `Start`, `Middle`, `End`, 0 to 2.
   */
  MITSUAMI_ENUM_PROP_TRUNCATION = 11,
  /**
   * Where a text's lines go across its frame: `Start`, `Center`, `End`,
   * 0 to 2, the start and end following its direction.
   */
  MITSUAMI_ENUM_PROP_TEXT_ALIGN = 12,
  /**
   * Which way a node and what's in it run: `Inherit` (its parent's, or
   * the app's language's), `LeftToRight`, `RightToLeft`, 0 to 2.
   */
  MITSUAMI_ENUM_PROP_DIRECTION = 13,
  /**
   * What a text field is for, which the platform uses to pick an
   * on-screen keyboard and to offer autofill: `Text`, `Email`, `Url`,
   * `Phone`, 0 to 3.
   */
  MITSUAMI_ENUM_PROP_INPUT_PURPOSE = 14,
  /**
   * How an image fills a frame of another shape: `Contain` (as large as
   * fits, keeping its proportions), `Stretch` (the whole frame), 0 to 1.
   */
  MITSUAMI_ENUM_PROP_IMAGE_FIT = 15,
  /**
   * The pointer's cursor over a GPU surface: `Default`, `Hidden`, then
   * the platform's own `Text`, `Wait`, `Progress`, `Pointer`,
   * `Crosshair`, `NotAllowed`, `Help`, `Move`, `ResizeNorthSouth`,
   * `ResizeEastWest`, `ResizeNorthWestSouthEast`,
   * `ResizeNorthEastSouthWest`: 0 to 13. An image of the app's is
   * `mitsuami_set_cursor_image`.
   */
  MITSUAMI_ENUM_PROP_CURSOR = 16,
  /**
   * Where a window opens: `System` (where the platform puts it),
   * `Centred` on its screen's work area, 0 to 1. Where the platform
   * places windows itself (Wayland), it still does.
   */
  MITSUAMI_ENUM_PROP_PLACEMENT = 17,
};
#ifndef __cplusplus
#if __STDC_VERSION__ >= 202311L
typedef enum MitsuamiEnumProp MitsuamiEnumProp;
#else
typedef uint32_t MitsuamiEnumProp;
#endif // __STDC_VERSION__ >= 202311L
#endif // __cplusplus

/**
 * What a node is to assistive technology, for `mitsuami_set_a11y_role`:
 * a container composed of other controls can read out as one control.
 */
enum MitsuamiRole
#if defined(__cplusplus) || __STDC_VERSION__ >= 202311L
  : uint32_t
#endif // defined(__cplusplus) || __STDC_VERSION__ >= 202311L
 {
  MITSUAMI_ROLE_NONE = 0,
  MITSUAMI_ROLE_WINDOW = 1,
  MITSUAMI_ROLE_GROUP = 2,
  MITSUAMI_ROLE_STATIC_TEXT = 3,
  MITSUAMI_ROLE_HEADING = 4,
  MITSUAMI_ROLE_BUTTON = 5,
  MITSUAMI_ROLE_TOGGLE_BUTTON = 6,
  MITSUAMI_ROLE_MENU_BUTTON = 7,
  MITSUAMI_ROLE_TEXT_FIELD = 8,
  MITSUAMI_ROLE_SEARCH_FIELD = 9,
  MITSUAMI_ROLE_TEXT_AREA = 10,
  MITSUAMI_ROLE_CHECKBOX = 11,
  MITSUAMI_ROLE_SWITCH = 12,
  MITSUAMI_ROLE_RADIO_GROUP = 13,
  MITSUAMI_ROLE_RADIO_BUTTON = 14,
  MITSUAMI_ROLE_COMBO_BOX = 15,
  MITSUAMI_ROLE_PROGRESS_BAR = 16,
  MITSUAMI_ROLE_IMAGE = 17,
  MITSUAMI_ROLE_SEPARATOR = 18,
  MITSUAMI_ROLE_SLIDER = 19,
  MITSUAMI_ROLE_SPIN_BUTTON = 20,
  MITSUAMI_ROLE_COLOR_WELL = 21,
  MITSUAMI_ROLE_LIST = 22,
  MITSUAMI_ROLE_LIST_ITEM = 23,
  MITSUAMI_ROLE_TABLE = 24,
  MITSUAMI_ROLE_COLUMN_HEADER = 25,
  MITSUAMI_ROLE_ROW = 26,
  MITSUAMI_ROLE_CELL = 27,
  MITSUAMI_ROLE_TREE = 28,
  MITSUAMI_ROLE_TREE_ITEM = 29,
  MITSUAMI_ROLE_SCROLL_AREA = 30,
  MITSUAMI_ROLE_TAB_GROUP = 31,
  MITSUAMI_ROLE_TAB = 32,
  MITSUAMI_ROLE_TAB_LIST = 33,
};
#ifndef __cplusplus
#if __STDC_VERSION__ >= 202311L
typedef enum MitsuamiRole MitsuamiRole;
#else
typedef uint32_t MitsuamiRole;
#endif // __STDC_VERSION__ >= 202311L
#endif // __cplusplus

/**
 * Where a drawn widget draws, while its `draw` runs.
 */
typedef struct MitsuamiCanvas MitsuamiCanvas;

/**
 * A string a caller gives: UTF-8, a pointer and a length.
 */
typedef struct MitsuamiStr {
  const uint8_t *ptr;
  size_t len;
} MitsuamiStr;

/**
 * How the app runs, for `mitsuami_run_app`. Empty strings are unset.
 */
typedef struct MitsuamiAppOptions {
  /**
   * Its id, reverse-DNS (`com.example.App`).
   */
  struct MitsuamiStr id;
  /**
   * Its name, as the platform shows it.
   */
  struct MitsuamiStr name;
  /**
   * Its icon in the user's icon theme, by name, as Linux apps give
   * theirs; `icon_file` where there's no theme.
   */
  struct MitsuamiStr icon_name;
  /**
   * Its icon, an image file.
   */
  struct MitsuamiStr icon_file;
  /**
   * One process per id and user session: launching it again hands the
   * launch to the running one (`mitsuami_on_reopen`), and the new one
   * ends.
   */
  bool single_instance;
  /**
   * It keeps running while no window is open, until `mitsuami_quit`.
   */
  bool runs_without_windows;
} MitsuamiAppOptions;

/**
 * A kind of file an open dialog offers: its name, and its extensions
 * (without the dot); none: every file, as an "All files" choice after the
 * others.
 */
typedef struct MitsuamiFileFilter {
  struct MitsuamiStr name;
  const struct MitsuamiStr *extensions;
  size_t count;
} MitsuamiFileFilter;

/**
 * A key and its modifiers. `key` is a `MitsuamiKey`; `ch` is the
 * character for `Char` and the number for `F` (1 for F1).
 */
typedef struct MitsuamiShortcut {
  uint32_t key;
  uint32_t ch;
  /**
   * ⌘ on macOS, Ctrl elsewhere.
   */
  bool primary;
  bool shift;
  bool alt;
} MitsuamiShortcut;

/**
 * What a drawn widget asks of its caller.
 */
typedef struct MitsuamiDrawnCallbacks {
  /**
   * Draws the widget, `width` by `height` points, into the canvas with
   * the `mitsuami_canvas_*` functions, and calls nothing else: the `Ui`
   * is laying out, and any other call fails (change the tree after it
   * returns). It's called again on a new size, new metrics (dark
   * mode needn't: semantic colours follow it) and after
   * `mitsuami_drawn_redraw`.
   */
  void (*draw)(void*, uint32_t, struct MitsuamiCanvas*, float, float);
  void *user;
} MitsuamiDrawnCallbacks;

/**
 * A colour as for [`mitsuami_set_color`]: `semantic`, or 9 for the fixed
 * `r`, `g`, `b`, `a`.
 */
typedef struct MitsuamiColor {
  uint32_t semantic;
  uint8_t r;
  uint8_t g;
  uint8_t b;
  uint8_t a;
} MitsuamiColor;

/**
 * Keys or the pointer on a GPU surface that takes input (`TakesInput`).
 * `kind` says which, and which fields it fills:
 * - 0 `Key`: `code` (the W3C UI Events name of the key's place, `KeyW`,
 *   whatever the layout), `native` (the platform's code), `pressed`,
 *   `repeat`, `modifiers`, `text` (what it typed, on a surface that takes
 *   text; empty otherwise) and `unmodified` (the character it types with
 *   no modifiers, 0 for none);
 * - 1 `Text`: `text` an input method committed;
 * - 2 `Preedit`: `text`, an input method's composition in progress, and
 *   `cursor` its caret in bytes (negative: none); empty when it ends;
 * - 3 `DeleteSurrounding`: `before` and `after` the caret, in characters;
 * - 4 `PointerMoved`: `x`, `y` in points from the surface's top left,
 *   and `modifiers`;
 * - 5 `PointerLeft`;
 * - 6 `Button`: `button` (`Primary`, `Secondary`, `Middle`, `Back`,
 *   `Forward`, 0 to 4, or 100 plus the platform's number), `pressed`,
 *   `x`, `y` and `modifiers`;
 * - 7 `Scroll`: `x`, `y`, in wheel notches when `lines`, else points;
 *   positive towards the end; and `modifiers`;
 * - 8 `Motion`: `x`, `y`, how far the locked pointer moved, in points;
 * - 9 `RawMotion`: `x`, `y`, the same in the mouse's own counts.
 *
 * `modifiers` are bits: Shift 1, Control 2, Alt 4, Meta (Command, Super) 8.
 */
typedef struct MitsuamiSurfaceInput {
  uint32_t kind;
  struct MitsuamiStr code;
  uint32_t native;
  bool pressed;
  bool repeat;
  uint32_t modifiers;
  struct MitsuamiStr text;
  uint32_t unmodified;
  ptrdiff_t cursor;
  size_t before;
  size_t after;
  uint32_t button;
  bool lines;
  float x;
  float y;
} MitsuamiSurfaceInput;

/**
 * An event, with the value that came with it in the field its
 * `value_kind` names.
 */
typedef struct MitsuamiEvent {
  uint32_t kind;
  uint32_t value_kind;
  const uint8_t *text;
  size_t text_len;
  bool flag;
  double number;
  uint64_t index;
  /**
   * Where a moved tab went.
   */
  uint64_t to;
  /**
   * Where a pointer event was, in the node's coordinates.
   */
  float x;
  float y;
  /**
   * A `SurfaceInput` event's input; null otherwise.
   */
  const struct MitsuamiSurfaceInput *surface_input;
} MitsuamiEvent;

/**
 * One language's translations: its tag (`pt-BR`) and a Fluent file's text.
 * A language can come more than once, a file each.
 */
typedef struct MitsuamiLocale {
  struct MitsuamiStr language;
  struct MitsuamiStr source;
} MitsuamiLocale;

/**
 * A value passed to a message: `Text` (`text`), `Number` (`number`, which
 * selects plural forms, and which the platform writes) or `Date`
 * (`number` seconds since 1970), 0 to 2.
 */
typedef struct MitsuamiArg {
  struct MitsuamiStr name;
  uint32_t kind;
  struct MitsuamiStr text;
  double number;
} MitsuamiArg;

/**
 * What a list asks of its caller. The list's id comes with each call.
 */
typedef struct MitsuamiListCallbacks {
  /**
   * Builds the row for a key when the platform shows it: a node in no
   * tree yet (0 for an empty row).
   */
  uint32_t (*build_row)(void*, uint32_t, const uint8_t*, size_t);
  /**
   * The platform let a row go: its node is destroyed.
   */
  void (*release_row)(void*, uint32_t, uint32_t);
  /**
   * The user changed the selection; `mitsuami_list_selected` has it.
   */
  void (*selection_changed)(void*, uint32_t);
  /**
   * The user activated a row (double-click, Return): its key.
   */
  void (*activated)(void*, uint32_t, const uint8_t*, size_t);
  void *user;
  /**
   * Where rows dragged within the list can be dropped: 1 onto rows, 2
   * between rows, both or-ed; 0, rows don't move.
   */
  uint32_t moves;
  /**
   * Rows were dragged and dropped (`moves`): their keys, in the list's
   * order, and where: `to` is 0 onto the row `to_key`, 1 before it, 2
   * at the end.
   */
  void (*moved)(void*, uint32_t, const struct MitsuamiStr*, size_t, uint32_t, const uint8_t*, size_t);
  /**
   * Nonzero: rows don't animate in where the platform animates them
   * (WinUI's list view slides and fades them in, again when they all
   * change), for lists whose rows move or change wholesale. 0 keeps the
   * platform's.
   */
  uint32_t still;
} MitsuamiListCallbacks;

/**
 * An entry of a context menu, in a flat list: submenus are a
 * `SubmenuStart` (its title) and the entries up to their `SubmenuEnd`.
 */
typedef struct MitsuamiMenuEntry {
  /**
   * `Item`, `Separator`, `SubmenuStart`, `SubmenuEnd`: 0 to 3.
   */
  uint32_t kind;
  /**
   * An item's, unique in the menu: what choosing it reports.
   */
  uint32_t id;
  struct MitsuamiStr title;
  bool enabled;
  /**
   * None, a check box's (off, on) or a radio item's (off, on): 0 to 4.
   */
  uint32_t check;
  /**
   * An item every app has, which a platform may move to a place of its
   * own (macOS's app menu): `None`, `About`, `Settings`, `Quit`, 0 to 3.
   * Menu bars only.
   */
  uint32_t role;
  /**
   * The item's shortcut, shown in the menu, if `has_shortcut`; in a
   * menu bar it also chooses the item.
   */
  bool has_shortcut;
  struct MitsuamiShortcut shortcut;
} MitsuamiMenuEntry;

/**
 * One item of a sidebar.
 */
typedef struct MitsuamiSidebarItem {
  struct MitsuamiStr title;
  /**
   * The name of its icon in the platform's own set (an SF Symbol, a
   * symbolic theme icon, a Segoe Fluent Icons glyph); empty: none.
   */
  struct MitsuamiStr icon;
  /**
   * A second line under the title, in the platform's secondary style;
   * empty: none.
   */
  struct MitsuamiStr subtitle;
  /**
   * Its context menu, as `mitsuami_set_context_menu` takes one (no
   * entries: none). Choosing an item reports `ContextMenuItem` on the
   * sidebar, so ids are unique across its items.
   */
  const struct MitsuamiMenuEntry *menu;
  size_t menu_count;
} MitsuamiSidebarItem;

/**
 * A group of a sidebar's items, under a heading unless its title is
 * empty.
 */
typedef struct MitsuamiSidebarSection {
  struct MitsuamiStr title;
  const struct MitsuamiSidebarItem *items;
  size_t count;
} MitsuamiSidebarSection;

/**
 * A length: `Auto` (unit 0, so a zeroed length is auto), points (1), a
 * platform spacing token (2: `None`, `Xs`, `Sm`, `Md`, `Lg`, `Xl`,
 * `Indent` as 0 to 6 in `value`), a percentage of the container (3), or
 * the node's (4, `em`) or the platform body's (5, `rem`) font size, or
 * the node's natural size (6, `MaxContent`: a list's least or most size,
 * as high as its rows), or a fraction of a grid's free space (7, `fr`:
 * grid tracks only, elsewhere `Auto`).
 */
typedef struct MitsuamiLength {
  uint32_t unit;
  float value;
} MitsuamiLength;

/**
 * A grid track: as small as `min` and as large as `max` (CSS's
 * `minmax(min, max)`; both `Auto` is an auto track, both a length a fixed
 * one). `MaxContent` is the track's content's natural size, so a row
 * `minmax(0, max-content)` grows from nothing up to what's in it.
 */
typedef struct MitsuamiTrack {
  struct MitsuamiLength min;
  struct MitsuamiLength max;
} MitsuamiTrack;

/**
 * A GPU surface's native handles, as `raw-window-handle` describes them,
 * for a GPU API to make its surface on: `platform` is `None`, `Wayland`
 * (`display` the `wl_display`, `window` the `wl_surface`), `Xlib`
 * (`display` the `Display`, `window_id` the window), `Xcb` (`display` the
 * connection, `window_id` the window), `AppKit` (`window` the `NSView`,
 * layer-backed), `Win32` (`window` the `HWND`, `display` the
 * `HINSTANCE`), 0 to 5.
 */
typedef struct MitsuamiSurfaceHandles {
  uint32_t platform;
  void *display;
  void *window;
  uint64_t window_id;
} MitsuamiSurfaceHandles;

/**
 * What a table asks of its caller. The table's id comes with each call.
 */
typedef struct MitsuamiTableCallbacks {
  /**
   * Builds a row's cell in a column (its index) when the platform shows
   * the row: a node in no tree yet (0 for an empty cell).
   */
  uint32_t (*build_cell)(void*, uint32_t, const uint8_t*, size_t, size_t);
  /**
   * The platform let a cell go: its node is destroyed.
   */
  void (*release_cell)(void*, uint32_t, uint32_t);
  /**
   * The user changed the selection; `mitsuami_list_selected_key` has it.
   */
  void (*selection_changed)(void*, uint32_t);
  /**
   * The user activated a row (double-click, Return): its key.
   */
  void (*activated)(void*, uint32_t, const uint8_t*, size_t);
  /**
   * The user pressed a sortable header: the column, and true if
   * descending. The caller sorts its rows.
   */
  void (*sorted)(void*, uint32_t, size_t, bool);
  void *user;
  /**
   * As a list's.
   */
  uint32_t still;
} MitsuamiTableCallbacks;

/**
 * A column of a table.
 */
typedef struct MitsuamiTableColumn {
  struct MitsuamiStr title;
  /**
   * How wide it starts, in points; 0 or less, the platform's default.
   */
  float width;
  /**
   * It takes the room left past the other columns' widths.
   */
  bool expand;
  /**
   * Pressing its header sorts the table by it.
   */
  bool sortable;
  /**
   * Its cells fill their row, without the platform's padding (a graph
   * whose lines join from row to row).
   */
  bool fills_row;
} MitsuamiTableColumn;

/**
 * What a tree asks of its caller: a list's, and the user opening and
 * closing rows. The tree's id comes with each call.
 */
typedef struct MitsuamiTreeCallbacks {
  /**
   * Builds the row for a key when the platform shows it: a node in no
   * tree yet (0 for an empty row).
   */
  uint32_t (*build_row)(void*, uint32_t, const uint8_t*, size_t);
  /**
   * The platform let a row go: its node is destroyed.
   */
  void (*release_row)(void*, uint32_t, uint32_t);
  /**
   * The user changed the selection; `mitsuami_list_selected` has it.
   */
  void (*selection_changed)(void*, uint32_t);
  /**
   * The user activated a row (double-click, Return): its key. It opens
   * nothing.
   */
  void (*activated)(void*, uint32_t, const uint8_t*, size_t);
  /**
   * The user opened or closed rows; `mitsuami_tree_expanded_key` has
   * the open ones. Children of a row just opened can be set then.
   */
  void (*expanded_changed)(void*, uint32_t);
  void *user;
  /**
   * As a list's `still`.
   */
  uint32_t still;
  /**
   * As a list's `moves`: onto a row is into it, before one at its place
   * among its parent's rows, and a node never goes inside itself.
   */
  uint32_t moves;
  /**
   * As a list's `moved`.
   */
  void (*moved)(void*, uint32_t, const struct MitsuamiStr*, size_t, uint32_t, const uint8_t*, size_t);
} MitsuamiTreeCallbacks;

/**
 * A node of a tree, as the caller gives it.
 */
typedef struct MitsuamiTreeNode {
  struct MitsuamiStr key;
  /**
   * The key of the node it's in; empty at the top.
   */
  struct MitsuamiStr parent;
  /**
   * Nonzero: it opens even without children (a folder not read yet). A
   * node with children opens either way.
   */
  uint32_t opens;
} MitsuamiTreeNode;

#ifdef __cplusplus
extern "C" {
#endif // __cplusplus

/**
 * mitsuami-ffi's version, as a NUL-terminated string that lives as long as
 * the library: for an app to check the library it runs with.
 */
MITSUAMI_API const char *mitsuami_version(void);

/**
 * The last error on this thread, as UTF-8: its length, with `*ptr` set to
 * its bytes, valid until the next call that fails.
 *
 * # Safety
 * `ptr` is valid for a write.
 */
MITSUAMI_API size_t mitsuami_last_error(const uint8_t **ptr);

/**
 * Runs the app until its last window closes, calling `setup(user)` once
 * it has started, to open its windows. Call it on the main thread: AppKit
 * runs only there.
 *
 * # Safety
 * The strings are as [`string`] says; `setup` is a valid function.
 */
MITSUAMI_API
bool mitsuami_run(const uint8_t *id,
                  size_t id_len,
                  const uint8_t *name,
                  size_t name_len,
                  void (*setup)(void*),
                  void *user);

/**
 * As [`mitsuami_run`], with the app's other options.
 *
 * # Safety
 * `options` points to options whose strings are as [`string`] says;
 * `setup` is a valid function.
 */
MITSUAMI_API
bool mitsuami_run_app(const struct MitsuamiAppOptions *options,
                      void (*setup)(void*),
                      void *user);

/**
 * Ends the app once this turn is done, windows open or not.
 */
MITSUAMI_API bool mitsuami_quit(void);

/**
 * Where WinUI's windows show the app's menus: 0 a bar on its own row
 * under the title bar (the default), 1 a bar in the title bar after the
 * title, 2 a bar at the title bar's start, 3 a button at the title bar's
 * start that opens them, beside document tabs there. Only WinUI has the
 * choice; the others ignore it. Call it before `mitsuami_run`, on the
 * thread that calls that.
 */
MITSUAMI_API bool mitsuami_set_menu_bar_place(uint32_t place);

/**
 * Shows an alert on `window` (0: the focused one), its buttons in order
 * of importance, the first the default; `style` is `Info`, `Warning` or
 * `Critical`, 0 to 2; `destructive` is the index of the button that
 * destroys something (Delete), drawn so where the platform's alerts draw
 * one, or negative for none. `answer(user, index)` gets the button chosen.
 *
 * # Safety
 * The strings are as [`string`] and [`strings`] say.
 */
MITSUAMI_API
bool mitsuami_alert(uint32_t window,
                    struct MitsuamiStr title,
                    struct MitsuamiStr message,
                    const struct MitsuamiStr *buttons,
                    size_t count,
                    uint32_t style,
                    ptrdiff_t destructive,
                    void (*answer)(void*, size_t),
                    void *user);

/**
 * Asks for files to open, or with `folders` for folders, on `window` (0:
 * the focused one), starting in `start_folder` if it's there.
 * `answer(user, paths, count)` gets what was chosen: none if cancelled.
 *
 * # Safety
 * The strings are as [`string`] says.
 */
MITSUAMI_API
bool mitsuami_open_file(uint32_t window,
                        struct MitsuamiStr title,
                        bool folders,
                        bool multiple,
                        struct MitsuamiStr start_folder,
                        void (*answer)(void*, const struct MitsuamiStr*, size_t),
                        void *user);

/**
 * As [`mitsuami_open_file`], with the kinds of file the dialog offers, the
 * first chosen to start with.
 *
 * # Safety
 * As [`mitsuami_open_file`]'s, and `filters` points to `filter_count`
 * filters, each to its `count` extensions.
 */
MITSUAMI_API
bool mitsuami_open_file_filtered(uint32_t window,
                                 struct MitsuamiStr title,
                                 bool folders,
                                 bool multiple,
                                 struct MitsuamiStr start_folder,
                                 const struct MitsuamiFileFilter *filters,
                                 size_t filter_count,
                                 void (*answer)(void*, const struct MitsuamiStr*, size_t),
                                 void *user);

/**
 * The keys a container, list or table takes while it, or a control in
 * it, has keyboard focus and the focused control doesn't use them: each
 * is reported as a `Key` event with its index here. On a text input or
 * search field, the keys it takes before its own editing (the arrows,
 * Return, Escape). None: it takes none.
 *
 * # Safety
 * `keys` points to `count` shortcuts.
 */
MITSUAMI_API bool mitsuami_set_keys(uint32_t id, const struct MitsuamiShortcut *keys, size_t count);

/**
 * Asks where to save a file, on `window` (0: the focused one), named
 * `name` and starting in `start_folder` if they're given.
 * `answer(user, path, count)` gets the path chosen (`count` 1), or none
 * (`count` 0) if cancelled.
 *
 * # Safety
 * The strings are as [`string`] says.
 */
MITSUAMI_API
bool mitsuami_save_file(uint32_t window,
                        struct MitsuamiStr title,
                        struct MitsuamiStr name,
                        struct MitsuamiStr start_folder,
                        void (*answer)(void*, const struct MitsuamiStr*, size_t),
                        void *user);

/**
 * As [`mitsuami_save_file`], with the kinds of file the dialog offers
 * to save as, the first chosen to start with, as
 * [`mitsuami_open_file_filtered`] takes them.
 *
 * # Safety
 * As [`mitsuami_save_file`]'s, and `filters` as
 * [`mitsuami_open_file_filtered`]'s.
 */
MITSUAMI_API
bool mitsuami_save_file_filtered(uint32_t window,
                                 struct MitsuamiStr title,
                                 struct MitsuamiStr name,
                                 struct MitsuamiStr start_folder,
                                 const struct MitsuamiFileFilter *filters,
                                 size_t filter_count,
                                 void (*answer)(void*, const struct MitsuamiStr*, size_t),
                                 void *user);

/**
 * Puts `text` on the clipboard. The write is issued right away; one the
 * platform refuses is only logged, as there's nothing the app could do.
 *
 * # Safety
 * The text is as [`string`] says.
 */
MITSUAMI_API bool mitsuami_set_clipboard_text(struct MitsuamiStr text);

/**
 * Reads the clipboard's text: `answer(user, text, count)` gets it
 * (`count` 1), or none (`count` 0) if it holds no text.
 */
MITSUAMI_API
bool mitsuami_clipboard_text(void (*answer)(void*, const struct MitsuamiStr*, size_t),
                             void *user);

/**
 * Opens `target` in another app, for `window` (0: the focused one): with
 * `url`, a URL in the app set for its scheme (the browser for `https:`);
 * otherwise a path, a file in the app set for its type, a folder in the
 * file manager. A launch that fails is only logged.
 *
 * # Safety
 * The target is as [`string`] says.
 */
MITSUAMI_API bool mitsuami_launch(uint32_t window, struct MitsuamiStr target, bool url);

/**
 * As [`mitsuami_launch`], then `done(user, outcome, message, len)` once the
 * platform has answered: `outcome` 0 opened, 1 the user cancelled (the
 * platform asked which app), 2 no app opens it, 3 it failed, `message`
 * saying why.
 *
 * # Safety
 * As [`mitsuami_launch`]'s.
 */
MITSUAMI_API
bool mitsuami_launch_then(uint32_t window,
                          struct MitsuamiStr target,
                          bool url,
                          void (*done)(void*, uint32_t, const uint8_t*, size_t),
                          void *user);

/**
 * Moves files and folders to the platform's trash, as its file manager
 * would (`window` 0: no window), then `done(user, outcome, message,
 * len)` as for [`mitsuami_launch_then`]: 2 when their disk has no trash,
 * those before the one that failed being in it already.
 *
 * # Safety
 * `paths` points to `count` strings.
 */
MITSUAMI_API
bool mitsuami_trash(uint32_t window,
                    const struct MitsuamiStr *paths,
                    size_t count,
                    void (*done)(void*, uint32_t, const uint8_t*, size_t),
                    void *user);

/**
 * Gives a control keyboard focus, as a click or Tab would: a form's field
 * left empty, say. Done at the next commit.
 */
MITSUAMI_API bool mitsuami_focus(uint32_t id);

/**
 * Focuses a text field or text area and selects its text from `start`
 * to `end`, counted in characters as people see them (grapheme
 * clusters); past its end is cut to it, so `SIZE_MAX` selects to the end.
 * Other controls are only focused. What's typed then replaces the
 * selection. Done at the next commit, so a field just made, in a window
 * just opened, takes it once it's there.
 */
MITSUAMI_API bool mitsuami_select_text(uint32_t id, size_t start, size_t end);

/**
 * Captures a window's content, offscreen, as the platform draws it, and
 * writes it to `path` as a PNG, in pixels (the window's scale); then
 * `done(user, ok)`. For tests and tools: no screen-recording permission
 * is needed.
 *
 * # Safety
 * The path is as [`string`] says.
 */
MITSUAMI_API
bool mitsuami_capture_png(uint32_t window,
                          struct MitsuamiStr path,
                          void (*done)(void*, bool),
                          void *user);

/**
 * Makes a widget the caller draws, `width` by `height` points unless its
 * style sizes it; `name` is what trees and snapshots call it. It gets
 * `Pointer` events, and is a group to assistive technology until
 * `mitsuami_drawn_set_semantics` says otherwise; 0 if it fails.
 *
 * # Safety
 * The name is as [`string`] says.
 */
MITSUAMI_API
uint32_t mitsuami_create_drawn(struct MitsuamiStr name,
                               struct MitsuamiDrawnCallbacks callbacks,
                               float width,
                               float height);

/**
 * What a drawn widget is to assistive technology: `role` (`Group`,
 * `Image`, `Button`, `Slider`: 0 to 3), its value as read out (empty:
 * none), and the actions it takes (`MitsuamiDrawnAction` bits). Its name
 * is the `A11yLabel` text prop.
 *
 * # Safety
 * The value is as [`string`] says.
 */
MITSUAMI_API
bool mitsuami_drawn_set_semantics(uint32_t id,
                                  uint32_t role,
                                  struct MitsuamiStr value,
                                  uint32_t actions);

/**
 * A drawn widget's size, in points, unless its style sizes it.
 */
MITSUAMI_API bool mitsuami_drawn_set_size(uint32_t id, float width, float height);

/**
 * Draws a drawn widget again, once the caller's state has changed.
 */
MITSUAMI_API bool mitsuami_drawn_redraw(uint32_t id);

/**
 * Fills a rectangle, rounded by `radius`, or strokes it with lines
 * `stroke` points wide if that's positive.
 *
 * # Safety
 * As [`canvas`] says.
 */
MITSUAMI_API
bool mitsuami_canvas_rect(struct MitsuamiCanvas *canvas_,
                          float x,
                          float y,
                          float width,
                          float height,
                          float radius,
                          float stroke,
                          struct MitsuamiColor color);

/**
 * Fills the ellipse in a rectangle, or strokes it as for
 * [`mitsuami_canvas_rect`].
 *
 * # Safety
 * As [`canvas`] says.
 */
MITSUAMI_API
bool mitsuami_canvas_ellipse(struct MitsuamiCanvas *canvas_,
                             float x,
                             float y,
                             float width,
                             float height,
                             float stroke,
                             struct MitsuamiColor color);

/**
 * Fills a path, or strokes it as for [`mitsuami_canvas_rect`]: path data
 * as for [`mitsuami_set_vector_icon`], its view box (or its bounds, if
 * `view_width` isn't positive) fitted in the square of `side` points at
 * `x`, `y`, as an icon of that size. The non-zero rule fills it.
 *
 * # Safety
 * As [`canvas`] says; the path data is as [`string`] says.
 */
MITSUAMI_API
bool mitsuami_canvas_path(struct MitsuamiCanvas *canvas_,
                          struct MitsuamiStr data,
                          float view_x,
                          float view_y,
                          float view_width,
                          float view_height,
                          float x,
                          float y,
                          float side,
                          float stroke,
                          struct MitsuamiColor color);

/**
 * Calls `callback(user, node, event)` for each event on the node that the
 * C ABI knows. `user` is the caller's, kept as long as the node.
 */
MITSUAMI_API
bool mitsuami_on_event(uint32_t id,
                       void (*callback)(void*, uint32_t, const struct MitsuamiEvent*),
                       void *user);

/**
 * The app's translations, and the language shown when none of the user's
 * is there (empty: the first one given). The app's language is chosen
 * from them: the first of the user's they have, or the one
 * `mitsuami_set_language` asked for. mitsuami's own strings (the app
 * menu, an alert's OK) follow it. False, with nothing changed, if a tag
 * isn't a language or a text isn't Fluent.
 *
 * # Safety
 * `locales` points to `count` locales, their strings as [`string`] says.
 */
MITSUAMI_API
bool mitsuami_set_locales(const struct MitsuamiLocale *locales,
                          size_t count,
                          struct MitsuamiStr fallback);

/**
 * Shows the app in this language (the one of its languages that best
 * matches it), in place of the user's, as an in-app language setting
 * does; empty goes back to the user's. Every message, the layout's
 * direction and mitsuami's own strings follow right away.
 *
 * # Safety
 * The tag is as [`string`] says.
 */
MITSUAMI_API bool mitsuami_set_language(struct MitsuamiStr language);

/**
 * The app's language, as a tag: its length, with `*ptr` set to its bytes,
 * valid until the next call to this or `mitsuami_tr`.
 *
 * # Safety
 * `ptr` is valid for a write.
 */
MITSUAMI_API size_t mitsuami_language(const uint8_t **ptr);

/**
 * A message in the app's language (`id.attribute` for an attribute), with
 * its arguments: its length, with `*ptr` set to its UTF-8, valid until the
 * next call to this or `mitsuami_language`. A message missing from every
 * language is its id. Set texts again when the language changes
 * (`mitsuami_on_language_changed`).
 *
 * # Safety
 * The strings are as [`string`] says, `args` points to `count` arguments,
 * and `ptr` is valid for a write.
 */
MITSUAMI_API
size_t mitsuami_tr(struct MitsuamiStr id,
                   const struct MitsuamiArg *args,
                   size_t count,
                   const uint8_t **ptr);

/**
 * Calls `callback(user, language, len)` with the app's language now and
 * whenever it changes (the user's settings, `mitsuami_set_language`, new
 * translations): for the app to set its texts again. Returns the
 * observer, stopped with `mitsuami_unobserve`; 0 if it fails.
 */
MITSUAMI_API
uint64_t mitsuami_on_language_changed(void (*callback)(void*, const uint8_t*, size_t),
                                      void *user);

/**
 * Makes a list: the platform's own list control, which builds rows (with
 * `build_row`) only as it shows them. Rows are keyed by strings, unique
 * in the list. It selects one row at a time until its `SelectionMode`
 * says otherwise.
 */
MITSUAMI_API uint32_t mitsuami_create_list(struct MitsuamiListCallbacks callbacks);

/**
 * The list's rows, by key, in order.
 *
 * # Safety
 * `keys` points to `count` strings.
 */
MITSUAMI_API bool mitsuami_list_set_keys(uint32_t id, const struct MitsuamiStr *keys, size_t count);

/**
 * What dragging a list's or table's rows carries out of the app: the file
 * or folder at `paths[i]` for the row `keys[i]`. Dragging a row gives a
 * copy of its file to the file manager or another app, and dragging a
 * selected row carries every selected row's, as the platform drags a
 * selection. Rows without a file don't drag. Set again to change them.
 *
 * # Safety
 * `keys` and `paths` each point to `count` strings.
 */
MITSUAMI_API
bool mitsuami_list_set_row_files(uint32_t id,
                                 const struct MitsuamiStr *keys,
                                 const struct MitsuamiStr *paths,
                                 size_t count);

/**
 * Selects the rows with these keys.
 *
 * # Safety
 * `keys` points to `count` strings.
 */
MITSUAMI_API
bool mitsuami_list_set_selected(uint32_t id,
                                const struct MitsuamiStr *keys,
                                size_t count);

/**
 * Scrolls a list or table just enough to show the row with this key,
 * shown yet or not; a key it doesn't have yet is scrolled to once it has.
 *
 * # Safety
 * The key is as [`string`] says.
 */
MITSUAMI_API bool mitsuami_list_scroll_to(uint32_t id, struct MitsuamiStr key);

/**
 * How many rows are selected; `mitsuami_list_selected_key` gives each.
 */
MITSUAMI_API size_t mitsuami_list_selected_count(uint32_t id);

/**
 * The key of the `index`th selected row: its length, with `*ptr` set to
 * its bytes, valid until the selection changes.
 *
 * # Safety
 * `ptr` is valid for a write.
 */
MITSUAMI_API size_t mitsuami_list_selected_key(uint32_t id, size_t index, const uint8_t **ptr);

/**
 * Runs `apply` on node `id`'s native view after its other props are set,
 * and again whenever they change, so what it sets wins: keep it
 * idempotent. `native` is the view itself: a `GtkWidget *` on GTK, an
 * `NSView *` on macOS, a `QObject *` (the item) with the `kde` build, and
 * a `UIElement`'s `IInspectable *` on Windows, borrowed for the call. It's
 * the control a `Tweak` gets: on GTK a list's or text area's own view,
 * not the scrolled window around it, and a group's card. A later call
 * replaces the earlier one. Headless tests don't run it.
 */
MITSUAMI_API
bool mitsuami_set_native_tweak(uint32_t id,
                               void (*apply)(void *user, void *native),
                               void *user);

/**
 * Makes a node that hosts a native view of the app's own, for what no
 * widget covers. `create` runs once, when the backend creates the node,
 * and returns the view, which the node then owns: a new `GtkWidget *` as
 * `gtk_*_new` returns it (floating) on GTK, an `NSView *` with a
 * reference the node takes on macOS, a `QObject *` (a `QQuickItem`) on
 * Qt, and a `UIElement`'s `IInspectable *` with a reference the node
 * takes on Windows. Its size is the platform's natural one: set a size
 * to change it. Null makes an empty view. Headless tests don't call
 * `create`. 0 if it fails.
 */
MITSUAMI_API uint32_t mitsuami_create_native_view(void *(*create)(void *user), void *user);

/**
 * On Qt (the `kde` build), makes a QML item from `qml`, with mitsuami's
 * imports in front (`QQC2.SpinBox { to: 5 }`), and returns its
 * `QObject *` for `mitsuami_create_native_view`'s `create` to return.
 * Null on other platforms, and if the QML doesn't load.
 *
 * # Safety
 * `qml` is as [`string`] says.
 */
MITSUAMI_API void *mitsuami_qml_load(struct MitsuamiStr qml);

/**
 * Makes a node of `kind` (a `MitsuamiKind`), in no tree yet; 0 if it
 * fails.
 */
MITSUAMI_API uint32_t mitsuami_create(uint32_t kind);

/**
 * Makes a scroll view along `axes` (`Vertical`, `Horizontal`, `Both`: 0
 * to 2) and the container it scrolls, which `*content` is set to: the
 * caller adds to that. The content keeps its natural length along the
 * scrolling axes and stretches across the other, a column unless it
 * scrolls only sideways. 0 if it fails.
 *
 * # Safety
 * `content` is valid for a write.
 */
MITSUAMI_API uint32_t mitsuami_create_scroll_view(uint32_t axes, uint32_t *content);

/**
 * Where a text area's first line starts on this platform, into `out` (top,
 * end, bottom, start, in points from its edges): what a hint laid over it
 * lines up with, where the platform's text area shows no placeholder.
 *
 * # Safety
 * `out` holds four floats.
 */
MITSUAMI_API bool mitsuami_text_area_insets(float *out);

/**
 * A slider's or number field's range, and its step (where `step` is
 * positive; else the platform's default). Set it before its `Number`,
 * which it clamps.
 */
MITSUAMI_API bool mitsuami_set_range(uint32_t id, double min, double max, double step);

/**
 * Scrolls a scroll view to this offset of its content, in points,
 * clamped to its content as laid out: past the end is the end. Call it
 * once layout has run (`mitsuami_frame`).
 */
MITSUAMI_API bool mitsuami_scroll_to(uint32_t id, float x, float y);

/**
 * Opens a window with `title` and a content size in points; a negative
 * height follows the content's height, as a dialog's does. Closing it
 * destroys it, unless `mitsuami_set_asks_before_closing` says the app decides;
 * the app ends with its last window.
 *
 * # Safety
 * The title is as [`string`] says.
 */
MITSUAMI_API
uint32_t mitsuami_create_window(const uint8_t *title,
                                size_t title_len,
                                float width,
                                float height);

/**
 * Opens a window as `mitsuami_create_window` does, sized as `mode` (a
 * `MitsuamiWindowSize`) says; `height` is unused where the mode takes
 * only a width.
 *
 * # Safety
 * The title is as [`string`] says.
 */
MITSUAMI_API
uint32_t mitsuami_create_window_sized(const uint8_t *title,
                                      size_t title_len,
                                      uint32_t mode,
                                      float width,
                                      float height);

/**
 * Resizes a window's content, in points; a window that follows its
 * content's height takes only the width. False if `window` isn't a
 * window.
 */
MITSUAMI_API bool mitsuami_set_window_size(uint32_t window, float width, float height);

/**
 * A window's content size in points, into `size` (width, height). False
 * if `window` isn't a window.
 *
 * # Safety
 * `size` points to two floats.
 */
MITSUAMI_API bool mitsuami_window_size(uint32_t window, float *size);

/**
 * The smallest content size the user can make a window, in points; a
 * window smaller when it's set grows to it.
 */
MITSUAMI_API bool mitsuami_set_window_min_size(uint32_t window, float width, float height);

/**
 * Where a window goes and how large it is, as `FrameChanged` and
 * `mitsuami_window_frame` give it back: an app's saved frame, set as the
 * window opens. The position (when `has_position`) is the platform's own
 * desktop coordinates, a value to hand back, not to compute with; the
 * size is the content's, in points.
 */
MITSUAMI_API
bool mitsuami_set_window_frame(uint32_t window,
                               bool has_position,
                               float x,
                               float y,
                               float width,
                               float height);

/**
 * A window's restored frame, as the user last left it (neither maximized
 * nor full screen), into `out` (x, y, width, height): for the app to save
 * and set again next time. False until the platform has said where it is;
 * `*has_position` false where a window can't know (Wayland).
 *
 * # Safety
 * `has_position` is valid for a write, `out` holds four floats.
 */
MITSUAMI_API bool mitsuami_window_frame(uint32_t window, bool *has_position, float *out);

/**
 * Whether the app decides if `window` closes. While it does, the user's asking to close it
 * (its close button, Escape on a modal one, quitting) only reports `CloseRequested`, and the
 * window stays until the app destroys it.
 */
MITSUAMI_API bool mitsuami_set_asks_before_closing(uint32_t window, bool asks);

/**
 * Makes a window just made modal, before it shows: `modality` 0 blocks
 * `owner` (a sheet on macOS), 1 the whole app. Without an owner (0), it
 * blocks the whole app.
 */
MITSUAMI_API bool mitsuami_set_modal(uint32_t window, uint32_t owner, uint32_t modality);

/**
 * The bounds of a path's shapes, in its own units, into `out` (x, y,
 * width, height): for an app that pads an icon in a view box, to size it
 * against others. False if the data doesn't parse.
 *
 * # Safety
 * The path data is as [`string`] says, and `out` holds four floats.
 */
MITSUAMI_API bool mitsuami_vector_icon_bounds(struct MitsuamiStr data, float *out);

/**
 * Makes an icon showing the app's own icon, from path data as for
 * [`mitsuami_set_vector_icon`]; 0 if it fails. WinUI makes an icon a
 * `FontIcon` or a `PathIcon` by its first props, so an icon that will
 * show the app's own is made so.
 *
 * # Safety
 * The path data is as [`string`] says.
 */
MITSUAMI_API
uint32_t mitsuami_create_vector_icon(struct MitsuamiStr data,
                                     float view_x,
                                     float view_y,
                                     float view_width,
                                     float view_height);

/**
 * The app's own icon on an icon or a button, from path data in the SVG
 * syntax, fitted to its view box, or to its bounds if `view_width` isn't
 * positive. Empty data takes it away. False if the data doesn't parse.
 *
 * # Safety
 * The path data is as [`string`] says.
 */
MITSUAMI_API
bool mitsuami_set_vector_icon(uint32_t id,
                              struct MitsuamiStr data,
                              float view_x,
                              float view_y,
                              float view_width,
                              float view_height);

/**
 * What an image shows: `width × height` pixels of straight RGBA8, top
 * row first, `scale` pixels to a point (its natural size is the pixels'
 * over the scale).
 *
 * # Safety
 * `rgba` points to `len` bytes.
 */
MITSUAMI_API
bool mitsuami_set_image(uint32_t id,
                        uint32_t width,
                        uint32_t height,
                        float scale,
                        const uint8_t *rgba,
                        size_t len);

/**
 * What an image shows: an image file the platform decodes (PNG and JPEG
 * everywhere, other formats where the platform reads them), read now. An
 * image that can't be read shows nothing.
 *
 * # Safety
 * The path is as [`string`] says.
 */
MITSUAMI_API bool mitsuami_set_image_file(uint32_t id, struct MitsuamiStr path);

/**
 * A GPU surface's cursor, an image of the app's: `width × height` pixels
 * of straight RGBA8, `scale` pixels to a point, the point that points at
 * `hotspot_x`, `hotspot_y` points from its top left.
 *
 * # Safety
 * `rgba` points to `len` bytes.
 */
MITSUAMI_API
bool mitsuami_set_cursor_image(uint32_t id,
                               uint32_t width,
                               uint32_t height,
                               float scale,
                               const uint8_t *rgba,
                               size_t len,
                               float hotspot_x,
                               float hotspot_y);

/**
 * Where the caret is on a GPU surface that takes text, in points from its
 * top left: the input method's candidate window opens by it. A negative
 * width: none.
 */
MITSUAMI_API
bool mitsuami_set_text_cursor(uint32_t id,
                              float x,
                              float y,
                              float width,
                              float height);

/**
 * Puts `child` in `parent` at `index`, or last if `index` is past the end,
 * moving it from where it was. False if the tree wouldn't hold: see
 * [`place`].
 */
MITSUAMI_API bool mitsuami_insert_child(uint32_t parent, uint32_t child, size_t index);

/**
 * Puts `child` last in `parent`, among the children of its sort (see
 * [`place`]), moving it from where it was.
 */
MITSUAMI_API bool mitsuami_append_child(uint32_t parent, uint32_t child);

/**
 * Destroys a node and everything in it.
 */
MITSUAMI_API bool mitsuami_destroy(uint32_t id);

/**
 * Shows a notification outside the app's windows, as the platform shows
 * its apps': `title`, and `body` and `id` unless empty. A notification
 * with the id of one still there replaces it. `done(user, outcome,
 * message, len)` as for [`mitsuami_launch_then`], once the platform has it
 * (2: the platform shows none, or the user turned them off).
 *
 * # Safety
 * The strings are as [`string`] says.
 */
MITSUAMI_API
bool mitsuami_notify(struct MitsuamiStr id,
                     struct MitsuamiStr title,
                     struct MitsuamiStr body,
                     void (*done)(void*, uint32_t, const uint8_t*, size_t),
                     void *user);

/**
 * Takes away the notification with this id, if it's still there.
 *
 * # Safety
 * The id is as [`string`] says.
 */
MITSUAMI_API bool mitsuami_withdraw_notification(struct MitsuamiStr id);

/**
 * Calls `callback(user, id, len)` with a notification's id when the user
 * clicks it; the platform has brought the app forward. Returns the
 * observer, stopped with `mitsuami_unobserve`; 0 if it fails.
 */
MITSUAMI_API uint64_t mitsuami_on_notification_activated(void (*callback)(void*,
                                                                          const uint8_t*,
                                                                          size_t), void *user);

/**
 * Calls `callback(user, args, count, files, file_count)` in a
 * single-instance app each time it's launched again: the launch's
 * arguments, and the files the platform opened it with. Returns the
 * observer, stopped with `mitsuami_unobserve`; 0 if it fails.
 */
MITSUAMI_API uint64_t mitsuami_on_reopen(void (*callback)(void*,
                                                          const struct MitsuamiStr*,
                                                          size_t,
                                                          const struct MitsuamiStr*,
                                                          size_t), void *user);

/**
 * The app's icon in the platform's tray (macOS's menu bar extras, Linux's
 * StatusNotifierItem hosts, Windows' notification area), replacing the
 * one shown before: `title` its accessible name, an icon by theme name
 * (`icon_name`, Linux) or image file (`icon_file`), the app's without
 * either, `tooltip` unless empty, and the menu a click opens, its entries
 * as `mitsuami_set_menu`'s; choosing an item calls `chosen(user, id)`.
 * Set again to change it.
 *
 * # Safety
 * The strings are as [`string`] says, `entries` as `mitsuami_set_menu`'s.
 */
MITSUAMI_API
bool mitsuami_set_tray(struct MitsuamiStr title,
                       struct MitsuamiStr icon_name,
                       struct MitsuamiStr icon_file,
                       struct MitsuamiStr tooltip,
                       const struct MitsuamiMenuEntry *entries,
                       size_t count,
                       void (*chosen)(void*, uint32_t),
                       void *user);

/**
 * Takes the tray icon away.
 */
MITSUAMI_API bool mitsuami_remove_tray(void);

/**
 * Whether the tray icon is showing: false before the platform has shown
 * it, and where nothing shows tray icons (GNOME without its extension).
 */
MITSUAMI_API bool mitsuami_tray_shown(void);

/**
 * Shows an error the app can't start past, in the platform's own dialog,
 * and returns once the user has read it: callable before `mitsuami_run`,
 * with no window, as a failure to start is. Where there's no desktop to
 * show it on, it returns at once: write the message to stderr too.
 *
 * # Safety
 * The strings are as [`string`] says.
 */
MITSUAMI_API bool mitsuami_fatal_error(struct MitsuamiStr title, struct MitsuamiStr message);

/**
 * Calls `callback(user)` on the UI thread soon. Any thread may call it.
 */
MITSUAMI_API void mitsuami_post(void (*callback)(void*), void *user);

/**
 * Sets one of a node's `MitsuamiTextProp`s.
 *
 * # Safety
 * The value is as [`string`] says.
 */
MITSUAMI_API bool mitsuami_set_text(uint32_t id, uint32_t prop, const uint8_t *value, size_t len);

/**
 * Sets one of a node's `MitsuamiBoolProp`s.
 */
MITSUAMI_API bool mitsuami_set_bool(uint32_t id, uint32_t prop, bool value);

/**
 * Sets one of a node's `MitsuamiNumberProp`s.
 */
MITSUAMI_API bool mitsuami_set_number(uint32_t id, uint32_t prop, double value);

/**
 * The node's context menu, shown on the platform's own gestures; no
 * entries: none. Choosing an item reports `ContextMenuItem` on the node.
 *
 * # Safety
 * `entries` points to `count` entries, their titles as [`string`] says.
 */
MITSUAMI_API
bool mitsuami_set_context_menu(uint32_t id,
                               const struct MitsuamiMenuEntry *entries,
                               size_t count);

/**
 * Builds the node's context menu as the platform opens it, for a menu
 * that depends on what's selected or under the pointer then (a table's
 * rows): `build(user, node)` calls `mitsuami_set_context_menu` on the
 * node, and that's the menu shown. It's called from the platform's own
 * event (a right-click), outside any other call. Null: the menu is the
 * one set, as before.
 */
MITSUAMI_API
bool mitsuami_set_context_menu_on_open(uint32_t id,
                                       void (*build)(void*, uint32_t),
                                       void *user);

/**
 * Builds a menu button's menu as the platform opens it, as
 * [`mitsuami_set_context_menu_on_open`] does a context menu:
 * `build(user, node)` calls `mitsuami_set_menu` on the node.
 */
MITSUAMI_API
bool mitsuami_set_menu_on_open(uint32_t id,
                               void (*build)(void*, uint32_t),
                               void *user);

/**
 * A menu button's or split button's menu, as a context menu's entries. Choosing an item
 * reports `MenuItem` on the node.
 *
 * # Safety
 * As [`mitsuami_set_context_menu`]'s.
 */
MITSUAMI_API
bool mitsuami_set_menu(uint32_t id,
                       const struct MitsuamiMenuEntry *entries,
                       size_t count);

/**
 * The app's menu bar: its menus are the top-level submenus of `entries`
 * (each a `SubmenuStart`, its entries, a `SubmenuEnd`). The platform
 * shows it as its menu bar (macOS's, with the roles' items in the app
 * menu) or as it shows an app's menus; `chosen(user, id)` gets the item
 * chosen, by a click or its shortcut. Set again to change it.
 *
 * # Safety
 * As [`mitsuami_set_menu`] says.
 */
MITSUAMI_API
bool mitsuami_set_menu_bar(const struct MitsuamiMenuEntry *entries,
                           size_t count,
                           void (*chosen)(void*, uint32_t),
                           void *user);

/**
 * A window's own menus, as [`mitsuami_set_menu_bar`]'s: shown with the
 * app's, and only in that window where each window has its menus
 * (Windows, GNOME, KDE); on macOS in the bar while it's the main window.
 * Set again to change them.
 *
 * # Safety
 * As [`mitsuami_set_menu`] says.
 */
MITSUAMI_API
bool mitsuami_set_window_menu_bar(uint32_t window,
                                  const struct MitsuamiMenuEntry *entries,
                                  size_t count,
                                  void (*chosen)(void*, uint32_t),
                                  void *user);

/**
 * Lets a container take files and folders dropped on it from the
 * platform's file manager: `folders`, and files with these extensions
 * (without the dot), or any file if `any_file`. Nothing taken: none.
 * It reports `DropHover` and `FilesDropped`.
 *
 * # Safety
 * `extensions` points to `count` strings.
 */
MITSUAMI_API
bool mitsuami_set_file_drop(uint32_t id,
                            bool folders,
                            bool any_file,
                            const struct MitsuamiStr *extensions,
                            size_t count);

/**
 * Sets a colour: `semantic` is one of the platform's own, which follow
 * dark mode, high contrast and the accent (`Label`, `SecondaryLabel`,
 * `Accent`, `Separator`, `ControlBackground`, `WindowBackground`, `Error`,
 * `Warning`, `Success`: 0 to 8; `Placeholder`: 10; `OnAccent`: 11), or 9 for the fixed
 * `r`, `g`, `b`, `a`.
 */
MITSUAMI_API
bool mitsuami_set_color(uint32_t id,
                        uint32_t prop,
                        uint32_t semantic,
                        uint8_t r,
                        uint8_t g,
                        uint8_t b,
                        uint8_t a);

/**
 * # Safety
 * `values` points to `count` strings.
 */
MITSUAMI_API
bool mitsuami_set_strings(uint32_t id,
                          uint32_t prop,
                          const struct MitsuamiStr *values,
                          size_t count);

/**
 * What a search field suggests for its text: `count` titles, and as many
 * details (an empty one is none), shown under it as its platform shows a
 * field's suggestions. None: no list. Picking one reports
 * `SuggestionChosen` with its index.
 *
 * # Safety
 * `titles` and `details` each point to `count` strings.
 */
MITSUAMI_API
bool mitsuami_set_suggestions(uint32_t id,
                              const struct MitsuamiStr *titles,
                              const struct MitsuamiStr *details,
                              size_t count);

/**
 * Sets an index; a negative one is none.
 */
MITSUAMI_API bool mitsuami_set_index(uint32_t id, uint32_t prop, ptrdiff_t index);

/**
 * Sets one of a node's `MitsuamiEnumProp`s to one of that prop's
 * values, as its enum numbers them.
 */
MITSUAMI_API bool mitsuami_set_enum(uint32_t id, uint32_t prop, uint32_t value);

/**
 * Makes the node read out as `role` (a `MitsuamiRole`) to assistive
 * technology, in place of what its widget is; negative goes back to the
 * widget's own.
 */
MITSUAMI_API bool mitsuami_set_a11y_role(uint32_t id, int32_t role);

/**
 * Names the node by another's text, as a label beside a field does: what
 * assistive technology reads as its name. 0 takes it away.
 */
MITSUAMI_API bool mitsuami_set_a11y_labelled_by(uint32_t id, uint32_t label);

/**
 * Brings the window `id` is in (or the window `id` is) forward, at the
 * next commit.
 */
MITSUAMI_API bool mitsuami_present(uint32_t id);

/**
 * Centres a window on its screen's work area, as `Placement` centred does
 * when it opens. Where the platform places windows itself (Wayland, GTK),
 * it stays where it is.
 */
MITSUAMI_API bool mitsuami_centre_window(uint32_t window);

/**
 * The size, in points, of the work area (the screen less its bars and
 * docks) of the screen `window` is on, or with 0 the one a new window
 * opens on, into `size` (width, height). False if the platform can't
 * tell.
 *
 * # Safety
 * `size` points to two floats.
 */
MITSUAMI_API bool mitsuami_work_area(uint32_t window, float *size);

/**
 * The control with keyboard focus in `window`; 0 if none.
 */
MITSUAMI_API uint32_t mitsuami_focused(uint32_t window);

/**
 * Moves a control ahead in the Tab order: controls with a tab index come
 * first, lowest first, then the rest in tree order. A negative `index`
 * takes it out again.
 */
MITSUAMI_API bool mitsuami_set_tab_index(uint32_t id, int32_t index);

/**
 * Scrolls every enclosing scroll view, list and table just enough to
 * show the node.
 */
MITSUAMI_API bool mitsuami_scroll_into_view(uint32_t id);

/**
 * A scroll view's, list's or table's scroll offset, into `offset` (x, y).
 * False for other nodes.
 *
 * # Safety
 * `offset` points to two floats.
 */
MITSUAMI_API bool mitsuami_scroll_offset(uint32_t id, float *offset);

/**
 * The part of the node that shows, in window coordinates, into `rect`
 * (x, y, width, height): its frame clipped by every enclosing scroll
 * view and by the window. False if none of it shows.
 *
 * # Safety
 * `rect` points to four floats.
 */
MITSUAMI_API bool mitsuami_visible_rect(uint32_t id, float *rect);

/**
 * Whether node `id` exists: made, and not destroyed.
 */
MITSUAMI_API bool mitsuami_exists(uint32_t id);

/**
 * The node's parent; 0 for a window, a node in no tree, or no node.
 */
MITSUAMI_API uint32_t mitsuami_parent(uint32_t id);

/**
 * The node's children, in order: up to `capacity` of them into
 * `children`. Returns how many it has, which may be more: call again with
 * room for them all.
 *
 * # Safety
 * `children` points to room for `capacity` ids, or is null with 0.
 */
MITSUAMI_API size_t mitsuami_children(uint32_t id, uint32_t *children, size_t capacity);

/**
 * A sidebar's items, in sections, in order. Set again when they change:
 * the chosen index stays as it was, so set it too if the item moved.
 *
 * # Safety
 * `sections` points to `count` sections, each to its `count` items, with
 * strings as [`string`] says and menus as `mitsuami_set_context_menu`'s.
 */
MITSUAMI_API
bool mitsuami_sidebar_set_sections(uint32_t id,
                                   const struct MitsuamiSidebarSection *sections,
                                   size_t count);

/**
 * Calls `callback(user, id, width, height)` with a node's size after each
 * layout that changes it, and now: a container query, as `use_size` is.
 * For a window, its content's size, as `use_viewport` is. Zero until its
 * first layout. Returns the observer, never 0, which goes with the node or
 * with `mitsuami_unobserve`; 0 if it fails.
 */
MITSUAMI_API uint64_t mitsuami_observe_size(uint32_t id, void (*callback)(void*,
                                                                          uint32_t,
                                                                          float,
                                                                          float), void *user);

/**
 * Stops an observer (`mitsuami_observe_size`,
 * `mitsuami_on_language_changed`): its callback isn't called again. False
 * if it's gone already.
 */
MITSUAMI_API bool mitsuami_unobserve(uint64_t observer);

/**
 * Hides a node, or shows it again: it takes no room while hidden, and
 * keeps its layout for when it's back.
 */
MITSUAMI_API bool mitsuami_set_hidden(uint32_t id, bool hidden);

/**
 * A node's frame as last laid out, relative to its native parent: x, y,
 * width and height in `out`. A node not laid out yet is at zero, so
 * read it once layout has run (a posted callback, after the change that
 * made it).
 *
 * # Safety
 * `out` is valid for four writes.
 */
MITSUAMI_API bool mitsuami_frame(uint32_t id, float *out);

/**
 * A container's direction: 0 a column (the default), 1 a row.
 */
MITSUAMI_API bool mitsuami_set_direction(uint32_t id, bool row);

/**
 * The space between a container's children.
 */
MITSUAMI_API bool mitsuami_set_gap(uint32_t id, struct MitsuamiLength gap);

/**
 * The space between a grid's rows and between its columns, or a wrapping
 * row's lines and its children: CSS's `row-gap` and `column-gap`.
 */
MITSUAMI_API
bool mitsuami_set_gaps(uint32_t id,
                       struct MitsuamiLength row,
                       struct MitsuamiLength column);

/**
 * Padding, with start and end following the text's direction.
 */
MITSUAMI_API
bool mitsuami_set_padding(uint32_t id,
                          struct MitsuamiLength top,
                          struct MitsuamiLength end,
                          struct MitsuamiLength bottom,
                          struct MitsuamiLength start);

/**
 * Takes a node out of its container's flow, placed by its insets from the
 * container's edges (auto: not placed by that edge), over the nodes in it
 * (a drawn backdrop behind a label, say); `absolute` false puts it back.
 */
MITSUAMI_API
bool mitsuami_set_position(uint32_t id,
                           bool absolute,
                           struct MitsuamiLength top,
                           struct MitsuamiLength end,
                           struct MitsuamiLength bottom,
                           struct MitsuamiLength start);

/**
 * Room kept around a node, outside it: top, end, bottom, start (end and
 * start follow the text direction).
 */
MITSUAMI_API
bool mitsuami_set_margin(uint32_t id,
                         struct MitsuamiLength top,
                         struct MitsuamiLength end,
                         struct MitsuamiLength bottom,
                         struct MitsuamiLength start);

/**
 * The least size the layout gives a node; auto: none.
 */
MITSUAMI_API
bool mitsuami_set_min_size(uint32_t id,
                           struct MitsuamiLength width,
                           struct MitsuamiLength height);

/**
 * The most size the layout gives a node; auto: none.
 */
MITSUAMI_API
bool mitsuami_set_max_size(uint32_t id,
                           struct MitsuamiLength width,
                           struct MitsuamiLength height);

/**
 * The size the layout gives a node; auto: its content's.
 */
MITSUAMI_API
bool mitsuami_set_size(uint32_t id,
                       struct MitsuamiLength width,
                       struct MitsuamiLength height);

/**
 * How much of its container's free room, along the container's axis, a
 * node takes, against its siblings' grow; 0, the default: none.
 */
MITSUAMI_API bool mitsuami_set_grow(uint32_t id, float grow);

/**
 * A container's grid rows (`mitsuami_set_grid_columns` for its columns),
 * which make it a grid.
 *
 * # Safety
 * `rows` points to `count` tracks.
 */
MITSUAMI_API
bool mitsuami_set_grid_rows(uint32_t id,
                            const struct MitsuamiTrack *rows,
                            size_t count);

/**
 * A container's grid columns, which make it a grid.
 *
 * # Safety
 * `columns` points to `count` tracks.
 */
MITSUAMI_API
bool mitsuami_set_grid_columns(uint32_t id,
                               const struct MitsuamiTrack *columns,
                               size_t count);

/**
 * Where a node's size starts before its container shares out the room
 * left or takes back what's missing (CSS's `flex-basis`): `Auto`, its own
 * size, by default; 0 for nodes that share the room by `grow` alone.
 */
MITSUAMI_API bool mitsuami_set_basis(uint32_t id, struct MitsuamiLength basis);

/**
 * A container's children go on to another line (a row's) or column (a
 * column's) when they don't fit, as chips and tags do.
 */
MITSUAMI_API bool mitsuami_set_wrap(uint32_t id, bool wrap);

/**
 * How much a node gives up when its container's children don't fit,
 * against the others (weighted by their sizes, as CSS's `flex-shrink`);
 * 1 by default, 0 never.
 */
MITSUAMI_API bool mitsuami_set_shrink(uint32_t id, float shrink);

/**
 * How a container aligns its children across its direction: 0 unset,
 * then `Start`, `End`, `Center`, `Stretch`, `Baseline`.
 */
MITSUAMI_API bool mitsuami_set_align_items(uint32_t id, uint32_t align_items);

/**
 * How a node aligns itself in its container, over the container's
 * `align_items`: as for that.
 */
MITSUAMI_API bool mitsuami_set_align_self(uint32_t id, uint32_t align_self);

/**
 * How a container spreads its children along its direction: 0 unset, then
 * `Start`, `End`, `Center`, `Stretch`, `SpaceBetween`, `SpaceAround`,
 * `SpaceEvenly`.
 */
MITSUAMI_API bool mitsuami_set_justify(uint32_t id, uint32_t justify);

/**
 * A GPU surface's native handles, from any thread; they stay valid until
 * `mitsuami_surface_release`, even after the widget is gone. False if the
 * handle is unknown or the platform's is none of these (a headless one).
 *
 * # Safety
 * `out` is valid for a write.
 */
MITSUAMI_API bool mitsuami_surface_handles(uint64_t id, struct MitsuamiSurfaceHandles *out);

/**
 * A GPU surface's size in pixels, and its scale (pixels to a point), into
 * `out` (width, height, scale), from any thread: a render thread reads it
 * before each frame. False if the handle is unknown.
 *
 * # Safety
 * `out` holds three floats.
 */
MITSUAMI_API bool mitsuami_surface_size(uint64_t id, float *out);

/**
 * Lets a GPU surface's handle go, once the app's GPU surface on it is
 * gone: the native surface lives until then. Any thread.
 */
MITSUAMI_API bool mitsuami_surface_release(uint64_t id);

/**
 * Makes a table: the platform's own table control, rows of cells under
 * these column headers, which builds cells (with `build_cell`) only for
 * the rows it shows. Its rows, selection and selection mode are set as a
 * list's, with the `mitsuami_list_*` functions. With sortable columns, it
 * starts sorted by the first, ascending (`mitsuami_table_set_sort`).
 *
 * # Safety
 * `columns` points to `count` columns, their titles as [`string`] says.
 */
MITSUAMI_API
uint32_t mitsuami_create_table(struct MitsuamiTableCallbacks callbacks,
                               const struct MitsuamiTableColumn *columns,
                               size_t count);

/**
 * Shows the table sorted by a sortable column, descending if
 * `descending`; not reported back as the user's.
 */
MITSUAMI_API bool mitsuami_table_set_sort(uint32_t id, size_t column, bool descending);

/**
 * Calls `callback(user)` on the UI thread after `ms` milliseconds, and
 * again every `ms` while `repeat`, until `mitsuami_cancel_timer`: what a
 * C app has in place of mitsuami's `sleep` in a task. Returns the timer,
 * never 0; 0 if it fails.
 */
MITSUAMI_API
uint64_t mitsuami_set_timer(uint32_t ms,
                            bool repeat,
                            void (*callback)(void*),
                            void *user);

/**
 * Stops a timer: its callback isn't called again. False if it has
 * already fired (one that doesn't repeat) or was cancelled.
 */
MITSUAMI_API bool mitsuami_cancel_timer(uint64_t timer);

/**
 * Makes a tree: the platform's own tree control, which builds rows (with
 * `build_row`) only as it shows them, and shows a node's children while
 * it's open. Rows are keyed by strings, unique in the tree. Selection,
 * activation and scrolling are the list functions'. It selects one row at
 * a time until its `SelectionMode` says otherwise.
 */
MITSUAMI_API uint32_t mitsuami_create_tree(struct MitsuamiTreeCallbacks callbacks);

/**
 * The tree's nodes: every node the caller has, each with its parent's
 * key, in order within its parent. Only the children of open nodes show.
 *
 * # Safety
 * `nodes` points to `count` nodes, their strings as [`string`] says.
 */
MITSUAMI_API
bool mitsuami_tree_set_nodes(uint32_t id,
                             const struct MitsuamiTreeNode *nodes,
                             size_t count);

/**
 * Opens the rows with these keys, and closes the others. A key of a node
 * in a closed one opens it once that shows.
 *
 * # Safety
 * `keys` points to `count` strings.
 */
MITSUAMI_API
bool mitsuami_tree_set_expanded(uint32_t id,
                                const struct MitsuamiStr *keys,
                                size_t count);

/**
 * The rows whose children are being read, as a folder on a network share
 * opening: the platform's spinner shows where their disclosure is, until
 * the caller sets them again without it.
 *
 * # Safety
 * `keys` points to `count` strings.
 */
MITSUAMI_API
bool mitsuami_tree_set_loading(uint32_t id,
                               const struct MitsuamiStr *keys,
                               size_t count);

/**
 * How many rows are open; `mitsuami_tree_expanded_key` gives each.
 */
MITSUAMI_API size_t mitsuami_tree_expanded_count(uint32_t id);

/**
 * The key of the `index`th open row: its length, with `*ptr` set to its
 * bytes, valid until the open rows change.
 *
 * # Safety
 * `ptr` is valid for a write.
 */
MITSUAMI_API size_t mitsuami_tree_expanded_key(uint32_t id, size_t index, const uint8_t **ptr);

#ifdef __cplusplus
}  // extern "C"
#endif  // __cplusplus

/* Helpers for C callers: not part of the ABI. */

#ifdef __cplusplus
extern "C" {
#define MITSUAMI_INLINE inline
#else
#define MITSUAMI_INLINE static inline
#endif

/* A NUL-terminated string as mitsuami takes them. */
MITSUAMI_INLINE MitsuamiStr mitsuami_str(const char *s)
{
    size_t n = 0;
    if (s)
        while (s[n])
            ++n;
    MitsuamiStr out = {(const uint8_t *)s, n};
    return out;
}

/* No length: the layout decides. */
MITSUAMI_INLINE MitsuamiLength mitsuami_auto(void)
{
    MitsuamiLength l = {0, 0};
    return l;
}

/* A length in points (logical pixels). */
MITSUAMI_INLINE MitsuamiLength mitsuami_px(float points)
{
    MitsuamiLength l = {1, points};
    return l;
}

/* The platform's spacing: none, xs, sm, md, lg, xl, indent (0 to 6). */
MITSUAMI_INLINE MitsuamiLength mitsuami_spacing(unsigned token)
{
    MitsuamiLength l = {2, (float)token};
    return l;
}

/* A percentage of the container's size. */
MITSUAMI_INLINE MitsuamiLength mitsuami_percent(float percent)
{
    MitsuamiLength l = {3, percent};
    return l;
}

/* The content's natural size: a list as high as its rows. */
MITSUAMI_INLINE MitsuamiLength mitsuami_max_content(void)
{
    MitsuamiLength l = {6, 0};
    return l;
}

/* A fraction of a grid's free space: grid tracks only. */
MITSUAMI_INLINE MitsuamiLength mitsuami_fr(float fraction)
{
    MitsuamiLength l = {7, fraction};
    return l;
}

/* A grid track of one length: `mitsuami_fr(1)`, `mitsuami_max_content()`. */
MITSUAMI_INLINE MitsuamiTrack mitsuami_track(MitsuamiLength length)
{
    MitsuamiTrack t = {length, length};
    return t;
}

/* `mitsuami_set_text` with a NUL-terminated string. */
MITSUAMI_INLINE bool mitsuami_set_text_c(uint32_t id, uint32_t prop, const char *value)
{
    MitsuamiStr s = mitsuami_str(value);
    return mitsuami_set_text(id, prop, s.ptr, s.len);
}

#ifdef __cplusplus
}
#endif

#endif /* MITSUAMI_H */
