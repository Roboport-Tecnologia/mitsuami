# mitsuami's C API, version 1: design

The C ABI as it stands (`mitsuami_*`, 140 functions) grew page by page
with the C showcase. This is its replacement, designed as a whole before
the first release. It follows Vulkan's and OpenXR's conventions, which C
programmers and binding generators already know, and it's judged on two
things equally: a call is safe to get wrong (an error, never undefined
behaviour), and a call is pleasant to write.

What's wrong with the current ABI, and how each point is answered below:

| Problem today | Answer |
|---|---|
| Callback parameters are Rust `extern "C" fn`: passing `NULL` is undefined behaviour | Every function pointer is nullable (`Option`) in Rust; `NULL` means "none" where a callback is optional and `MIMI_ERROR_VALIDATION_FAILURE` where it's required (§7) |
| `void *user` kept with no way to know when to free it | Lifetimes are the object's, which the app ends; nodes destroyed implicitly report it in an event carrying their `userData` (§6, §7) |
| `NodeId` is a `u32` that wraps in release builds, breaking "ids are never reused" | 64-bit ids in the core, never reused (§3) |
| Callback tables and options passed by value; no struct can grow | Every struct starts with `type` and `next`; new fields come as new chained structs (§4) |
| `bool` plus a message that isn't NUL-terminated or cleared | `MimiResult` codes, and a debug messenger for messages (§5) |
| Ids, props and enums are bare integers; outputs are `float *` arrays | Typed handles, typed enums, `MimiExtent2Df`/`MimiRect2Df` (§3, §9) |
| Five lifetimes for returned strings | The two-call idiom, into the caller's buffer (§8) |
| Only `mitsuami_run`, which owns the thread | The same, plus an embedding mode where the host's loop pumps mitsuami (§6) |
| No version macros; the runtime version is mitsuami's, not the API's | `MIMI_MAKE_VERSION`, `MIMI_CURRENT_API_VERSION`, checked at instance creation (§10) |
| Prints to stderr | The debug messenger, as `VK_EXT_debug_utils` has it (§5) |

## 1. Naming

As Vulkan and OpenXR: the prefix is `mimi` (functions), `Mimi` (types),
`MIMI_` (constants and macros). Not `mi`: mimalloc, which C and Rust apps
link in widely, already defines `MI_*` macros, and a clash there is a
compile error in the host app.

- Functions: `mimiCreateInstance`, `mimiDestroyNode`, `mimiSetTextProperty`.
  Verbs come first: `Create`, `Destroy`, `Get`, `Set`, `Enumerate`, `Show`.
- Types: `MimiInstance`, `MimiNode`, `MimiWindowCreateInfo`, `MimiEventDataClicked`.
- Enums: `MimiNodeKind` with `MIMI_NODE_KIND_BUTTON`; structure types are
  `MIMI_TYPE_WINDOW_CREATE_INFO`, results `MIMI_ERROR_HANDLE_INVALID`.
- Fields are camelCase (`userData`, `capacityInput`), as OpenXR's are.
- Extension names: `MIMI_ROP_extras`, `MIMI_ROP_gtk_native`, with their
  functions, types and constants suffixed `ROP`. `ROP` is Roboport's
  vendor tag, as `NV` is NVIDIA's in Vulkan: Khronos' `KHR` (and `EXT`,
  for multi-vendor extensions) aren't ours to use.

The header is `mitsuami/mitsuami.h` (the core API) plus one header per
platform extension (`mitsuami/mitsuami_platform.h`, as
`openxr_platform.h`, which needs the platform's own headers only for the
extensions a file asks for by macro, e.g. `MIMI_USE_PLATFORM_GTK`).

## 2. Objects

| Handle | What it is | Made by | Ended by |
|---|---|---|---|
| `MimiInstance` | The app: its id, name, icon, the platform. One per process. | `mimiCreateInstance` | `mimiDestroyInstance` |
| `MimiNode` | A widget, a window included | `mimiCreateNode`, `mimiCreateWindow`, `mimiCreateList`… | `mimiDestroyNode` (and its subtree) |
| `MimiTimer` | A one-shot or repeating timer | `mimiCreateTimer` | `mimiDestroyTimer`, or a one-shot firing |
| `MimiSurface` | A GPU surface's native handles, any thread | `mimiAcquireSurface` | `mimiReleaseSurface` |

