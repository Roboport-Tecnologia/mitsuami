//! mitsuami core: the retained node tree, styles and units, layout,
//! accessibility model, control flow and the backend contract.
//!
//! See [`docs/ARCHITECTURE.md`](https://github.com/Roboport-Tecnologia/mitsuami/blob/main/docs/ARCHITECTURE.md)
//! for the design.

pub mod a11y;
mod any_value;
mod app_info;
pub mod backend;
pub mod command;
mod custom;
pub mod draw;
mod element;
mod embedded;
mod flow;
pub mod geometry;
pub mod graphemes;
mod input;
pub mod l10n;
mod list;
mod measure;
mod resource;
mod row_store;
pub mod services;
mod store;
pub mod style;
mod surface;
mod table;
pub mod task;
mod tree;
mod tweak;
mod ui;
pub mod units;
mod vector_icon;
mod view;
mod widget;

pub use a11y::{A11yAction, A11yNode, A11yProps, ActionError, Role};
pub use any_value::{AnyValue, Opaque};
pub use app_info::{AppIcon, AppInfo, NativeAppInfo, NativeIcon, RunOptions};
pub use backend::{
    Appearance, AvailableSpace, Backend, EventSink, Key, MeasureRequest, NativeState, PlatformMetrics, SyntheticInput,
    TestHooks,
};
pub use command::{Command, EventValue, PointerEvent, PointerKind, UiEvent};
pub use custom::{Composed, Custom, CustomProps, CustomView, CustomWidget, Drawn, Render, Renderer};
pub use draw::{Canvas, Color, DisplayList, Path, Shape};
pub use element::{Element, ElementBuilder};
pub use embedded::{Embedded, Pump};
pub use flow::{For, Show};
pub use geometry::{Insets, Placement, Point, Rect, Size, WindowFrame, WindowSize};
pub use input::{KeyCode, Modifiers, MouseButton, ScrollDelta, SurfaceInput};
pub use list::{List, ListHandle, RowRender};
pub use measure::{NodeRef, node_ref, use_size, use_viewport};
pub use resource::{Action, Resource, action, resource, resource_on};
pub use row_store::RowStore;
pub use store::{Store, provide_stores, use_store};
pub use style::{Align, Display, FlexDirection, GridPlacement, Justify, Style, TextDirection, Track, repeat};
pub use surface::{NativeSurface, SurfaceHandle, SurfaceSize};
pub use table::{Sort, Table, TableColumn, TableWithoutEach, TableWithoutKey};
pub use tree::Tree;
pub use tweak::Tweak;
pub use ui::{Core, NodeInfo, Operations, Ui, UiCore, WeakUi};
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
