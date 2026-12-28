# mitsuami's C API, version 1: design

`mimi*` is mitsuami's API for C and for every language that binds C: the
core's `Ui` behind an instance, nodes, properties, events and requests.
It follows Vulkan's and OpenXR's conventions, which C programmers and
binding generators already know, and it's judged on two things equally:
a call is safe to get wrong (an error, never undefined behaviour), and a
call is pleasant to write.

This document is the design as it stands: what the API is and why (§1 to
§12), what it asks of the core (§13), where it has run and what's
designed but not built (§14), and how it may change once released (§15).
What happened on the way is in the repository's history, and each
feature's own notes are in `docs/ARCHITECTURE.md`.

What the design holds to, each answered below:

| Rule | How |
|---|---|
| No argument is undefined behaviour | Every function pointer is nullable (`Option` in Rust): `NULL` means "none" where a callback is optional and `MIMI_ERROR_VALIDATION_FAILURE` where it's required. Enums arrive as integers and are checked; handles are checked to exist (§3, §7) |
| The app knows when its data is free | Lifetimes are the object's, which the app ends; a node that goes says so in an event carrying its `userData` (§6, §7) |
| A stale handle is never another object | 64-bit ids in the core, never reused in the process (§3) |
| Any struct can grow | Every struct starts with `type` and `next`; new fields come as new chained structs (§4, §15) |
| A failure says what and why | `MimiResult` codes, and a debug messenger for the words (§5) |
| The compiler tells things apart | Typed handles, typed enums, `MimiExtent2Df` and `MimiRect2Df` (§3, §9) |
| A returned string has one lifetime | The two-call idiom, into the caller's buffer (§8) |
| The app's loop or the host's | Run mode, and an embedded mode where the host's loop runs or pumps mitsuami (§6) |
| An app and a library agree on a version | `MIMI_MAKE_VERSION`, `MIMI_CURRENT_API_VERSION`, checked at instance creation (§10) |
| The library never prints on its own account | The debug messenger, as `VK_EXT_debug_utils` has it (§5) |
| An extension is installed, not compiled in | Plug-ins: libraries on these calls alone, loaded as the app runs (§10) |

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
extension, `mitsuami/mitsuami_<tag>_<name>.h` (`mitsuami_rop_extras.h`,
`mitsuami_rop_wayland_surface.h`). None needs a platform's own headers:
a platform's objects cross as plain pointers and ids, so every platform's
headers are installed everywhere, as Vulkan's are.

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
message. Without one, errors and warnings go to stderr. This is where
everything the library has to say goes; it never prints otherwise.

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
  a window, a button no assistive technology can name (an image or icon
  without a name is decorative, as Rust's are). The call succeeds; the
  warning has an id like any message.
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

The instance settles the toolkit the app runs on. A library built with
both of a platform's (mitsuami's `gtk-kde`, `win32-fallback`) chooses as
`mitsuami::toolkit` does, and an app that doesn't work well on one leaves
it out with a chained `MimiToolkitSelectionInfo` (`allowedToolkits`, a
`MIMI_TOOLKIT_*_BIT` each), as Rust's `App::toolkits` does: the choice is
among those, `MITSUAMI_BACKEND` naming another is ignored with a warning
(the author's word over the user's environment), and none that can run
here is `MIMI_ERROR_FEATURE_UNSUPPORTED`. A platform's only toolkit
(macOS's, or a library's one) must be listed too, so an app lists every
platform's it ships on. Settled once, for the process: `mimiGetToolkit`
gives it after, and before, the one that would be with every toolkit
allowed.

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
    every node sends `NODE_DESTROYED`, newest first, while the core is
    still there, as a Rust app's cleanups run before its `Ui` goes: a
    node's handler may still set, read and destroy the nodes that haven't
    heard theirs. Those the platform took down with their windows (a
    run's, as its loop ended) are gone, as any destroyed node is before
    its `NODE_DESTROYED`. Nothing that would outlive the run starts: a
    node, a window, a request or a timer is `MIMI_ERROR_CALL_ORDER_INVALID`.
    Then `MIMI_TYPE_EVENT_DATA_INSTANCE_ENDED` comes, the last event, and the
    host destroys the instance, in that callback if it likes. It may
    destroy it before, whenever it's done with it, though from the
    callback only then: elsewhere in it the platform is mid-turn. What's
    left ends as if the app had: the nodes go and the windows close.
  - The host's app is the instance: an embedded one isn't single
    instance, and its process names, its Qt application and style, and
    on macOS its activation policy, delegate and menu bar stay the
    host's. A Qt host's `QApplication` is used, not made.
  - GTK, Qt and AppKit start embedded and pump; WinUI's loop is its own
    app's (`Application::Start`), so there an embedded instance is
    `MIMI_ERROR_FEATURE_UNSUPPORTED` at `mimiCreateInstance`.

There's no queue to poll (SDL's `SDL_PollEvent`, OpenXR's `xrPollEvent`),
on purpose. Some events need their answer before the callback returns
(§7), which a queue can't give, and one delivery means one lifetime for
an event's strings and the same behaviour in every mode. A host that
wants a queue copies what it needs in the callback.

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
so a switch over `type` with an extension's events wouldn't build with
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
`MIMI_TYPE_EVENT_DATA_POSTED`; it's the app's way back onto the UI thread.

**What isn't the app's doesn't reach the app.** The callback, and a
node's `userData`, are the app's. What makes controls for it out of the
API's own nodes (a plug-in, §10; a wrapper library) hears with listeners
instead, each with data of its own: a node's events
(`mimiAddNodeListener`, before the app hears them), and alone, in the
app's place, a request's answer (`mimiSetRequestListener`), a timer's
firing (`mimiSetTimerListener`) and what its own threads post
(`mimiPostCallback`). §10 says what each is for.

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
- Text that comes from the platform in that same encoding but isn't a
  path, a later launch's arguments (`--flag=a//b` names no file), is
  marked `encoding="platform"` instead: the wrappers give it as their
  language gives a program's own arguments (Python's `os.fsdecode`, not
  a `Path`, which would normalise it).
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

Props have typed setters, since a UI changes props one at a time:
`mimiSetTextProperty(node, MIMI_TEXT_PROPERTY_LABEL, "Save")`,
`mimiSetBoolProperty`, `mimiSetNumberProperty`, `mimiSetEnumProperty`,
`mimiSetIndexProperty`, `mimiSetColorProperty`, `mimiSetStringsProperty`, each
taking its typed enum. An enum property's value is of the enum the
property names (`MIMI_ENUM_PROPERTY_BUTTON_ROLE` takes a `MimiButtonRole`),
passed as an `int32_t`.

Each setter has its getter: `mimiGetTextProperty` and
`mimiGetStringsProperty` by the two-call idiom (§8, a list's strings one
index at a time), the others into a value, with `mimiGetNumberRange` for
a range. What a getter gives is what the core holds for the node: what
was set last, or what the user changed since, as the core takes the
user's changes in as it reports them. Once a turn has settled, that's
what the platform's control shows. A node that has none of a property
has its default, which the property's doc and the registry's `default`
say; `*set`, which the app may leave out, tells the two apart, and where
the default is the platform's own (an icon's size, a text's colour) it's
all there is to know. The app usually needs none of this: what the user
changes comes as events, and what the app set it knows. They're for what
is handed a node it didn't make: a plug-in following the app's field, a
wrapper's object asked for its text, a tool that inspects a tree.

