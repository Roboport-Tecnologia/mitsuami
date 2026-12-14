//! Windows: made, sized, framed, brought forward and made modal.

use mitsuami::core::UiCore;
use std::collections::HashSet;

use mitsuami::core::{Modality, Point, Prop, Size, WidgetKind, WindowFrame, WindowSize};

use super::*;

/// How a window is made.
pub type MimiWindowCreateFlags = MimiFlags64;
/// The window goes as soon as the user asks to close it, instead of staying
/// until the app destroys it.
pub const MIMI_WINDOW_CREATE_DESTROY_ON_CLOSE_BIT: MimiWindowCreateFlags = 0x1;

/// How a window's size follows its content.
pub type MimiWindowSizing = i32;
/// `size.width` wide, and as tall as its content when it shows: the
/// default, as Rust's `Window` is.
pub const MIMI_WINDOW_SIZING_FIT_CONTENT_HEIGHT: MimiWindowSizing = 0;
/// `size` is its content's size; the user may resize it.
pub const MIMI_WINDOW_SIZING_FIXED: MimiWindowSizing = 1;
/// `size.width` wide, and as tall as its content, always, as a dialog.
pub const MIMI_WINDOW_SIZING_FOLLOW_CONTENT_HEIGHT: MimiWindowSizing = 2;
/// As `FOLLOW_CONTENT_HEIGHT` until the user resizes it.
pub const MIMI_WINDOW_SIZING_FOLLOW_CONTENT_HEIGHT_UNTIL_RESIZED: MimiWindowSizing = 3;
/// `size` is a fraction (0 to 1) of the screen's work area.
pub const MIMI_WINDOW_SIZING_SCREEN_FRACTION: MimiWindowSizing = 4;

/// What `mimiCreateWindow` makes. It shows at the end of the turn it's
/// made in, with its content.
#[repr(C)]
pub struct MimiWindowCreateInfo {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub flags: MimiWindowCreateFlags,
    /// Given back in its events.
    pub userData: *mut c_void,
    pub title: *const c_char,
    /// Its content's size, in points, as `sizing` says. A width of 0 is
    /// 480, Rust's `Window`'s; a height of 0 is the content's, unless the
    /// size is fixed. Left zero, with `sizing`, the window is 480 wide and
    /// as tall as its content, as Rust's is.
    pub size: MimiExtent2Df,
    pub sizing: MimiWindowSizing,
}

/// Whom a modal window blocks.
pub type MimiModality = i32;
/// The owner window: a sheet on macOS. Without an owner, the app.
pub const MIMI_MODALITY_OWNER: MimiModality = 0;
/// The whole app.
pub const MIMI_MODALITY_APPLICATION: MimiModality = 1;

in_structure!(MimiWindowCreateInfo = MIMI_TYPE_WINDOW_CREATE_INFO);

thread_local! {
    /// Windows made with `MIMI_WINDOW_CREATE_DESTROY_ON_CLOSE_BIT`.
    static DESTROY_ON_CLOSE: RefCell<HashSet<u64>> = RefCell::new(HashSet::new());
}

/// The user asked to close window `id`: it goes if it was made to.
pub(crate) fn closed(id: NodeId) {
    if DESTROY_ON_CLOSE.with(|d| d.borrow().contains(&id.raw()))
        && let Ok(ui) = ui()
    {
        ui.destroy(id);
    }
}

/// Forgets what's kept for a window that's gone.
pub(crate) fn forget(id: u64) {
    DESTROY_ON_CLOSE.with(|d| d.borrow_mut().remove(&id));
}

/// A frame as the API gives it, and whether it has a position.
pub(crate) fn frame_of(frame: &WindowFrame) -> (MimiRect2Df, bool) {
    let at = frame.position.unwrap_or(Point::new(0.0, 0.0));
    let rect = MimiRect2Df {
        offset: MimiOffset2Df { x: at.x, y: at.y },
        extent: MimiExtent2Df { width: frame.size.width, height: frame.size.height },
    };
    (rect, frame.position.is_some())
}

