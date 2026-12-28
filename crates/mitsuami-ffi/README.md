# mitsuami-ffi

**These are the raw bindings:** the `mimi*` C API, its header and
registry generated from this crate's source. It's the ABI every other
language binds, complete and checked, and wordier than a person wants to
write. Writing an app in C or C++, use
[libmitsuami](https://github.com/Roboport-Tecnologia/libmitsuami)
instead: it builds this crate as one shared library, packaged for CMake,
Meson, pkg-config and make, with C and C++ wrappers over these calls
(`mitsuami_helpers.h`, `mitsuami.hpp`). Bindings for other languages
start from it too: [mitsuamia](https://github.com/Roboport-Tecnologia/mitsuamia)
(C#), [pymitsuami](https://github.com/Roboport-Tecnologia/pymitsuami)
(Python) and [gomitsuami](https://github.com/Roboport-Tecnologia/gomitsuami)
(Go) bind libmitsuami's library and generate their wrappers from the
registry below. Read on to write a binding, or a plug-in.

mitsuami's C API, for C and for bindings to other languages. It's designed
after Vulkan's and OpenXR's (`DESIGN.md` says how and why): an instance runs
the app, nodes are typed handles, every call returns a `MimiResult`, and
everything that happens comes back as an event carrying the app's own data.
The header is `include/mitsuami/mitsuami.h`. Beside it,
`registry/mimi.xml` describes the whole API for generating bindings in any
language, laid out as OpenXR's `xr.xml`: every type, enum, struct (which
structs chain on which, which members are arrays of which length, which
may be NULL) and command (its parameters, the result codes it can return,
whether any thread may call it). Both are generated from this crate's
source by mitsuami-ffi-gen, which `tests/header.rs` runs: it fails when
either is stale (`MITSUAMI_UPDATE_SNAPSHOTS=1` rewrites them), and
generates an extension's header and registry fragment the same way. The
header has a `PFN_` type for every function, for
`mimiGetInstanceProcAddr`.

## Rules

- **Names.** Functions are `mimi*`, types `Mimi*`, constants and macros
  `MIMI_*`. Verbs come first: `mimiCreateNode`, `mimiSetTextProperty`.
- **Results.** Every call that can fail returns a `MimiResult`: negative
  codes failed and changed nothing (`MIMI_FAILED(r)`), `MIMI_SUCCESS` and
  positive ones succeeded. `mimiResultToString` names a code. Why a call
  failed goes to the debug messenger: chain a
  `MimiDebugMessengerCreateInfo` on the instance's create info; without one,
  warnings and errors go to stderr.
- **The messenger** is what Vulkan's validation layers are, always on.
  Each message has a `messageId` that names what was found and never
  changes meaning (`MIMI-AppendChildren-parent-kind`), to silence one or
  assert on it, and the `node` it's about with its `nodeName`, which
  `mimiSetNodeDebugName` gives. Warnings are for what's allowed and
  probably a mistake: a node destroyed without ever being in a window, a
  node left out of every window when the run ends, a button assistive
  technology can't name (an image or icon without a name is decorative,
  as in Rust). At `VERBOSE`, every call (its handles
  and result) and every event is traced.
- **Nothing the app passes is undefined behaviour.** A NULL that can't be,
  a struct of the wrong `type`, an enum value out of range, a string that
  isn't UTF-8, a destroyed or made-up handle, a call on the wrong thread:
  each is an error code and a message.
- **Booleans** are `MimiBool32`: 0 is false and any other value true, as in
  C's own tests, so `flags & MASK` passes as it reads. The library only
  writes `MIMI_TRUE` or `MIMI_FALSE`.
- **Structs** start with `type` (`MIMI_TYPE_*`) and `next`. Chain the
  structs a call takes on `next`; a struct it doesn't take is an error.
  Write them with designated initializers: fields left out are zero, and
  every enum's 0 is its default. Enums that pick something (a kind, a
  property) start at 1, so a forgotten field fails instead of meaning the
  first one.
- **Handles.** `MimiInstance`, `MimiNode`, `MimiTimer`, `MimiRequest`,
  `MimiSurface` and `MimiCanvas`, each its own pointer type on 64-bit
  targets, `MIMI_NULL_HANDLE` for none. An id is never reused, in the
  process: a destroyed object's handle is `MIMI_ERROR_HANDLE_INVALID`,
  never another object.
- **Threads.** Every call is on the thread that made the instance (the
  main thread: macOS requires it), except those the registry marks
  `thread="any"` (`DESIGN.md` §11): posting (`mimiPostEvent`,
  `mimiPostCallback`), a GPU surface's acquiring, releasing and queries,
  `mimiIsExtensionEnabled`, `mimiIsInstanceThread`,
  `mimiSubmitDebugMessage`, and those that need
  no instance (`mimiGetApiVersion`, `mimiGetToolkit`,
  `mimiResultToString`, `mimiEnumerateInstanceExtensionProperties`,
  `mimiRegisterExtension`, `mimiLoadExtensionLibrary`). Others fail with
  `MIMI_ERROR_WRONG_THREAD`.
- **Strings** go in as UTF-8, NUL-terminated `const char *` (NULL is
  empty); paths are the platform's own bytes instead (on Unix as they
  are, on Windows WTF-8), marked so in their docs. Strings come out by
  the two-call idiom: called with a capacity of 0,
  a function says how much room it needs; called again with that, it fills
  the caller's buffer. Nothing the library returns is borrowed or needs
  freeing.
