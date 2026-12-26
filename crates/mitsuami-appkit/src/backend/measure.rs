//! Measuring widgets: their natural sizes, as AppKit gives them.

use mitsuami_core::backend::{AvailableSpace, MeasureRequest};
use mitsuami_core::{NodeId, Orientation, Size};
use objc2::AnyThread;
use objc2_app_kit::{NSAttributedStringNSStringDrawing, NSCell, NSTextField, NSView};
use objc2_foundation::{NSAttributedString, NSPoint, NSRect, NSSize, NSString};

use super::group::group_natural_size;
use super::images::FILE_ICON_SIZE;
use super::{State, Widget};

pub(super) fn measure(state: &State, id: NodeId, request: MeasureRequest) -> Size {
    let Some(node) = state.nodes.get(&id) else { return Size::ZERO };
    let natural = match &node.widget {
        // Measured as layout places it, by its alignment rect: the cell's
        // size has the 2pt a side a label insets its text, which are
        // outside that rect. With them, each label was 4pt wider than its
        // text and drew it 2pt left of its place.
        Widget::Label(label) => {
            let Some(cell) = label.cell() else { return Size::ZERO };
            let insets = label.alignmentRectInsets();
            let (across, down) = (insets.left + insets.right, insets.top + insets.bottom);
            let width = request.known_width.map(|w| f64::from(w) + across).or(match request.available_width {
                AvailableSpace::Definite(w) => Some(w as f64 + across),
                AvailableSpace::MinContent => Some(min_content_width(label, &cell)),
                AvailableSpace::MaxContent => None,
            });
            let bounds = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(width.unwrap_or(1.0e7), 1.0e7));
            let size = cell.cellSizeForBounds(bounds);
            ceil_size(NSSize::new((size.width - across).max(0.0), (size.height - down).max(0.0)))
        }
        Widget::Field(field) => {
            let intrinsic = field.intrinsicContentSize();
            Size::new(
                if intrinsic.width > 0.0 { intrinsic.width.ceil() as f32 } else { 200.0 },
                intrinsic.height.ceil() as f32,
            )
        }
        // A borderless button's intrinsic size leaves out part of its
        // image (a trash symbol measured 15 × 9); it's at least that big.
        Widget::Button(v) => {
            let size = ceil_size(v.intrinsicContentSize());
            match v.image() {
                Some(image) if !v.isBordered() => {
                    let image = ceil_size(image.size());
                    Size::new(size.width.max(image.width), size.height.max(image.height))
                }
                _ => size,
            }
        }
        Widget::Checkbox(v) => ceil_size(v.intrinsicContentSize()),
        Widget::RadioGroup(group) => ceil_size(group.stack.fittingSize()),
        Widget::Switch(v) => ceil_size(v.intrinsicContentSize()),
        // AppKit sizes pop-up buttons for their widest item.
        Widget::Select(v) => ceil_size(v.intrinsicContentSize()),
        Widget::MenuButton { popup, .. } => ceil_size(popup.intrinsicContentSize()),
        Widget::SplitButton(button) => ceil_size(button.control.intrinsicContentSize()),
        // No natural width: they're as wide as the layout makes them.
        Widget::Slider { slider, .. } => intrinsic(slider),
        Widget::NumberInput(n) => n.natural_size(),
        Widget::ColorWell(v) => ceil_size(v.intrinsicContentSize()),
        Widget::TextArea(area) => area.natural_size(state.mtm),
        // The image's size in points; nothing shown, none.
        Widget::Image(view) | Widget::Icon(view) => view.image().map_or(Size::ZERO, |image| ceil_size(image.size())),
        // A square, whatever the file.
        Widget::FileIcon(_) => {
            let side = node.icon_size.unwrap_or(FILE_ICON_SIZE);
            Size::new(side, side)
        }
        Widget::Progress(p) => intrinsic(p),
        Widget::Spinner { indicator, .. } => intrinsic(indicator),
        // As thick as AppKit makes it (a 1-point line); the layout
        // gives its length.
        Widget::Separator(line) => {
            let size = intrinsic(line);
            match node.orientation.unwrap_or_default() {
                Orientation::Horizontal => Size::new(0.0, size.height.max(1.0)),
                Orientation::Vertical => Size::new(size.width.max(1.0), 0.0),
            }
        }
        // As large as the layout makes it.
        Widget::GpuSurface(_) => Size::ZERO,
        Widget::Custom { view, render, props } => {
            render.measure(view, props.props(), &request).unwrap_or_else(|| intrinsic(view))
        }
        Widget::Native { view, measure, .. } => match measure {
            Some(measure) => measure(view, &request),
            None => intrinsic(view),
        },
        Widget::Tabs(tabs) => {
            tabs.natural_size(state.tab_insets.get().unwrap_or_else(|| crate::tabs::insets(state.mtm)))
        }
        Widget::DocumentTabs(tabs) => tabs.natural_size(),
        // Its title and border, empty.
        Widget::Group { frame, .. } => group_natural_size(&state.group_probes, frame.card()),
        // As high as its rows; the width is its style's.
        Widget::List(list) => Size::new(0.0, list.natural_height()),
        // Measured by the core, or never (the sidebar is the window's).
        Widget::Drawn { .. }
        | Widget::SplitView(_)
        | Widget::Window { .. }
        | Widget::Host(_)
        | Widget::Popover(_)
        | Widget::Scroll(_)
        | Widget::Sidebar(_) => Size::ZERO,
    };
    // A toolbar's control is as big as its toolbar makes it: its glass
    // capsule on macOS 26, larger than a button asks for. A field keeps
    // its width.
    if let Some(item) = state.toolbar_item_of(id)
        && let Some(Widget::Window { window, toolbar: Some(toolbar), .. }) =
            state.nodes[&item].parent.and_then(|w| state.nodes.get(&w)).map(|w| &w.widget)
        && toolbar.adopted(item)
    {
        window.layoutIfNeeded();
        if let Some(size) = toolbar.adopted_size(item) {
            let width = if toolbar.sizes_width(item) { size.width as f32 } else { natural.width };
            return Size::new(request.known_width.unwrap_or(width), size.height as f32);
        }
    }
    // A button in a row shown as one control is as wide as it asks, and
    // as tall as the toolbar makes the control.
    if let Some(item) = state.nodes[&id].parent.and_then(|row| state.toolbar_item_of(row))
        && let Some(Widget::Window { window, toolbar: Some(toolbar), .. }) =
            state.nodes[&item].parent.and_then(|w| state.nodes.get(&w)).map(|w| &w.widget)
        && toolbar.is_group(item)
    {
        window.layoutIfNeeded();
        if let Some(size) = toolbar.adopted_size(item) {
            return Size::new(request.known_width.unwrap_or(natural.width), size.height as f32);
        }
    }
    Size::new(request.known_width.unwrap_or(natural.width), request.known_height.unwrap_or(natural.height))
}

