//! Drawn widgets: measured by the app's size, drawn by its callback onto a
//! canvas the platform shows, and told what the pointer and assistive
//! technology do.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use mitsuami::core::a11y::{A11yAction, A11yProps, Role};
use mitsuami::core::{
    Canvas, Custom, CustomWidget, Drawn, MeasureRequest, Path, PlatformMetrics, Point, PointerEvent, PointerKind, Rect,
    Render, Renderer, Shape, Size, View,
};
use mitsuami::reactive::{Owner, Signal, signal};

use super::*;

/// A canvas while a draw callback runs: `MIMI_DEFINE_HANDLE`, gone when the
/// callback returns.
///
/// @parent MimiInstance
#[repr(transparent)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MimiCanvas(pub u64);

/// The accessibility actions a drawn widget takes, each sent as
/// `MIMI_TYPE_EVENT_DATA_DRAWN_ACTION`.
pub type MimiDrawnActionFlags = MimiFlags64;
/// Its primary action: press, toggle.
pub const MIMI_DRAWN_ACTION_ACTIVATE_BIT: MimiDrawnActionFlags = 0x1;
/// Step its value up or down: a slider, a rating.
pub const MIMI_DRAWN_ACTION_INCREMENT_BIT: MimiDrawnActionFlags = 0x2;
pub const MIMI_DRAWN_ACTION_DECREMENT_BIT: MimiDrawnActionFlags = 0x4;
/// Set its value to a text assistive technology gives.
pub const MIMI_DRAWN_ACTION_SET_VALUE_BIT: MimiDrawnActionFlags = 0x8;

/// What assistive technology asked of a drawn widget.
pub type MimiDrawnAction = i32;
pub const MIMI_DRAWN_ACTION_ACTIVATE: MimiDrawnAction = 1;
pub const MIMI_DRAWN_ACTION_INCREMENT: MimiDrawnAction = 2;
pub const MIMI_DRAWN_ACTION_DECREMENT: MimiDrawnAction = 3;
pub const MIMI_DRAWN_ACTION_SET_VALUE: MimiDrawnAction = 4;

/// A press of the pointer's primary button, or its release.
pub type MimiPointerKind = i32;
pub const MIMI_POINTER_KIND_DOWN: MimiPointerKind = 1;
pub const MIMI_POINTER_KIND_UP: MimiPointerKind = 2;

/// Draws a drawn widget, at `size`, onto `canvas` with `mimiCanvas*` calls,
/// the only calls it may make: others fail with
/// `MIMI_ERROR_CALL_ORDER_INVALID`. Called whenever the platform needs a
/// frame: its size or the platform's look changed, or `mimiRedraw` asked.
/// `userData` is the widget's.
pub type PFN_mimiDrawCallback =
    Option<unsafe extern "C" fn(node: MimiNode, canvas: MimiCanvas, size: MimiExtent2Df, userData: *mut c_void)>;

/// `MimiDrawnCreateInfo`'s flags: none yet.
pub type MimiDrawnCreateFlags = MimiFlags64;

/// What `mimiCreateDrawn` makes. Chain a `MimiLayoutInfo` on `next` to lay it
/// out from the start.
#[repr(C)]
pub struct MimiDrawnCreateInfo {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// Reserved: 0.
    pub flags: MimiDrawnCreateFlags,
    /// @optional
    pub parent: MimiNode,
    /// Given back in its events and to `pfnDraw`.
    pub userData: *mut c_void,
    /// Its natural size, in points, which its layout may change.
    pub size: MimiExtent2Df,
    /// The accessibility actions it takes. Its role, label and value are
    /// any node's: `mimiSetA11yRole`, `MIMI_TEXT_PROPERTY_A11Y_*`.
    pub actionFlags: MimiDrawnActionFlags,
    /// Required.
    pub pfnDraw: PFN_mimiDrawCallback,
}

