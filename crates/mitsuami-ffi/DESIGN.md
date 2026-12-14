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
| Only `mitsuami_run`, which owns the thread | The same, plus an embedded mode where the host's loop runs or pumps mitsuami (§6) |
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
  for multi-vendor extensions) aren't ours to use. Anyone who writes
  extensions registers a tag of their own (§10).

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
| `MimiRequest` | A one-shot request waiting for its answer (§7) | `mimiShowAlert`, `mimiRequestClipboardText`… | Its answer event |
| `MimiSurface` | A GPU surface's native handles, any thread | `mimiAcquireSurface` | `mimiReleaseSurface` |

Every handle is a child of the instance. Destroying a parent destroys its
children: the instance everything, a node its subtree. As in OpenXR, the
library never ends a handle on its own: a window the user closes sends
`MIMI_TYPE_EVENT_DATA_WINDOW_CLOSE_REQUESTED`, and stays until the app
destroys it (or the app sets `MIMI_WINDOW_CREATE_DESTROY_ON_CLOSE_BIT`).
A request is the exception, as it's one question: its handle ends with
the event that answers it, which names it.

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
core's ids become 64-bit and are never reused, in the process and not
only in one instance (node ids too, which the core counts across its
`Ui`s), so a stale handle is never another object, even the next
instance's. A call with a destroyed handle returns
`MIMI_ERROR_HANDLE_INVALID`; it's never undefined behaviour.

## 4. Structs

Every struct the app passes in or gets back starts with:

```c
MimiStructureType type;   /* MIMI_TYPE_WINDOW_CREATE_INFO, ... */
const void *next;       /* NULL, or the next struct in the chain */
```

(`void *next` in structs the library fills.) A struct the app allocates
can't grow; a new release adds a new struct the app chains on `next`
(§15 says what else may change, and what can't). The library checks
`type` on every struct, so a struct of the wrong kind or an uninitialised
one is `MIMI_ERROR_VALIDATION_FAILURE`, not a crash.

That includes the structs passed in arrays that describe something:
`MimiMenuItem`, `MimiAlertButton`, `MimiFileFilter`. Vulkan left `sType`
out of its array elements and had to ship `VkAttachmentDescription2`; a
menu item will want an icon one day. Only values that are complete by
definition go without: `MimiLength`, `MimiEdges`, `MimiTrack`, `MimiColor`,
`MimiExtent2Df`, `MimiOffset2Df`, `MimiRect2Df`, `MimiInsets` and
`MimiShortcut`, whose modifiers are a flags field
(`MIMI_SHORTCUT_MODIFIER_SHIFT_BIT`), so a new modifier is a new bit.

Writing a struct stays short with C99's designated initialisers:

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

A `MimiBool32` is false when 0 and true otherwise, as C's own tests are:
`mimiSetBoolProperty(node, property, flags & MASK)` does what it says. The
library only ever writes `MIMI_TRUE` or `MIMI_FALSE`.

## 5. Results and messages

Every function that can fail returns `MimiResult`, an `int32_t`:

- `MIMI_SUCCESS` (0).
- Positive: succeeded, with something to know: `MIMI_TIMEOUT_EXPIRED`
  (`mimiPumpEvents` waited and nothing happened).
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

The messenger is also what Vulkan's validation layers are there, without
the layers. Vulkan's drivers don't check, so checking is a component
loaded for development; here every call is checked always, as no call is
hot enough for it to cost, and there's nothing to load or intercept. What
the layers give beyond the checks, the messenger gives:

- **Message ids.** `MimiDebugMessengerCallbackData.messageId` names what
  was found (`"MIMI-SetTextProperty-kind"`; an extension's start with its
  own name), and never changes meaning, while the message's words may. An
  app silences one it knows about, and a test asserts on one, by id.
- **Names.** `mimiSetNodeDebugName(node, "save button")` names a node for
  messages only: the callback data carries the `node` a message is about
  and its `nodeName`, so a message says which widget, not node 4123.
- **Warnings**, for what's allowed and probably a mistake: nodes alive
  when the instance is destroyed, a node destroyed without ever being in
  a window, a property its platform ignores, a button no assistive
  technology can name (an image or icon without a name is decorative, as
  Rust's are). The call succeeds; the warning has an id
  like any message.
- **A trace.** At `VERBOSE`, every call with its handles and its result,
  and every event delivered, written from the one guard every function
  goes through: what a binding's author reads when a wrapper misbehaves.

A check runs only when something listens at its severity: a messenger
that asked for it, or stderr, which hears warnings and errors when
there's no messenger.

## 6. The instance and the loop

```c
MimiResult mimiCreateInstance(const MimiInstanceCreateInfo *info, MimiInstance *instance);
MimiResult mimiRunInstance(MimiInstance instance);                      /* run mode */
MimiResult mimiPumpEvents(MimiInstance instance, int64_t timeoutNs);    /* embedded */
MimiResult mimiRequestExit(MimiInstance instance);
MimiResult mimiDestroyInstance(MimiInstance instance);
```

`MimiInstanceCreateInfo` holds an `MimiApplicationInfo` (id, name, version,
the API version it was written for), the extensions to enable, the icon,
`flags` (`MIMI_INSTANCE_CREATE_SINGLE_INSTANCE_BIT`,
`MIMI_INSTANCE_CREATE_RUNS_WITHOUT_WINDOWS_BIT`,
`MIMI_INSTANCE_CREATE_EMBEDDED_BIT`) and `pfnEventCallback`, which is
required: events arrive one way, through it, as they happen. The first is
`MIMI_TYPE_EVENT_DATA_INSTANCE_READY`: build the windows there.

- **Run mode**: `mimiRunInstance` gives the thread to the platform's own
  loop until `mimiRequestExit` or the last window goes, and calls the
  callback with each event, inside the platform's nested loops too (a
  slider dragged on macOS updates as it moves). This is the usual app.
- **Embedded mode** (`MIMI_INSTANCE_CREATE_EMBEDDED_BIT`): the host owns
  the loop, and `mimiRunInstance` is `MIMI_ERROR_CALL_ORDER_INVALID`.
  - A host that runs the platform's own loop (an existing GTK, Qt or
    AppKit app) calls nothing more: the instance is ready once created,
    and the callback is called as the host's loop turns.
  - A host with a loop of its own (a game engine's frames) calls
    `mimiPumpEvents` in it: it turns the platform's loop until there's
    nothing left to do (`timeoutNs` 0), or waits that long for something
    first (`MIMI_TIMEOUT_EXPIRED` if nothing came; negative waits without
    end), calling the callback from inside, as `glfwPollEvents` does.
    A platform's nested loop (menu tracking, a live resize on macOS) keeps
    `mimiPumpEvents` from returning until it ends, and the callback is
    still called meanwhile. Where a backend can't be pumped from outside,
    `mimiPumpEvents` is `MIMI_ERROR_FEATURE_UNSUPPORTED`.
  - `INSTANCE_READY` comes on the loop's first turn, not inside
    `mimiCreateInstance`, and the windows made then show on that turn.
  - When the app is done (its last window closed, or `mimiRequestExit`)
    every node sends `NODE_DESTROYED`, then
    `MIMI_TYPE_EVENT_DATA_INSTANCE_ENDED` comes, the last event, and the
    host destroys the instance, in that callback if it likes. It may
    destroy it before, whenever it's done with it, though from the
    callback only then: elsewhere in it the platform is mid-turn. What's
    left ends as if the app had: the nodes go and the windows close.
  - The host's app is the instance: an embedded one isn't single
    instance, and its process names, its Qt application and style, and
    on macOS its activation policy, delegate and menu bar stay the
    host's. A Qt host's `QApplication` is used, not made.
  - GTK, Qt and AppKit start embedded and pump; WinUI's loop is its
    own app's
    (`Application::Start`), so there an embedded instance is
    `MIMI_ERROR_FEATURE_UNSUPPORTED` at `mimiCreateInstance`.

There's no queue to poll (SDL's `SDL_PollEvent`, OpenXR's `xrPollEvent`),
on purpose. Some events need their answer before the callback returns
(§7), which a queue can't give, and one delivery means one lifetime for
an event's strings and the same behaviour in every mode. A host that
wants a queue copies what it needs in the callback. Phase 5 below.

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
are NUL-terminated and live until the callback returns.

The header's enums are `int32_t`s with their values in an `enum`, not
`typedef enum`s as Vulkan's: an extension's values are `#define`s in its
own header, which can't add to the core's enum, and a `switch` over an
enum type warns at a value that isn't its own (`-Wswitch`, in `-Wall`),
so a switch over `type` with an extension's events didn't build with
`-Werror`. Each extension's header check switches over one of its values.

Every event about a node starts the same way, and that start has a name:

```c
typedef struct MimiEventDataNodeHeader {
    MimiStructureType type; const void *next;
    MimiNode node;
    void *nodeUserData;
} MimiEventDataNodeHeader;
```

`mimiGetEventNode(event, &header)` gives it, or `MIMI_NULL_HANDLE` in an
event that isn't about a node. So an app, or a binding, that keeps an
object per widget in `userData` sends every event to its object without a
case per event type, and only the object switches on `type`. It knows a
node event by its number: in the core's range and in each extension's
thousand (§10), node events are 101 to 199 and only they, which the
generator checks, so it needs no table and finds an extension's events
as it finds the core's.

Some events ask for an answer, which the app gives by a call before the
callback returns: `MIMI_TYPE_EVENT_DATA_MENU_OPENING` is answered with
`mimiSetMenu`, and the menu opens with what was set. Each such event says
so, and which calls answer it.

**User data.** Every create info has a `void *userData`, and every event
about an object carries it back (`nodeUserData`), so an app finds its own
state from the event without a table of its own, and without globals.
It's the app's until the object is gone:

- Destroyed by the app (`mimiDestroyNode`): when the call returns, the
  userData of the node and its whole subtree is free to release.
- So that apps needn't walk subtrees: every node destroyed sends
  `MIMI_TYPE_EVENT_DATA_NODE_DESTROYED` with its userData, the last event
  that names it. Freeing there is always right. Once a node is destroyed
  it's the only event about it: what its code queued that turn (a size,
  a row shown) is dropped, so a handler never gets a node it can't use.
  It carries the instance too, which a gone node can't be asked for.
