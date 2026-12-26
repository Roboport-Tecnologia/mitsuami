//! Groups: a card under its heading, as macOS's own settings show them, and
//! where it puts the group's children.
//!
//! The look is SwiftUI's grouped form, which System Settings is made of.
//! AppKit has no control for it: its group box, as Interface Builder makes
//! one, is the older look, with a small title and 5 points of margin. The
//! card is an `NSBox` of the custom type, which draws its fill but no
//! title, so the heading is a label of ours.

use std::cell::RefCell;
use std::collections::HashMap;

use mitsuami_core::{Size, TextStyle};
use objc2::rc::Retained;
use objc2::runtime::NSObjectProtocol;
use objc2::{ClassType, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAccessibility, NSBox, NSBoxType, NSColor, NSLineBreakMode, NSTextField, NSTitlePosition,
    NSUserInterfaceLayoutDirection, NSView,
};
use objc2_foundation::{NSPoint, NSRect, NSSize};

use super::fonts::font;
use super::ns;

/// A SwiftUI grouped form's, measured on macOS 26: the card's corners, its
/// content's margins, and between the heading and the card. The heading
/// starts where the content does.
const CORNER_RADIUS: f64 = 12.0;
const MARGIN: f64 = 10.0;
const HEADING_GAP: f64 = 10.0;

pub(super) struct GroupIvars {
    card: Retained<NSBox>,
    heading: Retained<NSTextField>,
}

define_class!(
    /// The heading and card behind a group's children, the group's size.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = GroupIvars]
    pub(super) struct GroupFrame;

    unsafe impl NSObjectProtocol for GroupFrame {}

    impl GroupFrame {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(setFrameSize:))]
        fn set_frame_size(&self, size: NSSize) {
            let _: () = unsafe { msg_send![super(self), setFrameSize: size] };
            self.place();
        }
    }
);

impl GroupFrame {
    pub(super) fn new(mtm: MainThreadMarker) -> Retained<GroupFrame> {
        let heading = NSTextField::labelWithString(&ns(""), mtm);
        heading.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
        // The group is named by it: the heading isn't read again.
        heading.setAccessibilityElement(false);
        heading.setHidden(true);
        let card = group_box(mtm, NSSize::new(0.0, 0.0));
        let this = GroupFrame::alloc(mtm).set_ivars(GroupIvars { card, heading });
        let this: Retained<GroupFrame> = unsafe { msg_send![super(this), init] };
        this.addSubview(&this.ivars().card);
        this.addSubview(&this.ivars().heading);
        this
    }

    /// The box, which tweaks get.
    pub(super) fn card(&self) -> &NSBox {
        &self.ivars().card
    }

    pub(super) fn set_title(&self, title: &str) {
        set_group_title(self.card(), title);
        self.sync();
    }

    /// The heading as shown: none if a tweak hid it.
    pub(super) fn title(&self) -> String {
        let card = self.card();
        if titled(card) { card.title().to_string() } else { String::new() }
    }

    pub(super) fn set_direction(&self, direction: NSUserInterfaceLayoutDirection) {
        self.setUserInterfaceLayoutDirection(direction);
        self.ivars().heading.setUserInterfaceLayoutDirection(direction);
        self.ivars().heading.setAlignment(super::field_alignment(direction));
        // A box that draws its title lays it out again only when the box
        // is: a title set just before kept the old side.
        self.card().setUserInterfaceLayoutDirection(direction);
        self.card().setNeedsLayout(true);
    }

    /// Shows the heading as the box is set up: its title, font and title
    /// position, which a tweak may have changed.
    pub(super) fn sync(&self) {
        let GroupIvars { card, heading } = self.ivars();
        heading.setStringValue(&card.title());
        heading.setFont(Some(&card.titleFont()));
        heading.setHidden(!headed(card));
        self.place();
    }

    fn place(&self) {
        let GroupIvars { card, heading } = self.ivars();
        let size = self.frame().size;
        if !headed(card) {
            card.setFrame(NSRect::new(NSPoint::new(0.0, 0.0), size));
            return;
        }
        let line = heading.intrinsicContentSize().height.ceil();
        let room = line + HEADING_GAP;
        let height = (size.height - room).max(0.0);
        let below = at_bottom(card);
        // The label's text is inset in it, by its alignment insets.
        let x = card.contentViewMargins().width;
        let text = NSRect::new(
            NSPoint::new(x, if below { height + HEADING_GAP } else { 0.0 }),
            NSSize::new((size.width - 2.0 * x).max(0.0), line),
        );
        heading.setFrame(heading.frameForAlignmentRect(text));
        card.setFrame(NSRect::new(NSPoint::new(0.0, if below { 0.0 } else { room }), NSSize::new(size.width, height)));
    }
}

/// The card: a rounded fill with no border.
fn group_box(mtm: MainThreadMarker, size: NSSize) -> Retained<NSBox> {
    // Made at its size: a box made empty and grown keeps its content
    // view's first frame.
    let card = NSBox::initWithFrame(NSBox::alloc(mtm), NSRect::new(NSPoint::new(0.0, 0.0), size));
    card.setBoxType(NSBoxType::Custom);
    card.setBorderWidth(0.0);
    card.setCornerRadius(CORNER_RADIUS);
    card.setFillColor(&card_fill());
    card.setContentViewMargins(NSSize::new(MARGIN, MARGIN));
    card.setTitleFont(&font(TextStyle::Headline));
    card.setTitlePosition(NSTitlePosition::NoTitle);
    card
}