/// The pointer's primary button went down or up on a drawn widget:
/// `position` is in its own points, from its top left.
#[repr(C)]
pub struct MimiEventDataDrawnPointer {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub kind: MimiPointerKind,
    pub position: MimiOffset2Df,
}

/// Assistive technology asked a drawn widget for one of the actions it
/// takes: `value` is the text for `MIMI_DRAWN_ACTION_SET_VALUE`, NULL
/// otherwise, and lives until the callback returns.
#[repr(C)]
pub struct MimiEventDataDrawnAction {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub action: MimiDrawnAction,
    /// @optional
    pub value: *const c_char,
}

/// A step of a path, with the points it takes: none for `CLOSE`, `points[0]`
/// for `MOVE_TO` and `LINE_TO`, all three for `CUBIC_TO` (two controls,
/// then the end).
pub type MimiPathVerb = i32;
pub const MIMI_PATH_VERB_MOVE_TO: MimiPathVerb = 1;
pub const MIMI_PATH_VERB_LINE_TO: MimiPathVerb = 2;
pub const MIMI_PATH_VERB_CUBIC_TO: MimiPathVerb = 3;
pub const MIMI_PATH_VERB_CLOSE: MimiPathVerb = 4;

/// One step of a path, in the widget's points.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MimiPathElement {
    pub verb: MimiPathVerb,
    pub points: [MimiOffset2Df; 3],
}

in_structure!(MimiDrawnCreateInfo = MIMI_TYPE_DRAWN_CREATE_INFO);

/// What the core's drawn widget holds of the app's.
#[derive(Clone)]
pub(crate) struct DrawnProps {
    draw: Rc<Callback>,
    size: Size,
    actions: MimiDrawnActionFlags,
    /// Bumped by `mimiRedraw`, so the props differ and the core draws again.
    generation: u64,
}

struct Callback {
    draw: unsafe extern "C" fn(MimiNode, MimiCanvas, MimiExtent2Df, *mut c_void),
    node: Cell<u64>,
    /// The instance it was made in: once it's destroyed, nothing's drawn.
    instance: u64,
}

impl PartialEq for DrawnProps {
    fn eq(&self, other: &DrawnProps) -> bool {
        Rc::ptr_eq(&self.draw, &other.draw)
            && (self.size, self.actions, self.generation) == (other.size, other.actions, other.generation)
    }
}

impl std::fmt::Debug for DrawnProps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Drawn {}×{}", self.size.width, self.size.height)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum DrawnEvent {
    Pointer(PointerEvent),
    Action(A11yAction),
}

pub(crate) struct FfiDrawn;

impl CustomWidget for FfiDrawn {
    const NAME: &'static str = "Drawn";
    type Props = DrawnProps;
    type Event = DrawnEvent;

    fn a11y(_: &DrawnProps) -> A11yProps {
        A11yProps::new(Role::Group)
    }

    fn action(props: &DrawnProps, action: &A11yAction) -> Option<DrawnEvent> {
        let bit = match action {
            A11yAction::Activate => MIMI_DRAWN_ACTION_ACTIVATE_BIT,
            A11yAction::Increment => MIMI_DRAWN_ACTION_INCREMENT_BIT,
            A11yAction::Decrement => MIMI_DRAWN_ACTION_DECREMENT_BIT,
            A11yAction::SetValue(_) => MIMI_DRAWN_ACTION_SET_VALUE_BIT,
            _ => 0,
        };
        (props.actions & bit != 0).then(|| DrawnEvent::Action(action.clone()))
    }
}

impl Drawn for FfiDrawn {
    fn measure(props: &DrawnProps, _: &MeasureRequest, _: &PlatformMetrics) -> Size {
        props.size
    }

