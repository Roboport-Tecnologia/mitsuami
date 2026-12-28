# mitsuami

## Native always wins

Being native on each platform is this project's reason to exist. mitsuami
bends to each platform's native controls, never the other way around:

- Widgets behave, size, animate and respond as the platform's own control
  does. Don't override a native control to make platforms uniform (sizes,
  snapping, step sizes, selection, focus rules).
- Props the app sets are passed through for the platform to use as it uses
  them; where a platform has no equivalent, it ignores them.
- Tests assert what every platform does (relative sizes, directions, events),
  not one uniform number. Where platforms differ, say so in a comment and in
  `docs/ARCHITECTURE.md`.
- A backend may fill in a behaviour its platform lacks when the other
  platforms share it and the platform's own apps build it the same way,
  e.g. GTK scales snap to their step in `change-value`. Say so in
  `docs/ARCHITECTURE.md`.
- The core enforces a rule only when a platform makes the alternative
  impossible, e.g. a `Select` always has an option chosen because GTK's
  drop-down can't show none.

## The C API is first class

The C API (`mimi*`, `crates/mitsuami-ffi`, its extensions in
`crates/mitsuami-ffi-platform`) is as much mitsuami's API as Rust's, and
must always be at feature parity with it: whatever a Rust app can do, a C
app can. A feature isn't done until it's in both, in the same change:

- Every new widget, prop, event, layout field, service, window or app
  option, and test kit action reaches C too, with its test in
  `crates/mitsuami-ffi/tests` (or the extension's), and its header and
  registry regenerated (`MITSUAMI_UPDATE_SNAPSHOTS=1 cargo test -p
  mitsuami-ffi --test header`, and `-p mitsuami-ffi-platform` for an
  extension's). That writes mitsuami-sys too.
- What's one platform's (a backend's app-wide choice, a native tweak)
  goes in that platform's extension (`MIMI_ROP_<platform>_native`); what
  the Rust test kit does goes in `MIMI_ROP_testing`.
- Those are the only extensions in the library: they reach into the
  backends. Every other is a plug-in, a library of its own on the C API
  alone (`DESIGN.md` §10), as mitsuami-extras' and bemtvi's are. What a
  plug-in needs and can't do is a gap in the C API: add the call, with
  its test in `crates/mitsuami-ffi/tests/plugins.rs`.
- The reactive layer and `view!` are the only exceptions: they're Rust's
  way of writing a UI, which bindings write in their own language over
  the C calls.
- Once 1.0 is released, the C API only grows as
  `crates/mitsuami-ffi/DESIGN.md` §15 allows: new calls, values, flag bits
  and chained structs, never a changed layout or signature. mitsuami-ffi-gen's
  `compat` test holds the registries to their baselines
  (`registry/baseline/`); before 1.0 a break is accepted on purpose with
  `MITSUAMI_ACCEPT_ABI_BREAK=1 cargo test -p mitsuami-ffi-gen --test compat`,
  never as a side effect of regenerating the header.
- The `mimi*` calls are primitives, Vulkan-style; ergonomics are the
  bindings' (libmitsuami's C and C++ wrappers, mitsuamia's C#), generated
  from the registry. Tell their sessions what changed in the API.

## Layout

- `crates/mitsuami-reactive`: signals, computed values, effects, owners,
  context.
- `crates/mitsuami-model`: what views are written with, with no tree or
  backend: props (`widget.rs`), styles and units, events, the `Ui` handle
  and the `Operations` it asks for (`ui.rs`), views and the builders,
  tasks, services' requests, localization (`l10n/`: Project Fluent;
  mitsuami's own strings, which backends show with `l10n::tr`, are in
  `locales/en-US/mitsuami.ftl`).
- `crates/mitsuami-core`: the `Core` that carries the operations out: node
  tree, the `Command` protocol, the backend contract, layout with Taffy
  and the accessibility tree (`engine/`). It re-exports the model at the
  same paths. Hosts reach a `Ui`'s core with `ui.core()` (`UiCore`).
- `crates/mitsuami-widgets`: the built-in widgets' builder API, on the
  model alone.
- `crates/mitsuami-macros`: `view!`, `#[component]`, `locales!` and
  `#[derive(IntoValue)]`.
- `crates/mitsuami-headless`: in-memory backend with fixed metrics; it
  validates the protocol and stands in for a platform in tests.
- Backends: `mitsuami-appkit`, `mitsuami-gtk` (Linux only),
  `mitsuami-winui` (Windows only), `mitsuami-kirigami` (Linux, `qt` feature),
  `mitsuami-win32` (Windows, `mitsuami`'s `win32` feature, which builds
  WinUI empty; some widgets only; its C extension is `MIMI_ROP_win32_native`, tweaks only; `win32-fallback` builds
  both and picks Win32 where the Windows App Runtime is missing).
  `mitsuami`'s `gtk-kde` feature builds GTK and Kirigami and picks
  Kirigami in a KDE Plasma session where it can run: the program links
  no Qt, and loads Kirigami's shim (`mitsuami-kirigami`'s `dlopen`).
  `mitsuami-linux` is GTK's and Kirigami's `GpuSurface` (Wayland subsurface,
  X11 child window, pointer locks).
- `crates/mitsuami-ffi`: a C ABI over the core's `Ui`, for bindings to
  other languages (`App::setup` starts them). `crates/mitsuami-ffi-gen`
  generates its header and registry, and its extensions', from their
  source, and is the program a plug-in's author runs (it holds the core's
  registry); `crates/mitsuami-ffi-platform` is the platforms' extensions
  (native views and tweaks, GPU surfaces' handles).
  `crates/mitsuami-sys` is the C API declared for Rust, for plug-ins:
  generated (`src/lib.rs`, `src/extensions/`) by the same header tests,
  but for `src/plugin.rs` and `src/extensions.rs`.
- `crates/mitsuami-test`: the test kit (queries, actions, snapshots, stories);
  `crates/mitsuami-test-macros`: its `#[test]` and `#[story]`.
- `crates/cargo-mitsuami`: `cargo mitsuami visual` runs the native tests,
  then reviews and accepts visual baselines.
- Packaging: `scripts/` builds the examples, `.github/scripts/` and
  `.github/apps/` the AppImages and the signed, notarized macOS bundles.
- `docs/BACKENDS.md` is the backend contract; `docs/ARCHITECTURE.md` has the
  design (§1–§12), a section per widget (§13) and per window and shell
  feature (§14), what each toolkit demands of its backend (§15), and the
  scope and known gaps (§16).

## Adding a widget

Touch every layer: `WidgetKind` and its props in the model (`Prop`,
`applies_to`, which the headless backend enforces, `affects_measure`, roles, a11y name and value, focus order, `absorb` for its
`Changed` event); the widget in `mitsuami-widgets` (plus a `__tag()` for
`view!`) and the prelude export in `mitsuami`; headless (measure, perform);
`mitsuami-test` (`format.rs` props and wireframe colour, locator actions);
all four backends (create, `set_prop`, measure, perform, `native_state`);
the C API (its `MimiNodeKind`, properties, events and create info, a
test in `crates/mitsuami-ffi/tests`, the header regenerated; a property is
read back too, so a text, number or strings one gets its arm in
`getters.rs`, which `tests/getters.rs` fails without);
a test suite; a story in `tests/stories.rs`; `docs/BACKENDS.md` (widget,
props, events, actions) and a note in `docs/ARCHITECTURE.md`.

Backend rules the tests enforce:

- `native_state` reads what the native widget shows; after every settle the
  test kit checks it contains every prop the core has (the mirror check).
  Props the platform can't read back are kept on the node.
- Programmatic sets must not emit `Changed`: GTK and WinUI change signals fire
  for them, so guard (GTK mutes events while applying commands, WinUI compares
  with a `shown_*` value). Qt's user-only signals (`toggled`, `activated`,
  `moved`) are used instead.
- `perform` does what assistive technology does, and never opens modal UI
  (menus, pop-ups).

## Testing

- No unit tests: integration tests in `crates/mitsuami/tests`, written with the
  test kit, run headless and natively. Each file is a `[[test]]` with
  `harness = false` in `crates/mitsuami/Cargo.toml` and ends with
  `mitsuami_test::main!();`.