What's set by a call of its own is read by one too. `mimiGetLayout`
fills a `MimiLayoutInfo` with every field and a mask that names them, so
it goes back to `mimiSetLayout` as it is or with one field changed; a
grid's tracks, which the struct can only count, come from
`mimiGetGridTracks`. `mimiGetSuggestionCount` with
`mimiGetSuggestionTitle` and `mimiGetSuggestionDetail` (a string each, so
every call is one plain two-call), `mimiGetKeys`, `mimiGetA11yRole` and
`mimiGetA11yLabelledBy` are their setters' other halves. What a host's Rust set and the API has no value for (a length
that's a share of the window, a reversed direction) is given as the
nearest it has: auto, the direction's axis.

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
`mimiInsertChild`, `mimiSetChildren(parent, count, children)` (a parent's
whole list, those left out kept in no tree: emptying or reordering one is
one call, not one per child), `mimiEnumerateChildren` (two-call),
`mimiGetParent`.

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

What isn't every app's, or isn't ours, is an extension: more functions,
types, events and values, under a name. A library lists those it has
(`mimiEnumerateInstanceExtensionProperties`, two-call), and an instance
enables the ones it names as it's made:

```c
const char *extensions[] = {"MIMI_ROP_extras"};
MimiInstanceCreateInfo info = { /* … */
    .enabledExtensionCount = 1, .enabledExtensionNames = extensions };
```

One the library doesn't have is `MIMI_ERROR_EXTENSION_NOT_PRESENT`, so an
app that needs one asks which there are first, or fails cleanly. An
extension's functions are `MIMI_ERROR_FUNCTION_UNSUPPORTED` until an
instance enabled it.

There are two places an extension can be.

**In the library**: the core's own, in mitsuami-ffi-platform. They reach
into the backends, so they're Rust on mitsuami and compiled with it:

- `MIMI_ROP_gtk_native`, `MIMI_ROP_appkit_native`, `MIMI_ROP_winui_native`,
  `MIMI_ROP_qt_native` (with QML): platform tweaks and native views;
  `MIMI_ROP_win32_native`, the classic controls' tweaks (a node's `HWND`),
  as the Win32 backend has no native views yet. Each
  is its toolkit's, and a library has the one it was built for, which
  `mimiGetToolkit` names (`MIMI_TOOLKIT_GTK`, `…_APPKIT`, `…_WINUI`,
  `…_QT`, `…_WIN32`): a binding loading whatever library is installed asks
  it, where Rust picks with `platform!` as it builds. A library built with
  both of a platform's toolkits (mitsuami's `gtk-kde`, `win32-fallback`)
  has both's extensions, and runs on the one chosen as the app starts:
  `mimiGetToolkit` says which, as Rust's `toolkit()` does, and the other's
  extension refuses its calls (`MIMI_ERROR_FEATURE_UNSUPPORTED`).
- A GPU surface's handles per platform (`MIMI_ROP_wayland_surface`,
  `…_xlib_surface`, `…_xcb_surface`, `…_appkit_surface`,
  `…_win32_surface`), as Vulkan's `VK_KHR_*_surface` are.
