//! mitsuami's model: what views are written with. Nodes and their props,
//! styles and units, events, the [`Ui`] handle and the operations it asks
//! for, views, the builders, tasks and services' requests. It has no tree
//! and no backend: mitsuami-core carries the operations out in an app, and
//! the C API's calls do in a plug-in.
//!
//! See [`docs/ARCHITECTURE.md`](https://github.com/Roboport-Tecnologia/mitsuami/blob/main/docs/ARCHITECTURE.md)
//! for the design.

pub mod a11y;
#[doc(hidden)]
pub mod any_value;
#[doc(hidden)]
pub mod app_info;
pub mod backend;
pub mod command;
#[doc(hidden)]
pub mod custom;
pub mod draw;
#[doc(hidden)]
pub mod element;
#[doc(hidden)]
pub mod flow;
pub mod geometry;
pub mod graphemes;
#[doc(hidden)]
pub mod input;
pub mod l10n;
#[doc(hidden)]
pub mod list;
#[doc(hidden)]
pub mod measure;
#[doc(hidden)]
pub mod resource;
#[doc(hidden)]
pub mod row_store;
pub mod services;
#[doc(hidden)]
pub mod store;
pub mod style;
#[doc(hidden)]
pub mod surface;
#[doc(hidden)]
pub mod table;
pub mod task;
#[doc(hidden)]
pub mod tree;
#[doc(hidden)]
pub mod tweak;
pub mod ui;
pub mod units;
#[doc(hidden)]
pub mod vector_icon;
#[doc(hidden)]
pub mod view;
#[doc(hidden)]
pub mod widget;

pub use a11y::{A11yAction, A11yNode, A11yProps, ActionError, Role};
pub use any_value::{AnyValue, Opaque};
pub use app_info::{AppIcon, AppInfo, NativeAppInfo, NativeIcon, RunOptions};
pub use backend::{
    Appearance, AvailableSpace, Key, MeasureRequest, NativeState, PlatformMetrics, SyntheticInput, Toolkit,
};
pub use command::{EventValue, PointerEvent, PointerKind, UiEvent};
pub use custom::{Composed, Custom, CustomProps, CustomView, CustomWidget, Drawn, Render, Renderer};
pub use draw::{Canvas, Color, DisplayList, Path, Shape};
pub use element::{Element, ElementBuilder};
pub use flow::{For, Show};
pub use geometry::{Insets, Placement, Point, Rect, Size, WindowFrame, WindowSize};
pub use input::{KeyCode, Modifiers, MouseButton, ScrollDelta, SurfaceInput};
pub use list::{List, ListHandle, RowRender};
pub use measure::{NodeRef, node_ref, use_size, use_viewport};
pub use resource::{Action, Resource, action, resource, resource_on};
pub use row_store::RowStore;
pub use store::{Store, provide_stores, use_store};
pub use style::{Align, Display, FlexDirection, GridPlacement, Justify, Style, TextDirection, Track, repeat};
pub use surface::{NativeSurface, SurfaceHandle, SurfaceSize, WeakSurfaceHandle};
pub use table::{Sort, Table, TableColumn, TableWithoutEach, TableWithoutKey};
pub use tree::Tree;
pub use tweak::Tweak;
pub use ui::{Operations, Ui, WeakUi};
pub use units::{Length, LengthExt, Spacing};
pub use vector_icon::{PathStep, VectorIcon};
pub use view::{AnyView, Callback, Children, Slot, View};
pub use widget::{
    ButtonRole, ButtonStyle, CellKey, ColumnData, ColumnSort, CurrentWindow, Cursor, DocumentTabsStyle, FileDrop,
    FileLookup, FontWeight, HeaderEdge, HorizontalAlign, ImageFit, ImageSource, InputPurpose, LayoutDirection,
    ListStyle, Modality, NodeId, Orientation, Pixels, Prop, RowDrop, RowKey, RowMoves, ScrollAxes, SelectionMode,
    SidebarItemData, SidebarSectionData, SortOrder, Suggestion, SystemCursor, TabsStyle, TextAlign, TextStyle,
    TreeIndent, TreeRow, Truncation, WidgetKind, moved_index,
};

pub use mitsuami_reactive as reactive;
pub use raw_window_handle;
/// Grapheme clusters, which text selections count (`NodeRef::select_text`).
pub use unicode_segmentation;
