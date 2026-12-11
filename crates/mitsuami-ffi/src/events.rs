//! Events.

use super::*;

#[repr(u32)]
pub enum MitsuamiEventKind {
    Click = 0,
    /// The user changed the value; `value` has it.
    Changed = 1,
    /// Return in a text field.
    Submit = 2,
    FocusIn = 3,
    FocusOut = 4,
    /// The user asked to close a window, which then closes.
    CloseRequested = 5,
    /// A search field searches, when its platform does: `value` has the
    /// text.
    Search = 6,
    /// The user asked to close a document tab: `index` is which. It stays
    /// until the app takes it away.
    TabCloseRequested = 7,
    /// The user moved a document tab from `index` to `to`. It's shown there
    /// already, and the titles and chosen index follow.
    TabMoved = 8,
    /// The user asked for a new document tab.
    NewTabRequested = 9,
    /// The user chose a context menu's item: `index` is its id.
    ContextMenuItem = 10,
    /// Files a node takes are over it (`flag`), or have left.
    DropHover = 11,
    /// Files were dropped on a node that takes them: `text` has their
    /// paths, each ended by a NUL.
    FilesDropped = 12,
    /// The primary button went down (`flag`) or up on a drawn widget, at
    /// `x`, `y` in its coordinates.
    Pointer = 13,
    /// Assistive technology (or a test) acted on a drawn widget: `index`
    /// is the `MitsuamiDrawnAction` bit, `text` a value it set.
    A11yAction = 14,
    /// The user chose a menu button's item: `index` is its id.
    MenuItem = 15,
    /// The user dismissed a popover (a click outside, Escape): `flag` is
    /// false.
    PopoverShownChanged = 16,
    /// The user picked a search field's suggestion: `index` is which.
    SuggestionChosen = 17,
    /// A key the node takes (`mitsuami_set_keys`) was pressed: `index` is
    /// its place in the list the app gave.
    Key = 18,
    /// The pointer came over a container that reports it (`flag`), or
    /// left.
    Hover = 19,
    /// The user showed or hid a sidebar (`flag`), the platform's way: its
    /// toggle, its divider dragged away.
    SidebarShownChanged = 20,
    /// The user activated a sidebar's item (a double-click, Return), after
    /// choosing it: `index` is which, counting across sections.
    SidebarItemActivated = 21,
    /// A scroll view's offset changed, by the user or `mitsuami_scroll_to`:
    /// `x` and `y` are where its content is scrolled to.
    Scrolled = 22,
    /// A container that reports it (`DoubleClick`) was double-clicked.
    DoubleClick = 23,
    /// A window's content was resized, by the user or the platform: `x` and
    /// `y` are its new width and height, in points.
    WindowResized = 24,
    /// A window became the active one, taking keys (`flag`), or stopped
    /// being it.
    WindowActiveChanged = 25,
    /// The user put a window in full screen (`flag`) or took it out, or the
    /// platform did; not reported for the app's own `FullScreen`.
    FullScreenChanged = 26,
    /// The user maximized a window (`flag`) or restored it, or the platform
    /// did; not reported for the app's own `Maximized`.
    MaximizedChanged = 27,
    /// A GPU surface's native surface exists: `index` is its handle, for
    /// `mitsuami_surface_handles` and `mitsuami_surface_size` from any
    /// thread, until `mitsuami_surface_release`. Reported once, before any
    /// `SurfaceResized`.
    SurfaceReady = 28,
    /// A GPU surface's size in pixels changed (`x` by `y`), or its scale
    /// (`number`, pixels to a point).
    SurfaceResized = 29,
    /// Keys or the pointer on a GPU surface that takes input:
    /// `surface_input` has them.
    SurfaceInput = 30,
    /// The platform ended a GPU surface's pointer lock, or couldn't make
    /// it.
    PointerLockEnded = 31,
    /// The platform ended a GPU surface's keyboard grab, or couldn't make
    /// it.
    KeyboardGrabEnded = 32,
    /// A window's restored frame changed, as it showed or as the user moved
    /// or resized it: `mitsuami_window_frame` has it.
    FrameChanged = 33,
}

