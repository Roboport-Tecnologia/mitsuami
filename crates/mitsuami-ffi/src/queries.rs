//! Focus, the Tab order, scrolling, and what shows.

use mitsuami::core::UiCore;
use mitsuami::core::{Point, WidgetKind};

use super::*;

/// Distances in from each side of a box, in points, by where text starts
/// and ends.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MimiInsets {
    pub top: f32,
    pub end: f32,
    pub bottom: f32,
    pub start: f32,
}

/// Gives a control keyboard focus, as a click or Tab would: a form's field
/// left empty, say. Done at the end of the turn.
///
/// @errors node
#[unsafe(no_mangle)]
pub extern "C" fn mimiFocusNode(node: MimiNode) -> MimiResult {
    api("mimiFocusNode", &[("node", node.0)], || {
        kinds::node("mimiFocusNode", "node", node)?;
        let (ui, id) = crate::node(node)?;
        ui.focus(id);
        Ok(())
    })
}

/// The control with keyboard focus in a window, or `MIMI_NULL_HANDLE`.
///
/// # Safety
/// `focused` is valid for a write.
///
/// @errors node
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetFocusedNode(window: MimiNode, focused: *mut MimiNode) -> MimiResult {
    api("mimiGetFocusedNode", &[("window", window.0)], || {
        kinds::node("mimiGetFocusedNode", "window", window)?;
        let out = unsafe { out_ref(focused, "focused")? };
        let (ui, id) = windows::window(window, "window")?;
        *out = ui.focused(id).map_or(MimiNode::NULL, MimiNode::from);
        Ok(())
    })
}

/// What the platform sizes and shows things by now, as the Rust API's
/// widgets read it: for what the app draws or lays out itself to match
/// (a drawn widget as tall as a line of body text). Font sizes are in
/// points, the scale in pixels to a point. The app sets `type`; what's
/// chained on `next` is filled in too, as metrics come.
///
/// @returnedonly
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MimiPlatformMetrics {
    pub r#type: MimiStructureType,
    pub next: *mut c_void,
    pub scaleFactor: f32,
    /// Each text style's font size: `MIMI_TEXT_STYLE_BODY`'s, and so on.
    pub bodySize: f32,
    pub largeTitleSize: f32,
    pub titleSize: f32,
    pub headlineSize: f32,
    pub calloutSize: f32,
    pub captionSize: f32,
    pub monospaceSize: f32,
    /// The user's settings: dark mode, more contrast, less motion.
    pub darkMode: MimiBool32,
    pub highContrast: MimiBool32,
    pub reducedMotion: MimiBool32,
    /// The spacing scale, in points: what `MIMI_LENGTH_UNIT_SPACING`'s
    /// `MIMI_SPACING_XS` to `MIMI_SPACING_XL`, and `MIMI_SPACING_INDENT`,
    /// are on this platform.
    pub spacingXs: f32,
    pub spacingSm: f32,
    pub spacingMd: f32,
    pub spacingLg: f32,
    pub spacingXl: f32,
    pub spacingIndent: f32,
    /// Where a tab view, a group without a title, one with a title and a
    /// text area put their content, from their edges, in points; `start`
    /// is the left.
    pub tabInsets: MimiInsets,
    pub groupInsets: MimiInsets,
    pub titledGroupInsets: MimiInsets,
    pub textAreaInsets: MimiInsets,
    /// A split's divider's thickness, in points.
    pub splitDivider: f32,
}