- `MIMI_ROP_testing`, on every platform, for tests only: what the Rust
  test kit's locators do, for C. It finds nodes as the kit's queries do
  (by role, visible text, accessible label or test id), reads what
  assistive technology reads of them (role, state flags, frame, name,
  description, value), acts on them through the platform's
  accessibility, and gives them input through the platform as the user
  does (keys, typing, scrolling, the pointer over them, clicks on a box
  that hears them, double clicks, clicks at a point in a drawn node, files dragged in, rows dragged by
  the app's keys, a row added to a selection); and it asks a window to
  close as its close button does, and lists the open windows, the app's
  own dialogs too. Version 4 gives a test's instance the kit's scripted
  platform services, asked for before the instance is ready
  (`mimiUseScriptedServicesROP`, through `extend::when_attached`): the
  test takes what the app asked (alerts, file dialogs, trash, launches)
  and answers it, holds the clipboard, clicks notifications or turns
  them off, chooses the menu bar's and the tray's items by the app's ids
  (mapped to their titles' path, as the kit chooses), and takes the
  tray's host away. Snapshots stay the kit's: a C test compares what it
  reads, or captures a window (`mimiCaptureWindow`).

They're written with `mitsuami_ffi::extend` and listed by the crate that
makes the library (`mitsuami_ffi::extensions![;
mitsuami_ffi_platform::EXTENSIONS]`). That's for these alone. A new kind
of node needs code in each backend, so it's a change to mitsuami, not an
extension.

**In a library of its own: a plug-in.** Every other extension, ours and
anyone's: `MIMI_ROP_extras` (mitsuami-extras' widgets,
`libmitsuami_extras`), `MIMI_BTV_editor` (bemtvi's editor,
`libmimi_btv`). The rest of this section is about these.

#### What a plug-in is

Rust has no stable ABI, and two copies of mitsuami can't share a `Ui`, so
nothing written against mitsuami's Rust API can be loaded beside it. What
can is what's written against this API, which is stable (§15). A plug-in
is a client of `mimi*`, as an app is: it makes its controls out of the
nodes the API has, and links no mitsuami and no library of ours. The
app's library has the one core.

So an extension is built once and loaded by any library that has the
API, whichever its user installed, and nothing is rebuilt to add or
remove one: libmitsuami, `libmitsuami_extras` and `libmimi_btv` are
three files, and a system has the ones it wants. It works the same in a
library that isn't libmitsuami and in a Rust app with mitsuami-ffi linked
in, as it never names the library that loads it.

It composes the core's kinds, draws (`mimiCreateDrawn`, a GPU surface),
or wraps a platform's own view through its `*_native` extension. What it
can't be is what needs the core's inside: a new kind of node, a change to
how a platform's control behaves. Those are mitsuami's.

#### Loading

A plug-in's library exports one function:

```c
MimiResult mimiExtensionMain(const MimiExtensionLoadInfo *loadInfo);
```

The library that loads it calls it once, with its own API version and a
lookup, `loadInfo->pfnGetProcAddr`, through which the plug-in gets every
`mimi*` function by name. It isn't `mimiGetInstanceProcAddr`: with
`MIMI_NULL_HANDLE` that one gives only the functions that need no
instance, and a plug-in is loaded before there is one and called with
nothing but a node, so its lookup gives all of the core's. It keeps the
pointers; it links none of the functions. What it returns but
`MIMI_SUCCESS` fails the load. A plug-in stays loaded for the process:
there's no unloading (§14).

It then registers what it holds, once per extension:

```c
typedef struct MimiExtensionRegistrationInfo {
    MimiStructureType type; const void *next;
    MimiExtensionRegistrationFlags flags;       /* reserved: 0 */
    MimiVersion apiVersion;                     /* what it was written against */
    const char *extensionName;                  /* "MIMI_ACME_charts" */
    uint32_t extensionVersion;
    uint32_t extensionNumber;
    uint32_t requiredExtensionCount; const char *const *requiredExtensionNames;
    uint32_t functionCount;          const MimiExtensionFunction *functions;
    uint32_t usedExtensionCount;     const char *const *usedExtensionNames;
} MimiExtensionRegistrationInfo;

MimiResult mimiRegisterExtension(const MimiExtensionRegistrationInfo *registrationInfo);
```

From then on it's listed, enabled by name and found by
`mimiGetInstanceProcAddr` as the library's own are. It's refused:

- written against another major, or a newer minor than the library's
  (`MIMI_ERROR_API_VERSION_UNSUPPORTED`). A newer point release isn't
  refused: a patch adds no function (§15), so the plug-in finds all it
  calls;
- if its name or its number is another extension's here
  (`MIMI_ERROR_LIMIT_REACHED`): the same plug-in found twice, or two that
  took one unreserved number;
- if its name isn't `MIMI_<TAG>_<name>`, a function's name doesn't end in
  its tag, or its tag and its number disagree about being reserved
  (below).

It builds on other extensions as an app does, through an instance that
enabled them, and says which in two lists:

- *Required*: the app enables them with it, or the instance isn't made.
  For what the app has to know it's getting.
- *Used*: an instance that enables it enables these with it, where the
  library has them, and passes over those it hasn't. For what differs by
  platform: bemtvi's editor draws through its platform's surface
  extension, one of five, and its app enables `MIMI_BTV_editor` and
  needn't know which.

#### Where the library looks

Before it first says which extensions it has, the library loads the
plug-ins in, in order:

1. each folder of `MIMI_EXTENSION_PATH` (the platform's path list);
2. `mitsuami/extensions` beside itself: `lib/mitsuami/extensions`, on
   Windows `bin/mitsuami/extensions`, with the DLL. Beside the program,
   if the API is linked into it.

Every library file in a folder, in name order. One that doesn't load, or
whose extension an earlier one registered, is passed over, with why on
stderr (there's no messenger yet). One with no `mimiExtensionMain` is
passed over quietly: a folder may hold a plug-in's own dependencies, or a
build's other libraries (a cargo target folder, found by pymitsuami).
So installing an extension is putting a file in a folder, and removing it
is taking the file out.

A plug-in's code runs, so the library is careful about what it loads on
its own:

- Only absolute folders. A relative entry of `MIMI_EXTENSION_PATH` is
  passed over, and the library's own place comes from the system, never
  from the folder the app was started in.
- On Unix, a folder and each library in it must be the user's or root's,
  and writable by its owner alone. On Windows that's left to the
  folder's access list, as it is for the DLLs beside it: making
  `mitsuami\extensions` takes write access to the DLL's own folder,
  where the DLLs could be replaced anyway. So an installer must put the
  library where only administrators write, as `Program Files` is: a
  folder made under a drive's root inherits write access for every
  signed-in user (Meson's default prefix there is `C:\`, which puts
  plug-ins in `C:\bin\mitsuami\extensions`), and then any of them can
  plant a DLL that every mitsuami app, an elevated one too, loads.
  libmitsuami's packaging says so. A folder of `MIMI_EXTENSION_PATH` is
  trusted as given there, as Windows trusts `PATH`'s folders.
- On Windows, a plug-in's own DLLs load from its folder, the app's and
  System32, never the current folder or `PATH`
  (`LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_DEFAULT_DIRS`):
  where the app was started can't stand in a DLL for one it imports.

An app that ships a plug-in somewhere else loads it itself, before it
makes its instance: `mimiLoadExtensionLibrary(path)`. That one is the
app's to vouch for, and isn't checked.

#### What a plug-in needs of the library

Beyond what an app does, it has to keep out of the app's way: a node's
`userData` and the instance's one callback are the app's (§7).

| It needs | The call |
|---|---|
| To hear its own nodes, and keep its state with them | `mimiAddNodeListener(node, pfnListener, userData)` |
| That state again, from a node the app passes it | `mimiGetNodeListenerData(node, pfnListener, &found, &userData)` |
| The answer to what it asked the platform (a dialog, the clipboard) | `mimiSetRequestListener(request, pfnListener, userData)` |
| Its own timers | `mimiSetTimerListener(timer, pfnListener, userData)` |
| The way back from its own threads | `mimiPostCallback(instance, pfnCallback, userData)` |
| To tell the app something | `mimiEmitEvent(instance, event)` |
| To give the app a request it answers later | `mimiCreateRequest`, `mimiAnswerRequest` |
| To know it's enabled | `mimiIsExtensionEnabled(instance, name, &enabled)` |
| To know it's called on the instance's thread, where what it keeps per instance lives | `mimiIsInstanceThread(instance, &isInstanceThread)` |
| To say what's wrong with a call to it | `mimiSubmitDebugMessage(instance, severity, data)` |
| Its own translations, in the app's language | `mimiSetExtensionLocales(instance, name, count, locales, fallback)`, `mimiTranslateExtension(instance, name, id, …)` |
| The app's language, and its changes | `mimiGetLanguage`, and `MIMI_TYPE_EVENT_DATA_LANGUAGE_CHANGED` heard with `mimiAddInstanceListener` |
| Numbers and dates outside its messages, the user's way | `mimiFormatNumber(instance, value, &format, …)`, `mimiFormatDateTime(instance, seconds, &format, …)` |

- **A node's listener** hears each event about the node before the app's
  callback does, with data of its own. It's added by a call on a node
  there is, not chained on a create info, so a plug-in follows a node the
  app handed it as it follows one it made. A node has as many as were
  added, called in that order, and they go with it: there's no removing
  one. It
  hears; it can't keep an event from the app. `NODE_DESTROYED` is the
  last it hears, and it always hears it, also when the instance is
  destroyed with the node still in a host's `Ui`.
- **A control's state** is the listener's `userData`: made with the
  node, freed at its `NODE_DESTROYED`. The listener is handed it with
  each event; the control's own functions, which the app calls with
  nothing but the node, get it back with `mimiGetNodeListenerData`. The
  listener's function is the key, so each finds only its own, and a node
  that isn't the control's has none: that's also how a function tells
  its own nodes from others (`found`). A node that's gone has none, and
  nothing is said, so what a plug-in's thread posted for a node before
  it went finds nothing and stops. A plug-in keeps no table of its own.
- **A request's and a timer's listener** hear in the app's place, alone.
  What a plug-in asks the core for on its own account would otherwise
  reach the app's callback with a `userData` the app doesn't know. A
  request's is set as the request is made (an answer never comes inside
  the call that makes it) and goes with its one answer; a timer's goes
  with the timer.
- **`mimiPostCallback`** runs a function on the instance's thread, in
  turn with what `mimiPostEvent` posts, from any thread: the wake of a
  plug-in's own threads, which the app's `POSTED` event isn't for.
- **`mimiEmitEvent`** sends an event of the extension's own range to the
  app's callback, at once. One about a node starts as
  `MimiEventDataNodeHeader` does, is heard by the node's listeners
  first, and is dropped once the node is gone, as the core's are.
- **A request of its own** is made with `mimiCreateRequest`, which gives
  a `MimiRequest` to hand the app, and answered with `mimiAnswerRequest`
  and the extension's own answer event (200 to 299 in its range,
  starting as `MimiEventDataRequestHeader` does, named in its call's
  `@answer`). If the app cancels first, or the node it names or the
  instance goes, the library tells the plug-in (`pfnCancelled`) and
  sends the cancelled answer itself: the size the plug-in said, zero
  after its header. Exactly one answer always comes, and one the plug-in
  sends after that goes nowhere.
- **Its translations** are Fluent files, as the app's are, given under
  its extension's name with `mimiSetExtensionLocales`: a domain of their
  own, so its ids and the app's never meet. Its language follows the
  app's: the one the app shows where it has a translation for it, else
  the user's languages, then its own fallback. `mimiTranslateExtension`
  gives a message as `mimiTranslate` gives the app's (two calls, the
  same arguments), with numbers and dates written by the platform, as
  the app's are; one of mitsuami's own strings it doesn't give is the
  app's. What's missing, or doesn't format, is said to the messenger
  naming it. Both refuse an extension the instance didn't enable
  (`MIMI_ERROR_EXTENSION_NOT_PRESENT`), which covers one the library
  doesn't have. It hears the language change, and its own catalogs
  replaced, as `LANGUAGE_CHANGED`, with its instance listener, and
  formats its text again. The app's language tag
  (`mimiGetLanguage`) is all it needs of the language: the direction is
  the tag's script's (right to left for Arabic, Hebrew, …), which the
  core lays its nodes out by on its own, and a drawn node reads it from
  the tag as the core does.
