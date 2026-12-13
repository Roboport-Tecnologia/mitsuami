# Paths that aren't UTF-8, and `mimiShowFatalError`'s thread

Two gaps the December 2026 security review found in the C API, which each
needed a decision about the API. Each says what happened, where, what
could be done, and what was chosen. Both recommendations were taken and
are done (2026-12-12): paths are the platform's own bytes, marked
`path="true"` in the registry (1b, `src/paths.rs`), and
`mimiShowFatalError` refuses another thread, writing to stderr (2c).

## 1. Paths that aren't valid UTF-8

### What happened

The API's strings are UTF-8 (DESIGN.md §8), and paths are strings, so a
path the platform hands over that isn't valid UTF-8 is changed on its way
to the app, and one the app has can't be passed in.

Out, to the app, each through `to_string_lossy`, which puts U+FFFD for
what isn't UTF-8:

- the open and save dialogs' answers (`requests.rs`, `answer_paths`);
- `FILES_DROPPED` (`events.rs`);
- `REOPENED`'s files, those the app is asked to open (`events.rs`).

The app gets a path that names another file, or none: a save dialog's
answer writes somewhere the user didn't choose, or fails. Nothing says
so.

In, from the app, through `text()`, which refuses what isn't UTF-8 with
`VALIDATION_FAILURE`:

- `mimiSetRowFiles`' paths, `MIMI_TEXT_PROPERTY_FILE` (file icons),
  the dialogs' `startFolder`, `mimiLaunch`'s path, `mimiMoveToTrash`'s paths,
  `mimiCaptureWindow`'s path.

That's safe, but such a file can't be shown, dragged, launched or
trashed.

Where it happens:

- **Linux:** file names are bytes, in no encoding. Names from old
  archives, other systems' disks or a Latin-1 locale aren't UTF-8. This
  is where it matters.
- **Windows:** names are UTF-16 that may hold lone surrogates. Rare, made
  by programs, not people.
- **macOS:** APFS and HFS+ keep names in UTF-8, so it doesn't happen.

The core and the backends hold paths as `PathBuf`, so they lose nothing.
Only the C boundary converts.

### What could be done

**a. Report and leave out.** Keep UTF-8. Out: a path that isn't valid
UTF-8 is left out of `FILES_DROPPED` and `REOPENED`, and a dialog whose
answer has one answers `MIMI_REQUEST_OUTCOME_FAILED`. Each sends a
warning to the messenger naming the path, lossily, for people to read.
In: no change. WinUI's dragged-out files already do this. *Small, and
never wrong, but those files are out of the app's reach.*

**b. Paths in the platform's own bytes.** Keep `const char *` for paths
but document them as the file system's encoding, not UTF-8: on Unix the
OS's bytes (UTF-8 in practice, but not checked), and on Windows WTF-8,
which is UTF-8 that may also encode lone surrogates. That's what Rust's
`OsStr::as_encoded_bytes` gives, so out is one call. In, Unix takes any
bytes; Windows checks the bytes are WTF-8 before
`OsStr::from_encoded_bytes_unchecked`. Paths can't contain NUL, so
NUL-terminated still works. Apps on Unix pass them to `open` as they
are. On Windows, apps convert WTF-8 to UTF-16 for `_wfopen` and
`CreateFileW`, the same work any UTF-8 needs there. The C++ wrapper's
`std::filesystem::path` does it. *Every file is reachable, with no new
types. The cost is that a path is no longer a string the app can show
without care: it shows it lossily, as file managers do.*

**c. A path type.** `MimiPath { const uint8_t *bytes; uint32_t length; }`
in the same encoding as b, used wherever a path goes. *Clearer in the
header, but a new struct on a dozen calls and events, for what b gets
from documentation.*

**d. Both strings.** Each path event carries a UTF-8 display string and
the raw bytes. *Doubles every path field.*

**Recommendation: b**, marked in the header the way `@len` marks
lengths, as a `@path` tag the generator puts in the registry, so the
wrappers give a path type (`std::filesystem::path` in C++). Until then,
a is a one-day change that stops the silent wrong paths.

## 2. `mimiShowFatalError` off the main thread

### What happened

It's `@global`: no instance needed, for errors before one exists. Its
doc says "call it on the main thread", and nothing checks. What each
platform does from another thread:

- **AppKit:** returns without showing anything (`MainThreadMarker::new`
  is `None`), and the call says `MIMI_SUCCESS`. The user never sees the
  error.
- **GTK:** `gtk::init()` runs on that thread, which makes it GTK's. A
  later `mimiCreateInstance` on the main thread fails.
- **Kirigami:** makes the `QApplication` on that thread, which Qt
  requires to be the main one. Qt warns and later breaks.
- **WinUI:** `MessageBoxW` works from any thread, so nothing goes
  wrong.

Nothing is memory-unsafe, but DESIGN.md §11 promises
`MIMI_ERROR_WRONG_THREAD` for a call on the wrong thread.

### What could be done

**a. Check, and refuse.** On Linux the main thread's id is the process
id (`gettid() == getpid()`). On macOS, `pthread_main_np()`. With an
instance, the instance's thread is the one to use, as for any call.
Windows needs no check. Each refusal returns `WRONG_THREAD`, which the
app can still print. *Small, and the behaviour matches the doc.*

**b. Show it from any thread.** Send it to the main thread and wait.
Before an instance there's no loop to send to, and an app that fails
early often has none yet. Showing it on the main thread would need that
thread to be free, which the caller can't promise. *Not workable in
general.*

**c. Fall back.** Off the main thread, write the title and message to
stderr and return `WRONG_THREAD`. *a, with something left for the
user when the app was started from a terminal.*

**Recommendation: c**: a's check, plus the stderr line, as the library's
messages already go there when there's no messenger.