Every handle is a child of the instance. Destroying a parent destroys its
children: the instance everything, a node its subtree. As in OpenXR, the
library never ends a handle on its own: a window the user closes sends
`MIMI_TYPE_EVENT_DATA_WINDOW_CLOSE_REQUESTED`, and stays until the app
destroys it (or the app sets `MIMI_WINDOW_CREATE_DESTROY_ON_CLOSE_BIT`).

## 3. Handles

As OpenXR's `XR_DEFINE_HANDLE`:

```c
#if defined(__LP64__) || defined(_WIN64) || defined(__x86_64__) || defined(__aarch64__)
#define MIMI_DEFINE_HANDLE(object) typedef struct object##_T *object;
#else
#define MIMI_DEFINE_HANDLE(object) typedef uint64_t object;
#endif
#define MIMI_NULL_HANDLE 0
MIMI_DEFINE_HANDLE(MimiInstance)
MIMI_DEFINE_HANDLE(MimiNode)
```

On 64-bit targets each handle is its own pointer type, so passing a timer
where a node goes is a compile error, `if (!node)` works, and a debugger
shows the value. Under the pointer is an id, never a real address: the
core's ids become 64-bit and are never reused, so a stale handle is never
another object. A call with a destroyed handle returns
`MIMI_ERROR_HANDLE_INVALID`; it's never undefined behaviour.

## 4. Structs

Every struct the app passes in or gets back starts with:

```c
MimiStructureType type;   /* MIMI_TYPE_WINDOW_CREATE_INFO, ... */
const void *next;       /* NULL, or the next struct in the chain */
```

(`void *next` in structs the library fills.) A struct can't grow; a new
release adds a new struct the app chains on `next`. The library checks
`type` on every struct, so a struct of the wrong kind or an uninitialised
one is `MIMI_ERROR_VALIDATION_FAILURE`, not a crash. Writing one stays short
with C99's designated initialisers:

```c
MimiWindowCreateInfo info = {
    .type = MIMI_TYPE_WINDOW_CREATE_INFO,
    .title = "Counter",
    .size = {320, 0},
    .sizing = MIMI_WINDOW_SIZING_FIT_CONTENT_HEIGHT,
};
```

Fields the app leaves zero mean the default: every value enum's 0 is its
default (a text style's is `BODY`, a truncation's `END`), and every count
0 is none. Enums that pick something (a node kind, a property) start at 1,
so a field left out fails instead of meaning the first one. Where a zero
can't be a default, a mask says which fields to read: `MimiLayoutInfo`'s
shrink starts at 1, as flexbox's does, and a layout change sets only the
fields its mask names.

## 5. Results and messages

Every function that can fail returns `MimiResult`, an `int32_t`:

- `MIMI_SUCCESS` (0).
- Positive: succeeded, with something to know: `MIMI_EVENT_UNAVAILABLE`,
  `MIMI_TIMEOUT_EXPIRED`.
- Negative: failed, and changed nothing. `MIMI_ERROR_VALIDATION_FAILURE`
  (an argument is wrong), `MIMI_ERROR_HANDLE_INVALID`,
  `MIMI_ERROR_WRONG_THREAD`, `MIMI_ERROR_CALL_ORDER_INVALID`,
  `MIMI_ERROR_SIZE_INSUFFICIENT`, `MIMI_ERROR_FEATURE_UNSUPPORTED` (not on
  this platform), `MIMI_ERROR_EXTENSION_NOT_PRESENT`,
  `MIMI_ERROR_FUNCTION_UNSUPPORTED` (its extension wasn't enabled),
  `MIMI_ERROR_API_VERSION_UNSUPPORTED`, `MIMI_ERROR_LIMIT_REACHED`,
  `MIMI_ERROR_FILE_ACCESS_ERROR`, `MIMI_ERROR_RUNTIME_FAILURE`.

`MIMI_SUCCEEDED(r)`, `MIMI_FAILED(r)` and `MIMI_UNQUALIFIED_SUCCESS(r)` test them;
`mimiResultToString` names one.

Why it failed, in words, goes to the **debug messenger**: a callback the
app registers in the instance's create info (`MimiDebugMessengerCreateInfo`,
chained on `next`, so it hears errors made while creating the instance
too), with a severity, the function that failed, and a NUL-terminated
message. Without one, errors and warnings go to stderr, as now. This is
where everything the library has to say goes; it never prints otherwise.

Errors in how the API is used (a wrong handle, a bad argument, the wrong
thread) are programming mistakes: they fail with a code and a message and
change nothing, so an app can ignore the return of a setter it knows is
right and still hear the mistake in the messenger during development.