/// The platform's metrics now, as the instance's widgets read them.
///
/// # Safety
/// `metrics` is valid for a write.
///
/// @errors HANDLE_INVALID WRONG_THREAD CALL_ORDER_INVALID RUNTIME_FAILURE
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetPlatformMetrics(
    instance: MimiInstance,
    metrics: *mut MimiPlatformMetrics,
) -> MimiResult {
    api("mimiGetPlatformMetrics", &[("instance", instance.0)], || {
        let out = unsafe { out_ref(metrics, "metrics")? };
        if out.r#type != MIMI_TYPE_PLATFORM_METRICS {
            return Err(Error::of(
                "metrics",
                "type",
                format!("metrics.type is {}, not MIMI_TYPE_PLATFORM_METRICS", out.r#type),
            ));
        }
        let m = nodes::instance_ui(instance)?.metrics();
        let f = &m.font_sizes;
        *out = MimiPlatformMetrics {
            r#type: out.r#type,
            next: out.next,
            scaleFactor: m.scale_factor,
            bodySize: f.body,
            largeTitleSize: f.large_title,
            titleSize: f.title,
            headlineSize: f.headline,
            calloutSize: f.callout,
            captionSize: f.caption,
            monospaceSize: f.monospace,
            darkMode: events::flag(m.dark_mode),
            highContrast: events::flag(m.high_contrast),
            reducedMotion: events::flag(m.reduced_motion),
            spacingXs: m.spacing.xs,
            spacingSm: m.spacing.sm,
            spacingMd: m.spacing.md,
            spacingLg: m.spacing.lg,
            spacingXl: m.spacing.xl,
            spacingIndent: m.spacing.indent,
            tabInsets: insets_of(m.tab_insets),
            groupInsets: insets_of(m.group_insets),
            titledGroupInsets: insets_of(m.titled_group_insets),
            textAreaInsets: insets_of(m.text_area_insets),
            splitDivider: m.split_divider,
        };
        Ok(())
    })
}

/// Insets as the API has them: `start` is the left, as the platform's
/// are physical.
fn insets_of(i: mitsuami::core::Insets) -> MimiInsets {
    MimiInsets { top: i.top, end: i.right, bottom: i.bottom, start: i.left }
}

/// How many graphemes (characters as people see them, what
/// `mimiSelectText` counts) the first `byteCount` bytes of `text` hold:
/// with the bytes up to a place in the text, its place in graphemes,
/// which C can't count alone (a flag, an emoji of several, an accent
/// combined). The bytes are UTF-8, and end between characters.
///
/// # Safety
/// `text` holds `byteCount` bytes; `count` is valid for a write.
///
/// @errors VALIDATION_FAILURE RUNTIME_FAILURE
/// @param text len=byteCount
/// @thread any
/// @global
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiCountGraphemes(text: *const c_char, byteCount: u32, count: *mut u32) -> MimiResult {
    api("mimiCountGraphemes", &[], || {
        let out = unsafe { out_ref(count, "count")? };
        let bytes = unsafe { array(text.cast::<u8>(), byteCount, "text")? };
        let text = std::str::from_utf8(bytes)
            .map_err(|_| Error::of("text", "utf8", "text isn't UTF-8, or byteCount ends inside a character"))?;
        *out = u32::try_from(mitsuami::core::graphemes::count(text)).unwrap_or(u32::MAX);
        Ok(())
    })
}

/// Focuses a text field or text area and selects its text from `start` to
/// `end`, counted in characters as people see them (grapheme clusters);
/// past its end is cut to it, so `UINT32_MAX` selects to the end. Other
/// controls are only focused. What's typed then replaces the selection.
/// Done at the end of the turn, so a field just made takes it once it
/// shows.
///
/// @errors node
#[unsafe(no_mangle)]
pub extern "C" fn mimiSelectText(node: MimiNode, start: u32, end: u32) -> MimiResult {
    api("mimiSelectText", &[("node", node.0)], || {
        kinds::node("mimiSelectText", "node", node)?;
        let (ui, id) = crate::node(node)?;
        if start > end {
            return Err(Error::of("start", "past-end", format!("start {start} is past end {end}")));
        }
        ui.select_text(id, start as usize..end as usize);
        Ok(())
    })
}

