//! mitsuami: native widgets on macOS (AppKit), Windows (WinUI 3) and Linux
//! (GTK 4, or Qt Quick and Kirigami for KDE Plasma), driven by one
//! declarative, Vue-inspired layer. More at
//! [mitsuami.roboport.com.br](https://mitsuami.roboport.com.br).
//!
//! ```ignore
//! use mitsuami::prelude::*;
//!
//! #[component]
//! fn Counter(initial: i32) -> impl View {
//!     let count = signal(initial);
//!     view! {
//!         <Column gap=Spacing::Md padding=2.em()>
//!             <Text text_style=TextStyle::Title>{move || format!("Count: {}", count.get())}</Text>
//!             <Button @click=move || count.update(|c| *c += 1)>"Increment"</Button>
//!         </Column>
//!     }
//! }
//! ```
//!
//! [`view!`] and [`#[component]`](component) are sugar: they expand to the
//! builder API, which works on its own.
//!
//! ```ignore
//! Column::new().gap(Spacing::Md).padding(2.em()).children((
//!     Text::new(move || format!("Count: {}", count.get())).text_style(TextStyle::Title),
//!     Button::new("Increment").on_click(move || count.update(|c| *c += 1)),
//! ))
//! ```
//!
//! The platform backend is chosen by target OS: AppKit on macOS, WinUI 3 on
//! Windows, and on Linux GTK 4, or Qt Quick and Kirigami (KDE Plasma) with
//! the `kde` feature. The [README](https://github.com/Roboport-Tecnologia/mitsuami#getting-started)
//! lists what each platform needs; with `kde`, turn on `mitsuami-test`'s own
//! `kde` feature too.
//!
//! Escape hatches, for when the shared widgets aren't enough:
//! - [`platform!`] picks per-platform code (a whole screen, a detail) at
//!   compile time, while stores and composables stay shared.
//! - `.native(tweak(…))` sets something on the native widget directly, with
//!   each backend's `tweak` (`appkit::tweak` on macOS, say).
//! - `NativeView` embeds any native view in the shared tree
//!   (`appkit::NativeView` on macOS, `gtk::NativeView` or
//!   `kirigami::NativeView` on Linux, `winui::NativeView` on Windows).
//! - Custom widgets: one [`CustomWidget`](core::CustomWidget) definition,
//!   rendered natively per platform or drawn with the
//!   [`Canvas`](core::Canvas) API.
//! - [`GpuSurface`](prelude::GpuSurface) is a surface the app presents to
//!   with its own GPU API (wgpu, Metal, Vulkan, Direct3D), from its own
//!   thread.

// On docs.rs, each backend module says which platform has it.
#![cfg_attr(docsrs, feature(doc_cfg))]

mod app;
mod platforms;
mod toolkit;

pub use app::{App, fatal_error};
pub use mitsuami_core as core;
/// The `raw-window-handle` a [`SurfaceHandle`](prelude::SurfaceHandle) implements.
pub use mitsuami_core::raw_window_handle;
pub use mitsuami_core::unicode_segmentation;
pub use mitsuami_core::{t, tr};
pub use mitsuami_macros::{IntoValue, component, locales, view};
pub use mitsuami_reactive as reactive;
pub use mitsuami_widgets as widgets;
#[doc(hidden)]
pub use platforms::__platform_unmatched;
#[doc(hidden)]
pub use toolkit::settle_toolkit;
pub use toolkit::{Toolkit, toolkit};

/// The AppKit backend: native renders, native views, and the `objc2`
/// bindings to write them with.
#[cfg(target_os = "macos")]
pub use mitsuami_appkit as appkit;

/// The GTK 4 backend (the `gtk` and `gtk-kde` features): native renders,
/// native views, and the `gtk4` bindings to write them with (`gtk::gtk`).
#[cfg(all(target_os = "linux", any(feature = "gtk", feature = "gtk-kde"), not(feature = "kde")))]
pub use mitsuami_gtk as gtk;

/// The Qt Quick and Kirigami backend (the `kde` and `gtk-kde` features):
/// native renders, native views, and `QmlObject`, the handle to write them
/// with.
#[cfg(all(target_os = "linux", any(feature = "kde", feature = "gtk-kde")))]
pub use mitsuami_kirigami as kirigami;

#[cfg(all(target_os = "linux", not(any(feature = "gtk", feature = "kde", feature = "gtk-kde"))))]
compile_error!("mitsuami: pick a Linux toolkit with the `gtk` (default), `kde` or `gtk-kde` feature");

/// The WinUI 3 backend: native renders, native views, and the XAML
/// bindings to write them with (`winui::bindings`, `winui::windows_core`).
#[cfg(all(windows, not(feature = "win32")))]
pub use mitsuami_winui as winui;

/// The Win32 backend (the `win32` and `win32-fallback` features): tweaks,
/// and the bindings to write them with (`win32::bindings`).
#[cfg(all(windows, any(feature = "win32", feature = "win32-fallback")))]
pub use mitsuami_win32 as win32;

pub mod prelude {
    pub use crate::{App, IntoValue, component, fatal_error, locales, platform, t, tr, view};
    pub use mitsuami_widgets::prelude::*;
}