#[repr(u32)]
pub enum MitsuamiValueKind {
    None = 0,
    Text = 1,
    Bool = 2,
    Number = 3,
    Index = 4,
    /// A colour well's colour, as `0xRRGGBB` in `index`.
    Color = 5,
}

/// An event, with the value that came with it in the field its
/// `value_kind` names.
#[repr(C)]
pub struct MitsuamiEvent {
    pub kind: u32,
    pub value_kind: u32,
    pub text: *const u8,
    pub text_len: usize,
    pub flag: bool,
    pub number: f64,
    pub index: u64,
    /// Where a moved tab went.
    pub to: u64,
    /// Where a pointer event was, in the node's coordinates.
    pub x: f32,
    pub y: f32,
    /// A `SurfaceInput` event's input; null otherwise.
    pub surface_input: *const MitsuamiSurfaceInput,
}

/// Keys or the pointer on a GPU surface that takes input (`TakesInput`).
/// `kind` says which, and which fields it fills:
/// - 0 `Key`: `code` (the W3C UI Events name of the key's place, `KeyW`,
///   whatever the layout), `native` (the platform's code), `pressed`,
///   `repeat`, `modifiers`, `text` (what it typed, on a surface that takes
///   text; empty otherwise) and `unmodified` (the character it types with
///   no modifiers, 0 for none);
/// - 1 `Text`: `text` an input method committed;
/// - 2 `Preedit`: `text`, an input method's composition in progress, and
///   `cursor` its caret in bytes (negative: none); empty when it ends;
/// - 3 `DeleteSurrounding`: `before` and `after` the caret, in characters;
/// - 4 `PointerMoved`: `x`, `y` in points from the surface's top left,
///   and `modifiers`;
/// - 5 `PointerLeft`;
/// - 6 `Button`: `button` (`Primary`, `Secondary`, `Middle`, `Back`,
///   `Forward`, 0 to 4, or 100 plus the platform's number), `pressed`,
///   `x`, `y` and `modifiers`;
/// - 7 `Scroll`: `x`, `y`, in wheel notches when `lines`, else points;
///   positive towards the end; and `modifiers`;
/// - 8 `Motion`: `x`, `y`, how far the locked pointer moved, in points;
/// - 9 `RawMotion`: `x`, `y`, the same in the mouse's own counts.
///
/// `modifiers` are bits: Shift 1, Control 2, Alt 4, Meta (Command, Super) 8.
#[repr(C)]
pub struct MitsuamiSurfaceInput {
    pub kind: u32,
    pub code: MitsuamiStr,
    pub native: u32,
    pub pressed: bool,
    pub repeat: bool,
    pub modifiers: u32,
    pub text: MitsuamiStr,
    pub unmodified: u32,
    pub cursor: isize,
    pub before: usize,
    pub after: usize,
    pub button: u32,
    pub lines: bool,
    pub x: f32,
    pub y: f32,
}

pub(crate) fn modifier_bits(m: &mitsuami::core::Modifiers) -> u32 {
    u32::from(m.shift) | u32::from(m.control) << 1 | u32::from(m.alt) << 2 | u32::from(m.meta) << 3
}