## 6. The instance and the loop

```c
MimiResult mimiCreateInstance(const MimiInstanceCreateInfo *info, MimiInstance *instance);
MimiResult mimiRunInstance(MimiInstance instance);           /* run mode */
MimiResult mimiPollEvent(MimiInstance instance, MimiEventDataBuffer *event);  /* embedding */
MimiResult mimiWaitEvents(MimiInstance instance, int64_t timeoutNs);         /* embedding */
MimiResult mimiRequestExit(MimiInstance instance);
MimiResult mimiDestroyInstance(MimiInstance instance);
```

`MimiInstanceCreateInfo` holds an `MimiApplicationInfo` (id, name, version,
the API version it was written for), the extensions to enable, the icon,
`flags` (`MIMI_INSTANCE_CREATE_SINGLE_INSTANCE_BIT`,
`MIMI_INSTANCE_CREATE_RUNS_WITHOUT_WINDOWS_BIT`), and how events arrive:

- **Run mode** (`pfnEventCallback` set): `mimiRunInstance` gives the thread to
  the platform's own loop until `mimiRequestExit` or the last window goes,
  and calls the callback with each event as it happens, inside the
  platform's nested loops too (a slider dragged on macOS updates as it
  moves). The first event is `MIMI_TYPE_EVENT_DATA_INSTANCE_READY`: build
  the windows there. This is the usual app.