- Nodes also end on their own (a window closed, a list's row let go), so
  an app keeping one (for a timer, a request's answer) asks
  `mimiIsNodeValid`, which tells the messenger nothing either way.

**One-shot requests** (alerts, open and save dialogs, the clipboard,
launching a file, the trash, notifications, captures) don't take
callbacks: the call takes a `userData`, returns at once, and its answer
comes later as one event (`MIMI_TYPE_EVENT_DATA_ALERT_ANSWERED`…) carrying
it. Exactly one answer always comes, `MIMI_REQUEST_OUTCOME_CANCELLED` if its
window was destroyed or the instance ends first, so the app can free what
it passed in that event.

Each of these calls ends with a `MimiRequest *request`, which may be
`NULL`: the handle of the request while it waits, which its answer event
carries too. `mimiCancelRequest(request)` takes down what it shows (an
alert, a dialog) or stops waiting for it (the clipboard), and the answer
still comes, as `CANCELLED`. After its answer a request's handle is
`MIMI_ERROR_HANDLE_INVALID`, like any handle that's gone.

Every answer starts as `MimiEventDataRequestHeader` does (`request`,
`userData`, `outcome`), and `mimiGetEventRequest(event, &header)` gives
it, or `MIMI_NULL_HANDLE` in an event that answers none, as
`mimiGetEventNode` gives a node: what keeps a handler per request (a
binding's awaitable) finds it without a case per answer. Answers are
numbered 200 to 299 in their range, the core's or an extension's, and
only they (the instance's other events are 300 on), and each call that
asks names its answer in the registry (`answer=`, from an `@answer` the
generator checks). An extension makes requests too, with
`mimiCreateRequest`, answered by its own events (§10).

**Timers** are objects: `mimiCreateTimer` (interval, repeating or not,
userData), `MIMI_TYPE_EVENT_DATA_TIMER_FIRED`, `mimiDestroyTimer`.
**Posting from other threads**: `mimiPostEvent(instance, userData)` queues
`MIMI_TYPE_EVENT_DATA_POSTED`; it's the one way back onto the UI thread.

**Callbacks** remain only where the library needs an answer synchronously,
during layout or drawing: building and releasing a virtual list's or
table's rows and cells, drawing a drawn widget, a native view's creation,
a platform tweak. (Filling a menu as it opens is an event with an answer,
above: it needs no data back but a call the app already has.) Each is a
`PFN_mimi...` field in its object's create info, beside that object's
`userData`, which is passed to it. Optional ones may be `NULL`; required
ones are checked. Each says which `mimi*` calls it may make (a draw callback:
only `mimiCanvas*`; a build callback: making nodes in its row and setting
their properties, never putting its list in it, destroying nodes or
turning the loop; a tweak and a native view's creation: none but a
platform's loader made for them, `mimiLoadQmlROP`, as the platform runs
them while it changes the tree), and other calls fail with
`MIMI_ERROR_CALL_ORDER_INVALID`. The container a build callback is given
stays its list's: it can't be destroyed or moved.

## 8. Strings and arrays

- In: UTF-8, NUL-terminated `const char *`; `NULL` is the empty string.
  Arrays are a pointer and a `uint32_t` count.
- Paths, both ways, are the platform's own encoding instead, not
  necessarily UTF-8: on Unix their bytes, on Windows WTF-8 (UTF-8 that
  may also carry the lone surrogates a UTF-16 name can hold), so every
  file the platform names reaches the app as it is and the app can name
  any. The registry marks them `path="true"`, for the wrappers to give a
  path type (`docs/paths-and-fatal-errors.md`). On macOS they're UTF-8
  anyway: APFS and HFS+ keep names in it, and AppKit holds paths as
  strings (a list's dragged files, `NSURL`s made from them), so the tests
  pass a name that isn't UTF-8 through AppKit only on the other Unixes.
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
(an error for kinds without one), and `parent`: `MIMI_NULL_HANDLE`, or
the node it's appended to as it's made. A `MimiLayoutInfo` chained on
`next` lays it out from the start, so most nodes take one call, and a tree
built top-down needs no `mimiAppendChildren`. Lists, tables, trees, drawn
widgets, scroll views, windows and native views have their own create
calls, as their create infos carry callbacks; all but a window's have
`parent` too.

Props keep today's typed setters, since a UI changes props one at a time:
`mimiSetTextProperty(node, MIMI_TEXT_PROPERTY_LABEL, "Save")`,
`mimiSetBoolProperty`, `mimiSetNumberProperty`, `mimiSetEnumProperty`,
`mimiSetIndexProperty`, `mimiSetColorProperty`, `mimiSetStringsProperty`, each
taking its typed enum. An enum property's value is of the enum the
property names (`MIMI_ENUM_PROPERTY_BUTTON_ROLE` takes a `MimiButtonRole`),
passed as an `int32_t`. There are no getters: what the user changes comes
as events, and what the app set it knows.

A property set on a kind of node that never takes it (a checkbox's
`CHECKED` on a text) is `MIMI_ERROR_VALIDATION_FAILURE`, as any wrong
argument is: mitsuami's Rust builders don't compile it, and C has only
this. It's not the same as a property a kind takes and one platform has
no use for, which is passed through, as everywhere in mitsuami, with §5's
warning. Which kinds take which is the core's to say (§13).

That `int32_t` is the one place the compiler can't check, so
libmitsuami's `mitsuami/mitsuami_helpers.h`, generated from the registry
(§12a), has a `static inline` setter per enum property that takes its
enum: `mimiSetButtonRole(node, MIMI_BUTTON_ROLE_CANCEL)`. They're C over
the ABI, not part of it: bindings generate their own from the same
registry. §12b has the rest of that header.

`mimiGetNodeInstance(node, &instance)` gives a node's instance, so
something handed only a node (a helper that makes a child in a parent, a
control made of others) needs no instance passed beside it.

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

### Extensions

Extensions are listed by `mimiEnumerateInstanceExtensionProperties` (two-call)
and enabled by name at instance creation. Ours:

- `MIMI_ROP_extras`: mitsuami-extras' widgets, in its own header and its
  own library: a plug-in (below).
- `MIMI_ROP_gtk_native`, `MIMI_ROP_appkit_native`, `MIMI_ROP_winui_native`,
  `MIMI_ROP_qt_native` (with QML): platform tweaks and native views,
  today's `mitsuami_set_native_tweak`, `mitsuami_create_native_view` and
  `mitsuami_qml_load`. Each is its toolkit's, and a library has the one
  it was built for, which `mimiGetToolkit` names (`MIMI_TOOLKIT_GTK`,
  `…_APPKIT`, `…_WINUI`, `…_QT`): a binding loading whatever library is
  installed asks it, where Rust picks with `platform!` as it builds.
- The GPU surface's handles per platform (`MIMI_ROP_wayland_surface`…), as
  Vulkan's `VK_KHR_*_surface` are.
- `MIMI_ROP_testing`, on every platform, for tests only: what the Rust
  test kit's locators do, for C. It finds nodes as the kit's queries do
  (by role, visible text, accessible label or test id), reads what
  assistive technology reads of them (role, state flags, frame, name,
  description, value), acts on them through the platform's
  accessibility, and gives them input through the platform as the user
  does (keys, typing, scrolling, the pointer over them, double clicks,
  clicks at a point in a drawn node, files dragged in, rows dragged by
  the app's keys); and it asks a window to close as its close button
  does. SourceGit's tests drive its app with it, where they reached into
  the bindings' internals. Snapshots stay the kit's: a C test compares
  what it reads, or captures a window (`mimiCaptureWindow`).

Anyone can write more, and ship it apart from the library:

**An extension is a library of its own: a plug-in.** Rust has no stable
ABI, and two copies of mitsuami can't share a `Ui`, so nothing written
against mitsuami's Rust API can be loaded beside it. What can is what's
written against this API, which is stable (§15): a plug-in is a client of
`mimi*`, as an app is, and makes its controls out of the nodes the API
has. It links no mitsuami and no library of ours; the app's library has
the one core. So an extension is built once and loaded by any library
that has the API, whichever its user installed, with no library rebuilt:
libmitsuami, `libmitsuami_extras`, `libmimi_btv`, each on its own.

What's in the library itself is the core and what reaches into the
backends: the platform extensions and the test kit's, in
mitsuami-ffi-platform, written with `mitsuami_ffi::extend` and listed by
the crate that makes the library (`mitsuami_ffi::extensions![;
mitsuami_ffi_platform::EXTENSIONS]`). That's ours alone now: a new kind
of node needs code in each backend, so it's a change to mitsuami, not an
extension.

**Loading.** A plug-in's library exports one function:

```c
MimiResult mimiExtensionMain(const MimiExtensionLoadInfo *loadInfo);
```

The library that loads it calls it once, with its own API version and a
lookup, `loadInfo->pfnGetProcAddr`, through which the plug-in gets every
`mimi*` function by name (with `MIMI_NULL_HANDLE`, all of the core's: it's
loaded before there's an instance). It links none of them, which is what
lets it work in a library that isn't called libmitsuami, and in a Rust
app with mitsuami-ffi linked in. It then registers what it holds:

```c
MimiResult mimiRegisterExtension(const MimiExtensionRegistrationInfo *registrationInfo);
```

with its name, version and number, the extensions it needs or uses, and
its functions by name. From then on it's listed, enabled by name
and found by `mimiGetInstanceProcAddr` as the library's own are. It's
refused if it was written against another major or a newer minor, or if
its name or number is taken. A plug-in stays loaded for the process.

The library loads the plug-ins in the folders of `MIMI_EXTENSION_PATH`,
then those in `mitsuami/extensions` beside itself (beside the program, if
the API is linked into it), before it first says which extensions it
has; an app loads one it ships elsewhere with
`mimiLoadExtensionLibrary(path)`. A plug-in's code runs, so the folders
are absolute ones: a relative entry of `MIMI_EXTENSION_PATH` is passed
over, and the library's own place comes from the system, never from the
folder the app was started in. On Unix a folder, and each library in it,
is the user's or root's and writable by its owner alone, or it's passed
over, with why on stderr; on Windows that's left to the folder's access
list. What an app loads itself, by path, is the app's to vouch for. So
installing an extension is putting a
file in a folder, and an app that needs one finds out as it always did:
it asks which there are and enables them, or fails cleanly with
`MIMI_ERROR_EXTENSION_NOT_PRESENT`.

**What a plug-in needs of the library**, beyond what an app does, is to
keep out of the app's way: a node's `userData` and the instance's one
callback are the app's.

- *Its nodes' events.* `mimiAddNodeListener(node, pfnListener, userData)`:
  a listener hears each event about a node before the app's callback
  does, `NODE_DESTROYED` last, with data of its own. As many as were
  added, in that order, gone with the node. It hears; it can't keep an
  event from the app. That's where a control's state lives and ends: a
  listener always hears its node's end, also when the instance is
  destroyed with the node still in a host's `Ui`.
- *What it asks for on its own account* is answered to it alone, as the
  app would get an event whose `userData` it doesn't know:
  `mimiSetRequestListener(request, …)` for a request's answer (a dialog,
  the clipboard), `mimiSetTimerListener(timer, …)` for a timer, and
  `mimiPostCallback(instance, pfnCallback, userData)` for the way back
  from its own threads.
- *Its own events* go to the app's callback with
  `mimiEmitEvent(instance, event)`, an event of its range; one about a
  node is heard by the node's listeners first and dropped once the node
  is gone, as the core's are.
- *Its requests*: `mimiCreateRequest` gives it a `MimiRequest` to hand
  the app, which it answers with `mimiAnswerRequest` and its own answer
  event (200 to 299 in its thousand, starting as
  `MimiEventDataRequestHeader` does, named in its call's `@answer`). If
  the app cancels first, or the node it names or the instance goes, the
  library tells the plug-in (`pfnCancelled`) and sends the cancelled
  answer itself, the size the plug-in said, zero after its header:
  exactly one answer always comes.
- *Whether it's enabled*: `mimiIsExtensionEnabled`, which its functions
  check first, as the library's do.
- *The debug messenger*: `mimiSubmitDebugMessage`, so what's wrong with a
  call to it is said where the library says its own.

It builds on other extensions as an app does, through an instance that
enabled them. Those it must have, it names as required
(`requiredExtensionNames`), and the app enables them with it or the
instance isn't made. Those it uses where the library has them, it names
as used (`usedExtensionNames`), and an instance that enables it enables
them with it: bemtvi's editor draws on a GPU surface through its
platform's surface extension, which is one of five, and its app enables
`MIMI_BTV_editor` and needn't know which.

**Functions.** A function of an extension that wasn't enabled returns
`MIMI_ERROR_FUNCTION_UNSUPPORTED`. One the library doesn't have isn't a
symbol at all, and an app or binding that linked it wouldn't load, so:

```c
MimiResult mimiGetInstanceProcAddr(MimiInstance instance, const char *name, PFN_mimiVoidFunction *function);
```

gives any function by name, and `MIMI_ERROR_FUNCTION_UNSUPPORTED` for one
of an extension that isn't there or isn't enabled. Bindings that load the
library at run time take every function from it. A plug-in's header has
no prototypes for that reason: it gives C each function as an inline call
under the function's own name, found through the instance it's called for
(its own, or its node's), beside its `PFN_`.

**Numbers.** An extension's structure types, events, result codes, node
kinds and the values it adds to the core's enums mustn't meet another's.
As in Vulkan, each extension has a number `n`, from 1, and its values are
`1000000000 + (n - 1) * 1000 + offset` (negated for error codes), a
thousand each; the core's own values stay below. Its node events take
offsets 101 to 199, and its requests' answers 200 to 299, as the core's
do (§7).

Tags and numbers are reserved in `registry/reservations.toml`, the one
file of the registry written by hand (`mimi.xml` is generated, so it
can't take them):

```toml
[tags]
ROP = "Roboport"
ACME = "Acme Corp <https://acme.example>"

[extensions]
MIMI_ROP_extras = 1
MIMI_ACME_charts = 17
```

A pull request adding a line is all an author needs from us: the
extension's code and header live with its author, who writes the number
in its own source. The generator copies the file into `mimi.xml`'s
`<tags>` and `<extensions>`, where bindings read it. The reservation
doesn't wait for a release of mitsuami: the number is the author's from
the merge, and nothing in `mitsuami-ffi` has to know it.

**Before it's reserved**, or for an extension that's one app's own and
never will be: the numbers 10000 to 20000 are nobody's
(`MIMI_ADHOC_EXTENSION_NUMBER_FIRST` to `…_LAST`), and an extension that
takes one says so in its name, with an `X` before its tag:
`MIMI_XACME_charts`, `mimiCreateChartXACME`. No reserved tag starts with
`X`, and the library registers a name with one only with a number of
that range, and such a number only with one. The generator gives the
number from the name (`mitsuami-ffi-gen adhoc MIMI_XACME_charts`), so
everyone building one extension has the same; two extensions that meet on
one can't both be registered, which is said as the second is. Reserved,
it loses the `X` and takes its number, which changes its names and its
values: its users rebuild. A plug-in may register both for a while.

**The Rust side.** A plug-in in Rust is written on mitsuami-sys: the API
declared for Rust, generated with the header from the same source (types,
constants, structs, and the functions as a table filled through the
lookup), with what each of an extension's functions does before and after
its own work as the library's do (it's enabled, an error is a result and
a message, a panic isn't the app's), and the platform extensions'
declarations, for a plug-in that builds on them. It depends on nothing
else of ours. mitsuami-extras' `MIMI_ROP_extras` is written so, and
bemtvi's `MIMI_BTV_editor`.

mitsuami's own builders, the reactive layer and `view!` are for apps on
the Rust API; a plug-in can't use them, as they're the core. So a control
that's both a Rust view and a C extension is built twice, as extras'
are, until there's a binding of the Rust API over these calls (it's a
binding like any other, §12b, and none of the API waits for it).

**Nodes.** An extension's control is made by its own create call
(`mimiCreateChartACME`, with a create info that has `userData` and
`parent` as the core's do) and is a `MimiNode` like any other: layout,
children, focus, `NODE_DESTROYED` and the core's properties work on it.
It's made of the kinds the core has, and `mimiGetNodeKind` says which.
What only it has, it sets through its own functions.

**Headers and the registry.** An extension's header
(`mitsuami/mitsuami_acme_charts.h`) and its registry fragment are
generated from its Rust source by the generator the core uses (§12a), and
bindings merge the fragments they want with `mimi.xml`. For a plug-in the
generator is a program, `mitsuami-ffi-gen <crate folder>`, that holds the
core's registry and header as it was built, so it needs none of
mitsuami's source: any 1.x generator serves any 1.x extension, as a minor
version only adds (§15). `--reservations <file>` adds tags and numbers
to the core's, for an extension whose line isn't merged yet. It compiles
the header as C and as C++, warnings as errors, always; laying it out
with clang-format (`--no-format`) and checking it against cbindgen's
reading (`--oracle`) are the author's choice.

## 11. Threads

Every call is on the instance's thread, except:
`mimiPostEvent`, `mimiPostCallback`, `mimiIsExtensionEnabled`,
`mimiSubmitDebugMessage`, `mimiAcquireSurface`, `mimiReleaseSurface` and
the surface queries (any thread), and `mimiResultToString`,
`mimiGetApiVersion`, `mimiGetToolkit`,
`mimiEnumerateInstanceExtensionProperties`, `mimiRegisterExtension`,
`mimiLoadExtensionLibrary` (any thread, no instance needed).
A call on another thread fails with `MIMI_ERROR_WRONG_THREAD`.
`mimiShowFatalError` needs no instance but a thread the platform's toolkit
can show it from: the instance's, or with none the process's main thread
(on Linux the one whose id is the process's, on macOS `pthread_main_np`;
Windows' message box takes any). Elsewhere AppKit couldn't show it and GTK
or Qt would have made that thread theirs, so it fails, writing the title
and message to stderr.

## 12. What it looks like

The counter, a window with a button that counts its clicks, is
`examples/counter.c`, and the README shows it. Its event callback:

```c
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
Here the Rust source is the truth: mitsuami-ffi-gen parses it into one
model and writes both the header and the registry from that model, so
neither can drift. What C types can't say comes from `@` lines in the doc
comments (`@errors`, `@param … len=…`, `@extends`…), which the header
leaves out. Every command that returns a `MimiResult` must declare its
codes, and the random-call test fails if a command returns one its
`errorcodes` don't list. cbindgen derives its own header from the same
source, and the generator checks every struct and prototype against it.

Wrappers (§12b) give each kind of node its own constructor, setters and
handlers, so the registry also says what belongs to what, which until now
only the doc comments did, in prose:

- each property's node kinds (`MIMI_BOOL_PROPERTY_CHECKED`: checkbox,
  switch, toggle button), and each enum property's enum;
- each node event's kinds (`CLICKED`: button, toolbar item…); an
  extension's event that only the nodes one create call makes send says
  that call and its output instead (`made="mimiCreateEditorBTV.editor"`,
  from `@made` on the event, checked as a parameter's `made=` is), so a
  wrapper's class for that node gets a named handler for it;
- what a kind's `text` in `MimiNodeCreateInfo` is (a button's is
  `MIMI_TEXT_PROPERTY_LABEL`), or that it has none;
- the call that makes a kind, where it isn't `mimiCreateNode`;
- which kinds of node each command's node parameter takes (`kinds=` on
  the parameter, `all` for any): the core's from `kinds::COMMANDS`, the
  table the library refuses a call by, whose check the generator finds
  in each command's body; an extension's from `@param <name> kinds=…`.
  A node output that's always one kind says it (`kind=`, from `@param
  <name> kind=…`), which the core asserts as it makes it;
- which bit of a struct's mask applies each of its members
  (`MimiLayoutInfo`'s `inset` is `MIMI_LAYOUT_POSITION_BIT`'s), from an
  `@mask` on each, which the generator checks covers every member and
  every bit. An enum property's enum is an `@enum` on its value, checked
  against what the library takes.

These aren't written a second time: the generator reads them from the
core's own table (§13), the one the library refuses a call by (§9), so
the registry can't say a property goes on a kind the library refuses. An
event's kinds are those that send it by themselves; where a property
makes any node send it (`MIMI_BOOL_PROPERTY_CLICKABLE` and `CLICKED`),
the registry names the property. An extension's fragment says the same
of its own kinds, and which of the core's properties and events they
take.

The generator is a crate of its own, mitsuami-ffi-gen, so an extension (§10) generates its header and registry fragment as the core
does, and fails its tests the same way when either is stale. It writes
nothing else: the wrappers are libmitsuami's (§12b). It checks that
every value is in its owner's range: the core's below 1000000000, an extension's in the
thousand its number reserves. For the core it also checks our extensions
against `registry/reservations.toml`; an extension's own run can't, as
its line may be newer than the generator it builds with.

## 12b. Wrappers

The API above is the ABI: what a binding binds, complete and checked, and
wordier than a person wants to write. What people write by hand is a
wrapper over it, in headers beside `mitsuami.h`. None of them adds to the
ABI or changes what it means.

**They're libmitsuami's, not mitsuami-ffi's.** mitsuami-ffi ends at the
ABI: its header, its registry and the generator of both. The wrappers
are generated by libmitsuami, from the registry alone:

- They're inline code over the `mimi*` calls, so a change to how they
  read is no change to the ABI and no release of mitsuami-ffi.
- libmitsuami is where the core and the extensions it ships meet (one
  library, §10): only there are `mimi.xml` and the fragments of every
  extension in it at hand, so only there can the helpers cover extras'
  kinds as they cover the core's.
- Made from `mimi.xml`, not from the Rust source mitsuami-ffi-gen reads,
  they read the registry as any binding must, so a fact the registry
  lacks shows there, where it's cheap to add, and not in a binding.
- Vulkan-Hpp is made the same way, from `vk.xml`, outside the headers.

`mitsuami.hpp` is header-only, so there's no libmitsuami++ to build: it
installs as a component of its own (the CMake target `mitsuami::mitsuami++`,
`mitsuami++.pc`, a Meson dependency), which a distribution may package
apart. It moves to a project of its own only if it comes to be released
on its own.

**C, without state: `mitsuami/mitsuami_helpers.h`.** `static inline`
functions and macros that keep nothing, so they mix with the calls under
them one line at a time.

```c
MimiNode window = mimiWindow(app->instance, "Counter", .size = {320, 0},
                             .sizing = MIMI_WINDOW_SIZING_FIT_CONTENT_HEIGHT);
MimiNode column = mimiColumn(window, .gap = mimiLengthSpacing(MIMI_SPACING_MD),
                             .padding = mimiEdgesAll(mimiLengthSpacing(MIMI_SPACING_LG)));
app->label = mimiText(column, "Not clicked yet");
mimiButton(column, "Click me", app);
```

- A constructor per kind, which takes the parent and gives the node, or
  `MIMI_NULL_HANDLE`: the messenger says why, as the result isn't seen.
- The layout as designated initialisers, without the mask. The macro
  makes a compound literal and the helper names every field that isn't
  zero. That's right for a new node, where a field left zero is its
  default anyway (shrink, whose default is 1, is named only when set);
  changing a layout later takes `mimiSetLayout` and its mask, as setting
  a field back to zero must be sayable.
- A setter per property that takes its type: §9's enum ones, and
  `mimiSetTextf(node, property, "Clicked %u times", clicks)`.
- A cast per event: `mimiEventAsClicked(event)` is the event as a
  `const MimiEventDataClicked *`, or `NULL` when it's another.
- The two-call functions in one: `mimiTranslateAlloc` gives a string to
  `free`. It's allocated in the app's own C library, since the helper is
  compiled into the app.
- Menu items as macros that fill `type`: `MIMI_MENU_ITEM(id, "Open")`,
  `MIMI_MENU_SEPARATOR`.

The macros are C99's compound literals, which C++ doesn't have: this
header is for C.

**C, with state: `mitsuami/mitsuami_app.h`.** Handlers per node and per
request in place of the one switch, as GTK's `g_signal_connect`:

```c
mimiOnClicked(button, on_click, app);
mimiAlertThen(window, &alert, on_answer, app);
```

It takes the instance's event callback for itself, keeps the handlers by
node id (so `userData` stays the app's) and forgets a node's at its
`NODE_DESTROYED`. One C file of the app defines
`MIMI_APP_IMPLEMENTATION` before including it, as stb's headers have it,
so there's still one library to link. An app that uses it gets its
events from it, not from `pfnEventCallback`. It's written once the C
showcase has moved to this API and shown what the switch costs at that
size.

**C++: `mitsuami/mitsuami.hpp`**, as Vulkan-Hpp is to Vulkan, in the
namespace `mimi`; C++17, with C++20 where it's there.

```cpp
mimi::App app{{.id = "com.example.counter", .name = "Counter"}};
app.onReady([&] {
    auto window = app.window({.title = "Counter", .size = {320, 0}});
    auto column = window.add<mimi::Container>(mimi::Layout{}.gap(mimi::Spacing::eMd));
    auto label = column.add<mimi::Text>("Not clicked yet");
    column.add<mimi::Button>("Click me").onClicked([&clicks, label] {
        label.setText("Clicked " + std::to_string(++clicks) + " times");
    });
});
return app.run();
```

- Handles are values that own nothing, copied freely, as `vk::Device`
  is: the tree owns its nodes, and a node that destroyed itself with its
  C++ object would be destroyed twice with its parent. The instance and
  timers have owning types.
- A class per kind with that kind's properties and events only, so the
  wrong property on a node doesn't compile.
- `enum class` for enums, each value after an `e` (`mimi::Spacing::eMd`,
  as Vulkan-Hpp has them), so a platform's macros can't meet them
  (Xlib's `Success`, `None`, `Bool`, which the preprocessor rewrites
  whatever the namespace, and an app on `MIMI_ROP_xlib_surface` includes
  Xlib); typed bit masks for flags, and structs that
  fill their own `type`, so designated initialisers (C++20) need no more
  than the fields; in C++17 they're set by chained setters.
- `mimi::Layout` is a builder whose setters each name their field in the
  mask, so it's exact for a change as well as for a new node.
- Events and answers go to lambdas, kept by node and by request and
  destroyed at `NODE_DESTROYED` and at the answer. A request is also
  awaitable (C++20): one answer always comes, which is what `co_await`
  needs.
- A failed call throws `mimi::Error` with its result, or, with
  `MIMI_HPP_NO_EXCEPTIONS`, is returned: hosts built without exceptions
  are common.
- Strings go in as `const char *` or `std::string`. A `std::string_view`
  is copied first, as the ABI's strings end in a NUL.

It owns the instance's event callback, as every binding does.

**What they share** is the registry, not code: the C helpers are made of
compound literals C++ can't compile, and a table of `std::function`s is
shorter than a C one made to compile as both. So the two are generated
from the same facts (§12a), name the same things the same way
(`mimiOnClicked`, `onClicked`), end a handler at the same moment, and are
shown by the same example, the counter, which libmitsuami's tests build
three ways: on the ABI, with the helpers, and in C++.

## 13. What changes in the core (mitsuami 3.0)

- `NodeId` is 64-bit, counted across the process's `Ui`s (it can't wrap in practice:
  2⁶⁴ nodes).
- An event's strings, and the events of nodes destroyed with a parent,
  reach the ABI (`NODE_DESTROYED` for each node of a subtree).
- One-shot services answer exactly once, `Cancelled` when their window or
  the app goes first.
- Embedded mode: each backend's `start`, beside its `run_with`, which
  hooks the `Ui` into a loop the host turns and returns an `Embedded`
  that can `pump` it from outside, and `App::start` over them (phase 5,
  done, 2026-12-12).
- One-shot services can be cancelled by the app: what they show is taken
  down, and they answer `Cancelled`. In Rust, dropping an alert's or a
  file dialog's future does it: each has a `DialogId`, and
  `Services::dismiss` takes it down as its window's going would (done,
  phase 4).
- Which kinds take which props, and send which events, as data
  (`Prop::applies_to(kind)`, beside `affects_measure`): until now only
  the typed builders in `mitsuami-widgets` knew, so nothing checked a
  prop that came another way. A new widget fills it in with its props.
  The headless backend refuses a prop on a kind that doesn't take it, as
  it does any command the protocol doesn't allow, so the tests of every
  widget check the table against what the builders set.
- `NodeId::raw` and anything else public that changes makes this
  mitsuami's 3.0.

## 14. Phases

Each ends with its tests passing headless and natively on GTK and
Kirigami, and a commit. Windows is tested too (2026-12-12, Windows 11):
the core's tests (`tests/ffi.rs`, `tests/embedded.rs`) and the platform
extensions' pass natively on WinUI, and the header and `counter.c`
compile with MSVC, warnings as errors, in its default C, C11 and C17 and
as C++17, and clang-tidy finds nothing in them (`tests/header.rs`). So is macOS (2026-12-12, again 2026-12-13,
macOS 26.7, Apple clang 21): the same tests pass natively on AppKit, and the header
and `counter.c` compile with `-Wall -Wextra -pedantic -Werror` as C99
and C11. The `mitsuami_*` functions were
removed when the new API replaced them (2026-12-12): nothing was
released, so nothing was deprecated first. mitsuami-extras moved to it
in phase 4, and the C showcase (`mitsuami-c-showcase`) after, every page
on `mimi*` through libmitsuami's `mitsuami_helpers.h` (2026-12-13).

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
   Then, before phase 3 builds on them, what a review of phases 1 and 2
   changed in this design (done, 2026-12-12, but for the warning for a
   property its platform ignores, as no backend says yet which it
   ignores; `mimiCancelRequest` takes down what an alert or a dialog
   shows since phase 4, through `Services::dismiss`, §13):
   - `type` and `next` in `MimiMenuItem`, `MimiAlertButton` and
     `MimiFileFilter`; `MimiShortcut`'s modifiers as flags (§4).
   - Any non-zero `MimiBool32` is true (§4).
   - `MimiEventDataNodeHeader` and `mimiGetEventNode` (§7).
   - `parent` in the create infos (§9).
   - `MimiRequest`: the out-parameter, the handle in each answer event,
     `mimiCancelRequest` (§7).
   - `pfnEventCallback` required, `MIMI_EVENT_UNAVAILABLE` removed (§5, §6).
   - The messenger's `messageId`, `node` and `nodeName`,
     `mimiSetNodeDebugName`, the warnings and the trace (§5).
   - The extensions' number ranges, `registry/reservations.toml` and the
     generator's range check (§10, §12a).
3. **Callback objects** (done, 2026-12-12). Lists, tables, trees, drawn
   widgets, sidebars, images and vector icons, GPU surfaces and their
   cursors. Rows are `uint64_t` keys, built by a callback into a container
   the library makes and destroys, so there's no release callback. A
   list's or table's rows are set all at once (`mimiSetRows`), or a few
   go in or out (`mimiInsertRows`, `mimiRemoveRows`, 2026-12-12), so a
   log or a chat adding rows doesn't send every key again. They're a
   `RowStore`'s splices, which the core and the platform's list take as
   they are (`Command::SpliceRows`, 2026-12-13): adding a row costs that
   row, not the list's. `mimiRemoveRows` finds its keys' places by a scan
   of the keys, cheap beside the hashing a whole order cost. A GPU
   surface's native handles are the platforms' surface extensions', in
   phase 4: until then a surface reports, sizes and takes input, but an
   app can't present to it.
4. **Extensions.** `mitsuami_ffi::extend` as a public API, `extensions!`,
   `mimiGetInstanceProcAddr`, the generator as a crate. `MIMI_ROP_extras`
   is the proof: extras-ffi moves to it using nothing a third party
   couldn't. Then the platform extensions. (Done, 2026-12-12: the
   platforms' are mitsuami-ffi-platform's modules, one extension each,
   with surfaces' handles in plain pointers and ids so their headers
   need no platform headers. On AppKit the tests list and enable them
   and acquire a surface, but call none of their functions yet. On WinUI
   they also run (2026-12-13, `tests/ffi.rs`'s `winui` module): a tweak
   gets its node's element after its props, a view hosts the app's
   element and lets it go with its node, and C sets XAML properties by
   name, attached ones and `{StaticResource …}` and `{x:Null}` included,
   and merges resources; `tests/before_run.rs` runs an instance with the
   app-wide choices (the menu bar's and toolbar's places, where windows
   open, the menu bar in full screen) set before the run, and has them
   refused during it. They found `x:` undeclared in the setter's
   markup and `{x:Null}` refused as an error, both fixed, and
   `{ThemeResource …}` refused, as XAML resolves a theme resource only in
   a style: it's now a setter in a style the element wears, based on the
   one it had, and follows the theme live over the node's look
   (2026-12-13).)
   With the generator a crate, what the wrappers (§12b) need of the
   ABI: `mimiGetNodeInstance`, the core's tables of which kinds take
   which props and send which events (§13), the check they give every
   property setter (§9), and the registry's facts about kinds (§12a)
   (done, 2026-12-12). The wrappers themselves, `mitsuami_helpers.h`
   and `mitsuami.hpp`, and the counter built in each, are libmitsuami's
   work. `mitsuami_app.h` (§12b) waited for the C showcase to move,
   which it has (2026-12-13); it's on hold.
5. **Embedded mode.** `MIMI_INSTANCE_CREATE_EMBEDDED_BIT`: first under a
   host that runs the platform's loop, then `mimiPumpEvents`, backend by
   backend. (Done, 2026-12-12, for GTK, Qt and AppKit, each run
   natively by `tests/embedded.rs`, AppKit's also by libmitsuami's
   `tests/embedded.cpp`; WinUI says it can't, §6, which
   `tests/embedded.rs` checks natively there.)
6. **Parity with Rust** (2026-12-13). The C API is first class: what a
   Rust app can do, a C app can, and a feature lands in both at once.
   The reactive layer and `view!` are the exceptions: they're Rust's way
   of writing a UI, which bindings write in their own language over
   these calls. An audit of the Rust builders against it, method by
   method, found and closed the last gaps: a grid child's rows and
   columns (`gridRow`, `gridColumn`), `aspectRatio` and `justifySelf` in
   `MimiLayoutInfo`, and WinUI's app-wide choices
   (`MIMI_ROP_winui_native`: the toolbar's place, where windows open,
   the menu bar in full screen). What the Rust test kit's locators do is
   `MIMI_ROP_testing`'s, version 3 (§10; 3 chooses in a sidebar item's
   menu). Platform metrics changing reach neither: the core lays out
   again, and neither API hears of it.
7. **Plug-ins** (2026-12-13, not committed: on the branches
   `runtime-extensions-audit` here and `runtime-extensions` in
   mitsuami-extras, libmitsuami and bemtvi). An extension is a library of
   its own, loaded as the app runs (§10): registering, loading
   (`mimiLoadExtensionLibrary`, `MIMI_EXTENSION_PATH`, `mitsuami/extensions`
   beside the library), node, request and timer listeners,
   `mimiPostCallback`, `mimiEmitEvent`, `mimiCreateRequest` and
   `mimiAnswerRequest`, `mimiIsExtensionEnabled`,
   `mimiSubmitDebugMessage`; mitsuami-sys; the generator as a program,
   the core read from its registry; the numbers nobody reserves.
   `tests/plugins.rs` is a plug-in on these calls alone, registered in
   the test's process.

   Three plug-ins took what they needed and showed what was missing:
   - `MIMI_ROP_extras`, `libmitsuami_extras`: extras' two widgets, made
     again on the calls. Its tests are a host that loads the library
     Cargo built. libmitsuami builds it beside itself and installs it in
     `mitsuami/extensions`; its packaging test finds it listed by each
     build system's `hello`, and runs extras' wrappers' tests against it
     on GTK (Broadway), with and without it installed.
   - A plug-in's header gave C no way to call it, as the library an app
     links hasn't its symbols: hence the inline calls in its header.
   - `MIMI_BTV_editor`, `libmimi_btv`: bemtvi's editor, with threads of
     its own, a GPU surface, timers, dialogs and the clipboard. From it:
     the request and timer listeners and `mimiPostCallback` (what it asks
     for went to the app's callback), and the platform extensions
     declared in mitsuami-sys (it gets its surface's handles as an app
     does), and the extensions a plug-in uses being enabled with it (its
     app would have had to know which platform's to enable).

   Linux only, headless and GTK. bemtvi's tests also ran on GTK on
   Wayland (a headless sway, `MITSUAMI_SHOW_WINDOWS=1`), where the editor
   draws through `MIMI_ROP_wayland_surface`, and its C example showed the
   editor there, loaded from `mitsuami/extensions`; its X11, AppKit and
   Win32 handles are untried. From that run: a node's listeners hear its
   end when the instance is destroyed without its run ending too (a host
   that drives the `Ui` itself), or a plug-in's state outlived the
   instance. The loader's Windows half (`LoadLibraryW`, the folder beside
   the DLL) and its macOS half only type-check. On Windows a program built by CMake
   against a copy of the DLL has no `mitsuami/extensions` beside that
   copy: `cmake/mitsuamiHelpers.cmake` would copy it too. Not done:
   unloading a plug-in (none is), and a binding of the Rust API over
   these calls, so a control is written once for both.

## 15. Compatibility

Once 1.0 is released, the API changes in only these ways. A minor version
adds; a patch fixes; anything else waits for 2.0, a new soname
(`libmitsuami.so.2`) beside the old one. Until then (2026-12-13) nothing
is released, and the rules are what the shape review that drafted them
made true: every create and request info has `flags`, and every struct
the app allocates that may grow has `type` and `next`.

**What a minor version may add:**
- Functions, structs, handles, node kinds, properties, event types,
  request types, result codes, and values of any enum.
- Bits of a `flags` field. Each create and request info has one, reserved
  as 0 until its first bit; a library that doesn't know a bit refuses it
  (`MIMI_ERROR_VALIDATION_FAILURE`), and an app can't meet an older
  library anyway (§10).
- Structs to chain on an existing one's `next`, each with its own
  structure type: how a struct the app allocates grows (§4). Layout's next
  fields are a chained struct with a mask of its own, as `MimiLayoutInfo`'s
  are its mask's.
- Members at the end of a struct only the library allocates and passes by
  pointer, never in an array (events, `MimiDebugMessengerCallbackData`):
  an app built for the older version reads the part it knows.
- Registry attributes and elements (`default`, `mirrors`, `<helpers>`):
  they describe the ABI without changing it, and a binding's generator
  ignores what it doesn't know.

**What any release may change:** the words. A doc comment's text, in
the header and in the registry's `<comment>`s and `comment` attributes,
may be reworded, corrected or extended in a patch, as can how the
generated header is laid out: neither changes the ABI, and a binding
regenerated from the new registry changes only its docs. A regenerated
`mimi.xml` whose only differences are those is no API change. What a
comment newly promises can't take back what the old one did; a fix that
makes a call do what its documentation always said, or what every
platform's own control does where it said nothing (a split's pane cut at
its divider, 2026-12-13), is a patch too.

**What never changes within 1.x:**
- A function's name, parameters, or what a documented call does. A fix
  that makes a call do what its documentation says is a patch.
- The layout of a struct the app allocates (create and request infos,
  outputs the app passes to be filled: `MimiPlatformMetrics`,
  `MimiExtensionProperties`): no member added, removed, moved or retyped.
- Value structs without `type` (`MimiLength`, `MimiEdges`, `MimiColor`,
  `MimiExtent2Df`, `MimiShortcut`…): fixed for good. A different shape is
  a new type.
- A callback's signature (`PFN_*`): what it would need more of comes in
  an event, or in a new member of a chained struct with a new callback.
- Numbers: a value, once given, keeps its meaning.

**What an app must take:** values it doesn't know in what the library
gives it. An event type it doesn't know is ignored; a request type,
outcome, key code or result code it doesn't know is handled as the
nearest it does (`MIMI_FAILED` for any error).

**Numbers.** The core's values run a thousand at a time, each laid out as
its first thousand: structure types below 100, node events 101 to 199,
requests' answers 200 to 299, the instance's events from 300. When one
range fills, the core goes on in the next thousand (1101 to 1199 are
node events), up to the extensions' 1,000,000,000; a node event is still
one whose value modulo 1000 is 101 to 199 (§7). Each extension has one
thousand (§10): an extension that outgrows it is followed by a new one,
as Vulkan's are.

**Extensions** version on their own (`extensionVersion`), by the same
rules. One that must change incompatibly is replaced by another of a new
name (`MIMI_ROP_testing2`), which a library can list beside the old.
Which extensions 1.0 settles: the core's, and those libmitsuami ships:
mitsuami-ffi-platform's and `MIMI_ROP_extras`.