- **Enabled, and the messenger**: an extension's function checks the
  first before it does anything, as the library's do, and says what was
  wrong with a call through the second, with an id of its own
  (`MIMI-CreateChartACME-series`), so its messages read as the
  library's.

A listener and a posted callback may make the calls the event callback
may.

#### Functions

A function the library doesn't have isn't a symbol at all, and an app or
binding that linked it wouldn't load, so:

```c
MimiResult mimiGetInstanceProcAddr(MimiInstance instance, const char *name, PFN_mimiVoidFunction *function);
```

gives any function by name, and `MIMI_ERROR_FUNCTION_UNSUPPORTED` for one
of an extension that isn't there or isn't enabled. Bindings that load the
library at run time take every function from it.

For a plug-in that's the only way: the library an app links never has
its symbols. So a plug-in's header has no prototypes. It has each
function's `PFN_`, and gives C the function under its own name as an
inline call that finds it through the instance it's called for (its
instance parameter, or its node's instance):

```c
static inline MimiResult mimiSetTextAreaValueROP(MimiNode column, const char *value) {
    /* mimiGetNodeInstance, mimiGetInstanceProcAddr, then the call */
}
```

An app writes `mimiSetTextAreaValueROP(column, "…")` whether the
extension is a plug-in or not. One that calls it often keeps the pointer
instead, as the wrappers do. So a plug-in's function returns a
`MimiResult`, which says it wasn't found, and takes an instance or a
node, to be found by.

#### Numbers

An extension's structure types, events, result codes and the values it
adds to the core's enums mustn't meet another's. As in Vulkan, each
extension has a number `n`, from 1, and its values are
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
`MIMI_XACME_charts`, `mimiCreateChartXACME`.

- No reserved tag starts with `X`, and none of those numbers is
  reserved: the generator refuses both in a reservations file.
- The library registers a name with such a tag only with a number of
  that range, and such a number only with such a tag.
- The generator gives the number from the name (`mitsuami-ffi-gen adhoc
  MIMI_XACME_charts`), so everyone building one extension has the same.
- Two extensions that meet on one number can't both be registered, which
  is said as the second is. Whoever built one of them picks another.
- Reserved, it loses the `X` and takes its line's number. That changes
  its names and its values: its users rebuild. A plug-in may register
  both for a while, so they move when they can.

#### Nodes