- **Embedding mode** (no callback): the host owns the loop (a game
  engine's frame loop, an existing GTK or Qt app). `mimiWaitEvents` runs the
  platform's loop until something happens or the timeout passes, and
  `mimiPollEvent` takes the queued events one at a time, as SDL and GLFW do.
  Inside a platform's nested loop (menu tracking, a live resize on macOS)
  events wait until it ends. Not every backend can be pumped from outside:
  where one can't, `mimiCreateInstance` fails with
  `MIMI_ERROR_FEATURE_UNSUPPORTED` in this mode. Phase 5 below.

One instance per process; a second is `MIMI_ERROR_LIMIT_REACHED`. Every call
but a few (§11) is on the thread that made the instance.

## 7. Events, user data and callbacks

**Events.** Everything that happens comes as an event: a struct whose
`type` says which, starting with the common header.

```c
typedef struct MimiEventDataBaseHeader { MimiStructureType type; const void *next; } MimiEventDataBaseHeader;

typedef struct MimiEventDataClicked {
    MimiStructureType type; const void *next;
    MimiNode node;
    void *nodeUserData;
} MimiEventDataClicked;
```

The app switches on `type` and casts, as OpenXR apps do. Strings in events
are NUL-terminated and live until the callback returns (run mode) or the
next `mimiPollEvent` (embedding mode).

**User data.** Every create info has a `void *userData`, and every event
about an object carries it back (`nodeUserData`), so an app finds its own
state from the event without a table of its own, and without globals.
It's the app's until the object is gone:

- Destroyed by the app (`mimiDestroyNode`): when the call returns, the
  userData of the node and its whole subtree is free to release.
- So that apps needn't walk subtrees: every node destroyed sends
  `MIMI_TYPE_EVENT_DATA_NODE_DESTROYED` with its userData, the last event
  that names it. Freeing there is always right.

**One-shot requests** (alerts, open and save dialogs, the clipboard,
launching a file, the trash, notifications, captures) don't take
callbacks: the call takes a `userData`, returns at once, and its answer
comes later as one event (`MIMI_TYPE_EVENT_DATA_ALERT_ANSWERED`…) carrying
it. Exactly one answer always comes, `MIMI_REQUEST_OUTCOME_CANCELLED` if its
window was destroyed or the instance ends first, so the app can free what
it passed in that event.

**Timers** are objects: `mimiCreateTimer` (interval, repeating or not,
userData), `MIMI_TYPE_EVENT_DATA_TIMER_FIRED`, `mimiDestroyTimer`.
**Posting from other threads**: `mimiPostEvent(instance, userData)` queues
`MIMI_TYPE_EVENT_DATA_POSTED`; it's the one way back onto the UI thread.

**Callbacks** remain only where the library needs an answer synchronously,
during layout or drawing: building and releasing a virtual list's or
table's rows and cells, drawing a drawn widget, filling a menu as it
opens, a native view's creation, a platform tweak. Each is a
`PFN_mimi...` field in its object's create info, beside that object's
`userData`, which is passed to it. Optional ones may be `NULL`; required
ones are checked. Each says which `mimi*` calls it may make (a draw callback:
only `mimiCanvas*`), and other calls fail with
`MIMI_ERROR_CALL_ORDER_INVALID`.

## 8. Strings and arrays

- In: UTF-8, NUL-terminated `const char *`; `NULL` is the empty string.
  Arrays are a pointer and a `uint32_t` count.
- Out: OpenXR's two-call idiom:

  ```c
  MimiResult mimiGetLanguage(MimiInstance instance, uint32_t capacityInput, uint32_t *countOutput, char *buffer);
  ```

  Called with capacity 0, it sets `*countOutput` to the size needed (with
  the NUL); called with a buffer that size, it fills it. Too small is
  `MIMI_ERROR_SIZE_INSUFFICIENT`. Nothing the library returns is borrowed,
  and nothing needs freeing.

## 9. Nodes, props and layout

```c
MimiResult mimiCreateNode(MimiInstance instance, const MimiNodeCreateInfo *info, MimiNode *node);
```

`MimiNodeCreateInfo` has the kind, the `userData`, and `text`: a text's
text, a button's label, a field's value, a group's title, an icon's name
(an error for kinds without one). A `MimiLayoutInfo` chained on `next`
lays it out from the start, so most nodes take one call. Lists, tables,
trees, drawn widgets, scroll views, windows and native views have their
own create calls, as their create infos carry callbacks.

Props keep today's typed setters, since a UI changes props one at a time:
`mimiSetTextProperty(node, MIMI_TEXT_PROPERTY_LABEL, "Save")`,
`mimiSetBoolProperty`, `mimiSetNumberProperty`, `mimiSetEnumProperty`,
`mimiSetIndexProperty`, `mimiSetColorProperty`, `mimiSetStringsProperty`, each
taking its typed enum. An enum property's value is of the enum the
property names (`MIMI_ENUM_PROPERTY_BUTTON_ROLE` takes a `MimiButtonRole`),
passed as an `int32_t`. There are no getters: what the user changes comes
as events, and what the app set it knows.

Layout is one struct: `mimiSetLayout(node, const MimiLayoutInfo *)` sets the
fields its `mask` names (direction, wrapping, gaps, padding, margins,
sizes, basis, grow, shrink, alignment, position, grid tracks, hidden) and
leaves the rest, so a node's whole layout is one call and changing one
field is a short one; fields the mask leaves out aren't read. Lengths are
`MimiLength { MimiLengthUnit unit; float value; }`, made by the header's
inline `mimiLengthPoints`, `mimiLengthSpacing`, `mimiLengthPercent` and
`mimiLengthFr` (C++ has no compound literals, so not macros). Sizes and rects that come back are `MimiExtent2Df`, `MimiOffset2Df` and
`MimiRect2Df`, as OpenXR names them.

Children: `mimiAppendChildren(parent, count, children)` (one or many),
`mimiInsertChild`, `mimiEnumerateChildren` (two-call), `mimiGetParent`.

## 10. Versions and extensions

```c
#define MIMI_MAKE_VERSION(major, minor, patch) \
    ((((major) & 0xffffULL) << 48) | (((minor) & 0xffffULL) << 32) | ((patch) & 0xffffffffULL))
#define MIMI_CURRENT_API_VERSION MIMI_MAKE_VERSION(1, 0, 0)
#define MIMI_VERSION_MAJOR(v) ...
```

`MimiApplicationInfo.apiVersion` is the version the app was written against
(usually `MIMI_CURRENT_API_VERSION`). Instance creation fails with
`MIMI_ERROR_API_VERSION_UNSUPPORTED` if the library's major differs or its
minor is older. `mimiGetApiVersion` says which the library has. libmitsuami's
version, and so its soname, is the API version: 1.0.0 is `.so.1`.

Extensions are listed by `mimiEnumerateInstanceExtensionProperties` (two-call)
and enabled by name at instance creation:

- `MIMI_ROP_extras`: mitsuami-extras' widgets, in its own header.
- `MIMI_ROP_gtk_native`, `MIMI_ROP_appkit_native`, `MIMI_ROP_winui_native`,
  `MIMI_ROP_qt_native` (with QML): platform tweaks and native views,
  today's `mitsuami_set_native_tweak`, `mitsuami_create_native_view` and
  `mitsuami_qml_load`.
- The GPU surface's handles per platform (`MIMI_ROP_wayland_surface`…), as
  Vulkan's `VK_KHR_*_surface` are.

A function of an extension that wasn't enabled returns
`MIMI_ERROR_FUNCTION_UNSUPPORTED`. `mimiGetInstanceProcAddr` gives any
function by name, for bindings that load the library at run time.

## 11. Threads

Every call is on the instance's thread, except:
`mimiPostEvent`, `mimiAcquireSurface`, `mimiReleaseSurface` and the surface
queries (any thread), and `mimiResultToString`, `mimiGetApiVersion`,
`mimiEnumerateInstanceExtensionProperties` (any thread, no instance needed).
A call on another thread fails with `MIMI_ERROR_WRONG_THREAD`.

## 12. What it looks like

The counter, a window with a button that counts its clicks, is
`examples/counter.c`, and the README shows it. Its event callback:

```c
static void on_event(const MimiEventDataBaseHeader *event, void *userData)
{
    App *app = userData;
    switch (event->type) {
    case MIMI_TYPE_EVENT_DATA_INSTANCE_READY:
        build(app);
        break;
    case MIMI_TYPE_EVENT_DATA_CLICKED: {
        char text[32];
        snprintf(text, sizeof text, "Clicked %u times", ++app->clicks);
        mimiSetTextProperty(app->label, MIMI_TEXT_PROPERTY_TEXT, text);
        break;
    }
    default:
        break;
    }
}
```

The callback takes `userData` last, as Vulkan's callbacks do. No globals,
no casts to `uint8_t *`, no lengths, and the errors are codes.

## 12a. The registry

`registry/mimi.xml` is the API as data, laid out as OpenXR's `xr.xml`, for
generating bindings in any language: types, enums and bitmasks with their
values, handles with their parents, structs with their `type` values,
`structextends`, member lengths and optional members, function pointers,
and commands with their parameters (`len`, `optional`), `successcodes`,
`errorcodes` and, where any thread may call them, `thread="any"`.

Vulkan and OpenXR write their XML by hand and generate headers from it.
Here the Rust source is the truth: `tests/header.rs` parses it into one
model and writes both the header and the registry from that model, so
neither can drift. What C types can't say comes from `@` lines in the doc
comments (`@errors`, `@param … len=…`, `@extends`…), which the header
leaves out. Every command that returns a `MimiResult` must declare its
codes, and the random-call test fails if a command returns one its
`errorcodes` don't list. cbindgen derives its own header from the same
source, and the generator checks every struct and prototype against it.

## 13. What changes in the core (mitsuami 3.0)

- `NodeId` is 64-bit, its counter checked (it can't wrap in practice:
  2⁶⁴ nodes).
- An event's strings, and the events of nodes destroyed with a parent,
  reach the ABI (`NODE_DESTROYED` for each node of a subtree).
- One-shot services answer exactly once, `Cancelled` when their window or
  the app goes first.
- Embedding mode: backends that can be pumped from outside (`Ui::pump`, per
  backend; phase 5).
- `NodeId::raw` and anything else public that changes makes this
  mitsuami's 3.0.

## 14. Phases

Each ends with its tests passing headless and natively on GTK and
Kirigami, and a commit. The `mitsuami_*` functions stay beside the new
ones, in the same header, until phase 4 covers everything they do; then
mitsuami-extras and the C showcase move to the new API and the old one is
removed. Nothing is released, so nothing is deprecated first.

1. **Foundations** (done, 2026-12-12). Naming, handles, `MimiResult`, the
   messenger, structs with `type`/`next`, versions, the instance in run
   mode, events through the callback, nodes, properties, layout, children,
   windows, focus and scrolling. 64-bit ids in the core.
2. **Services as requests** (done, 2026-12-12). Alerts, dialogs,
   clipboard, launch, trash, notifications, captures, each answered once
   by an event (cancelled if the instance ends first); timers as handles
   (a repeating one's interval is at least 1 ms); posting from any thread;
   translations (the two-call strings); menus, the menu bar and the tray,
   with one `MENU_ITEM_CHOSEN` event and menus built as they open; file
   drops; size reports.
3. **Callback objects.** Lists, tables, trees, drawn widgets, sidebars,
   images and vector icons, GPU surfaces and their cursors.
4. **Extensions.** `MIMI_ROP_extras`, the platform ones, `mimiGetInstanceProcAddr`.
5. **Embedding mode.** `mimiPollEvent`/`mimiWaitEvents`, backend by backend.