/// The window `handle` names: an error for other nodes.
pub(crate) fn window(handle: MimiNode, what: &str) -> Result<(Ui, NodeId)> {
    let (ui, id) = node(handle)?;
    match ui.kind(id) {
        Some(WidgetKind::Window) => Ok((ui, id)),
        kind => Err(Error::of(what, "kind", format!("{what} is a {kind:?}, not a window"))),
    }
}

/// Makes a window, empty: append its content to it. It shows at the end of
/// the turn, and the run ends when the last window is destroyed.
///
/// # Safety
/// `createInfo` points to a valid `MimiWindowCreateInfo`; `window` is valid
/// for a write.
///
/// @errors node
/// @param window kind=MIMI_NODE_KIND_WINDOW
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiCreateWindow(
    instance: MimiInstance,
    createInfo: *const MimiWindowCreateInfo,
    window: *mut MimiNode,
) -> MimiResult {
    api("mimiCreateWindow", &[("instance", instance.0)], || {
        let out = unsafe { out_ref(window, "window")? };
        let (info, _) = unsafe { input(createInfo, "createInfo", &[])? };
        let ui = nodes::instance_ui(instance)?;
        if info.flags & !MIMI_WINDOW_CREATE_DESTROY_ON_CLOSE_BIT != 0 {
            return Err(Error::of(
                "createInfo.flags",
                "bits",
                format!("createInfo.flags has unknown bits {:#x}", info.flags),
            ));
        }
        let (width, height) = (info.size.width, info.size.height);
        finite("createInfo.size", &[width as f64, height as f64])?;
        // A width left out is Rust's default; a fraction of the screen has
        // none.
        let width = if width == 0.0 && info.sizing != MIMI_WINDOW_SIZING_SCREEN_FRACTION {
            WindowSize::DEFAULT_WIDTH
        } else {
            width
        };
        let size = match info.sizing {
            MIMI_WINDOW_SIZING_FIXED => WindowSize::Fixed(Size::new(width, height)),
            MIMI_WINDOW_SIZING_FIT_CONTENT_HEIGHT => WindowSize::FitHeight(width),
            MIMI_WINDOW_SIZING_FOLLOW_CONTENT_HEIGHT => WindowSize::FollowHeight(width),
            MIMI_WINDOW_SIZING_FOLLOW_CONTENT_HEIGHT_UNTIL_RESIZED => WindowSize::FollowHeightUntilResized(width),
            MIMI_WINDOW_SIZING_SCREEN_FRACTION => {
                if !(0.0..=1.0).contains(&width) || !(0.0..=1.0).contains(&height) {
                    return Err(Error::of(
                        "createInfo.size",
                        "fraction",
                        "createInfo.size is a screen fraction: each from 0 to 1",
                    ));
                }
                WindowSize::Screen { width, height }
            }
            other => {
                return Err(Error::of(
                    "createInfo.sizing",
                    "enum",
                    format!("createInfo.sizing is {other}, which isn't a MimiWindowSizing"),
                ));
            }
        };
        let fixed = info.sizing == MIMI_WINDOW_SIZING_FIXED;
        // Finite, checked above: no NaN to compare.
        if width <= 0.0 || (fixed && height <= 0.0) {
            return Err(Error::of(
                "createInfo.size",
                "empty",
                format!("createInfo.size is {width}×{height}: a window needs a size"),
            ));
        }
        let title = unsafe { text(info.title, "createInfo.title")? };
        let id = ui.create_window(title, size);
        if info.flags & MIMI_WINDOW_CREATE_DESTROY_ON_CLOSE_BIT != 0 {
            DESTROY_ON_CLOSE.with(|d| d.borrow_mut().insert(id.raw()));
        }
        events::watch(&ui, id, info.userData);
        nodes::in_window(&ui, id);
        kinds::made("mimiCreateWindow", "window", &ui, id, MIMI_NODE_KIND_WINDOW);
        *out = id.into();
        Ok(())
    })
}