/// Moves a control ahead in the Tab order: controls with a tab index come
/// first, lowest first, then the rest in tree order. -1 takes it out again.
///
/// @errors node
#[unsafe(no_mangle)]
pub extern "C" fn mimiSetTabIndex(node: MimiNode, tabIndex: i32) -> MimiResult {
    api("mimiSetTabIndex", &[("node", node.0)], || {
        kinds::node("mimiSetTabIndex", "node", node)?;
        let (ui, id) = crate::node(node)?;
        let index = match tabIndex {
            -1 => None,
            i if i >= 0 => Some(i as u32),
            other => return Err(Error::of("tabIndex", "range", format!("tabIndex is {other}: 0 or more, or -1"))),
        };
        ui.set_tab_index(id, index);
        Ok(())
    })
}

/// Scrolls every scroll view, list and table around the node just enough
/// to show it.
///
/// @errors node
#[unsafe(no_mangle)]
pub extern "C" fn mimiScrollIntoView(node: MimiNode) -> MimiResult {
    api("mimiScrollIntoView", &[("node", node.0)], || {
        kinds::node("mimiScrollIntoView", "node", node)?;
        let (ui, id) = crate::node(node)?;
        ui.scroll_into_view(id);
        Ok(())
    })
}

/// Scrolls a scroll view to this offset of its content, in points, clamped
/// to its content as laid out: past the end is the end.
///
/// @errors node
#[unsafe(no_mangle)]
pub extern "C" fn mimiScrollTo(scrollView: MimiNode, offset: MimiOffset2Df) -> MimiResult {
    api("mimiScrollTo", &[("scrollView", scrollView.0)], || {
        kinds::node("mimiScrollTo", "scrollView", scrollView)?;
        let (ui, id) = crate::node(scrollView)?;
        finite("offset", &[offset.x as f64, offset.y as f64])?;
        if ui.kind(id) != Some(WidgetKind::ScrollView) {
            return Err(Error::of("node", "kind", format!("node {} isn't a scroll view", id.raw())));
        }
        ui.scroll_to(id, Point::new(offset.x, offset.y));
        Ok(())
    })
}

/// A scroll view's, list's or table's scroll offset, in points.
///
/// # Safety
/// `offset` is valid for a write.
///
/// @gets mimiScrollTo
/// @errors node
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetScrollOffset(node: MimiNode, offset: *mut MimiOffset2Df) -> MimiResult {
    api("mimiGetScrollOffset", &[("node", node.0)], || {
        kinds::node("mimiGetScrollOffset", "node", node)?;
        let out = unsafe { out_ref(offset, "offset")? };
        let (ui, id) = crate::node(node)?;
        let at = ui.core().scroll_offset(id).ok_or_else(|| {
            Error::of("node", "kind", format!("node {} isn't a scroll view, list or table", id.raw()))
        })?;
        *out = MimiOffset2Df { x: at.x, y: at.y };
        Ok(())
    })
}

/// The part of a node that shows, in its window's coordinates: its frame
/// clipped by every scroll view around it and by the window. An empty
/// rectangle if none of it shows, as on a tab view's page not chosen.
///
/// # Safety
/// `rect` is valid for a write.
///
/// @errors node
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetVisibleRect(node: MimiNode, rect: *mut MimiRect2Df) -> MimiResult {
    api("mimiGetVisibleRect", &[("node", node.0)], || {
        kinds::node("mimiGetVisibleRect", "node", node)?;
        let out = unsafe { out_ref(rect, "rect")? };
        let (ui, id) = crate::node(node)?;
        *out = ui.visible_rect(id).map(MimiRect2Df::from).unwrap_or_default();
        Ok(())
    })
}

/// Where a text area's first line starts on this platform, in points from
/// its edges: what a hint laid over it lines up with, where the platform's
/// text area shows no placeholder.
///
/// # Safety
/// `insets` is valid for a write.
///
/// @errors node
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetTextAreaInsets(instance: MimiInstance, insets: *mut MimiInsets) -> MimiResult {
    api("mimiGetTextAreaInsets", &[("instance", instance.0)], || {
        let out = unsafe { out_ref(insets, "insets")? };
        let ui = nodes::instance_ui(instance)?;
        let i = ui.metrics().text_area_insets;
        *out = MimiInsets { top: i.top, end: i.right, bottom: i.bottom, start: i.left };
        Ok(())
    })
}