/// How narrow text can be: a line the cell cuts off, its ellipsis; text
/// that wraps, its longest word, as GTK's and Qt's labels measure. AppKit
/// has no such measure, and wraps a word wider than the cell by letters.
fn min_content_width(label: &NSTextField, cell: &NSCell) -> f64 {
    let text = label.attributedStringValue();
    let one_line = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(1.0e7, 1.0e7));
    // The cell's own insets, around the text.
    let padding = (cell.cellSizeForBounds(one_line).width - text.size().width).max(0.0);
    if text.length() == 0 {
        return padding.ceil();
    }
    let attributes = unsafe { text.attributesAtIndex_effectiveRange(0, std::ptr::null_mut()) };
    let piece = |part: &str| unsafe {
        NSAttributedString::initWithString_attributes(
            NSAttributedString::alloc(),
            &NSString::from_str(part),
            Some(&attributes),
        )
        .size()
        .width
    };
    let widest = if label.maximumNumberOfLines() == 1 {
        piece("…")
    } else {
        text.string().to_string().split_whitespace().map(piece).fold(0.0, f64::max)
    };
    (widest + padding).ceil()
}

fn ceil_size(size: NSSize) -> Size {
    Size::new(size.width.ceil() as f32, size.height.ceil() as f32)
}

/// `intrinsicContentSize`, with "no intrinsic size" (-1) as zero.
fn intrinsic(view: &NSView) -> Size {
    let size = view.intrinsicContentSize();
    ceil_size(NSSize::new(size.width.max(0.0), size.height.max(0.0)))
}