/// The C ABI's form of a surface's input; its strings borrow `input`.
pub(crate) fn surface_input(input: &mitsuami::core::SurfaceInput) -> MitsuamiSurfaceInput {
    use mitsuami::core::{MouseButton, ScrollDelta, SurfaceInput};
    let none = MitsuamiStr { ptr: std::ptr::null(), len: 0 };
    let text = |t: &str| MitsuamiStr { ptr: t.as_ptr(), len: t.len() };
    let mut out = MitsuamiSurfaceInput {
        kind: 0,
        code: none,
        native: 0,
        pressed: false,
        repeat: false,
        modifiers: 0,
        text: none,
        unmodified: 0,
        cursor: -1,
        before: 0,
        after: 0,
        button: 0,
        lines: false,
        x: 0.0,
        y: 0.0,
    };
    match input {
        SurfaceInput::Key { code, native, pressed, repeat, modifiers, text: typed, unmodified } => {
            out.code = text(code.name());
            (out.native, out.pressed, out.repeat) = (*native, *pressed, *repeat);
            out.modifiers = modifier_bits(modifiers);
            out.text = typed.as_deref().map_or(none, text);
            out.unmodified = unmodified.map_or(0, u32::from);
        }
        SurfaceInput::Text(committed) => (out.kind, out.text) = (1, text(committed)),
        SurfaceInput::Preedit { text: composing, cursor } => {
            (out.kind, out.text) = (2, text(composing));
            out.cursor = cursor.map_or(-1, |c| c as isize);
        }
        SurfaceInput::DeleteSurrounding { before, after } => (out.kind, out.before, out.after) = (3, *before, *after),
        SurfaceInput::PointerMoved { position, modifiers } => {
            (out.kind, out.x, out.y, out.modifiers) = (4, position.x, position.y, modifier_bits(modifiers));
        }
        SurfaceInput::PointerLeft => out.kind = 5,
        SurfaceInput::Button { button, pressed, position, modifiers } => {
            out.kind = 6;
            out.button = match button {
                MouseButton::Primary => 0,
                MouseButton::Secondary => 1,
                MouseButton::Middle => 2,
                MouseButton::Back => 3,
                MouseButton::Forward => 4,
                MouseButton::Other(n) => 100 + u32::from(*n),
                _ => 99,
            };
            (out.pressed, out.x, out.y, out.modifiers) = (*pressed, position.x, position.y, modifier_bits(modifiers));
        }
        SurfaceInput::Scroll { delta, modifiers } => {
            out.kind = 7;
            (out.lines, out.x, out.y) = match delta {
                ScrollDelta::Lines { x, y } => (true, *x, *y),
                ScrollDelta::Points { x, y } => (false, *x, *y),
            };
            out.modifiers = modifier_bits(modifiers);
        }
        SurfaceInput::Motion { dx, dy } => (out.kind, out.x, out.y) = (8, *dx, *dy),
        SurfaceInput::RawMotion { dx, dy } => (out.kind, out.x, out.y) = (9, *dx, *dy),
        _ => out.kind = 99,
    }
    out
}