- `cargo test --workspace` runs headless; `MITSUAMI_NATIVE=1 cargo test
  --workspace` runs on this machine's native backend (AppKit on macOS, GTK
  on Linux, WinUI on Windows). Kirigami needs CI's features:
  `-p mitsuami -p mitsuami-kirigami
  --features mitsuami/kde,mitsuami-test/kde,mitsuami-kirigami/qt`; without
  `mitsuami-test/kde` the tests still run on GTK. Win32 needs
  `MITSUAMI_NATIVE=1 cargo test -p mitsuami --features win32` on Windows
  (or `--features win32-fallback` with `MITSUAMI_BACKEND=win32`); the C
  API's crates take `--features
  mitsuami/win32,mitsuami-ffi-platform/win32,mitsuami-test/win32`. Both
  Linux toolkits from one build: `--features
  mitsuami/gtk-kde,mitsuami-test/gtk-kde` with `MITSUAMI_BACKEND=gtk`
  or `=kirigami`.
- Native snapshots and visual baselines are per machine image
  (`tests/{snapshots,visual}/<backend>/<image>/`). Only CI's images are
  committed; this machine's (`macos-26@2x`) is recorded on first run and
  ignored by git. Don't set `MITSUAMI_IMAGE` locally, or you'd record into
  CI's image directory.
- CI runs by hand (`gh workflow run test.yml --ref <branch>`), and
  `release.yml` runs `test.yml` (headless only) on every `v*` tag. Baselines
  for new stories, on every platform, come from a failed CI run:
  `.github/scripts/accept-snapshots.sh <run id>`.
- Don't run CI for now, for the same reason as visual baselines below:
  development moves too fast. Type-check the other platforms from macOS
  (below) and say in the commit message what only type-checks; the
  maintainer runs CI in a later pass.
- Some input can't be simulated here, e.g. holding a button down: AppKit's
  tracking loops read the physical mouse button, and posting real events
  (`CGEvent`) needs an Accessibility permission this terminal lacks. Build a
  small `swiftc` app in the scratchpad with the variants side by side and
  ask the maintainer to try it (run with `!`). That's how AppKit steppers
  made in code were found not to repeat (`docs/ARCHITECTURE.md`
  §13.10, NumberInput).
- Visual stories aren't validated yet: development moves too fast for
  baselines to keep up. Missing or failing visual baselines (stories, and
  the other platforms' captures) are expected; don't treat them as
  regressions, and don't try to fix them. The maintainer will review every
  capture by eye in a later pass. Still add a story for each new widget.
  Releases are the exception: CI's visual baselines must pass (step 4 of
  Releasing); only this machine's local ones may fail.

## Checking other platforms from macOS

Type-check (no linking, no running) the backends that can't build here:

```sh
# WinUI
cargo clippy -p mitsuami-winui -p mitsuami --all-targets --target x86_64-pc-windows-msvc
# GTK and Kirigami (DOCS_RS skips the gtk-rs -sys build scripts)
MITSUAMI_SKIP_QT=1 DOCS_RS=1 CARGO_TARGET_DIR=target/linux-check cargo clippy \
  -p mitsuami-gtk -p mitsuami-kirigami -p mitsuami --all-targets \
  --features mitsuami/kde,mitsuami-kirigami/qt,mitsuami-test/kde --target x86_64-unknown-linux-gnu
```

Needs the `x86_64-pc-windows-msvc` and `x86_64-unknown-linux-gnu` rustup
targets. `MITSUAMI_SKIP_QT=1` skips Kirigami's C++ shim; compile it (no
linking) against Homebrew's Qt 6 (`brew install qt`):

```sh
cd crates/mitsuami-kirigami && Q=/opt/homebrew/lib && clang++ -std=c++17 -fsyntax-only \
  -Icpp -F$Q -I/opt/homebrew/include $(for f in QtCore QtGui QtQml QtQuick \
  QtQuickControls2 QtWidgets QtQmlIntegration QtDBus; do echo -I$Q/$f.framework/Headers; done) \
  -I$(echo $Q/QtGui.framework/Headers/6.*/QtGui) cpp/shim.cpp
```
Say in the commit message when code was only type-checked.

WinUI bindings are generated: add types and members to
`crates/mitsuami-winui/bindgen/filter.txt`, then
`cargo run --manifest-path crates/mitsuami-winui/bindgen/Cargo.toml`.

## Releasing

1. Bump the version in `Cargo.toml`: `[workspace.package]`'s `version` and
   every `=X.Y.Z` in `[workspace.dependencies]`, and, for a minor or major
   version, the README's install snippets (`mitsuami = "1.3"`). Any cargo
   command then updates `Cargo.lock`; refresh the examples' own lockfiles too
   (`cargo metadata --manifest-path examples/<name>/Cargo.toml` for
   `showcase` and `gpu-surface`). From the release that publishes the C API
   (3.0) on, once `cargo test -p mitsuami-ffi-gen --test compat` passes,
   make the release's registries the baselines the next one is held to
   (`MITSUAMI_ACCEPT_ABI_BREAK=1`, same test).
2. Write `docs/release-notes/vX.Y.Z.md`: a one-line summary
   ("mitsuami 1.3.5 keeps …"), then a section per platform (`## macOS
   (AppKit)`, `## Linux (GTK)`, …) with a bullet per change, a bold
   sentence saying what users get and then why. Leave out the site link
   and the Full Changelog line, which the workflow adds, and, in point
   releases, "a drop-in update": it's implied.