/// Resizes a window's content, in points. One that follows its content's
/// height takes only the width.
///
/// @errors node
#[unsafe(no_mangle)]
pub extern "C" fn mimiSetWindowSize(window: MimiNode, size: MimiExtent2Df) -> MimiResult {
    api("mimiSetWindowSize", &[("window", window.0)], || {
        kinds::node("mimiSetWindowSize", "window", window)?;
        let (ui, id) = self::window(window, "window")?;
        finite("size", &[size.width as f64, size.height as f64])?;
        if !(size.width > 0.0 && size.height > 0.0) {
            return Err(Error::of("size", "range", format!("size is {}×{}", size.width, size.height)));
        }
        ui.core().set_window_size(id, Size::new(size.width, size.height));
        Ok(())
    })
}

/// A window's content size, in points.
///
/// # Safety
/// `size` is valid for a write.
///
/// @gets mimiSetWindowSize
/// @errors node
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetWindowSize(window: MimiNode, size: *mut MimiExtent2Df) -> MimiResult {
    api("mimiGetWindowSize", &[("window", window.0)], || {
        kinds::node("mimiGetWindowSize", "window", window)?;
        let out = unsafe { out_ref(size, "size")? };
        let (ui, id) = self::window(window, "window")?;
        *out = ui
            .core()
            .window_size(id)
            .ok_or_else(|| Error::new(MIMI_ERROR_RUNTIME_FAILURE, "no-size", "no size yet"))?
            .into();
        Ok(())
    })
}

/// The least size the user can resize a window's content to, in points.
///
/// @errors node
#[unsafe(no_mangle)]
pub extern "C" fn mimiSetWindowMinSize(window: MimiNode, minSize: MimiExtent2Df) -> MimiResult {
    api("mimiSetWindowMinSize", &[("window", window.0)], || {
        kinds::node("mimiSetWindowMinSize", "window", window)?;
        let (ui, id) = self::window(window, "window")?;
        finite("minSize", &[minSize.width as f64, minSize.height as f64])?;
        if !(minSize.width >= 0.0 && minSize.height >= 0.0) {
            return Err(Error::of("minSize", "range", format!("minSize is {}×{}", minSize.width, minSize.height)));
        }
        crate::set_prop(&ui, id, Prop::MinSize(Size::new(minSize.width, minSize.height)))?;
        Ok(())
    })
}

/// Puts a window where a frame from `mimiGetWindowFrame` (or
/// `MIMI_TYPE_EVENT_DATA_WINDOW_FRAME_CHANGED`) says, as an app restores
/// its windows: the position is the platform's own, to hand back, not to
/// compute with. Without `hasPosition`, only the size.
///
/// @errors node
#[unsafe(no_mangle)]
pub extern "C" fn mimiSetWindowFrame(window: MimiNode, frame: MimiRect2Df, hasPosition: MimiBool32) -> MimiResult {
    api("mimiSetWindowFrame", &[("window", window.0)], || {
        kinds::node("mimiSetWindowFrame", "window", window)?;
        let (ui, id) = self::window(window, "window")?;
        let has_position = boolean(hasPosition);
        let (at, size) = (frame.offset, frame.extent);
        finite("frame", &[at.x as f64, at.y as f64, size.width as f64, size.height as f64])?;
        if !(size.width > 0.0 && size.height > 0.0) {
            return Err(Error::of("frame.size", "range", format!("frame's size is {}×{}", size.width, size.height)));
        }
        let frame = WindowFrame {
            position: has_position.then(|| Point::new(at.x, at.y)),
            size: Size::new(size.width, size.height),
        };
        crate::set_prop(&ui, id, Prop::Frame(frame))?;
        Ok(())
    })
}