/// Calls `callback(user, node, event)` for each event on the node that the
/// C ABI knows. `user` is the caller's, kept as long as the node.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_on_event(
    id: u32,
    callback: extern "C" fn(*mut c_void, u32, *const MitsuamiEvent),
    user: *mut c_void,
) -> bool {
    let user = user as usize;
    guard(|| {
        ui()?.on_event(node(id), move |event| {
            let kind = match event {
                UiEvent::Click => MitsuamiEventKind::Click,
                UiEvent::Changed(_) => MitsuamiEventKind::Changed,
                UiEvent::Submit => MitsuamiEventKind::Submit,
                UiEvent::FocusIn => MitsuamiEventKind::FocusIn,
                UiEvent::FocusOut => MitsuamiEventKind::FocusOut,
                UiEvent::WindowCloseRequested => MitsuamiEventKind::CloseRequested,
                UiEvent::Search(_) => MitsuamiEventKind::Search,
                UiEvent::TabCloseRequested(_) => MitsuamiEventKind::TabCloseRequested,
                UiEvent::TabMoved { .. } => MitsuamiEventKind::TabMoved,
                UiEvent::NewTabRequested => MitsuamiEventKind::NewTabRequested,
                UiEvent::ContextMenuItem(_) => MitsuamiEventKind::ContextMenuItem,
                UiEvent::MenuItem(_) => MitsuamiEventKind::MenuItem,
                UiEvent::PopoverShownChanged(_) => MitsuamiEventKind::PopoverShownChanged,
                UiEvent::SuggestionChosen(_) => MitsuamiEventKind::SuggestionChosen,
                UiEvent::Key(_) => MitsuamiEventKind::Key,
                UiEvent::DropHover(_) => MitsuamiEventKind::DropHover,
                UiEvent::Hover(_) => MitsuamiEventKind::Hover,
                UiEvent::SidebarShownChanged(_) => MitsuamiEventKind::SidebarShownChanged,
                UiEvent::SidebarItemActivated(_) => MitsuamiEventKind::SidebarItemActivated,
                UiEvent::Scrolled(_) => MitsuamiEventKind::Scrolled,
                UiEvent::DoubleClick => MitsuamiEventKind::DoubleClick,
                UiEvent::WindowResized(_) => MitsuamiEventKind::WindowResized,
                UiEvent::WindowActiveChanged(_) => MitsuamiEventKind::WindowActiveChanged,
                UiEvent::FullScreenChanged(_) => MitsuamiEventKind::FullScreenChanged,
                UiEvent::MaximizedChanged(_) => MitsuamiEventKind::MaximizedChanged,
                UiEvent::SurfaceReady(_) => MitsuamiEventKind::SurfaceReady,
                UiEvent::SurfaceResized(_) => MitsuamiEventKind::SurfaceResized,
                UiEvent::SurfaceInput(_) => MitsuamiEventKind::SurfaceInput,
                UiEvent::PointerLockEnded => MitsuamiEventKind::PointerLockEnded,
                UiEvent::KeyboardGrabEnded => MitsuamiEventKind::KeyboardGrabEnded,
                UiEvent::FrameChanged(_) => MitsuamiEventKind::FrameChanged,
                UiEvent::FilesDropped(_) => MitsuamiEventKind::FilesDropped,
                UiEvent::Pointer(_) => MitsuamiEventKind::Pointer,
                UiEvent::Custom(value) if value.downcast_ref::<DrawnAction>().is_some() => {
                    MitsuamiEventKind::A11yAction
                }
                _ => return,
            };
            let mut out = MitsuamiEvent {
                kind: kind as u32,
                value_kind: MitsuamiValueKind::None as u32,
                text: std::ptr::null(),
                text_len: 0,
                flag: false,
                number: 0.0,
                index: 0,
                to: 0,
                x: 0.0,
                y: 0.0,
                surface_input: std::ptr::null(),
            };
            // Lives until the callback returns, as `out` points to it.
            let input = match event {
                UiEvent::SurfaceInput(input) => Some(surface_input(input)),
                _ => None,
            };
            if let Some(input) = &input {
                out.surface_input = input;
            }
            // Lives until the callback returns, as `out` borrows it.
            let mut paths = String::new();
            match event {
                UiEvent::ContextMenuItem(id) | UiEvent::MenuItem(id) => {
                    out.value_kind = MitsuamiValueKind::Index as u32;
                    out.index = u64::from(*id);
                }
                UiEvent::PopoverShownChanged(shown) => {
                    out.value_kind = MitsuamiValueKind::Bool as u32;
                    out.flag = *shown;
                }
                UiEvent::DropHover(over) | UiEvent::Hover(over) | UiEvent::SidebarShownChanged(over) => {
                    out.value_kind = MitsuamiValueKind::Bool as u32;
                    out.flag = *over;
                }
                UiEvent::FilesDropped(dropped) => {
                    for path in dropped {
                        paths.push_str(&path.to_string_lossy());
                        paths.push('\0');
                    }
                    out.value_kind = MitsuamiValueKind::Text as u32;
                    out.text = paths.as_ptr();
                    out.text_len = paths.len();
                }
                UiEvent::SuggestionChosen(index) | UiEvent::SidebarItemActivated(index) => {
                    out.value_kind = MitsuamiValueKind::Index as u32;
                    out.index = *index as u64;
                }
                UiEvent::Key(shortcut) => {
                    let keys = ui().ok().and_then(|ui| {
                        ui.props(node(id)).into_iter().find_map(|p| match p {
                            Prop::Keys(keys) => Some(keys),
                            _ => None,
                        })
                    });
                    out.value_kind = MitsuamiValueKind::Index as u32;
                    out.index = keys.and_then(|k| k.iter().position(|s| s == shortcut)).unwrap_or(0) as u64;
                }
                UiEvent::TabCloseRequested(index) => {
                    out.value_kind = MitsuamiValueKind::Index as u32;
                    out.index = *index as u64;
                }
                UiEvent::TabMoved { from, to } => {
                    out.value_kind = MitsuamiValueKind::Index as u32;
                    out.index = *from as u64;
                    out.to = *to as u64;
                }
                UiEvent::Scrolled(at) => (out.x, out.y) = (at.x, at.y),
                UiEvent::WindowResized(size) => (out.x, out.y) = (size.width, size.height),
                UiEvent::SurfaceReady(handle) => {
                    out.value_kind = MitsuamiValueKind::Index as u32;
                    out.index = keep_surface(handle.clone());
                }
                UiEvent::SurfaceResized(size) => {
                    out.value_kind = MitsuamiValueKind::Number as u32;
                    (out.x, out.y, out.number) = (size.width as f32, size.height as f32, f64::from(size.scale));
                }
                UiEvent::WindowActiveChanged(on) | UiEvent::FullScreenChanged(on) | UiEvent::MaximizedChanged(on) => {
                    out.value_kind = MitsuamiValueKind::Bool as u32;
                    out.flag = *on;
                }
                UiEvent::Pointer(pointer) => {
                    out.value_kind = MitsuamiValueKind::Bool as u32;
                    out.flag = pointer.kind == PointerKind::Down;
                    (out.x, out.y) = (pointer.position.x, pointer.position.y);
                }
                UiEvent::Custom(value) => {
                    let DrawnAction(action) = value.downcast_ref::<DrawnAction>().unwrap();
                    out.value_kind = MitsuamiValueKind::Index as u32;
                    out.index = u64::from(action_bit(action));
                    if let A11yAction::SetValue(text) = action {
                        out.value_kind = MitsuamiValueKind::Text as u32;
                        out.text = text.as_ptr();
                        out.text_len = text.len();
                    }
                }
                _ => {}
            }
            if let UiEvent::Search(text) = event {
                out.value_kind = MitsuamiValueKind::Text as u32;
                out.text = text.as_ptr();
                out.text_len = text.len();
            }
            if let UiEvent::Changed(value) = event {
                match value {
                    EventValue::Text(text) => {
                        out.value_kind = MitsuamiValueKind::Text as u32;
                        out.text = text.as_ptr();
                        out.text_len = text.len();
                    }
                    EventValue::Bool(b) => {
                        out.value_kind = MitsuamiValueKind::Bool as u32;
                        out.flag = *b;
                    }
                    EventValue::Number(n) => {
                        out.value_kind = MitsuamiValueKind::Number as u32;
                        out.number = *n;
                    }
                    EventValue::Index(i) => {
                        out.value_kind = MitsuamiValueKind::Index as u32;
                        out.index = *i as u64;
                    }
                    EventValue::Color(Color::Rgba(r, g, b, _)) => {
                        out.value_kind = MitsuamiValueKind::Color as u32;
                        out.index = u64::from_be_bytes([0, 0, 0, 0, 0, *r, *g, *b]);
                    }
                    _ => {}
                }
            }
            if guard(|| {
                callback(user as *mut c_void, id, &out);
                Ok(())
            })
            .is_none()
            {
                eprintln!("mitsuami: an event callback panicked");
            }
        });
        Ok(())
    })
    .is_some()
}