- **Events.** The instance's `pfnEventCallback` hears every event. Switch on
  `event->type` and cast to its struct (`MIMI_TYPE_EVENT_DATA_CLICKED`:
  `MimiEventDataClicked`). An event about a node starts as
  `MimiEventDataNodeHeader` does: the node, and the `userData` it was made
  with. `mimiGetEventNode` gives that for any event (`MIMI_NULL_HANDLE`
  for one about none), so an app that keeps an object per node can pass
  each event on to its object without a case per type; `mimiGetEventRequest`
  does the same for a request's answer. Strings in an event live until
  the callback returns. The callback and a node's `userData` are the
  app's: what makes controls for it (a plug-in, a wrapper library) hears
  through listeners of its own instead (`mimiAddNodeListener`,
  `mimiAddInstanceListener`, `mimiSetRequestListener`,
  `mimiSetTimerListener`, `mimiSetMenuListener`, `mimiPostCallback`).
- **Lifetimes.** A node's `userData` is the app's until the node is gone:
  every node that goes (destroyed by the app, with its parent, or with the
  instance's run) sends `MIMI_TYPE_EVENT_DATA_NODE_DESTROYED` with it, the
  last event that names it, after the call or turn that destroyed it. Free
  it there. A window the user asks to close stays until the app destroys
  it, unless it was made with `MIMI_WINDOW_CREATE_DESTROY_ON_CLOSE_BIT`.
- **Versions.** `MimiApplicationInfo.apiVersion` is the API the app was
  written for, `MIMI_CURRENT_API_VERSION`. The instance refuses another
  major, or a newer minor, with `MIMI_ERROR_API_VERSION_UNSUPPORTED`.

## A window with a button

`examples/counter.c`, checked to build warning-free as C99 and C11 with
GCC or Clang, and with MSVC in its default C, C11 and C17, and to have
nothing Clang's static analyzer finds:

```c
#include <mitsuami/mitsuami.h>
#include <stdio.h>

typedef struct App {
  MimiInstance instance;
  MimiNode label;
  unsigned clicks;
} App;

static void build(App* app) {
  MimiNode window, column, button;
  MimiWindowCreateInfo window_info = {
      .type = MIMI_TYPE_WINDOW_CREATE_INFO,
      .title = "Counter",
      .size = {320, 0},
      .sizing = MIMI_WINDOW_SIZING_FIT_CONTENT_HEIGHT,
  };
  mimiCreateWindow(app->instance, &window_info, &window);

  /* A column, laid out from the start: the layout is chained on. */
  MimiLayoutInfo layout = {
      .type = MIMI_TYPE_LAYOUT_INFO,
      .mask = MIMI_LAYOUT_GAP_BIT | MIMI_LAYOUT_PADDING_BIT,
      .gap = mimiLengthSpacing(MIMI_SPACING_MD),
      .padding = mimiEdgesAll(mimiLengthSpacing(MIMI_SPACING_LG)),
  };
  /* Each node is made in its parent, top-down. */
  MimiNodeCreateInfo column_info = {.type = MIMI_TYPE_NODE_CREATE_INFO,
                                    .next = &layout,
                                    .kind = MIMI_NODE_KIND_CONTAINER,
                                    .parent = window};
  mimiCreateNode(app->instance, &column_info, &column);

  MimiNodeCreateInfo label_info = {.type = MIMI_TYPE_NODE_CREATE_INFO,
                                   .kind = MIMI_NODE_KIND_TEXT,
                                   .parent = column,
                                   .text = "Not clicked yet"};
  mimiCreateNode(app->instance, &label_info, &app->label);

  /* Its events carry this, to tell it from other buttons. */
  MimiNodeCreateInfo button_info = {.type = MIMI_TYPE_NODE_CREATE_INFO,
                                    .kind = MIMI_NODE_KIND_BUTTON,
                                    .parent = column,
                                    .text = "Click me",
                                    .userData = "count"};
  mimiCreateNode(app->instance, &button_info, &button);
}

static void on_event(const MimiEventDataBaseHeader* event, void* userData) {
  App* app = userData;
  switch (event->type) {
    case MIMI_TYPE_EVENT_DATA_INSTANCE_READY:
      build(app);
      break;
    case MIMI_TYPE_EVENT_DATA_CLICKED: {
      char text[32];
      // snprintf is bounded; the analyzer asks for C11's snprintf_s, which is
      // optional, and glibc and macOS don't have it.
      // NOLINTNEXTLINE(clang-analyzer-security.insecureAPI.DeprecatedOrUnsafeBufferHandling)
      snprintf(text, sizeof text, "Clicked %u times", ++app->clicks);
      mimiSetTextProperty(app->label, MIMI_TEXT_PROPERTY_TEXT, text);
      break;
    }
    default:
      break;
  }
}

/* Why a call failed: the library says so here, while the call returns its
   code. */
static void on_message(MimiDebugMessageSeverityFlags severity,
                       const MimiDebugMessengerCallbackData* data,
                       void* userData) {
  (void)severity;
  (void)userData;
  fputs("mitsuami: ", stderr);
  fputs(data->functionName, stderr);
  fputs(": ", stderr);
  fputs(data->message, stderr);
  fputs("\n", stderr);
}

int main(void) {
  App app = {0};
  MimiDebugMessengerCreateInfo messenger = {
      .type = MIMI_TYPE_DEBUG_MESSENGER_CREATE_INFO,
      .pfnUserCallback = on_message,
  };
  MimiInstanceCreateInfo info = {
      .type = MIMI_TYPE_INSTANCE_CREATE_INFO,
      .next = &messenger,
      .applicationInfo = {.id = "com.example.Counter",
                          .name = "Counter",
                          .apiVersion = MIMI_CURRENT_API_VERSION},
      .pfnEventCallback = on_event,
      .userData = &app,
  };
  MimiResult result = mimiCreateInstance(&info, &app.instance);
  if (MIMI_SUCCEEDED(result)) result = mimiRunInstance(app.instance);
  mimiDestroyInstance(app.instance);
  if (MIMI_FAILED(result)) {
    char name[MIMI_MAX_RESULT_STRING_SIZE];
    mimiResultToString(result, name);
    fputs("mitsuami: ", stderr);
    fputs(name, stderr);
    fputs("\n", stderr);
    return 1;
  }
  return 0;
}
```

## What's there

Everything a Rust app can do, a C app can: the C API is kept at parity
with Rust's (`DESIGN.md` §14), but for what's Rust's by design,
the reactive layer and `view!`, which bindings build in their own
language over these calls.

**The instance.** `mimiCreateInstance` (the app's id, name and icon, one
instance per user session, running without windows, the debug messenger,
`MIMI_INSTANCE_CREATE_EMBEDDED_BIT` for a host that runs its own loop),
`mimiRunInstance`, `mimiPumpEvents` (embedded), `mimiRequestExit`,
`mimiDestroyInstance`, `mimiGetApiVersion`, `mimiGetToolkit` (which
toolkit the app runs on, as Rust's `platform!` arms name them),
`mimiEnumerateInstanceExtensionProperties`, `mimiResultToString`,
`mimiGetPlatformMetrics`, `mimiGetInstanceTime` (the clock its timers run
by, a test's own in a test), `MIMI_TYPE_EVENT_DATA_REOPENED`.

**Nodes and the tree.** `mimiCreateNode` by `MimiNodeKind`, its text, its
`parent` and a chained `MimiLayoutInfo` in one call; `mimiCreateWindow`,
`mimiCreateScrollView` (with its content); `mimiAppendChildren` (all or
none), `mimiInsertChild`, `mimiSetChildren` (a parent's whole list in
one call), `mimiDetachNode` (out of its tree, kept),
`mimiDestroyNode`, `mimiIsNodeValid`, `mimiGetParent`,
`mimiEnumerateChildren`, `mimiGetNodeKind`, `mimiGetNodeInstance`,
`mimiSetNodeUserData`, `mimiSetNodeDebugName`. The tree stays one the
platforms can show: only containers hold nodes, a scroll view one, a tab
view page containers, a window its content, toolbar items and one
sidebar. A `MIMI_NODE_KIND_FRAGMENT` groups nodes with no node of the
platform's: its children show among its parent's. Once a node is destroyed, nothing more is heard of it but its
`NODE_DESTROYED`.

**Properties**, by kind of value, each with its enum of what it sets:
`mimiSetTextProperty`, `mimiSetBoolProperty`, `mimiSetNumberProperty` (and
`mimiSetNumberRange`), `mimiSetEnumProperty` (its value of the enum the
property names: `MimiTextStyle`, `MimiButtonRole`…),
`mimiSetColorProperty` (the platform's colours, which follow dark mode, or
fixed ones), `mimiSetStringsProperty`, `mimiSetIndexProperty`, and
`mimiSetSuggestions`, `mimiSetKeys`, `mimiSetA11yRole`,
`mimiSetA11yLabelledBy`. Every one is read back by its getter
(`mimiGetTextProperty`… `mimiGetNumberRange`, `mimiGetSuggestionCount`,
`mimiGetKeys`, `mimiGetA11yRole`…), as it was set or as the platform
changed it. A slider's or number input's value stays within its range:
a range that leaves it out moves it in, with no change event. Colours are
made with `mimiColorSemantic` or `mimiColorRgba`.

**Layout.** `mimiSetLayout` changes the fields its `mask` names
(direction, wrapping, gaps, padding, margins, sizes, aspect ratio, grow
and shrink, alignment, position, a grid's tracks, a grid child's rows,
columns and place across its cell, display, line alignment, hidden)
and leaves the rest; `mimiGetLayout` and `mimiGetGridTracks` read it
back. `mimiGetNodeFrame` says where a node was laid out. Lengths are
points, the platform's spacings, percentages, font sizes (`em`, `rem`),
shares of the window (`vw`, `vh`, `vmin`, `vmax`), natural sizes, least
and most content, or grid fractions, each with a helper
(`mimiLengthPoints`, `mimiLengthSpacing`, `mimiLengthEm`,
`mimiLengthVw`, `mimiLengthFr`…).

**Windows.** `mimiSetWindowSize`, `mimiGetWindowSize`,
`mimiSetWindowMinSize`, `mimiGetWindowFrame` and `mimiSetWindowFrame`
(to restore where it was), `mimiPresentWindow`, `mimiCenterWindow`, `mimiGetWorkArea`,
`mimiSetWindowModal`, and the events of their closing, resizing, moving,
activation, full screen and maximizing.

**Focus, keys and scrolling.** `mimiFocusNode`, `mimiGetFocusedNode`,
`mimiSelectText`, `mimiSetTabIndex`, `mimiScrollTo`, `mimiScrollIntoView`,
`mimiGetScrollOffset`, `mimiGetVisibleRect`, the axes a scroll view
scrolls (`MIMI_ENUM_PROPERTY_SCROLL_AXES`), `mimiGetTextAreaInsets`,
`mimiKeyCodeToString`, `mimiCountGraphemes`.

**Images and icons.** `MIMI_TEXT_PROPERTY_IMAGE_FILE` for a file,
`mimiSetImagePixels` for RGBA8 in memory (copied, with a row pitch, so a
part of a larger image needs no copy), and `mimiSetVectorIcon` for an
icon or a button drawn from SVG path data in the text's colour.

**Lists, tables and trees.** Rows are the app's `uint64_t` keys. The
platform builds only the rows it shows: `pfnBuildRow` in the create info
gets the row's own container to fill (as `parent`), and a row the
platform lets go is destroyed, its nodes sending `NODE_DESTROYED`. During
it, calls that destroy nodes or change rows fail. `mimiCreateList` and
`mimiSetRows`, or a few rows in or out with `mimiInsertRows` and
`mimiRemoveRows` (which cost those rows, not the list's);
`mimiCreateTable`, with typed columns and `pfnBuildCell` for each cell,
`mimiSetTableSort` (`MIMI_SORT_ORDER_NONE` for none), `mimiGetTableSort`,
`mimiSetTableColumnTitle` and the `TABLE_SORT_CHANGED` event; `mimiCreateTree`, its rows given per parent
(`mimiSetTreeRoots`, `mimiSetTreeChildren`, as they're read), with
`mimiSetTreeRowLoading`, `mimiSetTreeExpanded`, `mimiGetTreeExpanded`
and the `TREE_ROW_EXPANDED_CHANGED` event; for any of the three,
`mimiSetRowSelection`, `mimiGetRowSelection`, `mimiScrollToRow` and
`mimiSetRowFiles`, the create info's `flags` (no row animations) and
`estimatedRowHeight`, and the events `ROW_SELECTION_CHANGED`,
`ROW_ACTIVATED` and `ROWS_MOVED` (where the create info's `moveFlags`
let rows be dragged).

**Drawn widgets.** `mimiCreateDrawn`: a control the app draws, at its
natural size (`mimiSetDrawnSize`), whenever the platform needs a frame or
`mimiRedraw` asks. `pfnDraw` gets a `MimiCanvas`, valid only while it runs,
and may make only `mimiCanvas*` calls: `mimiCanvasDrawRect`,
`mimiCanvasDrawEllipse` and `mimiCanvasDrawPath`, each filled or stroked.
Its role, label and value are any node's; it hears the pointer
(`DRAWN_POINTER`) and the accessibility actions its `actionFlags` take
(`DRAWN_ACTION`).

**GPU surfaces.** A `MIMI_NODE_KIND_GPU_SURFACE` node reports
`SURFACE_READY`, then `SURFACE_RESIZED`; `mimiAcquireSurface` gives any
thread a `MimiSurface` that keeps the native surface alive until
`mimiReleaseSurface`, and `mimiGetSurfaceSize` and
`mimiGetSurfacePlatform` read its size and which platform's it is. Its
native handles are each platform's surface extension's. With
`MIMI_BOOL_PROPERTY_TAKES_INPUT` it takes focus and reports keys (by
`MimiKeyCode`, with what they type under `TEXT_INPUT`), input methods'
text and compositions, the pointer, buttons and scrolls, each its own
`SURFACE_*` event; `POINTER_LOCK` and `KEYBOARD_GRAB` hold until the
platform ends them. Cursors: `MIMI_ENUM_PROPERTY_CURSOR`,
`mimiSetCursorImage`, and `mimiSetTextCursor` for the caret.

**Sidebars.** `mimiSetSidebarSections`: items (title, icon, subtitle, a
context menu each) in sections; `MIMI_INDEX_PROPERTY_SELECTED` counts
items across them, and `MIMI_TYPE_EVENT_DATA_SIDEBAR_ITEM_ACTIVATED` and
`…_SIDEBAR_SHOWN_CHANGED` report what the user does.

**Requests**, answered later by exactly one event each, carrying the
request's handle and `userData`. Each call's last argument, which may be
NULL, gets the `MimiRequest` handle, which ends with that answer.
`mimiCancelRequest` hurries the answer, as `MIMI_REQUEST_OUTCOME_CANCELLED`,
as the instance's end does for requests still waiting: `mimiShowAlert`,
`mimiShowOpenFileDialog`, `mimiShowSaveFileDialog`,
`mimiRequestClipboardText`, `mimiSetClipboardText`, `mimiLaunch`,
`mimiMoveToTrash`, `mimiShowNotification`, `mimiCaptureWindow`; and
`mimiWithdrawNotification`, `mimiShowFatalError`. `mimiGetEventRequest`
gives any answer's request, handle and `userData`.

**Timers and threads.** `mimiCreateTimer` (`MIMI_TYPE_EVENT_DATA_TIMER_FIRED`
until `mimiDestroyTimer`; `mimiGetTimerUserData`), and `mimiPostEvent`,
from any thread, for `MIMI_TYPE_EVENT_DATA_POSTED` on the instance's.

**Translations.** `mimiSetLocales` (Fluent), `mimiSetLanguage`,
`mimiGetLanguage`, `mimiTranslate`, and `MIMI_TYPE_EVENT_DATA_LANGUAGE_CHANGED`.
An extension's own Fluent files, apart from the app's and in its
language: `mimiSetExtensionLocales` and `mimiTranslateExtension`. Numbers
and dates outside messages, as the platform writes them:
`mimiFormatNumber` and `mimiFormatDateTime`.

**Menus.** `mimiSetMenu` (a context menu, a button's menu), `mimiSetMenuBar`
(the app's or a window's), `mimiSetTray` (its icon a file or bytes, with
a dark variant), `mimiRemoveTray`, `mimiGetTrayShown`. Items are plain,
checked or radio, separators and submenus; every chosen item is
`MIMI_TYPE_EVENT_DATA_MENU_ITEM_CHOSEN`, and a menu built as it opens is
set during `MIMI_TYPE_EVENT_DATA_MENU_OPENING`.

**Files and sizes.** `mimiSetFileDrop`, and `MIMI_BOOL_PROPERTY_REPORTS_SIZE`
for `MIMI_TYPE_EVENT_DATA_NODE_RESIZED`.

**Extensions.** An app lists those its library has with
`mimiEnumerateInstanceExtensionProperties` and enables the ones it needs
in its instance's create info; a function of one that isn't enabled is
`MIMI_ERROR_FUNCTION_UNSUPPORTED`. `mimiGetInstanceProcAddr` gives any
function by name, for bindings that load the library at run time and for
functions a library may not have. There are two kinds (`DESIGN.md` §10).

*In the library*, the core's own, which reach into the backends:
mitsuami-ffi-platform's, written with `mitsuami_ffi::extend` and listed
by the crate that makes the library
(`mitsuami_ffi::extensions![; mitsuami_ffi_platform::EXTENSIONS]`;
libmitsuami's is ours, as mitsuami-ffi alone isn't a shared library).
Each with its own header:

- Native views and tweaks, one per toolkit (`mimiGetToolkit` says which
  the app runs on):
  - `MIMI_ROP_gtk_native`;
  - `MIMI_ROP_qt_native`: QML (`mimiLoadQmlROP`), a property's setters
    and getters, and finding an object;
  - `MIMI_ROP_appkit_native`;
  - `MIMI_ROP_winui_native`: a XAML property set by name, resources
    merged, and the app-wide choices: the toolbar's and menu bar's
    places, where windows open, and the menu bar in full screen;
  - `MIMI_ROP_win32_native`: tweaks only.
- A GPU surface's handles: `MIMI_ROP_wayland_surface`, `_xlib_surface`,
  `_xcb_surface`, `_appkit_surface`, `_win32_surface`.
- `MIMI_ROP_testing`, for tests (below).

*Plug-ins*, every other: a library of its own, written against this API
alone and loaded by any library that has it, as `MIMI_ROP_extras`
(mitsuami-extras' widgets) and `MIMI_BTV_editor` (bemtvi's editor) are.
It exports `mimiExtensionMain`, gets every call through the lookup it's
given, and registers what it holds with `mimiRegisterExtension`. The
library loads the plug-ins in `MIMI_EXTENSION_PATH`'s folders and in
`mitsuami/extensions` beside itself before it first says which
extensions it has; an app loads one from elsewhere with
`mimiLoadExtensionLibrary`, before it makes its instance. What a plug-in needs beyond an
app's calls is here too: its own events (`mimiEmitEvent`), requests
(`mimiCreateRequest`, `mimiAnswerRequest`), the listeners above,
`mimiIsExtensionEnabled`, `mimiIsInstanceThread` (whether it's called on
the instance's thread), `mimiSubmitDebugMessage`, and
`pfnInstanceEnding` in its registration, called as an instance that
enabled it ends. One in Rust is written on mitsuami-sys, and
mitsuami-ffi-gen makes its header and registry fragment.

**Testing.** `MIMI_ROP_testing` is what the Rust test kit's locators do,
for a C test, on every platform. It finds nodes as the kit's queries do
(`mimiQueryNodesROP`: by role, visible text, accessible label or test
id), reads what assistive technology reads of them
(`mimiGetA11yStateROP`, `mimiGetA11yTextROP`), acts on them through the
platform's accessibility (`mimiPerformA11yActionROP`), gives them input
through the platform as the user does (`mimiPressKeyROP`,
`mimiTypeTextROP`, `mimiScrollByROP`, `mimiSetPointerOverROP`,
`mimiClickROP`, `mimiClickAtROP`, `mimiDoubleClickROP`,
`mimiDragFilesROP`, `mimiMoveRowsROP`), and asks a window to close
(`mimiRequestWindowCloseROP`). These are primitives, as the rest of the
API is: settling between steps, assertions that wait, and locators that
find their node again are the bindings' test helpers, over them.