3. Commit both as "Bump the version to X.Y.Z" and push `main`.
4. Validate, the one exception to "don't run CI": `cargo test --workspace`,
   `MITSUAMI_NATIVE=1 cargo test --workspace`, the type-checks above, and
   `gh workflow run test.yml --ref main`. Tag only once it's green, visual
   baselines included: unpack a failed run's captures as pending ones
   (`<name>.new.png`, `<name>.layout.txt.new` next to their baselines) for
   the maintainer to review in `cargo mitsuami visual review`, commit what
   they accept, and run CI again.
5. `git tag vX.Y.Z && git push origin vX.Y.Z`. `release.yml` checks
   the tag matches the version, runs the headless tests on Linux and
   Windows, publishes the crates, builds the showcase and Files apps, and
   creates the GitHub release from the notes file. Nothing waits for a Mac:
   step 4 tested macOS, and the macOS apps are added to the release when
   they're built. If that job fails or gets no runner, the release is out
   without them (the site's macOS download links are broken meanwhile):
   `gh run rerun <run id> --failed` builds and adds them.
6. Once the crates are out, move mitsuami-extras (`../mitsuami-extras`) to
   the release: in its `Cargo.toml`, `X.Y.Z` (a caret version: extras is a
   library) for every mitsuami crate, the C API's included, all from
   crates.io, with no git dependency or `[patch.crates-io]` left. The
   SourceGit port's edge build gets mitsuami through extras.

To fix a release's text afterwards, edit the notes file and
`gh release edit vX.Y.Z` with the same text, link and Full Changelog
included. If the apps or the release failed after the crates went to
crates.io, tag `vX.Y.Z+ghfixN`: it rebuilds them without publishing.

## Conventions

- A public enum mitsuami hands to the app to match on (in a callback, an
  event, a future's output) is `#[non_exhaustive]`. One the app only picks
  from, or that the backends map (the protocol, props' values like
  `ButtonStyle`, `Color`, `Key`), stays exhaustive, and backends match it
  without a `_` arm so each new variant fails to compile until handled.
  New variants in exhaustive enums can go in a minor version; making an
  enum `#[non_exhaustive]` waits for a major. `docs/ARCHITECTURE.md` §10,
  "Enums that grow".

- Everything is formatted: run `cargo fmt --all` before committing (and in
  `examples/gpu-surface`, `examples/showcase` and
  `crates/mitsuami-winui/bindgen`, which are crates of their own when you
  touch them). CI's test workflow checks it. C and C++ written by hand
  (`crates/mitsuami-ffi/examples/counter.c`, the Kirigami shim's
  `cpp/shim.{h,cpp}`) are clang-format's, Google style (`.clang-format`):
  `clang-format -i` them; CI checks with clang-format 23.1.5. The C API's
  generated headers are laid out by mitsuami-ffi-gen with that same
  clang-format (`CLANG_FORMAT`, or on PATH; `pipx install
  clang-format==23.1.5`): without it the header tests can't tell a stale
  header and say so, and `MITSUAMI_UPDATE_SNAPSHOTS=1` refuses. clang-tidy
  (`.clang-tidy`: the static analyzer, findings as errors) lints them in
  mitsuami-ffi's `header` test and mitsuami-kirigami's `shim` test, where
  it's installed; a finding that's the analyzer's mistake takes a
  `// NOLINTNEXTLINE(<check>)` under a line saying why.

- Docs say how things are, not how they came to be: the design in the
  present tense, how each platform does it and why, and its limits. What
  ran where and when, who found what, what a bug was and what's left to
  check go in commit messages, not in `docs/` or a crate's `DESIGN.md`.
  What was learned stays, as the rule and its reason. Keep section
  numbers: code and other projects cite them.
- Match the surrounding code's comment density and voice: short, plain
  sentences that say why.
- Commit subjects are imperative and plain ("Show Lists as gtk::ListViews on
  GTK"), with the milestone in parentheses when there is one ("(M7)").