An extension's control is made by its own create call
(`mimiCreateChartACME`, with a create info that has `userData` and
`parent` as the core's do) and is a `MimiNode` like any other: layout,
children, focus, `NODE_DESTROYED` and the core's properties work on it.
It's made of the kinds the core has, and `mimiGetNodeKind` says which.
What only it has, it sets through its own functions. Where it's several
nodes the app hears from (a text area in a column), its create info has
a `userData` for each, and its create call gives each back.

#### Writing one in Rust: mitsuami-sys

mitsuami-sys is the API declared for Rust, and all a plug-in depends on
of ours. It links nothing, so it's no second core. It's generated with
the header, from the same source (§12a), but for `plugin.rs`:

- `lib.rs`: the core's types, constants and structs (each with a
  `Default` that's zero with its `type` set), and `Api`, every function
  as a field, filled through the lookup.
- `extensions/<name>.rs`: the same for each extension in
  mitsuami-ffi-platform, with a `Functions::load(instance)`, for a
  plug-in that builds on one.
- `plugin.rs`, by hand: `Extension` (what a plug-in registers, and what
  the generator reads its name and number from), `load` (the whole of a
  `mimiExtensionMain`), and `Extension::call`, which does around a
  function's own work what the library's functions do: the instance
  enabled the extension, the call is on its thread
  (`MIMI_ERROR_WRONG_THREAD` otherwise; `call_any_thread` for a
  function any thread may call), an error is a result and a message, a
  panic isn't the app's to unwind.

```rust
pub static EXTENSION: Extension = Extension {
    name: c"MIMI_XACME_charts",
    version: 1,
    number: 12046,
    requires: &[],
    uses: &[],
    functions: &[mitsuami_sys::function!(mimiCreateChartXACME)],
    // Where it lets go of what it keeps per instance, as one ends.
    instance_ending: None,
};

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiExtensionMain(loadInfo: *const MimiExtensionLoadInfo) -> MimiResult {
    unsafe { mitsuami_sys::load(loadInfo, &[&EXTENSION]) }
}

/// @errors node
/// @param chart kind=MIMI_NODE_KIND_DRAWN
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiCreateChartXACME(
    instance: MimiInstance,
    createInfo: *const MimiChartCreateInfoXACME,
    chart: *mut MimiNode,
) -> MimiResult {
    EXTENSION.call(c"mimiCreateChartXACME", instance, |api| {
        // mimiCreateDrawn, mimiAddNodeListener, …
        Ok(())
    })
}
```

Its crate is a `cdylib`. Its types and constants are worth a file of
their own (`src/api.rs`) on the API's types alone, as its tests take that
file too (below).

mitsuami's builders, the reactive layer and `view!` are for apps on the
Rust API. A plug-in can't use them: they're the core. So a control that's
both a Rust view and a C extension is built twice today, as extras' are
(§14, "The seam", is the design that makes it once).

A view written on mitsuami's Rust API has its calls here, one for one.
What a plug-in's author looks for first:

| In Rust | On the calls |
|---|---|
| `Column`, `Row`, `align`, `gap`, `grow`, children | `mimiCreateNode`, `mimiSetLayout`, `mimiAppendChildren` |
| `.hidden(…)`, `.absolute()` with `top`, `start`, `end` | `MimiLayoutInfo`'s `hidden`, `position` and `inset`, by mask |
| A prop a signal drives (`.text(move \|\| …)`) | The setter, called from a listener: there are no signals across the calls |
| `bind(signal)`, `on_click`, `on_change` | `mimiAddNodeListener`, and the event's type |
| `platform! { macos \| gtk => … }` | `mimiGetToolkit`, asked as it runs: one library serves each OS's toolkits |
| `ui.metrics()` | `mimiGetPlatformMetrics`, `mimiGetTextAreaInsets` |
| `ui.kind(node)`, `ui.parent(node)` | `mimiGetNodeKind`, `mimiGetParent` |
| A view the app passes in (`impl View`) | A node the app made, moved in with `mimiAppendChildren` |
| `spawn_local`, `sleep` | `mimiPostCallback`, a one-shot timer with `mimiSetTimerListener` |
| `open_file(…).await`, `clipboard_text().await` | The request, with `mimiSetRequestListener` |
| `on_cleanup` | The listener's `NODE_DESTROYED` |
| `locales!`, `t!("id", count = n)` | `mimiSetExtensionLocales`, `mimiTranslateExtension` |
| `l10n::language()`, its change | `mimiGetLanguage`, `LANGUAGE_CHANGED` with `mimiAddInstanceListener` |
| `l10n::format_number`, `format_date_time` | `mimiFormatNumber`, `mimiFormatDateTime` |

A plug-in needn't be Rust. The calls are C's, and one written in C
against `mitsuami.h` writes its own header.

#### Its header and registry fragment

An extension's header (`mitsuami/mitsuami_acme_charts.h`) and its
registry fragment are generated from its Rust source by the generator
the core uses (§12a), and bindings merge the fragments they want with
`mimi.xml`. For a plug-in the generator is a program:

```
mitsuami-ffi-gen <crate folder> [--check] [--reservations <file>]
                 [--file <name.rs>] [--no-format] [--oracle]
mitsuami-ffi-gen adhoc <MIMI_XTAG_name>
```

- It holds the core's registry and header as it was built, so it needs
  none of mitsuami's source. Any 1.x generator serves any 1.x extension,
  as a minor version only adds (§15); 2.0 has its own.
- `--check` writes nothing and fails if either file is stale: what an
  extension's tests run. As a library it's
  `mitsuami_ffi_gen::Library::plugin(dir)`.
- `--reservations <file>` adds tags and numbers to the core's, a file as
  `reservations.toml` is: for an extension whose line isn't merged yet.
  It can't take a name or a number the core's has.
- It compiles the header as C and as C++, warnings as errors, always:
  that's what proves the header to those who'll include it. Laying it
  out with clang-format (off with `--no-format`) and checking it against
  cbindgen's reading of the source (`--oracle`) are the author's choice.

The source says what C can't with the same `@` lines the core's does
(§12a): `@errors`, `@param … kinds=`, `@made`, `@answer`. Its
`mimiExtensionMain`, and anything `#[doc(hidden)]`, aren't part of its
API.

#### Testing one

A plug-in's tests are a host: a test binary with mitsuami, mitsuami-ffi
(and mitsuami-ffi-platform, if it uses a platform's extensions) and the
test kit, which loads the plug-in (`mimiLoadExtensionLibrary`) and drives
its nodes as any test does, headless and natively.

- Cargo builds a test's own crate for the tests to link, and a plug-in
  isn't linked: the test builds it itself first (`cargo build --lib
  --message-format=json`, which also says where the library is), or it
  loads a stale one.
- The extension's types come from its own source, included by path
  (`#[path = "../src/api.rs"]`), over the host's types: the plug-in
  takes the API's from mitsuami-sys, the test from mitsuami-ffi.
- Its functions come from `mimiGetInstanceProcAddr` on an instance that
  enabled it, as an app's do.
- What a listener does is in the tree before the turn that called it
  commits, so the kit's settling sees it as it sees any change. What it
  can't see is work a plug-in does off the turn, on a thread of its own,
  until that comes back by `mimiPostCallback` or a timer: a test waits
  for what it shows, as it would for any app's.

#### Shipping one

A plug-in installs one library into `mitsuami/extensions` of whatever
has the API, and for those who build against it its header, its registry
fragment and wrappers (§12b), which libmitsuami-gen makes from the
fragment for anyone.

libmitsuami does this for extras: with its `extras` option, each of its
packagings builds mitsuami-extras' plug-in with the library and installs
it beside it, with its header and wrappers among the library's. A
distribution may put that one file in a package of its own.

## 11. Threads

Every call is on the instance's thread, except:
`mimiPostEvent`, `mimiPostCallback`, `mimiIsExtensionEnabled`,
`mimiIsInstanceThread`, `mimiSubmitDebugMessage`, `mimiAcquireSurface`,
`mimiReleaseSurface` and the surface queries (any thread), and `mimiResultToString`,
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
handlers, so the registry also says what belongs to what:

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

The generator is a crate of its own, mitsuami-ffi-gen, and a program
(§10), so an extension generates its header and registry fragment as the
core does, and fails its tests the same way when either is stale. From
the one model it writes:

- the core's header, `mimi.xml`, and the table `mimiGetInstanceProcAddr`
  finds the core's functions in (`src/commands.rs`);
- each extension's header and fragment; for a plug-in, against the
  core's registry as the generator holds it, with the inline calls that
  stand for prototypes (§10);
- mitsuami-sys: the same declarations for Rust, the core's and the
  platform extensions' (§10).

It writes no wrappers: those are libmitsuami's (§12b). It checks that
every value is in its owner's range: the core's below 1000000000, an
extension's in the thousand its number reserves. It checks an extension
against the reservations: the core's, and for a plug-in those it's given
beside them, or that its name and number say it's unreserved (§10).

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
- libmitsuami is where the core and the extensions it ships meet: there
  `mimi.xml` and their fragments are at hand, so there the helpers cover
  extras' kinds as they cover the core's. Its generator, libmitsuami-gen,
  is a crate, so a plug-in that ships on its own makes its wrappers with
  it, from its fragment and `mimi.xml`.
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
events from it, not from `pfnEventCallback`. It isn't written (§14).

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

## 13. What the API asks of the core

The API is a layer over the core's `Ui`, and adds nothing the Rust API
lacks. What it relies on, each part of mitsuami 3.0:

- `NodeId` is 64-bit, counted across the process's `Ui`s, and never
  reused (it can't wrap in practice: 2⁶⁴ nodes). A handle is its id.
- An event's strings, and the events of nodes destroyed with a parent,
  reach the API: `NODE_DESTROYED` for each node of a subtree.
- One-shot services answer exactly once, `Cancelled` when their window or
  the app goes first, and can be cancelled by the app: what they show is
  taken down. In Rust, dropping an alert's or a file dialog's future does
  it: each has a `DialogId`, and `Services::dismiss` takes it down as its
  window's going would.
- Embedded mode: each backend's `start`, beside its `run_with`, which
  hooks the `Ui` into a loop the host turns and returns an `Embedded`
  that can `pump` it from outside, and `App::start` over them.
- Which kinds take which props, and send which events, as data
  (`Prop::applies_to(kind)`, beside `affects_measure`). A new widget
  fills it in with its props. The headless backend refuses a prop on a
  kind that doesn't take it, as it does any command the protocol doesn't
  allow, so the tests of every widget check the table against what the
  builders set. The API refuses by the same table (§9), and the registry
  is written from it (§12a).
- Rows that change a few at a time are a `RowStore`'s splices, which the
  core and the platform's list take as they are (`Command::SpliceRows`):
  `mimiInsertRows` and `mimiRemoveRows` cost the rows they name, not the
  list's.

Plug-ins ask nothing of the core: everything in §10 is in mitsuami-ffi,
over the same `Ui`.

## 14. Where it stands, and what's next

Nothing is released: 1.0 is this document made true and run everywhere.
The API is whole, and at parity with the Rust API: what a Rust app can
do, a C app can, and a feature lands in both at once. The exceptions are
the reactive layer and `view!`, which are Rust's way of writing a UI,
and which bindings write in their own language over these calls.

### Where it has run

| | Headless | GTK | Kirigami | AppKit | WinUI |
|---|---|---|---|---|---|
| The core (`tests/ffi.rs`, `runs.rs`, `dialog_cancel.rs`) | yes | yes | yes | yes | yes |
| The platform extensions and `MIMI_ROP_testing` | yes | yes | yes | lists, enables and acquires a surface; calls none of their functions | yes, tweaks, native views and the app-wide choices too |
| Embedded mode (`tests/embedded.rs`) | yes | yes | yes | yes | refused, as designed (§6) |
| The header and `examples/counter.c`, warnings as errors | | `cc`, `c++` | | Apple clang, C99 and C11 | MSVC: default C, C11, C17, C++17 |
| Plug-ins: registering and the calls of §10 (`tests/plugins.rs`) | yes | yes | yes | yes | yes |
| Plug-ins: the loader and discovery | yes | yes | yes | yes | yes, elevated too (by hand) |
| The calls (`tests/parity.rs`) | yes, 18 tests | yes, 18 | yes, 18 | yes, 18 | yes, 18 |
| The widgets' suites on the calls (`MITSUAMI_CALLS=1`) | yes | yes | yes | yes | yes |
| `MIMI_ROP_extras` as a plug-in | yes | yes | yes | yes | yes |
| A Rust plug-in's own library translating through its host (`tests/plugin_library.rs`) | yes | | | | |
| `MIMI_BTV_editor` as a plug-in, drawing | yes | yes, on Wayland | | yes | yes, on Win32 |

Empty is not run. libmitsuami's packaging test builds and runs C and C++
apps on the core, with extras' plug-in installed and without, on Linux,
macOS and Windows.

Known to be missing where it hasn't run:

- Embedded mode's second instance in one process: an instance made after
  another was destroyed inside a pump (GTK keeps its tick scheduler only
  while it's still its own) runs headless in the tests, never natively.

- The editor's X11 surface handles are untried: on Linux it has drawn on
  Wayland only.
- GTK's private test display (Broadway) has no GPU surface, so a plug-in
  that draws on one is tested there without its renderer, as headless.
  Drawing is tested with `MITSUAMI_SHOW_WINDOWS=1`, on a compositor.

### What's next

In the order it's needed.

**1. Publishing.** mitsuami-ffi, mitsuami-ffi-platform, mitsuami-sys and
mitsuami-ffi-gen go to crates.io with mitsuami 3.0, the generator
installable (`cargo install mitsuami-ffi-gen`), and mitsuami-model,
mitsuami-widgets and mitsuami-calls with them. They're ready: each builds
from its package. The generator holds the core's registry and header as
copies in its own crate (`core/`), as a published one hasn't
mitsuami-ffi's folder; the header test writes them, checked stale as the
rest is. mitsuami and mitsuami-ffi take the test kit by path alone, as it
depends on both and crates.io takes no cycle. Until 3.0 they come from
git, and a plug-in's manifest names the branch.

**2. Unloading.** Not designed, and not planned: a registered extension
lives as long as the process. Its listeners and the app's handles to its
nodes would have to end first, and nothing asks for it.

Done since: a plug-in hears each instance that enabled it end
(`pfnInstanceEnding` in its registration), once and first, before the
library answers what waits and tells its listeners their nodes ended,
so it lets go of what it keeps per instance; the loader runs everywhere (Windows discovery leaves a
folder's protection to the installer, §10); destroying an instance
whose run didn't end answers what waits, cancelled, before its
listeners hear their nodes end; one Rust API on both sides of the calls
(the seam, below).

**On hold:**

- `mitsuami_app.h` (§12b): handlers per node in C. The C showcase moved
  to the helpers without it, on the one switch.
- The warning for a property a platform ignores (§5): no backend says
  yet which it ignores.
- `mitsuami.hpp` as a project of its own (§12b): only if it comes to be
  released on its own.

### The seam: one Rust API, the core or the calls under it

Steps 1 to 5 of the order below are built: the operations are a trait,
`Operations` (`mitsuami-model/src/ui.rs`), and the `Ui` a view is
handed is a handle over one, carried out by the `Core` or, in a plug-in,
by `mitsuami-calls`' `Calls` over the C API. The model is a crate of its
own, `mitsuami-model`, apart from the core; extras' widgets and bemtvi's
editor are each one source, built on either. What follows is the design,
and each step below says what it became and what's left of it.

**The observation.** mitsuami's Rust API has three layers, and only the
bottom one knows a platform:

```
view!, #[component], signals        Rust's own, over the builders
builders, View, lists, services     call a Ui's operations
the Ui                              the tree, layout, the backends
```

The builders never reach a backend. They ask a `Ui` to make a node of a
kind, set a prop, set a style, put a child in, hear an event, run a task,
ask a service. `mimi*` is a C ABI over that same `Ui`, call for call. So
the builders and a C app are two clients of one list of operations, and
today that list is written down twice without either saying so: as the
`Ui`'s methods, and as the header.

**The seam.** The `Ui` a view is handed becomes a handle over those
operations, with two things that carry them out:

- *The core*: today's `Ui`, in the library and in a Rust app. Nothing
  about it changes: the same tree, the same turn.
- *The calls*: each operation done through `mimi*`, in a plug-in. No
  tree of its own: the host's is the tree.

Everything above the seam is one source, compiled for either:
the builders, `View`, the reactive layer, `view!`, and a crate of
controls written on them. `View::build(self, ui: &Ui)` keeps its
signature, so no app and no control changes. mitsuami-extras is one
crate again, a library for Rust apps and, with an entry point
(`mimiExtensionMain`) and its C functions over the same views, a
plug-in. bemtvi's editor is its view, `bemtvi-mitsuami`, on the calls,
and its second host goes.

A plug-in has the reactive layer in it, its own copy: signals and effects
never cross, only handles and callbacks do. It has no core in it.

**What the seam is made of.** What the builder side calls on a `Ui`
today, which is a small part of what a `Ui` has:

| A view does | On the core | On the calls |
|---|---|---|
| Makes a node, a window | `create`, `create_window` | `mimiCreateNode` and the create calls of lists, tables, trees, drawn nodes, scroll views; `mimiCreateWindow` |
| Sets what it shows | `set_prop` | the typed setters (§9), `mimiSetRows` and the rest by prop |
| Lays it out | `set_style`, `update_style` | `mimiSetLayout`, and the two enum properties that are style |
| Names it for assistive technology and tests | `set_a11y`, `update_a11y`, `set_test_id` | the `A11Y_*` and `TEST_ID` properties, `mimiSetA11yRole`, `mimiSetA11yLabelledBy` |
| Builds its tree | `append_child`, `insert_child`, `set_children`, `destroy` | `mimiAppendChildren`, `mimiInsertChild`, `mimiSetChildren`, `mimiDestroyNode` |
| Hears it | `on_event` | `mimiAddNodeListener`, the event decoded |
| Asks about it | `exists`, `kind`, `props`, `style`, `a11y`, `parent`, `children`, `frame`, `visible_rect`, `window_of`, `metrics` | `mimiIsNodeValid`, `mimiGetNodeKind`, the getters (§9), `mimiGetParent`, `mimiEnumerateChildren`, `mimiGetNodeFrame`, `mimiGetVisibleRect`, `mimiGetPlatformMetrics` |
| Moves focus and scrolls | `focus`, `focused`, `set_tab_index`, `select_text`, `present`, `scroll_to`, `scroll_into_view`, `scroll_to_row` | `mimiFocusNode`, `mimiGetFocusedNode`, `mimiSetTabIndex`, `mimiSelectText`, `mimiPresentWindow`, `mimiScrollTo`, `mimiScrollIntoView`, `mimiScrollToRow` |
| Asks a service | `alert`, `open_file`, `save_file`, `clipboard_text`, `set_clipboard_text`, `trash`, `launch`, `notify` | the request, with `mimiSetRequestListener`: its future resolves at the answer |
| Sets menus | `set_menu`, `set_window_menu`, `set_tray` | `mimiSetMenu`, `mimiSetMenuBar`, `mimiSetTray` |
| Runs later | `spawn_local`, `sleep`, `now`, a task's cancelling, a timer's waking | a task polled from `mimiPostCallback`; a one-shot timer with `mimiSetTimerListener` |
| Watches a size | `observe_size`, `unobserve_size`, `measured_size` (`use_size`, `use_viewport`) | a node listener's layout event and `mimiGetNodeFrame` |
| Shows rows | `scroll_to_row`, `splice_rows` | the list's and table's row calls |
| Sends a composed widget's event | `emit` | `mimiEmitEvent` |
| Hears the app | `on_notification_activated`, `on_reopen`, `tray_shown`, `quit`, `withdraw_notification` | their listeners and calls, or "not on the calls" where a plug-in can't |
| Translates | `t!`, `tr!`, `l10n::language()`, a library's catalogs (`l10n::set_domain_locales`, `with_domain`), `l10n::format_number`, `format_date_time` | `mimiTranslate`, `mimiTranslateExtension`, `mimiSetExtensionLocales`, `mimiGetLanguage`, `LANGUAGE_CHANGED`, `mimiFormatNumber`, `mimiFormatDateTime` |

The rest of a `Ui` isn't the seam's, and stays the core's alone:

- *Running it*: `tick`, `commit`, `process_events`, the clock, the
  services installed, the app's info. The host runs the `Ui`; a plug-in
  is called from inside its turn.
- *Testing it*: `native_state`, `inspect`, `capture`, `perform`,
  `synthesize`, the accessibility tree. The test kit drives the host's
  `Ui`, where a plug-in's nodes are; from C that's `MIMI_ROP_testing`.

**Parity, by the compiler.** The rule is that what a Rust app can do, a
C app can. Today an audit holds it. With the seam it holds by
construction, twice:

- An operation added to the seam has to be given both ways. Until
  there's a call for it, the calls' side doesn't build.
- The values that cross are exhaustive enums, matched without a `_` arm
  as the backends match them: a new `Prop`, kind of node or event fails
  to build in the calls' side until the API has its property, kind or
  event struct.

So the Rust API can't grow ahead of the C API by oversight. It can only
do it by someone writing "not on the calls" in a match arm, where it's
read.

**One table, both ways.** A `Prop` and a C property, a `UiEvent` and an
event struct, a `Style` and a `MimiLayoutInfo` each correspond one to
one. mitsuami-ffi reads the C side into the core's (the setters, §9) and
since the getters also writes the core's back out (§9), each by hand, in
two places. The calls' side needs both again, the other way round. They
become one description per property, event and layout field, from which
each direction comes, in a crate both sides have: what the setters, the
getters, the events the library sends and the calls' side all read. The
generator's `@default`s (§12a) are already read this way. Built in
mitsuami-calls: `table` (properties, node kinds, colours, roles, window
sizing), `layout` (a `MimiLayoutInfo`, field by field) and `events`
(which C event carries each `UiEvent`, a sample of each, and the decoding
back), each matching the model's values with no `_` arm. `SurfaceInput`
grows (`#[non_exhaustive]`), so there every crate but the model needs
one: the model lists one of each kind itself (`one_of_each`), where the
compiler finds one left out, and `parity.rs` sends each through C.

**The crates.** A plug-in must have the types and the handle, and must
not have the tree, layout and the backends, or it's a second core. So
mitsuami-core divides:

- *The model*: `NodeId`, the kinds, `Prop`, `Style` and units, the
  events, the services' requests, the `Ui` handle and its operations,
  `View`, the element, list, table and tree builders, tasks. What a view
  is written with.
- *The core*: the tree, layout, the turn, the backend contract and the
  `Command` protocol. The one thing that carries the operations out for
  real. It gives the model's names again, so `mitsuami::core::Prop` is
  where it was.
- *The calls' side*: the operations over mitsuami-sys, with the table.
  What a plug-in has in the core's place.

mitsuami-widgets and mitsuami-macros need the model only. An app's
`mitsuami` is the model and the core, as now; a plug-in's is the model
and the calls' side, by a feature, under the same `mitsuami::prelude`.
That's a change to the crates' layout and not to what an app writes,
and it's mitsuami 3.0's to make, while 3.0 isn't out.

**What differs on the calls.**

- *A failure*: the core's operations can't fail, and a call can (a node
  gone, a kind that doesn't take a prop). The builders can't make most
  of them, as they don't compile a prop its kind doesn't take; the rest
  are said by the debug messenger, as a C app's are, and the operation
  does nothing.
- *An ask is a call*: `ui.kind(node)` and its like read the tree on the
  core and cross the calls in a plug-in. A view that asks in a loop pays
  for it there.
- *Closures*: an event's handler, a list's row builder, a drawn node's
  draw are closures in Rust and callbacks with `userData` in C. The
  calls' side boxes each and frees it at its node's `NODE_DESTROYED`,
  which a listener always hears (§10).
- *The scope*: a view's reactive scope ends with its node. On the core
  the node's handler going ends it; on the calls it's the listener's
  `NODE_DESTROYED`.
- *Translations*: a plug-in's library has its own copy of the model,
  with no `Ui` of its own to translate with. `Calls::start` gives that
  copy the host's (`mitsuami_calls::l10n::OverCalls`): a library's
  catalogs (`l10n::set_domain_locales`) go to the host with
  `mimiSetExtensionLocales`, under the domain's name, which is its
  extension's; `t!` and `tr!` come back from `mimiTranslateExtension`
  (`mimiTranslate` outside any domain), formatted by the host, so
  numbers and dates are its platform's; `l10n::format_number` and
  `format_date_time` outside messages are `mimiFormatNumber`'s and
  `mimiFormatDateTime`'s; `l10n::language()` is `mimiGetLanguage`'s;
  and `LANGUAGE_CHANGED` reads every message again.
  Linked into the host (the test kit's calls), the model is the host's,
  and the domain is in its localization directly. Either way the views
  name their domain where they're built, `l10n::with_domain`, as a
  library of views on the core does: the calls can't tell a plug-in's
  views from the app's it's handed.
  `tests/plugin_library.rs` runs the plug-in's case, with one built as
  a library of its own (`tests/l10n-plugin`): one linked into the host
  has the host's model.

**What can't cross.** A custom widget (`CustomWidget`, a kind of its own
with a render per backend) is code in the backends: its crate is the
core's side by what it is, and can't be a plug-in. A plug-in draws, or
wraps a native view through its platform's extension, or composes. That
is §10's limit, unchanged.

**What the API lacked, that the calls found.** All added: reversed
directions, lengths that are shares of the window (`MIMI_LENGTH_UNIT_VW`,
`VH`, `VMIN`, `VMAX`), a grid track of its least content
(`MIN_CONTENT`), a layout's `display` (flex, grid, block) and
`alignContent`, taking a table's sort away (`MIMI_SORT_ORDER_NONE`), a
scroll view's axes after it's made (`MIMI_ENUM_PROPERTY_SCROLL_AXES`), a
tray icon from an image's bytes or with one for dark backgrounds, a
launch's working directory, the app's menus' choices heard by the
plug-in that set them (`mimiSetMenuListener`), the app's events about
no node heard by a plug-in with the app (`mimiAddInstanceListener`: a
notification clicked, the app launched again, the language changed), its
instance ending (`pfnInstanceEnding`), and its own translations in the
app's language (`mimiSetExtensionLocales`, `mimiTranslateExtension`, and
`MIMI_TRANSLATION_ARG_TYPE_NONE` for an argument with no value), and
numbers and dates written by the platform outside messages
(`mimiFormatNumber`, `mimiFormatDateTime`). The calls say a gap only for what can't cross:
surface input added to the model after the C API (it grows), and a
style's own scrolling on a node that isn't a scroll view.

**Proving it.** The widgets' tests (`crates/mitsuami/tests`) build views
and check them through the test kit. Run a second time with the views
built on the calls' side, over the same headless core in the same
process, they check every builder through the C API: the functions are
linked in, so no library is loaded, and the calls' side takes them from
`mimiGetInstanceProcAddr`. A widget whose test passes on the core and
fails on the calls has found a gap. That run is the parity test, and it
replaces the audit.

It runs: `MITSUAMI_CALLS=1 cargo test -p mitsuami` builds each test's
views on the calls (mitsuami-test's `calls` feature), and the whole
suite passes there. The tests that reach the `Core` itself (`ui.core()`,
the backend's own state) are marked `core` and left out of that run,
and a gap the calls report fails the test that met it. `tests/parity.rs`
in mitsuami-ffi keeps its own checks: every event C carries, sent
through the calls.

What the run found and fixed: a page chosen before a tab view has its
pages; a row's view rebuilt before its old one's end was heard; a node
ref's size following it to the node built after; an alert closed with
its window answering its cancel button; a tree's spinner held back
twice, once in the plug-in and again in the library, which now says it
holds it back (`delays_spinners`); a row's context menu found through
the containers a cell's view sits in.

**In order.**

1. (Built.) The operations, as a trait the core's `Ui` implements, with the
   builders moved onto it. No behaviour changes; the headless and native
   suites say so.
   What isn't an operation (running the `Ui`, testing it, the backends'
   calls) is the `Core`'s, which a host reaches with `ui.core()`; on a
   `Ui` over the calls that panics, and views can't name it, so they use
   operations only.
2. (Built.) The model apart from the core, as crates. `mitsuami-model`
   has what views are written with and no tree; `mitsuami-core` has the
   `Core`, the tree, layout, `Command` and the backend contract, and
   re-exports the model at the same paths, so `mitsuami::core::Prop`
   is where it was. mitsuami-widgets depends on the model alone. A
   host reaches a `Ui`'s core with `ui.core()` (`UiCore`), and makes
   one with `Core::start(backend)`.
3. (Built.) The table, with the setters, getters and
   events of mitsuami-ffi read from it. The header doesn't change; its
   test says so. It's `mitsuami-calls`' `table`: a two-way map per C
   property (texts, flags, numbers, colours, strings, every choice's
   enum), which mitsuami-ffi's setters read and its getters through them,
   and `carried`, which says for every `Prop`, with no `_` arm, the
   property or call that sets it, or why none does: made with its node,
   a platform's extension's, the core's own from the style (a text's
   alignment, a node's direction, a split's panes), or a gap. It names
   no gap today. `layout` and `events` are the layout's and the events'
   tables, both ways: `mimiSetLayout` and `mimiGetLayout`, the library's
   events and the calls' decoding read them.
4. (Built, but for the widgets' suites.) The calls' side, and the widgets' tests run on it. The
   gaps it finds, closed. `mitsuami-calls`' `Calls` is an `Operations`
   over mitsuami-sys's `Api`: `Calls::start(api, instance)` gives a
   plug-in its `Ui`. It makes nodes and windows, sets props through the
   table (a range and its step through `mimiSetNumberRange`), the layout
   through `mitsuami-calls`' `layout`, accessibility and test ids, builds
   the tree, asks about nodes, focuses and scrolls, hears a node's
   clicks, changes, submits, searches, focus and hover through a listener
   (freed at `NODE_DESTROYED`), and every other event C carries, and runs
   tasks and timers from `mimiPostCallback` and C timers. Props with a
   call of their own go through it (keys, file drops, suggestions, vector
   icons, image pixels, sidebar sections, row files, windows' frame,
   least size and modality), as do roles, labelling nodes and windows
   sized by their content. A scroll view is the library's
   (`mimiCreateScrollView`), its content the view's own; a tree is
   `mimiCreateTree`'s, its rows given as top rows, each open row's
   children and the open set; a window's own menus, the app's menu bar
   and the tray go through `mimiSetMenuBar` and `mimiSetTray`, and run
   their handlers when the window, or for the app's, the listener
   `mimiSetMenuListener` sets, hears a choice. What it can't carry it says to the debug messenger and lists in
   `Calls::gaps` ("What the API lacks", above). Every service is a future over its request
   (alerts, dialogs, the clipboard, the trash, launching, notifications),
   answered by the request's listener. A node's menus (a context menu,
   a menu button's) go through `mimiSetMenu`; one built as it opens is
   built at `MENU_OPENING`, and a choice comes back as the core's. A GPU surface is acquired at `SURFACE_READY`,
   with its handles from the surface extension the instance enabled, and
   hears its resizes, input and window as on the core. A list is made by
   `mimiCreateList`: as the library builds a row (`pfnBuildRow`), the
   model's `List` hears `RowShown` and mounts into the library's row
   node, and hears `RowHidden` when the library lets it go. A table is
   made by `mimiCreateTable` with its columns: a row's first cell the
   library builds (`pfnBuildCell`) mounts the model's row, each cell
   takes the library's cell node, or a container moved into it when the
   library builds it, and the row goes with its last cell. A composed widget's own events go to its handlers on
   the calls' side, in the next turn, as on the core: a Rust value no C
   event carries. A size watched follows `NODE_RESIZED`, which the
   calls' side turns on (`REPORTS_SIZE`) for each node a view watches. `mitsuami-ffi/tests/parity.rs` builds views
   on it over the headless core in the test's process, through the
   lookup a plug-in is handed (`host::proc_addr`): texts, buttons,
   checkboxes, switches, text fields, sliders, selects, progress bars,
   separators, flex and reversed layout, lists, tables, trees, scroll
   views, menus, a window's and the app's menus, the tray, services, surfaces, props set by their
   own calls, roles and window sizing pass with no gap, and every event C
   carries crosses and comes back as it left. The widgets' own suites
   don't run on it yet. Extras' plug-in, the first on it, asked for
   three things the API now has: `mimiSetNodeUserData`, so a node a
   Rust view made carries the `userData` its C function promised;
   `MimiPlatformMetrics`' spacing scale and containers' insets, so the
   calls' metrics are the core's; and `Ui::toolkit` (`Toolkit`, from
   `mimiGetToolkit` on the calls, the backend's on the core), so a view
   built once for GTK's library and Qt's picks at run time where
   `platform!` picks at compile time. A crate of views depends on
   `mitsuami-widgets` (its `prelude`), not on `mitsuami`, which brings
   the core and a backend.
5. (Built.) Extras as one crate. bemtvi's editor on its view. Extras'
   widgets are one source, in the published crate on `mitsuami-widgets`
   alone; its plug-in (the unpublished `mitsuami-extras-ffi`) builds them
   on `Calls`, tags them with the app's `userData`, and links no core.
   bemtvi's editor view builds on the model and the widgets, and its
   plug-in builds it on `Calls`: its second host is gone, and it draws on
   a GPU surface acquired through the calls, on GTK on Wayland (a headless
   sway with `WLR_RENDERER=gles2` and floating windows).

## 15. Compatibility

Once 1.0 is released, the API changes in only these ways. A minor version
adds; a patch fixes; anything else waits for 2.0, a new soname
(`libmitsuami.so.2`) beside the old one. Until then nothing is released,
and the API is shaped so the rules can hold: every create and request
info has `flags`, and every struct the app allocates that may grow has
`type` and `next`.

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
its divider), is a patch too.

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

**Checked.** mitsuami-ffi-gen's `compat` test holds the registry to
these rules: the core's `mimi.xml` and each platform extension's
fragment, against its baseline in `registry/baseline/`. It fails on a
name gone, a command's or a callback's signature changed (its
parameters' names too, which bindings call by), a member added, moved,
retyped or taken from a struct the app allocates or a value struct, a
struct only the library allocates (`returnedonly`) changed but at its
end, and a value's or an extension's number moved. Comments and registry
attributes are left out, as words. Until 1.0 a baseline is a snapshot,
and a break is made on purpose: `MITSUAMI_ACCEPT_ABI_BREAK=1 cargo test
-p mitsuami-ffi-gen --test compat` makes the registries as they are the
baselines. From 1.0 a baseline is the last release's, written as the
release is made. A plug-in's author checks a fragment the same way:
`mitsuami-ffi-gen compat <old.xml> <new.xml>`.

**Plug-ins** are held by the same rules from the other side: what a
plug-in built for 1.x calls is there in every later 1.x, and it's refused
by a library older than the minor it was written against (§10). What the
library gives a plug-in as it loads (`MimiExtensionLoadInfo`) is the
library's to allocate, so it may grow at its end; what a plug-in passes
(`MimiExtensionRegistrationInfo`, `MimiRequestCreateInfo`) grows by
`next`. An unreserved extension (an `X` tag) promises nothing: its names
and numbers change when it's reserved.

