//! The table between the core's node events and the C API's, both ways.
//!
//! [`carried`] says, for every [`UiEvent`] with no `_` arm, the C event
//! that carries it to a node's listeners, or why none does: an event the
//! model gains doesn't build here until the C API has its event, or this
//! table says why it hasn't. [`samples`] gives one of each shape, which
//! mitsuami-ffi's registry facts read by type, and [`decode`] reads a C
//! event back as the core's, which a plug-in's views hear through the
//! calls. mitsuami-ffi's parity test sends each sample through the C API
//! and checks it comes back as it went.

use std::path::PathBuf;

use mitsuami_model::backend::Key;
use mitsuami_model::command::{EventValue, PointerEvent, PointerKind, UiEvent};
use mitsuami_model::draw::Color;
use mitsuami_model::geometry::{Point, Size, WindowFrame};
use mitsuami_model::input::{KeyCode, Modifiers, MouseButton, ScrollDelta, SurfaceInput};
use mitsuami_model::services::Shortcut;
use mitsuami_model::surface::SurfaceSize;
use mitsuami_model::widget::{ColumnSort, RowDrop, RowKey, SortOrder};
use mitsuami_sys as sys;

use crate::table;

/// How a core event reaches C.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventCarried {
    /// This node event carries it.
    Node(sys::MimiStructureType),
    /// The core's own, which no app hears: why.
    Internal(&'static str),
    /// C has no event for it yet: a gap.
    Gap(&'static str),
}

/// The C event that carries `event`, or why none does.
pub fn carried(event: &UiEvent) -> EventCarried {
    use EventCarried::{Internal, Node};
    match event {
        UiEvent::Click => Node(sys::MIMI_TYPE_EVENT_DATA_CLICKED),
        UiEvent::DoubleClick => Node(sys::MIMI_TYPE_EVENT_DATA_DOUBLE_CLICKED),
        UiEvent::Changed(value) => Node(match value {
            EventValue::Text(_) => sys::MIMI_TYPE_EVENT_DATA_TEXT_CHANGED,
            EventValue::Bool(_) => sys::MIMI_TYPE_EVENT_DATA_TOGGLED,
            EventValue::Number(_) => sys::MIMI_TYPE_EVENT_DATA_NUMBER_CHANGED,
            EventValue::Index(_) => sys::MIMI_TYPE_EVENT_DATA_SELECTION_CHANGED,
            EventValue::Color(_) => sys::MIMI_TYPE_EVENT_DATA_COLOR_CHANGED,
            EventValue::Rows(_) => sys::MIMI_TYPE_EVENT_DATA_ROW_SELECTION_CHANGED,
            EventValue::Sort(_) => sys::MIMI_TYPE_EVENT_DATA_TABLE_SORT_CHANGED,
        }),
        UiEvent::Submit => Node(sys::MIMI_TYPE_EVENT_DATA_SUBMITTED),
        UiEvent::Search(_) => Node(sys::MIMI_TYPE_EVENT_DATA_SEARCHED),
        UiEvent::SuggestionChosen(_) => Node(sys::MIMI_TYPE_EVENT_DATA_SUGGESTION_CHOSEN),
        UiEvent::FocusIn | UiEvent::FocusOut => Node(sys::MIMI_TYPE_EVENT_DATA_FOCUS_CHANGED),
        UiEvent::Hover(_) => Node(sys::MIMI_TYPE_EVENT_DATA_HOVER_CHANGED),
        UiEvent::Key(_) => Node(sys::MIMI_TYPE_EVENT_DATA_KEY_PRESSED),
        UiEvent::Scrolled(_) => Node(sys::MIMI_TYPE_EVENT_DATA_SCROLLED),
        UiEvent::PopoverShownChanged(_) => Node(sys::MIMI_TYPE_EVENT_DATA_POPOVER_SHOWN_CHANGED),
        UiEvent::TabCloseRequested(_) => Node(sys::MIMI_TYPE_EVENT_DATA_TAB_CLOSE_REQUESTED),
        UiEvent::TabMoved { .. } => Node(sys::MIMI_TYPE_EVENT_DATA_TAB_MOVED),
        UiEvent::NewTabRequested => Node(sys::MIMI_TYPE_EVENT_DATA_NEW_TAB_REQUESTED),
        UiEvent::WindowCloseRequested => Node(sys::MIMI_TYPE_EVENT_DATA_WINDOW_CLOSE_REQUESTED),
        UiEvent::WindowResized(_) => Node(sys::MIMI_TYPE_EVENT_DATA_WINDOW_RESIZED),
        UiEvent::WindowActiveChanged(_) => Node(sys::MIMI_TYPE_EVENT_DATA_WINDOW_ACTIVE_CHANGED),
        UiEvent::FullScreenChanged(_) => Node(sys::MIMI_TYPE_EVENT_DATA_WINDOW_FULL_SCREEN_CHANGED),
        UiEvent::MaximizedChanged(_) => Node(sys::MIMI_TYPE_EVENT_DATA_WINDOW_MAXIMIZED_CHANGED),
        UiEvent::FrameChanged(_) => Node(sys::MIMI_TYPE_EVENT_DATA_WINDOW_FRAME_CHANGED),
        UiEvent::ContextMenuItem(_) | UiEvent::MenuItem(_) | UiEvent::SidebarItemMenuItem(_) => {
            Node(sys::MIMI_TYPE_EVENT_DATA_MENU_ITEM_CHOSEN)
        }
        UiEvent::FilesDropped(_) => Node(sys::MIMI_TYPE_EVENT_DATA_FILES_DROPPED),
        UiEvent::DropHover(_) => Node(sys::MIMI_TYPE_EVENT_DATA_FILE_DROP_HOVER_CHANGED),
        UiEvent::SidebarShownChanged(_) => Node(sys::MIMI_TYPE_EVENT_DATA_SIDEBAR_SHOWN_CHANGED),
        UiEvent::SidebarItemActivated(_) => Node(sys::MIMI_TYPE_EVENT_DATA_SIDEBAR_ITEM_ACTIVATED),
        UiEvent::RowActivated(_) => Node(sys::MIMI_TYPE_EVENT_DATA_ROW_ACTIVATED),
        UiEvent::RowsMoved { .. } => Node(sys::MIMI_TYPE_EVENT_DATA_ROWS_MOVED),
        UiEvent::RowExpanded(..) => Node(sys::MIMI_TYPE_EVENT_DATA_TREE_ROW_EXPANDED_CHANGED),
        UiEvent::Pointer(_) => Node(sys::MIMI_TYPE_EVENT_DATA_DRAWN_POINTER),
        UiEvent::SurfaceReady(_) => Node(sys::MIMI_TYPE_EVENT_DATA_SURFACE_READY),
        UiEvent::SurfaceResized(_) => Node(sys::MIMI_TYPE_EVENT_DATA_SURFACE_RESIZED),
        UiEvent::SurfaceInput(input) => Node(match input {
            SurfaceInput::Key { .. } => sys::MIMI_TYPE_EVENT_DATA_SURFACE_KEY,
            SurfaceInput::Text(_) => sys::MIMI_TYPE_EVENT_DATA_SURFACE_TEXT,
            SurfaceInput::Preedit { .. } => sys::MIMI_TYPE_EVENT_DATA_SURFACE_PREEDIT,
            SurfaceInput::DeleteSurrounding { .. } => sys::MIMI_TYPE_EVENT_DATA_SURFACE_DELETE_SURROUNDING,
            SurfaceInput::PointerMoved { .. } => sys::MIMI_TYPE_EVENT_DATA_SURFACE_POINTER_MOVED,
            SurfaceInput::PointerLeft => sys::MIMI_TYPE_EVENT_DATA_SURFACE_POINTER_LEFT,
            SurfaceInput::Button { .. } => sys::MIMI_TYPE_EVENT_DATA_SURFACE_BUTTON,
            SurfaceInput::Scroll { .. } => sys::MIMI_TYPE_EVENT_DATA_SURFACE_SCROLL,
            SurfaceInput::Motion { .. } => sys::MIMI_TYPE_EVENT_DATA_SURFACE_MOTION,
            SurfaceInput::RawMotion { .. } => sys::MIMI_TYPE_EVENT_DATA_SURFACE_RAW_MOTION,
            // An app matches it with a `_` arm too: it grows.
            _ => return EventCarried::Gap("a surface's input C has no event for"),
        }),
        UiEvent::PointerLockEnded => Node(sys::MIMI_TYPE_EVENT_DATA_POINTER_LOCK_ENDED),
        UiEvent::KeyboardGrabEnded => Node(sys::MIMI_TYPE_EVENT_DATA_KEYBOARD_GRAB_ENDED),
        UiEvent::MetricsChanged => Internal("the backend's, which the core lays out again for"),
        UiEvent::RowShown(_) | UiEvent::RowHidden(_) => Internal("a list's rows, which the library builds"),
        UiEvent::RowWidth(_) | UiEvent::RowHeight(..) | UiEvent::ColumnWidths(_) | UiEvent::TreeIndent(_) => {
            Internal("a list's measures, which the core lays its rows out by")
        }
        UiEvent::ViewportInsets(_) => Internal("a scroll view's insets, which the core lays out by"),
        UiEvent::Remeasure => Internal("the backend's, which the core measures again for"),
        UiEvent::Custom(_) => Internal("a composed widget's own, a Rust value: its handlers hear it where it's sent"),
    }
}

/// One core event of each shape C carries.
pub fn samples() -> Vec<UiEvent> {
    let row = RowKey(1);
    let held = Modifiers { shift: true, control: false, alt: false, meta: false };
    let at = Point::new(3.0, 4.0);
    let size = SurfaceSize { width: 640, height: 480, scale: 2.0 };
    vec![
        UiEvent::Click,
        UiEvent::DoubleClick,
        UiEvent::Changed(EventValue::Text("text".into())),
        UiEvent::Changed(EventValue::Bool(true)),
        UiEvent::Changed(EventValue::Number(1.5)),
        UiEvent::Changed(EventValue::Index(2)),
        UiEvent::Changed(EventValue::Color(Color::Rgba(1, 2, 3, 255))),
        UiEvent::Changed(EventValue::Rows(vec![row])),
        UiEvent::Changed(EventValue::Sort(ColumnSort { column: 1, order: SortOrder::Descending })),
        UiEvent::Submit,
        UiEvent::Search("query".into()),
        UiEvent::SuggestionChosen(1),
        UiEvent::FocusIn,
        UiEvent::FocusOut,
        UiEvent::Hover(true),
        UiEvent::Key(Shortcut::new(Key::Enter)),
        UiEvent::Scrolled(at),
        UiEvent::PopoverShownChanged(true),
        UiEvent::TabCloseRequested(1),
        UiEvent::TabMoved { from: 0, to: 1 },
        UiEvent::NewTabRequested,
        UiEvent::WindowCloseRequested,
        UiEvent::WindowResized(Size::new(300.0, 200.0)),
        UiEvent::WindowActiveChanged(true),
        UiEvent::FullScreenChanged(true),
        UiEvent::MaximizedChanged(true),
        UiEvent::FrameChanged(WindowFrame { position: Some(at), size: Size::new(300.0, 200.0) }),
        UiEvent::ContextMenuItem(7),
        UiEvent::MenuItem(7),
        UiEvent::SidebarItemMenuItem(7),
        UiEvent::FilesDropped(vec![PathBuf::from("/tmp/a file.txt")]),
        UiEvent::DropHover(true),
        UiEvent::SidebarShownChanged(true),
        UiEvent::SidebarItemActivated(1),
        UiEvent::RowActivated(row),
        UiEvent::RowsMoved { rows: vec![row], to: RowDrop::Before(RowKey(2)) },
        UiEvent::RowExpanded(row, true),
        UiEvent::Pointer(PointerEvent { kind: PointerKind::Down, position: at }),
        UiEvent::SurfaceResized(size),
        UiEvent::SurfaceInput(SurfaceInput::Key {
            code: KeyCode::KeyA,
            native: 30,
            pressed: true,
            repeat: false,
            modifiers: held,
            text: Some("A".into()),
            unmodified: Some('a'),
        }),
        UiEvent::SurfaceInput(SurfaceInput::Text("text".into())),
        UiEvent::SurfaceInput(SurfaceInput::Preedit { text: "pre".into(), cursor: Some(1) }),
        UiEvent::SurfaceInput(SurfaceInput::DeleteSurrounding { before: 1, after: 2 }),
        UiEvent::SurfaceInput(SurfaceInput::PointerMoved { position: at, modifiers: held }),
        UiEvent::SurfaceInput(SurfaceInput::PointerLeft),
        UiEvent::SurfaceInput(SurfaceInput::Button {
            button: MouseButton::Secondary,
            pressed: true,
            position: at,
            modifiers: held,
        }),
        UiEvent::SurfaceInput(SurfaceInput::Scroll { delta: ScrollDelta::Lines { x: 0.0, y: 1.0 }, modifiers: held }),
        UiEvent::SurfaceInput(SurfaceInput::Motion { dx: 1.0, dy: 2.0 }),
        UiEvent::SurfaceInput(SurfaceInput::RawMotion { dx: 1.0, dy: 2.0 }),
        UiEvent::PointerLockEnded,
        UiEvent::KeyboardGrabEnded,
    ]
}

/// The samples a C event carries.
pub fn samples_of(ty: sys::MimiStructureType) -> Vec<UiEvent> {
    samples().into_iter().filter(|e| carried(e) == EventCarried::Node(ty)).collect()
}

/// A C node event, read back.
#[derive(Clone, Debug, PartialEq)]
pub enum Decoded {
    /// The core's event.
    Event(UiEvent),
    /// One of the node's keys (`mimiSetKeys`), by its index.
    Key(usize),
    /// The node is gone.
    Destroyed,
    /// Not the core's: the library's own (a surface ready, a menu opening,
    /// a size watched), or an extension's.
    Other,
}

/// `event`, a node event, as the core has it.
///
/// # Safety
/// `event` is a node event of the type it says.
pub unsafe fn decode(event: &sys::MimiEventDataBaseHeader) -> Decoded {
    macro_rules! as_ {
        ($t:ty) => {
            unsafe { &*(event as *const _ as *const $t) }
        };
    }
    let text = |p: *const std::ffi::c_char| {
        if p.is_null() { String::new() } else { unsafe { std::ffi::CStr::from_ptr(p) }.to_string_lossy().into_owned() }
    };
    let on = |b: sys::MimiBool32| b != sys::MIMI_FALSE;
    let index = |i: u32| i as usize;
    let point = |p: sys::MimiOffset2Df| Point::new(p.x, p.y);
    let rows = |count: u32, keys: *const sys::MimiRowKey| -> Vec<RowKey> {
        if keys.is_null() {
            Vec::new()
        } else {
            unsafe { std::slice::from_raw_parts(keys, count as usize) }.iter().map(|k| RowKey(*k)).collect()
        }
    };
    Decoded::Event(match event.r#type {
        sys::MIMI_TYPE_EVENT_DATA_NODE_DESTROYED => return Decoded::Destroyed,
        sys::MIMI_TYPE_EVENT_DATA_KEY_PRESSED => return Decoded::Key(index(as_!(sys::MimiEventDataKeyPressed).index)),
        sys::MIMI_TYPE_EVENT_DATA_CLICKED => UiEvent::Click,
        sys::MIMI_TYPE_EVENT_DATA_DOUBLE_CLICKED => UiEvent::DoubleClick,
        sys::MIMI_TYPE_EVENT_DATA_TEXT_CHANGED => {
            UiEvent::Changed(EventValue::Text(text(as_!(sys::MimiEventDataTextChanged).text)))
        }
        sys::MIMI_TYPE_EVENT_DATA_TOGGLED => {
            UiEvent::Changed(EventValue::Bool(on(as_!(sys::MimiEventDataToggled).checked)))
        }
        sys::MIMI_TYPE_EVENT_DATA_NUMBER_CHANGED => {
            UiEvent::Changed(EventValue::Number(as_!(sys::MimiEventDataNumberChanged).value))
        }
        sys::MIMI_TYPE_EVENT_DATA_SELECTION_CHANGED => {
            UiEvent::Changed(EventValue::Index(index(as_!(sys::MimiEventDataSelectionChanged).index)))
        }
        sys::MIMI_TYPE_EVENT_DATA_COLOR_CHANGED => match table::color(as_!(sys::MimiEventDataColorChanged).color) {
            Some(color) => UiEvent::Changed(EventValue::Color(color)),
            None => return Decoded::Other,
        },
        sys::MIMI_TYPE_EVENT_DATA_ROW_SELECTION_CHANGED => {
            let e = as_!(sys::MimiEventDataRowSelectionChanged);
            UiEvent::Changed(EventValue::Rows(rows(e.rowCount, e.rows)))
        }
        sys::MIMI_TYPE_EVENT_DATA_TABLE_SORT_CHANGED => {
            let e = as_!(sys::MimiEventDataTableSortChanged);
            let order =
                if e.order == sys::MIMI_SORT_ORDER_DESCENDING { SortOrder::Descending } else { SortOrder::Ascending };
            UiEvent::Changed(EventValue::Sort(ColumnSort { column: index(e.column), order }))
        }
        sys::MIMI_TYPE_EVENT_DATA_SUBMITTED => UiEvent::Submit,
        sys::MIMI_TYPE_EVENT_DATA_SEARCHED => UiEvent::Search(text(as_!(sys::MimiEventDataSearched).text)),
        sys::MIMI_TYPE_EVENT_DATA_SUGGESTION_CHOSEN => {
            UiEvent::SuggestionChosen(index(as_!(sys::MimiEventDataSuggestionChosen).index))
        }
        sys::MIMI_TYPE_EVENT_DATA_FOCUS_CHANGED => {
            if on(as_!(sys::MimiEventDataFocusChanged).focused) {
                UiEvent::FocusIn
            } else {
                UiEvent::FocusOut
            }
        }
        sys::MIMI_TYPE_EVENT_DATA_HOVER_CHANGED => UiEvent::Hover(on(as_!(sys::MimiEventDataHoverChanged).hovered)),
        sys::MIMI_TYPE_EVENT_DATA_SCROLLED => UiEvent::Scrolled(point(as_!(sys::MimiEventDataScrolled).offset)),
        sys::MIMI_TYPE_EVENT_DATA_POPOVER_SHOWN_CHANGED => {
            UiEvent::PopoverShownChanged(on(as_!(sys::MimiEventDataPopoverShownChanged).shown))
        }
        sys::MIMI_TYPE_EVENT_DATA_TAB_CLOSE_REQUESTED => {
            UiEvent::TabCloseRequested(index(as_!(sys::MimiEventDataTabCloseRequested).index))
        }
        sys::MIMI_TYPE_EVENT_DATA_TAB_MOVED => {
            let e = as_!(sys::MimiEventDataTabMoved);
            UiEvent::TabMoved { from: index(e.fromIndex), to: index(e.toIndex) }
        }
        sys::MIMI_TYPE_EVENT_DATA_NEW_TAB_REQUESTED => UiEvent::NewTabRequested,
        sys::MIMI_TYPE_EVENT_DATA_WINDOW_CLOSE_REQUESTED => UiEvent::WindowCloseRequested,
        sys::MIMI_TYPE_EVENT_DATA_WINDOW_RESIZED => {
            let size = as_!(sys::MimiEventDataWindowResized).size;
            UiEvent::WindowResized(Size::new(size.width, size.height))
        }
        sys::MIMI_TYPE_EVENT_DATA_WINDOW_ACTIVE_CHANGED => {
            UiEvent::WindowActiveChanged(on(as_!(sys::MimiEventDataWindowActiveChanged).active))
        }
        sys::MIMI_TYPE_EVENT_DATA_WINDOW_FULL_SCREEN_CHANGED => {
            UiEvent::FullScreenChanged(on(as_!(sys::MimiEventDataWindowFullScreenChanged).fullScreen))
        }
        sys::MIMI_TYPE_EVENT_DATA_WINDOW_MAXIMIZED_CHANGED => {
            UiEvent::MaximizedChanged(on(as_!(sys::MimiEventDataWindowMaximizedChanged).maximized))
        }
        sys::MIMI_TYPE_EVENT_DATA_WINDOW_FRAME_CHANGED => {
            let e = as_!(sys::MimiEventDataWindowFrameChanged);
            UiEvent::FrameChanged(WindowFrame {
                position: on(e.hasPosition).then(|| point(e.frame.offset)),
                size: Size::new(e.frame.extent.width, e.frame.extent.height),
            })
        }
        sys::MIMI_TYPE_EVENT_DATA_MENU_ITEM_CHOSEN => {
            let e = as_!(sys::MimiEventDataMenuItemChosen);
            match e.menu {
                sys::MIMI_MENU_TARGET_CONTEXT_MENU => UiEvent::ContextMenuItem(e.itemId),
                sys::MIMI_MENU_TARGET_SIDEBAR_ITEM => UiEvent::SidebarItemMenuItem(e.itemId),
                _ => UiEvent::MenuItem(e.itemId),
            }
        }
        sys::MIMI_TYPE_EVENT_DATA_FILES_DROPPED => {
            let e = as_!(sys::MimiEventDataFilesDropped);
            let paths = if e.paths.is_null() {
                &[][..]
            } else {
                unsafe { std::slice::from_raw_parts(e.paths, e.pathCount as usize) }
            };
            UiEvent::FilesDropped(paths.iter().filter_map(|p| crate::ui::path(*p)).collect())
        }
        sys::MIMI_TYPE_EVENT_DATA_FILE_DROP_HOVER_CHANGED => {
            UiEvent::DropHover(on(as_!(sys::MimiEventDataFileDropHoverChanged).hovering))
        }
        sys::MIMI_TYPE_EVENT_DATA_SIDEBAR_SHOWN_CHANGED => {
            UiEvent::SidebarShownChanged(on(as_!(sys::MimiEventDataSidebarShownChanged).shown))
        }
        sys::MIMI_TYPE_EVENT_DATA_SIDEBAR_ITEM_ACTIVATED => {
            UiEvent::SidebarItemActivated(index(as_!(sys::MimiEventDataSidebarItemActivated).index))
        }
        sys::MIMI_TYPE_EVENT_DATA_ROW_ACTIVATED => {
            UiEvent::RowActivated(RowKey(as_!(sys::MimiEventDataRowActivated).row))
        }
        sys::MIMI_TYPE_EVENT_DATA_ROWS_MOVED => {
            let e = as_!(sys::MimiEventDataRowsMoved);
            let to = match e.drop {
                sys::MIMI_ROW_DROP_ONTO_ROW => RowDrop::On(RowKey(e.targetRow)),
                sys::MIMI_ROW_DROP_BEFORE_ROW => RowDrop::Before(RowKey(e.targetRow)),
                _ => RowDrop::End,
            };
            UiEvent::RowsMoved { rows: rows(e.rowCount, e.rows), to }
        }
        sys::MIMI_TYPE_EVENT_DATA_TREE_ROW_EXPANDED_CHANGED => {
            let e = as_!(sys::MimiEventDataTreeRowExpandedChanged);
            UiEvent::RowExpanded(RowKey(e.row), on(e.expanded))
        }
        sys::MIMI_TYPE_EVENT_DATA_DRAWN_POINTER => {
            let e = as_!(sys::MimiEventDataDrawnPointer);
            let kind = if e.kind == sys::MIMI_POINTER_KIND_UP { PointerKind::Up } else { PointerKind::Down };
            UiEvent::Pointer(PointerEvent { kind, position: point(e.position) })
        }
        sys::MIMI_TYPE_EVENT_DATA_SURFACE_RESIZED => {
            let s = as_!(sys::MimiEventDataSurfaceResized).size;
            UiEvent::SurfaceResized(SurfaceSize { width: s.width, height: s.height, scale: s.scale })
        }
        sys::MIMI_TYPE_EVENT_DATA_POINTER_LOCK_ENDED => UiEvent::PointerLockEnded,
        sys::MIMI_TYPE_EVENT_DATA_KEYBOARD_GRAB_ENDED => UiEvent::KeyboardGrabEnded,
        sys::MIMI_TYPE_EVENT_DATA_SURFACE_KEY => {
            let k = as_!(sys::MimiEventDataSurfaceKey);
            UiEvent::SurfaceInput(SurfaceInput::Key {
                code: table::key_code(k.keyCode).unwrap_or(KeyCode::Unidentified),
                native: k.nativeCode,
                pressed: on(k.pressed),
                repeat: on(k.repeat),
                modifiers: modifiers(k.modifiers),
                text: (!k.text.is_null()).then(|| text(k.text)),
                unmodified: char::from_u32(k.unmodified).filter(|c| *c != '\0'),
            })
        }
        sys::MIMI_TYPE_EVENT_DATA_SURFACE_TEXT => {
            UiEvent::SurfaceInput(SurfaceInput::Text(text(as_!(sys::MimiEventDataSurfaceText).text)))
        }
        sys::MIMI_TYPE_EVENT_DATA_SURFACE_PREEDIT => {
            let p = as_!(sys::MimiEventDataSurfacePreedit);
            UiEvent::SurfaceInput(SurfaceInput::Preedit { text: text(p.text), cursor: usize::try_from(p.cursor).ok() })
        }
        sys::MIMI_TYPE_EVENT_DATA_SURFACE_DELETE_SURROUNDING => {
            let d = as_!(sys::MimiEventDataSurfaceDeleteSurrounding);
            UiEvent::SurfaceInput(SurfaceInput::DeleteSurrounding { before: index(d.before), after: index(d.after) })
        }
        sys::MIMI_TYPE_EVENT_DATA_SURFACE_POINTER_MOVED => {
            let m = as_!(sys::MimiEventDataSurfacePointerMoved);
            UiEvent::SurfaceInput(SurfaceInput::PointerMoved {
                position: point(m.position),
                modifiers: modifiers(m.modifiers),
            })
        }
        sys::MIMI_TYPE_EVENT_DATA_SURFACE_POINTER_LEFT => UiEvent::SurfaceInput(SurfaceInput::PointerLeft),
        sys::MIMI_TYPE_EVENT_DATA_SURFACE_BUTTON => {
            let b = as_!(sys::MimiEventDataSurfaceButton);
            let other = MouseButton::Other(u16::try_from(b.otherButton).unwrap_or(u16::MAX));
            let button = match b.button {
                sys::MIMI_MOUSE_BUTTON_OTHER => other,
                // A button a newer library names: still a press, as another
                // button, so its release pairs with it.
                named => table::mouse_button(named).unwrap_or(other),
            };
            UiEvent::SurfaceInput(SurfaceInput::Button {
                button,
                pressed: on(b.pressed),
                position: point(b.position),
                modifiers: modifiers(b.modifiers),
            })
        }
        sys::MIMI_TYPE_EVENT_DATA_SURFACE_SCROLL => {
            let s = as_!(sys::MimiEventDataSurfaceScroll);
            let (x, y) = (s.delta.x, s.delta.y);
            let delta = if s.unit == sys::MIMI_SCROLL_UNIT_LINES {
                ScrollDelta::Lines { x, y }
            } else {
                ScrollDelta::Points { x, y }
            };
            UiEvent::SurfaceInput(SurfaceInput::Scroll { delta, modifiers: modifiers(s.modifiers) })
        }
        sys::MIMI_TYPE_EVENT_DATA_SURFACE_MOTION => {
            let m = as_!(sys::MimiEventDataSurfaceMotion);
            UiEvent::SurfaceInput(SurfaceInput::Motion { dx: m.delta.x, dy: m.delta.y })
        }
        sys::MIMI_TYPE_EVENT_DATA_SURFACE_RAW_MOTION => {
            let m = as_!(sys::MimiEventDataSurfaceRawMotion);
            UiEvent::SurfaceInput(SurfaceInput::RawMotion { dx: m.delta.x, dy: m.delta.y })
        }
        _ => return Decoded::Other,
    })
}

/// The keys held, as the model has them.
fn modifiers(flags: sys::MimiKeyModifierFlags) -> Modifiers {
    Modifiers {
        shift: flags & sys::MIMI_KEY_MODIFIER_SHIFT_BIT != 0,
        control: flags & sys::MIMI_KEY_MODIFIER_CONTROL_BIT != 0,
        alt: flags & sys::MIMI_KEY_MODIFIER_ALT_BIT != 0,
        meta: flags & sys::MIMI_KEY_MODIFIER_META_BIT != 0,
    }
}