/// The system's fill for large shapes, new in macOS 14.
fn card_fill() -> Retained<NSColor> {
    if NSColor::class().metaclass().responds_to(sel!(quaternarySystemFillColor)) {
        NSColor::quaternarySystemFillColor()
    } else {
        NSColor::quaternaryLabelColor()
    }
}

fn set_group_title(card: &NSBox, title: &str) {
    card.setTitle(&ns(title));
    card.setTitlePosition(if title.is_empty() { NSTitlePosition::NoTitle } else { NSTitlePosition::AtTop });
    // One that draws its title (another box type, from a tweak) does it with
    // a label that keeps its size until the box is laid out again: a longer
    // title was cut at the first one's width.
    card.setNeedsLayout(true);
    card.layoutSubtreeIfNeeded();
}

fn titled(card: &NSBox) -> bool {
    card.titlePosition() != NSTitlePosition::NoTitle && !card.title().is_empty()
}

/// Whether the heading is ours to show: a box of another type, from a
/// tweak, draws its own title.
fn headed(card: &NSBox) -> bool {
    card.boxType() == NSBoxType::Custom && titled(card)
}

/// Where a tweak may have moved it.
fn at_bottom(card: &NSBox) -> bool {
    let position = card.titlePosition();
    [NSTitlePosition::AboveBottom, NSTitlePosition::AtBottom, NSTitlePosition::BelowBottom].contains(&position)
}

/// Where a group puts its content: its box's content view's place, and the
/// heading's room. A box isn't flipped: y grows up.
pub(super) fn group_insets(mtm: MainThreadMarker, title: &str) -> mitsuami_core::Insets {
    group_probe(mtm, title).0
}

/// A box with this title, big enough for it: where it puts its content,
/// and how wide its title needs it to be (the title inset from both
/// edges as from the leading one).
fn group_probe(mtm: MainThreadMarker, title: &str) -> (mitsuami_core::Insets, f32) {
    let frame = group_box(mtm, NSSize::new(10000.0, 300.0));
    set_group_title(&frame, title);
    probe_insets(&frame)
}

/// What a group's probe is made of: its box type, title, title font
/// (name and size), title position, border width and content margins.
#[derive(PartialEq, Eq, Hash)]
pub(super) struct ProbeKey(usize, String, String, u64, usize, u64, u64, u64);

/// Probes kept at most, so titles that keep changing (a count) don't pile
/// up between metrics changes.
const PROBES_KEPT: usize = 256;

/// A group's own box, as its tweaks left it: a probe set up as it is
/// (where the title goes, its font, the border and margins), since the box
/// itself may be too small to say. Boxes set up alike share a probe until
/// the metrics change.
pub(super) fn group_probe_like(
    probes: &RefCell<HashMap<ProbeKey, (mitsuami_core::Insets, f32)>>,
    shown: &NSBox,
) -> (mitsuami_core::Insets, f32) {
    let font = shown.titleFont();
    let margins = shown.contentViewMargins();
    let key = ProbeKey(
        shown.boxType().0,
        shown.title().to_string(),
        font.fontName().to_string(),
        font.pointSize().to_bits(),
        shown.titlePosition().0,
        shown.borderWidth().to_bits(),
        margins.width.to_bits(),
        margins.height.to_bits(),
    );
    if let Some(probe) = probes.borrow().get(&key) {
        return *probe;
    }
    let probe = probe_like(shown);
    let mut probes = probes.borrow_mut();
    if probes.len() >= PROBES_KEPT {
        probes.clear();
    }
    probes.insert(key, probe);
    probe
}

fn probe_like(shown: &NSBox) -> (mitsuami_core::Insets, f32) {
    let frame = group_box(MainThreadMarker::from(shown), NSSize::new(10000.0, 300.0));
    frame.setBoxType(shown.boxType());
    frame.setTitle(&shown.title());
    frame.setTitleFont(&shown.titleFont());
    frame.setTitlePosition(shown.titlePosition());
    frame.setBorderWidth(shown.borderWidth());
    frame.setContentViewMargins(shown.contentViewMargins());
    probe_insets(&frame)
}

fn probe_insets(frame: &NSBox) -> (mitsuami_core::Insets, f32) {
    let ours = headed(frame).then(|| {
        let label = NSTextField::labelWithString(&frame.title(), MainThreadMarker::from(frame));
        label.setFont(Some(&frame.titleFont()));
        label.intrinsicContentSize()
    });
    let heading = match ours {
        Some(size) => (size.width.ceil() + 2.0 * frame.contentViewMargins().width) as f32,
        None if titled(frame) => {
            let heading = frame.titleRect();
            (heading.origin.x * 2.0 + heading.size.width) as f32
        }
        None => 0.0,
    };
    let (bounds, content) = (frame.bounds(), frame.contentView().map_or(frame.bounds(), |v| v.frame()));
    let mut insets = mitsuami_core::Insets::new(
        (bounds.size.height - content.origin.y - content.size.height) as f32,
        (bounds.size.width - content.origin.x - content.size.width) as f32,
        content.origin.y as f32,
        content.origin.x as f32,
    );
    if let Some(size) = ours {
        let room = (size.height.ceil() + HEADING_GAP) as f32;
        if at_bottom(frame) { insets.bottom += room } else { insets.top += room }
    }
    (insets, heading)
}

/// A box's size with nothing in it: its border, and as wide as its title
/// needs.
pub(super) fn group_natural_size(
    probes: &RefCell<HashMap<ProbeKey, (mitsuami_core::Insets, f32)>>,
    frame: &NSBox,
) -> Size {
    let (insets, heading) = group_probe_like(probes, frame);
    Size::new(heading.max(insets.left + insets.right).ceil(), insets.top + insets.bottom)
}