    fn draw(props: &DrawnProps, canvas: &mut Canvas) {
        if !crate::is_live(props.draw.instance) {
            return;
        }
        // Nor once it's gone to the app (its NODE_DESTROYED sent, the run
        // ended), though the platform may show it still. Asked without a
        // panic: a drawing comes from the platform.
        let node = props.draw.node.get();
        let gone = STATE
            .try_with(|s| {
                s.try_borrow().ok().and_then(|s| s.as_ref().map(|s| s.ui.is_none() || !s.nodes.contains_key(&node)))
            })
            .ok()
            .flatten();
        if gone == Some(true) {
            return;
        }
        let size = canvas.size();
        let handle = next_handle();
        // The canvas lives as long as this call; its handle, as long as the
        // callback's.
        let ptr: *mut Canvas<'static> = (canvas as *mut Canvas).cast();
        CANVASES.with(|c| c.borrow_mut().push((handle, ptr)));
        DRAWING.set(DRAWING.get() + 1);
        struct Done;
        impl Drop for Done {
            fn drop(&mut self) {
                DRAWING.set(DRAWING.get() - 1);
                CANVASES.with(|c| c.borrow_mut().pop());
            }
        }
        let _done = Done;
        let cb = &props.draw;
        let extent = MimiExtent2Df { width: size.width, height: size.height };
        // The node's userData now, as mimiSetNodeUserData may have replaced
        // what it was made with.
        let node = NodeId::from_raw(cb.node.get());
        unsafe { (cb.draw)(node.into(), MimiCanvas(handle), extent, crate::user_data(node)) };
    }

    fn pointer(_: &DrawnProps, _: Size, event: &PointerEvent) -> Option<DrawnEvent> {
        Some(DrawnEvent::Pointer(*event))
    }
}

impl Render for FfiDrawn {
    fn renderer() -> Renderer<Self> {
        Renderer::drawn()
    }
}