/// A window's restored frame: its content size, and where the platform
/// says it is (`*hasPosition` false where it can't tell: Wayland, GTK).
///
/// # Safety
/// `frame` and `hasPosition` are valid for writes.
///
/// @gets mimiSetWindowFrame
/// @errors node
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetWindowFrame(
    window: MimiNode,
    frame: *mut MimiRect2Df,
    hasPosition: *mut MimiBool32,
) -> MimiResult {
    api("mimiGetWindowFrame", &[("window", window.0)], || {
        kinds::node("mimiGetWindowFrame", "window", window)?;
        let frame_out = unsafe { out_ref(frame, "frame")? };
        let position_out = unsafe { out_ref(hasPosition, "hasPosition")? };
        let (ui, id) = self::window(window, "window")?;
        let now = ui
            .props(id)
            .into_iter()
            .find_map(|p| match p {
                Prop::Frame(frame) => Some(frame),
                _ => None,
            })
            .ok_or_else(|| {
                Error::new(MIMI_ERROR_CALL_ORDER_INVALID, "not-shown", "the window hasn't shown yet: it has no frame")
            })?;
        let (rect, has_position) = frame_of(&now);
        *frame_out = rect;
        *position_out = if has_position { MIMI_TRUE } else { MIMI_FALSE };
        Ok(())
    })
}

/// Brings a window forward and makes it the active one.
///
/// @errors node
#[unsafe(no_mangle)]
pub extern "C" fn mimiPresentWindow(window: MimiNode) -> MimiResult {
    api("mimiPresentWindow", &[("window", window.0)], || {
        kinds::node("mimiPresentWindow", "window", window)?;
        let (ui, id) = self::window(window, "window")?;
        ui.present(id);
        Ok(())
    })
}

/// Centres a window on its screen.
///
/// @errors node
#[unsafe(no_mangle)]
pub extern "C" fn mimiCenterWindow(window: MimiNode) -> MimiResult {
    api("mimiCenterWindow", &[("window", window.0)], || {
        kinds::node("mimiCenterWindow", "window", window)?;
        let (ui, id) = self::window(window, "window")?;
        ui.core().centre_window(id);
        Ok(())
    })
}

/// The size of the work area (the screen less the platform's bars and docks)
/// of the screen `window` is on, or the main one for `MIMI_NULL_HANDLE`.
///
/// # Safety
/// `workArea` is valid for a write.
///
/// @errors node FEATURE_UNSUPPORTED
/// @param window optional
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetWorkArea(
    instance: MimiInstance,
    window: MimiNode,
    workArea: *mut MimiExtent2Df,
) -> MimiResult {
    api("mimiGetWorkArea", &[("instance", instance.0), ("window", window.0)], || {
        if window.0 != 0 {
            kinds::node("mimiGetWorkArea", "window", window)?;
        }
        let out = unsafe { out_ref(workArea, "workArea")? };
        let ui = nodes::instance_ui(instance)?;
        let id = if window.0 == 0 { None } else { Some(self::window(window, "window")?.1) };
        let area = ui.core().work_area(id).ok_or_else(|| {
            Error::new(MIMI_ERROR_FEATURE_UNSUPPORTED, "work-area", "the platform can't tell the work area")
        })?;
        *out = area.into();
        Ok(())
    })
}

/// Makes a window modal, before it shows: blocking `owner` (a sheet on
/// macOS) or, with `MIMI_MODALITY_APPLICATION` or no owner, the whole app.
///
/// @errors node
/// @param owner optional
#[unsafe(no_mangle)]
pub extern "C" fn mimiSetWindowModal(window: MimiNode, owner: MimiNode, modality: MimiModality) -> MimiResult {
    api("mimiSetWindowModal", &[("window", window.0), ("owner", owner.0)], || {
        kinds::node("mimiSetWindowModal", "window", window)?;
        if owner.0 != 0 {
            kinds::node("mimiSetWindowModal", "owner", owner)?;
        }
        let (ui, id) = self::window(window, "window")?;
        let owner = if owner.0 == 0 { None } else { Some(self::window(owner, "owner")?.1) };
        if owner == Some(id) {
            return Err(Error::of("owner", "itself", "a window can't be its own owner"));
        }
        let modality = match (modality, owner) {
            (MIMI_MODALITY_OWNER, Some(_)) => Modality::Window,
            (MIMI_MODALITY_OWNER | MIMI_MODALITY_APPLICATION, _) => Modality::Application,
            (other, _) => {
                return Err(Error::of("modality", "enum", format!("modality is {other}, which isn't a MimiModality")));
            }
        };
        crate::set_prop(&ui, id, Prop::Modal { owner, modality })?;
        Ok(())
    })
}
