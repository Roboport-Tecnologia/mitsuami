//! Built-in widgets. Platform-free: each is an
//! [`Element`](mitsuami_model::Element) with typed props, events and
//! accessibility defaults. Backends decide how they look.

macro_rules! widget {
    ($t:ty) => {
        impl ElementBuilder for $t {
            fn element(&mut self) -> &mut Element {
                &mut self.0
            }
        }

        impl View for $t {
            fn build(self, ui: &Ui) -> NodeId {
                self.0.build(ui)
            }
        }
    };
}

macro_rules! toggle {
    ($t:ident) => {
        impl $t {
            pub fn checked(mut self, checked: impl IntoValue<bool>) -> $t {
                self.0.prop(checked.into_value(), Prop::Checked);
                self
            }

            /// Two-way binding, Vue's `v-model`.
            pub fn bind(self, signal: Signal<bool>) -> $t {
                self.checked(signal).on_change(move |checked| signal.set(checked))
            }

            pub fn enabled(mut self, enabled: impl IntoValue<bool>) -> $t {
                self.0.prop(enabled.into_value(), Prop::Enabled);
                self
            }

            pub fn on_change(mut self, handler: impl Fn(bool) + 'static) -> $t {
                self.0.on(move |event| {
                    if let UiEvent::Changed(EventValue::Bool(checked)) = event {
                        handler(*checked);
                    }
                });
                self
            }
        }
    };
}

// ----------------------------------------------------------- view! tags
//
// `view!` builds `<Tag …>children</Tag>` as
// `Tag::__tag().….__children(move || children)`: containers take their
// children, text and buttons their text.

/// Widgets whose one child is their text: `<Text>"Hello"</Text>`.
macro_rules! text_tag {
    ($t:ident, $prop:ident) => {
        impl $t {
            #[doc(hidden)]
            pub fn __tag() -> $t {
                $t(Element::new(WidgetKind::$t))
            }

            #[doc(hidden)]
            pub fn __children<S: IntoValue<String>>(mut self, text: impl FnOnce() -> S) -> $t {
                self.0.prop(text().into_value(), Prop::$prop);
                self
            }
        }
    };
}

mod buttons;
mod choices;
mod color_well;
mod containers;
mod document_tabs;
mod media;
mod popover;
mod progress;
mod ranges;
mod scroll;
mod separator;
mod sidebar;
mod tabs;
mod text;
mod text_inputs;
mod toggles;
mod toolbar;
mod window;

pub use buttons::*;
pub use choices::*;
pub use color_well::*;
pub use containers::*;
pub use document_tabs::*;
pub use media::*;
pub use popover::*;
pub use progress::*;
pub use ranges::*;
pub use scroll::*;
pub use separator::*;
pub use sidebar::*;
pub use tabs::*;
pub use text::*;
pub use text_inputs::*;
pub use toggles::*;
pub use toolbar::*;
pub use window::*;

/// A value as an optional one, for props that take `None` for unset.
pub(crate) fn some<T: Clone + 'static>(value: mitsuami_reactive::Value<T>) -> mitsuami_reactive::Value<Option<T>> {
    match value {
        mitsuami_reactive::Value::Static(v) => mitsuami_reactive::Value::Static(Some(v)),
        mitsuami_reactive::Value::Dynamic(f) => mitsuami_reactive::Value::Dynamic(std::rc::Rc::new(move || Some(f()))),
    }
}

/// What views are written with: the widgets, the model's types and the
/// reactive layer, with no core and no backend. What a crate of views that
/// a plug-in builds too (mitsuami-calls) depends on; `mitsuami::prelude`
/// is this and the app.
pub mod prelude {
    pub use crate::{
        Button, Checkbox, ColorWell, Column, Container, DocumentTab, DocumentTabs, FileIcon, GpuSurface, Grid, Group,
        Icon, Image, MenuButton, NumberInput, PasswordInput, Popover, Progress, RadioGroup, Row, ScrollView,
        SearchInput, Select, Separator, Sidebar, SidebarItem, SidebarSection, Slider, Spinner, Split, SplitButton,
        Switch, Tab, Tabs, Text, TextArea, TextInput, ToggleButton, Toolbar, Window,
    };
    pub use mitsuami_model::Toolkit;
    pub use mitsuami_model::draw::DisplayList;
    pub use mitsuami_model::l10n::{self, Locales};
    pub use mitsuami_model::services::{
        Alert, AlertStyle, FileFilter, Launch, Menu, MenuBar, MenuItem, MenuRole, MenuSeparator, Notification,
        OpenFile, Reopen, SaveFile, ServiceError, Shortcut, TrayIcon, alert, clipboard_text, launch, launch_url,
        notify, on_notification_activated, on_reopen, open_file, quit, save_file, set_clipboard_text, set_menu,
        set_tray, trash, tray_shown, withdraw_notification,
    };
    pub use mitsuami_model::task::{TaskHandle, sleep, spawn_blocking, spawn_local};
    pub use mitsuami_model::{
        A11yAction, A11yProps, AppIcon, AppInfo, Canvas, Color, Composed, Custom, CustomView, CustomWidget, Drawn,
        MeasureRequest, Path, PlatformMetrics, PointerEvent, PointerKind, Rect, Render, Renderer, Shape,
    };
    pub use mitsuami_model::{Action, Resource, Store, action, resource, resource_on, use_store};
    pub use mitsuami_model::{
        Align, ButtonRole, ButtonStyle, Callback, Children, Cursor, DocumentTabsStyle, Element, ElementBuilder,
        FileDrop, FileLookup, FlexDirection, FontWeight, For, GridPlacement, HeaderEdge, ImageFit, ImageSource,
        InputPurpose, Justify, Key, KeyCode, Length, LengthExt, List, ListHandle, ListStyle, Modality, Modifiers,
        MouseButton, NodeId, NodeRef, Orientation, Pixels, Placement, Point, Role, RowDrop, RowMoves, RowStore,
        ScrollAxes, ScrollDelta, SelectionMode, Show, Size, Slot, Sort, SortOrder, Spacing, Suggestion, SurfaceHandle,
        SurfaceInput, SurfaceSize, SystemCursor, Table, TableColumn, TabsStyle, TextAlign, TextDirection, TextStyle,
        Track, Tree, Truncation, Tweak, Ui, VectorIcon, View, WindowFrame, WindowSize, node_ref, repeat, use_size,
        use_viewport,
    };
    pub use mitsuami_reactive::{
        Computed, IntoValue, Owner, Signal, Value, batch, computed, effect, inject, on_cleanup, provide, signal,
        untrack, watch,
    };
}