thread_local! {
    /// The canvases of the draw callbacks running, by handle.
    static CANVASES: RefCell<Vec<(u64, *mut Canvas<'static>)>> = const { RefCell::new(Vec::new()) };
    /// How deep the library is in draw callbacks.
    static DRAWING: Cell<u32> = const { Cell::new(0) };
    /// Each drawn widget's props, with the owner they live in.
    static DRAWN: RefCell<HashMap<u64, (Owner, Signal<DrawnProps>)>> = RefCell::new(HashMap::new());
}

/// An error unless `name` may be called now: in a draw callback, only
/// `mimiCanvas*` calls may, as the platform is drawing.
pub(crate) fn may_call(name: &str) -> Result<()> {
    if DRAWING.get() > 0 && !name.starts_with("mimiCanvas") {
        return Err(Error::new(
            MIMI_ERROR_CALL_ORDER_INVALID,
            "drawing",
            "called from a draw callback, which may only make mimiCanvas* calls",
        ));
    }
    Ok(())
}

pub(crate) fn forget(id: u64) {
    if let Some((owner, _)) = DRAWN.with(|d| d.borrow_mut().remove(&id)) {
        owner.dispose();
    }
}

pub(crate) fn forget_all() {
    let all: Vec<(Owner, Signal<DrawnProps>)> = DRAWN.with(|d| d.borrow_mut().drain().map(|(_, v)| v).collect());
    for (owner, _) in all {
        owner.dispose();
    }
}

fn size_of(size: MimiExtent2Df, what: &str) -> Result<Size> {
    points(what, &[f64::from(size.width), f64::from(size.height)])?;
    if size.width < 0.0 || size.height < 0.0 {
        return Err(Error::of(what, "range", format!("{what} is {}×{}: 0 or more", size.width, size.height)));
    }
    Ok(Size::new(size.width, size.height))
}

/// Makes a drawn widget: a control the app draws, measured at `size`,
/// redrawn as the platform needs (`pfnDraw`), and told what the pointer
/// (`DRAWN_POINTER`) and assistive technology (`DRAWN_ACTION`) do.
///
/// # Safety
/// `createInfo` points to a valid `MimiDrawnCreateInfo` and its chain;
/// `drawn` is valid for a write.
///
/// @errors node
/// @param drawn kind=MIMI_NODE_KIND_DRAWN
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiCreateDrawn(
    instance: MimiInstance,
    createInfo: *const MimiDrawnCreateInfo,
    drawn: *mut MimiNode,
) -> MimiResult {
    api("mimiCreateDrawn", &[("instance", instance.0)], || {
        crate::not_ending()?;
        let out = unsafe { out_ref(drawn, "drawn")? };
        let (info, chain) = unsafe { input(createInfo, "createInfo", &[MIMI_TYPE_LAYOUT_INFO])? };
        crate::reserved_flags(info.flags, "createInfo.flags")?;
        let ui = nodes::instance_ui(instance)?;
        let draw = info.pfnDraw.ok_or_else(|| Error::of("createInfo.pfnDraw", "null", "createInfo.pfnDraw is NULL"))?;
        let size = size_of(info.size, "createInfo.size")?;
        let known = MIMI_DRAWN_ACTION_ACTIVATE_BIT
            | MIMI_DRAWN_ACTION_INCREMENT_BIT
            | MIMI_DRAWN_ACTION_DECREMENT_BIT
            | MIMI_DRAWN_ACTION_SET_VALUE_BIT;
        if info.actionFlags & !known != 0 {
            return Err(Error::of(
                "createInfo.actionFlags",
                "bits",
                format!("createInfo.actionFlags has unknown bits {:#x}", info.actionFlags & !known),
            ));
        }
        let layout = match chain.first() {
            Some((_, ptr)) => Some(unsafe { layout::read(ptr.cast(), "the chained MimiLayoutInfo")? }),
            None => None,
        };
        let parent = nodes::new_parent(&ui, info.parent, mitsuami::core::WidgetKind::Custom(FfiDrawn::NAME))?;
        let callback = Rc::new(Callback { draw, node: Cell::new(0), instance: instance.0 });
        let me = Rc::new(Cell::new(0u64));
        let owner = Owner::new_root();
        let (props, id) = owner.with(|| {
            let props = signal(DrawnProps { draw: callback.clone(), size, actions: info.actionFlags, generation: 0 });
            let of_event = me.clone();
            let id = Custom::<FfiDrawn>::new(move || props.get())
                .on_event(move |event| report(of_event.get(), event))
                .build(&ui);
            (props, id)
        });
        me.set(id.raw());
        callback.node.set(id.raw());
        if let Some(layout) = layout {
            layout.apply(&ui, id);
        }
        events::watch(&ui, id, info.userData);
        DRAWN.with(|d| d.borrow_mut().insert(id.raw(), (owner, props)));
        if let Some(parent) = parent {
            nodes::place(&ui, parent, id, None);
        }
        kinds::made("mimiCreateDrawn", "drawn", &ui, id, MIMI_NODE_KIND_DRAWN);
        *out = id.into();
        Ok(())
    })
}

/// Sends a drawn widget's event to the app.
fn report(id: u64, event: &DrawnEvent) {
    let node = NodeId::from_raw(id);
    match event {
        DrawnEvent::Pointer(pointer) => events::emit(&MimiEventDataDrawnPointer {
            r#type: MIMI_TYPE_EVENT_DATA_DRAWN_POINTER,
            next: std::ptr::null(),
            node: node.into(),
            nodeUserData: user_data(node),
            kind: match pointer.kind {
                PointerKind::Down => MIMI_POINTER_KIND_DOWN,
                PointerKind::Up => MIMI_POINTER_KIND_UP,
            },
            position: MimiOffset2Df { x: pointer.position.x, y: pointer.position.y },
        }),
        DrawnEvent::Action(action) => {
            let (action, value) = match action {
                A11yAction::Activate => (MIMI_DRAWN_ACTION_ACTIVATE, None),
                A11yAction::Increment => (MIMI_DRAWN_ACTION_INCREMENT, None),
                A11yAction::Decrement => (MIMI_DRAWN_ACTION_DECREMENT, None),
                A11yAction::SetValue(value) => (MIMI_DRAWN_ACTION_SET_VALUE, Some(c_string(value))),
                _ => return,
            };
            events::emit(&MimiEventDataDrawnAction {
                r#type: MIMI_TYPE_EVENT_DATA_DRAWN_ACTION,
                next: std::ptr::null(),
                node: node.into(),
                nodeUserData: user_data(node),
                action,
                value: value.as_ref().map_or(std::ptr::null(), |v| v.as_ptr()),
            })
        }
    }
}

/// The props of a drawn widget made through the API.
fn props_of(node: MimiNode) -> Result<Signal<DrawnProps>> {
    crate::node(node)?;
    DRAWN
        .with(|d| d.borrow().get(&node.0).map(|(_, props)| *props))
        .ok_or_else(|| Error::of("node", "kind", format!("node {} isn't a drawn widget", node.0)))
}

/// Changes a drawn widget's natural size, as its content changed.
///
/// @errors node
#[unsafe(no_mangle)]
pub extern "C" fn mimiSetDrawnSize(node: MimiNode, size: MimiExtent2Df) -> MimiResult {
    api("mimiSetDrawnSize", &[("node", node.0)], || {
        kinds::node("mimiSetDrawnSize", "node", node)?;
        let size = size_of(size, "size")?;
        props_of(node)?.update(|p| p.size = size);
        Ok(())
    })
}

/// Has a drawn widget drawn again, as what it shows changed: its
/// `pfnDraw` is called before the next frame.
///
/// @errors node
#[unsafe(no_mangle)]
pub extern "C" fn mimiRedraw(node: MimiNode) -> MimiResult {
    api("mimiRedraw", &[("node", node.0)], || {
        kinds::node("mimiRedraw", "node", node)?;
        props_of(node)?.update(|p| p.generation += 1);
        Ok(())
    })
}

/// Runs `f` on the canvas `canvas` names, while its draw callback runs.
fn with_canvas(canvas: MimiCanvas, f: impl FnOnce(&mut Canvas) -> Result<()>) -> Result<()> {
    let ptr = CANVASES.with(|c| c.borrow().iter().rev().find(|(id, _)| *id == canvas.0).map(|(_, p)| *p));
    let ptr = ptr.ok_or_else(|| {
        Error::new(
            MIMI_ERROR_HANDLE_INVALID,
            "canvas",
            format!("canvas {} isn't one being drawn on: a canvas lasts as long as its draw callback", canvas.0),
        )
    })?;
    f(unsafe { &mut *ptr })
}

/// Fills `shape`, or strokes it `strokeWidth` wide.
fn paint(canvas: &mut Canvas, shape: Shape, color: MimiColor, stroke_width: f32) -> Result<()> {
    let color = props::color(color, "color")?;
    finite("strokeWidth", &[f64::from(stroke_width)])?;
    if stroke_width > 0.0 {
        canvas.stroke(shape, color, stroke_width);
    } else if stroke_width == 0.0 {
        canvas.fill(shape, color);
    } else {
        return Err(Error::of("strokeWidth", "range", format!("strokeWidth is {stroke_width}: 0 (fill) or more")));
    }
    Ok(())
}

fn rect_of(rect: *const MimiRect2Df, what: &str) -> Result<Rect> {
    let r = unsafe { rect.as_ref() }.ok_or_else(|| Error::of(what, "null", format!("{what} is NULL")))?;
    let values = [r.offset.x, r.offset.y, r.extent.width, r.extent.height].map(f64::from);
    finite(what, &values)?;
    Ok(Rect::new(r.offset.x, r.offset.y, r.extent.width, r.extent.height))
}

/// Draws a rectangle, its corners rounded `cornerRadius`: filled in
/// `color`, or with `strokeWidth` above 0, its outline that wide.
///
/// # Safety
/// `rect` points to a rectangle.
///
/// @errors VALIDATION_FAILURE HANDLE_INVALID RUNTIME_FAILURE
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiCanvasDrawRect(
    canvas: MimiCanvas,
    rect: *const MimiRect2Df,
    cornerRadius: f32,
    color: MimiColor,
    strokeWidth: f32,
) -> MimiResult {
    api("mimiCanvasDrawRect", &[("canvas", canvas.0)], || {
        with_canvas(canvas, |c| {
            let rect = rect_of(rect, "rect")?;
            finite("cornerRadius", &[f64::from(cornerRadius)])?;
            let shape = if cornerRadius > 0.0 { Shape::RoundedRect(rect, cornerRadius) } else { Shape::Rect(rect) };
            paint(c, shape, color, strokeWidth)
        })
    })
}

/// Draws the ellipse inside `rect`, filled or its outline, as
/// `mimiCanvasDrawRect` does.
///
/// # Safety
/// `rect` points to a rectangle.
///
/// @errors VALIDATION_FAILURE HANDLE_INVALID RUNTIME_FAILURE
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiCanvasDrawEllipse(
    canvas: MimiCanvas,
    rect: *const MimiRect2Df,
    color: MimiColor,
    strokeWidth: f32,
) -> MimiResult {
    api("mimiCanvasDrawEllipse", &[("canvas", canvas.0)], || {
        with_canvas(canvas, |c| paint(c, Shape::Ellipse(rect_of(rect, "rect")?), color, strokeWidth))
    })
}

/// Draws a path of lines and curves, filled or its outline, as
/// `mimiCanvasDrawRect` does. It starts with `MIMI_PATH_VERB_MOVE_TO`.
///
/// # Safety
/// `elements` points to `elementCount` elements.
///
/// @errors VALIDATION_FAILURE HANDLE_INVALID RUNTIME_FAILURE
/// @param elements len=elementCount
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiCanvasDrawPath(
    canvas: MimiCanvas,
    elementCount: u32,
    elements: *const MimiPathElement,
    color: MimiColor,
    strokeWidth: f32,
) -> MimiResult {
    api("mimiCanvasDrawPath", &[("canvas", canvas.0)], || {
        with_canvas(canvas, |c| {
            let elements = unsafe { array(elements, elementCount, "elements")? };
            if elements.first().is_some_and(|e| e.verb != MIMI_PATH_VERB_MOVE_TO) || elements.is_empty() {
                return Err(Error::of("elements", "start", "a path starts with MIMI_PATH_VERB_MOVE_TO"));
            }
            let mut path = Path::new();
            for (i, e) in elements.iter().enumerate() {
                let p = |n: usize| -> Result<Point> {
                    let at = e.points[n];
                    // Named only when it fails: a path may have many points.
                    if !(at.x.is_finite() && at.y.is_finite()) {
                        finite(&format!("elements[{i}].points"), &[f64::from(at.x), f64::from(at.y)])?;
                    }
                    Ok(Point::new(at.x, at.y))
                };
                path = match e.verb {
                    MIMI_PATH_VERB_MOVE_TO => {
                        let at = p(0)?;
                        path.move_to(at.x, at.y)
                    }
                    MIMI_PATH_VERB_LINE_TO => {
                        let at = p(0)?;
                        path.line_to(at.x, at.y)
                    }
                    MIMI_PATH_VERB_CUBIC_TO => path.curve_to(p(0)?, p(1)?, p(2)?),
                    MIMI_PATH_VERB_CLOSE => path.close(),
                    other => {
                        return Err(Error::of(
                            "elements.verb",
                            "enum",
                            format!("elements[{i}].verb is {other}, which isn't a MimiPathVerb"),
                        ));
                    }
                };
            }
            paint(c, Shape::Path(path), color, strokeWidth)
        })
    })
}
