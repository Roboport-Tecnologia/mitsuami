//! Objective-C classes bridging AppKit callbacks into mitsuami events.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;
use std::path::PathBuf;
use std::rc::Rc;

use mitsuami_core::services::{MenuEntry, MenuOnOpen, Shortcut};
use mitsuami_core::{
    DisplayList, EventSink, EventValue, FileDrop, Insets, Key, NodeId, Placement, Point, PointerEvent, PointerKind,
    Size, UiEvent, WidgetKind, WindowFrame,
};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool, NSObject, NSObjectProtocol, ProtocolObject, Sel};
use objc2::{
    AnyThread, ClassType, DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send, sel,
};
use objc2_app_kit::{
    NSButton, NSClickGestureRecognizer, NSColor, NSControl, NSControlStateValueOn, NSControlTextEditingDelegate,
    NSDragOperation, NSDraggingInfo, NSEvent, NSEventModifierFlags, NSEventType, NSGestureRecognizer,
    NSGestureRecognizerDelegate, NSMenu, NSMenuDelegate, NSPasteboardTypeFileURL, NSPopUpButton, NSRectFill,
    NSResponder, NSScreen, NSScrollView, NSSearchFieldDelegate, NSSlider, NSSwitch, NSText, NSTextDelegate,
    NSTextField, NSTextFieldDelegate, NSTextView, NSTextViewDelegate, NSTrackingArea, NSTrackingAreaOptions, NSView,
    NSViewFrameDidChangeNotification, NSWindow, NSWindowDelegate, NSWindowStyleMask,
};
use objc2_foundation::{
    NSArray, NSEdgeInsets, NSKeyValueObservingOptions, NSNotification, NSNotificationCenter,
    NSObjectNSKeyValueObserverRegistration, NSPoint, NSRect, NSSize, NSString, NSURL,
};

use crate::keys::Keys;

pub(crate) fn zero_rect() -> NSRect {
    NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(0.0, 0.0))
}

/// How far a scroll view is scrolled, from where its content starts: a
/// table's clip view is inset below its header, so its bounds start above.
pub(crate) fn scrolled(clip: &objc2_app_kit::NSClipView) -> NSPoint {
    let (origin, insets) = (clip.bounds().origin, clip.contentInsets());
    NSPoint::new(origin.x + insets.left, origin.y + insets.top)
}

/// Where a scroll view's clip view is in it: inside legacy scrollers
/// (overlay ones take no room) and its border.
pub(crate) fn viewport_insets(scroll: &objc2_app_kit::NSScrollView) -> Insets {
    let (outer, clip) = (scroll.bounds(), scroll.contentView().frame());
    let below = (clip.origin.y - outer.origin.y) as f32;
    let above = (outer.size.height - clip.size.height) as f32 - below;
    let (top, bottom) = if scroll.isFlipped() { (below, above) } else { (above, below) };
    let left = (clip.origin.x - outer.origin.x) as f32;
    Insets::new(top, (outer.size.width - clip.size.width) as f32 - left, bottom, left)
}

/// Where a scroll view's clip view would be with every scroller it has
/// shown, as AppKit sizes a scroll view for its content: legacy scrollers
/// take room, overlay ones none. The border's goes on the far edges, which
/// the core counts together.
pub(crate) fn bar_room(scroll: &objc2_app_kit::NSScrollView) -> Insets {
    use objc2::ClassType;
    let mtm = objc2::MainThreadMarker::from(scroll);
    let content = objc2_foundation::NSSize::new(100.0, 100.0);
    let scroller = objc2_app_kit::NSScroller::class();
    let frame = unsafe {
        objc2_app_kit::NSScrollView::frameSizeForContentSize_horizontalScrollerClass_verticalScrollerClass_borderType_controlSize_scrollerStyle(
            content,
            scroll.hasHorizontalScroller().then_some(scroller),
            scroll.hasVerticalScroller().then_some(scroller),
            scroll.borderType(),
            objc2_app_kit::NSControlSize::Regular,
            scroll.scrollerStyle(),
            mtm,
        )
    };
    Insets::new(0.0, (frame.width - content.width) as f32, (frame.height - content.height) as f32, 0.0)
}

/// Where a scroll view's clip view goes for this offset from where its
/// content starts.
pub(crate) fn clip_origin(clip: &objc2_app_kit::NSClipView, offset: NSPoint) -> NSPoint {
    let insets = clip.contentInsets();
    NSPoint::new(offset.x - insets.left, offset.y - insets.top)
}

pub(crate) struct HostIvars {
    /// Paint the window background, while a window's capture draws: an
    /// offscreen capture has no window background behind the host. On
    /// screen the window draws its own, which on macOS 26 isn't this flat
    /// colour, so a host painting it there didn't match the title bar.
    fill: Cell<bool>,
    /// The files it takes when they're dropped on it, if any.
    drop: RefCell<Option<Drop>>,
    /// A table's cell: it keeps its host centred in its height.
    centers: Cell<bool>,
    /// The keys it takes, if the app gave any.
    keys: RefCell<Option<Keys>>,
    /// A split's pane: how far it runs up under its window's bars with
    /// its split (see `SplitView::set_under_bar`).
    under_bar: Cell<f64>,
    /// The pointer passes through it, and what's in it, to what's under it.
    click_through: Cell<bool>,
}

/// A host's file drop: what it takes, where it reports, and whether
/// files it takes are over it.
pub(crate) struct Drop {
    pub(crate) id: NodeId,
    pub(crate) files: FileDrop,
    pub(crate) events: EventSink,
    pub(crate) hover: Cell<bool>,
}

define_class!(
    /// A layout host: a flipped view (origin top-left, like the core) that
    /// never lays out its children itself.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = HostIvars]
    pub(crate) struct HostView;

    impl HostView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(alignmentRectInsets))]
        fn alignment_rect_insets(&self) -> NSEdgeInsets {
            NSEdgeInsets { top: self.ivars().under_bar.get(), left: 0.0, bottom: 0.0, right: 0.0 }
        }

        /// Nothing in it is hit while clicks pass through: AppKit then
        /// looks at the views under it.
        #[unsafe(method(hitTest:))]
        fn hit_test(&self, point: NSPoint) -> *mut NSView {
            if self.ivars().click_through.get() {
                return std::ptr::null_mut();
            }
            unsafe { msg_send![super(self), hitTest: point] }
        }

        #[unsafe(method(resizeSubviewsWithOldSize:))]
        fn resize_subviews(&self, old: NSSize) {
            if self.ivars().centers.get() {
                self.center_subviews();
            } else {
                unsafe { msg_send![super(self), resizeSubviewsWithOldSize: old] }
            }
        }

        /// A key the focused view inside didn't use, passed up the
        /// responder chain: taken if it's one of the host's.
        #[unsafe(method(keyDown:))]
        fn key_down(&self, event: &NSEvent) {
            if !self.ivars().keys.borrow().as_ref().is_some_and(|keys| keys.take(event)) {
                unsafe { msg_send![super(self), keyDown: event] }
            }
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, dirty: NSRect) {
            if self.ivars().fill.get() {
                NSColor::windowBackgroundColor().setFill();
                NSRectFill(dirty);
            }
        }

        // `NSDraggingDestination`: copy the files it takes, refuse others.
        #[unsafe(method(draggingEntered:))]
        fn dragging_entered(&self, info: &ProtocolObject<dyn NSDraggingInfo>) -> NSDragOperation {
            self.drag_files(&dragged_paths(info))
        }

        #[unsafe(method(draggingUpdated:))]
        fn dragging_updated(&self, info: &ProtocolObject<dyn NSDraggingInfo>) -> NSDragOperation {
            self.drag_files(&dragged_paths(info))
        }

        #[unsafe(method(draggingExited:))]
        fn dragging_exited(&self, _info: Option<&ProtocolObject<dyn NSDraggingInfo>>) {
            self.drag_leave();
        }

        #[unsafe(method(performDragOperation:))]
        fn perform_drag_operation(&self, info: &ProtocolObject<dyn NSDraggingInfo>) -> bool {
            self.drop_files(&dragged_paths(info))
        }
    }
);

define_class!(
    /// A scroll view that can run up under its window's title bar and
    /// toolbar, as Finder's does, so what scrolls under them shows through
    /// (macOS 26 blurs it at the bar's edge). The part under the bar is
    /// outside its alignment rect, which is where the core placed it, and
    /// its content starts below the bar (`contentInsets`).
    #[unsafe(super(NSScrollView, NSView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Cell<f64>]
    pub(crate) struct EdgeScrollView;

    impl EdgeScrollView {
        #[unsafe(method(alignmentRectInsets))]
        fn alignment_rect_insets(&self) -> NSEdgeInsets {
            NSEdgeInsets { top: self.ivars().get(), left: 0.0, bottom: 0.0, right: 0.0 }
        }
    }
);

define_class!(
    /// A menu button's pull-down. A borderless one's icon is tinted the
    /// secondary colour, as a borderless button's; pressed, a borderless
    /// button's lights up to the label colour, so the pull-down drops its
    /// tint while its menu is open. `mouseDown:` returns once the menu
    /// closes.
    #[unsafe(super(NSPopUpButton, NSButton, NSControl, NSView))]
    #[thread_kind = MainThreadOnly]
    pub(crate) struct PullDown;

    impl PullDown {
        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            let tint = self.contentTintColor();
            if tint.is_some() {
                self.setContentTintColor(None);
                self.displayIfNeeded();
            }
            unsafe { msg_send![super(self), mouseDown: event] }
            if tint.is_some() {
                self.setContentTintColor(tint.as_deref());
            }
        }
    }
);

impl PullDown {
    pub(crate) fn create(mtm: MainThreadMarker) -> Retained<NSPopUpButton> {
        let this: Retained<PullDown> =
            unsafe { msg_send![PullDown::alloc(mtm), initWithFrame: zero_rect(), pullsDown: true] };
        this.into_super()
    }
}

impl EdgeScrollView {
    pub(crate) fn new(mtm: MainThreadMarker) -> Retained<EdgeScrollView> {
        let this = EdgeScrollView::alloc(mtm).set_ivars(Cell::new(0.0));
        unsafe { msg_send![super(this), initWithFrame: zero_rect()] }
    }

    /// How far it runs up under the bar.
    pub(crate) fn under_bar(&self) -> f64 {
        self.ivars().get()
    }

    /// Runs this far up under the bar (zero: not under it), keeping where
    /// the core placed it and how far it's scrolled. Whether it changed.
    pub(crate) fn set_under_bar(&self, height: f64) -> bool {
        if self.ivars().get() == height {
            return false;
        }
        let placed = self.alignmentRectForFrame(self.frame());
        let clip = self.contentView();
        let offset = scrolled(&clip);
        self.ivars().set(height);
        self.setContentInsets(NSEdgeInsets { top: height, left: 0.0, bottom: 0.0, right: 0.0 });
        self.setFrame(self.frameForAlignmentRect(placed));
        clip.scrollToPoint(clip_origin(&clip, offset));
        self.reflectScrolledClipView(&clip);
        true
    }
}

impl HostView {
    pub(crate) fn new(mtm: MainThreadMarker) -> Retained<HostView> {
        let this = HostView::alloc(mtm).set_ivars(HostIvars {
            fill: Cell::new(false),
            drop: RefCell::new(None),
            centers: Cell::new(false),
            keys: RefCell::new(None),
            under_bar: Cell::new(0.0),
            click_through: Cell::new(false),
        });
        unsafe { msg_send![super(this), initWithFrame: zero_rect()] }
    }

    pub(crate) fn set_click_through(&self, through: bool) {
        self.ivars().click_through.set(through);
    }

    pub(crate) fn click_through(&self) -> bool {
        self.ivars().click_through.get()
    }

    /// Runs this far up under its window's bars, as a split's pane does
    /// with its split: the part under them is outside its alignment rect,
    /// where the core placed it, and its bounds start that far above its
    /// top, so its children stay where the core put them.
    pub(crate) fn set_under_bar(&self, height: f64) {
        self.ivars().under_bar.set(height);
        self.keep_under_bar();
    }

    /// Its bounds as `set_under_bar` left them, after a new frame.
    pub(crate) fn keep_under_bar(&self) {
        let top = NSPoint::new(0.0, -self.ivars().under_bar.get());
        if self.bounds().origin != top {
            self.setBoundsOrigin(top);
        }
    }

    /// Paints the window background, for a window's capture.
    pub(crate) fn set_fill(&self, fill: bool) {
        self.ivars().fill.set(fill);
    }

    /// A table's cell: its host is centred in its height, now and as the
    /// row's height changes.
    pub(crate) fn new_cell(mtm: MainThreadMarker) -> Retained<HostView> {
        let cell = HostView::new(mtm);
        cell.ivars().centers.set(true);
        cell
    }

    /// Centres the host in a table's cell, at the left.
    pub(crate) fn center_subviews(&self) {
        let height = self.bounds().size.height;
        for view in self.subviews().iter() {
            let y = ((height - view.frame().size.height) / 2.0).round();
            view.setFrameOrigin(NSPoint::new(0.0, y));
        }
    }

    /// Takes these files when they're dropped on it, or none.
    pub(crate) fn set_file_drop(&self, drop: Option<Drop>) {
        match &drop {
            Some(_) => self.registerForDraggedTypes(&NSArray::from_slice(&[unsafe { NSPasteboardTypeFileURL }])),
            None => self.unregisterDraggedTypes(),
        }
        *self.ivars().drop.borrow_mut() = drop;
    }

    pub(crate) fn set_keys(&self, keys: Option<Keys>) {
        *self.ivars().keys.borrow_mut() = keys;
    }

    /// The keys it takes, if the app gave any.
    pub(crate) fn keys(&self) -> Option<Vec<Shortcut>> {
        self.ivars().keys.borrow().as_ref().map(|k| k.keys.clone())
    }

    pub(crate) fn takes(&self, shortcut: Shortcut) -> bool {
        self.ivars().keys.borrow().as_ref().is_some_and(|k| k.keys.contains(&shortcut))
    }

    /// Reports the shortcut if it's one of the host's.
    pub(crate) fn take(&self, shortcut: Shortcut) -> bool {
        self.ivars().keys.borrow().as_ref().is_some_and(|k| k.take_shortcut(shortcut))
    }

    pub(crate) fn file_drop(&self) -> Option<FileDrop> {
        self.ivars().drop.borrow().as_ref().map(|d| d.files.clone())
    }

    /// Files are over it: it copies them if it takes any, and says so
    /// once.
    pub(crate) fn drag_files(&self, paths: &[PathBuf]) -> NSDragOperation {
        let drop = self.ivars().drop.borrow();
        let Some(drop) = drop.as_ref() else { return NSDragOperation::None };
        if drop.files.accepted(paths).is_empty() {
            return NSDragOperation::None;
        }
        if !drop.hover.replace(true) {
            drop.events.emit(drop.id, UiEvent::DropHover(true));
        }
        NSDragOperation::Copy
    }

    pub(crate) fn drag_leave(&self) {
        let drop = self.ivars().drop.borrow();
        if let Some(drop) = drop.as_ref()
            && drop.hover.replace(false)
        {
            drop.events.emit(drop.id, UiEvent::DropHover(false));
        }
    }

    /// Files are dropped on it: it reports the ones it takes.
    pub(crate) fn drop_files(&self, paths: &[PathBuf]) -> bool {
        self.drag_files(paths);
        let accepted = self.ivars().drop.borrow().as_ref().map(|d| d.files.accepted(paths)).unwrap_or_default();
        if !accepted.is_empty()
            && let Some(drop) = self.ivars().drop.borrow().as_ref()
        {
            drop.events.emit(drop.id, UiEvent::FilesDropped(accepted.clone()));
        }
        self.drag_leave();
        !accepted.is_empty()
    }
}

/// The files and folders being dragged: the pasteboard's file URLs.
fn dragged_paths(info: &ProtocolObject<dyn NSDraggingInfo>) -> Vec<PathBuf> {
    let pasteboard = info.draggingPasteboard();
    let classes = NSArray::from_slice(&[NSURL::class()]);
    let Some(urls) = (unsafe { pasteboard.readObjectsForClasses_options(&classes, None) }) else {
        return Vec::new();
    };
    urls.iter()
        .filter_map(|url| url.downcast::<NSURL>().ok())
        .filter(|url| url.isFileURL())
        .filter_map(|url| url.path().map(|p| PathBuf::from(p.to_string())))
        .collect()
}

pub(crate) struct TargetIvars {
    id: NodeId,
    kind: WidgetKind,
    events: EventSink,
    /// Sliders whose step is too fine for tick marks: the step their
    /// action rounds to (see `set_ticks`).
    snap: Cell<Option<f64>>,
    /// A search field's suggestions, which its keys move through.
    suggestions: RefCell<Option<Rc<crate::suggestions::Suggestions>>>,
    /// A text field's own keys (`Prop::Keys`), which come before its
    /// editor's commands.
    keys: RefCell<Option<Vec<mitsuami_core::services::Shortcut>>>,
}

define_class!(
    /// Target of control actions and delegate of text fields and areas for one
    /// node.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = TargetIvars]
    pub(crate) struct ActionTarget;

    impl ActionTarget {
        #[unsafe(method(fire:))]
        fn fire(&self, sender: &AnyObject) {
            let TargetIvars { id, kind, events, snap, .. } = self.ivars();
            let event = match kind {
                WidgetKind::Button => UiEvent::Click,
                // Not its menu's segment, on a segmented control.
                WidgetKind::SplitButton if crate::backend::is_split_button_press(sender) => UiEvent::Click,
                WidgetKind::SplitButton => return,
                WidgetKind::Checkbox => match sender.downcast_ref::<NSButton>() {
                    Some(b) => {
                        // A click leaves the mixed state; later clicks
                        // mustn't cycle back into it.
                        b.setAllowsMixedState(false);
                        UiEvent::Changed(EventValue::Bool(b.state() == NSControlStateValueOn))
                    }
                    None => return,
                },
                WidgetKind::ToggleButton => match sender.downcast_ref::<NSButton>() {
                    Some(b) => UiEvent::Changed(EventValue::Bool(b.state() == NSControlStateValueOn)),
                    None => return,
                },
                WidgetKind::Switch => match sender.downcast_ref::<NSSwitch>() {
                    Some(s) => UiEvent::Changed(EventValue::Bool(s.state() == NSControlStateValueOn)),
                    None => return,
                },
                WidgetKind::Slider => match sender.downcast_ref::<NSSlider>() {
                    Some(s) => {
                        // Rounded to the step from the minimum, kept in
                        // range without `clamp` (a range may come upside
                        // down), and shown where it landed.
                        if let Some(step) = snap.get() {
                            let (min, max) = (s.minValue(), s.maxValue());
                            let value = min + ((s.doubleValue() - min) / step).round() * step;
                            s.setDoubleValue(value.min(max).max(min));
                        }
                        UiEvent::Changed(EventValue::Number(s.doubleValue()))
                    }
                    None => return,
                },
                WidgetKind::ColorWell => match sender.downcast_ref::<objc2_app_kit::NSColorWell>() {
                    Some(well) => UiEvent::Changed(EventValue::Color(crate::backend::opaque(&well.color()))),
                    None => return,
                },
                WidgetKind::Select => match sender.downcast_ref::<NSPopUpButton>().map(|p| p.indexOfSelectedItem()) {
                    Some(index) if index >= 0 => UiEvent::Changed(EventValue::Index(index as usize)),
                    _ => return,
                },
                WidgetKind::SearchInput => match sender.downcast_ref::<NSTextField>() {
                    Some(f) => UiEvent::Search(f.stringValue().to_string()),
                    None => return,
                },
                _ => return,
            };
            events.emit(*id, event);
        }
    }

    impl ActionTarget {
        /// A scroll view's clip view moved (`NSViewBoundsDidChangeNotification`).
        #[unsafe(method(scrolled:))]
        fn scrolled(&self, notification: &NSNotification) {
            let Some(object) = notification.object() else { return };
            let Some(clip) = object.downcast_ref::<objc2_app_kit::NSClipView>() else { return };
            let origin = scrolled(clip);
            let offset = Point::new(origin.x as f32, origin.y as f32);
            self.ivars().events.emit(self.ivars().id, UiEvent::Scrolled(offset));
        }

        /// A scroll view's clip view was resized or moved
        /// (`NSViewFrameDidChangeNotification`): as it was, or as legacy
        /// scrollers came or went.
        #[unsafe(method(viewportChanged:))]
        fn viewport_changed(&self, notification: &NSNotification) {
            let Some(object) = notification.object() else { return };
            let Some(scroll) = object
                .downcast_ref::<objc2_app_kit::NSClipView>()
                // SAFETY: the clip view is in its scroll view, on the main thread.
                .and_then(|clip| unsafe { clip.superview() })
                .and_then(|s| s.downcast::<objc2_app_kit::NSScrollView>().ok())
            else {
                return;
            };
            self.ivars().events.emit(self.ivars().id, UiEvent::ViewportInsets(viewport_insets(&scroll)));
        }
    }

    unsafe impl NSObjectProtocol for ActionTarget {}

    unsafe impl NSControlTextEditingDelegate for ActionTarget {
        /// Return / Enter submits. Deliberately not the field's action: that
        /// also fires when editing ends by Tab or a click elsewhere. A search
        /// field's action is its search, Return's included.
        #[unsafe(method(control:textView:doCommandBySelector:))]
        fn control_text_view_do_command_by_selector(
            &self,
            control: &NSControl,
            _text_view: &NSTextView,
            command: Sel,
        ) -> bool {
            // A search field's suggestions take their keys first, then the
            // field's own keys, before its editor uses them: the arrows
            // moving through a list beside it.
            if self.take_suggestion_key(command) || self.take_own_key() {
                return true.into();
            }
            if command == sel!(noop:) {
                return crate::keys::take_unused(control).into();
            }
            if command == sel!(insertNewline:) && self.ivars().kind != WidgetKind::SearchInput {
                self.ivars().events.emit(self.ivars().id, UiEvent::Submit);
            }
            // Escape, which a field doesn't use (a search field clears on
            // it): the field editor sends it to the window as
            // `cancelOperation:`, past the views round the field, so their
            // keys (`Prop::Keys`) are asked first here, as for any other
            // key the focused view didn't use. Otherwise not handled: AppKit
            // carries on with its default behaviour.
            command == sel!(cancelOperation:)
                && self.ivars().kind != WidgetKind::SearchInput
                && crate::keys::take_around(control, Shortcut::new(Key::Escape))
        }

        /// Editing ended (Tab, a click elsewhere): the suggestions hide.
        #[unsafe(method(controlTextDidEndEditing:))]
        fn control_text_did_end_editing(&self, _notification: &NSNotification) {
            if let Some(list) = self.ivars().suggestions.borrow().as_ref() {
                list.hide();
            }
        }

        #[unsafe(method(controlTextDidChange:))]
        fn control_text_did_change(&self, notification: &NSNotification) {
            if let Some(list) = self.ivars().suggestions.borrow().as_ref() {
                list.typed();
            }
            let Some(object) = notification.object() else { return };
            if let Some(field) = object.downcast_ref::<NSTextField>() {
                let text = field.stringValue().to_string();
                self.ivars().events.emit(self.ivars().id, UiEvent::Changed(EventValue::Text(text)));
            }
        }
    }

    unsafe impl NSTextFieldDelegate for ActionTarget {}

    unsafe impl NSSearchFieldDelegate for ActionTarget {}

    unsafe impl NSTextDelegate for ActionTarget {
        /// A text area's text changed: by typing, pasting, undo. The text
        /// view doesn't post it when its string is set.
        #[unsafe(method(textDidChange:))]
        fn text_did_change(&self, notification: &NSNotification) {
            let Some(object) = notification.object() else { return };
            if let Some(text) = object.downcast_ref::<NSText>() {
                let text = text.string().to_string();
                self.ivars().events.emit(self.ivars().id, UiEvent::Changed(EventValue::Text(text)));
            }
        }
    }

    unsafe impl NSTextViewDelegate for ActionTarget {
        /// A key the text area has no use for goes to the nodes around it.
        #[unsafe(method(textView:doCommandBySelector:))]
        fn text_view_do_command_by_selector(&self, text_view: &NSTextView, command: Sel) -> bool {
            command == sel!(noop:) && crate::keys::take_unused(text_view)
        }
    }
);

impl ActionTarget {
    /// The arrows, Return on the suggestion they reached, and Escape, while
    /// a search field's suggestions show: the field keeps the keyboard.
    fn take_suggestion_key(&self, command: Sel) -> bool {
        let suggestions = self.ivars().suggestions.borrow();
        let Some(list) = suggestions.as_ref().filter(|l| l.shown()) else { return false };
        if command == sel!(moveDown:) || command == sel!(moveUp:) {
            list.step(if command == sel!(moveDown:) { 1 } else { -1 });
        } else if command == sel!(insertNewline:)
            && let Some(row) = list.selected()
        {
            list.choose(row);
        } else if command == sel!(cancelOperation:) {
            list.dismiss();
        } else {
            return false;
        }
        true
    }

    /// The key being handled, if the field takes it itself.
    fn take_own_key(&self) -> bool {
        let keys = self.ivars().keys.borrow();
        let Some(keys) = keys.as_ref() else { return false };
        let app = objc2_app_kit::NSApplication::sharedApplication(MainThreadMarker::from(self));
        let Some(shortcut) = app
            .currentEvent()
            .filter(|event| event.r#type() == objc2_app_kit::NSEventType::KeyDown)
            .and_then(|event| crate::keys::shortcut_of(&event))
        else {
            return false;
        };
        let taken = keys.contains(&shortcut);
        if taken {
            self.ivars().events.emit(self.ivars().id, UiEvent::Key(shortcut));
        }
        taken
    }

    /// A text field's own keys.
    pub(crate) fn set_keys(&self, keys: Vec<mitsuami_core::services::Shortcut>) {
        *self.ivars().keys.borrow_mut() = Some(keys);
    }

    pub(crate) fn keys(&self) -> Option<Vec<mitsuami_core::services::Shortcut>> {
        self.ivars().keys.borrow().clone()
    }

    /// A search field's suggestions, for its keys.
    pub(crate) fn set_suggestions(&self, list: Rc<crate::suggestions::Suggestions>) {
        *self.ivars().suggestions.borrow_mut() = Some(list);
    }

    pub(crate) fn new(
        mtm: MainThreadMarker,
        id: NodeId,
        kind: WidgetKind,
        events: EventSink,
    ) -> Retained<ActionTarget> {
        let this = ActionTarget::alloc(mtm).set_ivars(TargetIvars {
            id,
            kind,
            events,
            snap: Cell::new(None),
            suggestions: RefCell::new(None),
            keys: RefCell::new(None),
        });
        unsafe { msg_send![super(this), init] }
    }

    /// A slider's action rounds what it reports to this step.
    pub(crate) fn set_snap(&self, step: Option<f64>) {
        self.ivars().snap.set(step);
    }
}

/// Native view address → node, shared between the backend and delegates.
pub(crate) type ViewMap = Rc<RefCell<HashMap<usize, NodeId>>>;

pub(crate) struct WindowIvars {
    id: NodeId,
    events: EventSink,
    views: ViewMap,
    /// The node we last reported as focused.
    focused: Cell<Option<NodeId>>,
    /// A dialog: Escape asks it to close.
    modal: Cell<bool>,
    /// Full screen as AppKit has it, or is moving into.
    full_screen: Cell<bool>,
    /// Full screen as the app wants it (and the user, who changes it too).
    full_screen_wanted: Cell<bool>,
    /// A transition is under way: AppKit ignores a toggle until it ends.
    full_screen_moving: Cell<bool>,
    /// The transition starting is the app's own, so it isn't reported.
    full_screen_ours: Cell<bool>,
    /// Zoomed (AppKit's maximized) as last reported or set, to tell the
    /// user's zooms from the app's.
    zoomed: Cell<bool>,
    /// The app's minimum content size, if it set one.
    min_size: Cell<Option<Size>>,
    /// The content sets the height, not the user.
    height_locked: Cell<bool>,
    /// The window's content (its host), when it's beside a sidebar: the
    /// window's content area is larger by the sidebar and the title bar.
    detail: RefCell<Option<Retained<NSView>>>,
    /// Its restored frame, as last reported or as the app set it.
    frame: Cell<Option<WindowFrame>>,
    /// The app's frame placed it: shown, it isn't centred.
    framed: Cell<bool>,
    /// The app's frame, set while it was zoomed, miniaturized or in full screen:
    /// applied as it's back to its own size.
    pending_frame: Cell<Option<WindowFrame>>,
    /// Asked to be centred while it was zoomed, miniaturized or in full screen:
    /// centred as it's back to its own size.
    pending_centre: Cell<bool>,
    /// While the app's own frame is being applied: its moves and resizes aren't
    /// reported one by one, only where it ends.
    frame_held: Cell<bool>,
    /// Whether it's ever ordered front: test windows stay offscreen, and
    /// report their frame once sized, as WinUI's do.
    shows: bool,
    /// The app's `Placement`, if it chose, for its native state.
    placement: Cell<Option<Placement>>,
    /// A zoom under way (AppKit animates it, the user's or the app's): the
    /// frame it ends at, and when it began. Its steps are neither the
    /// restored frame nor a change of zoom: they're reported once it ends.
    zooming: Cell<Option<(NSRect, std::time::Instant)>>,
}

define_class!(
    /// A node's window. With the focus on the window itself (nothing in it
    /// focusable, or nothing focused yet), no view turns Escape into
    /// `cancelOperation:`, and `NSWindow` beeps rather than passing the key
    /// on: a dialog closes on it here instead.
    #[unsafe(super(NSWindow, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    pub(crate) struct NodeWindow;

    impl NodeWindow {
        // Drawn for a capture with the active window's appearance, as the
        // user sees the window they work in: AppKit tints default and
        // prominent buttons only in the active key window, and a test's
        // window, never shown, in an app that's never active, has the
        // inactive one. Controls ask these, not `isKeyWindow` (found by
        // tracing a capture's messages); AppKit's own, so a macOS that
        // stops asking them only loses the tint.
        #[unsafe(method(_hasActiveAppearance))]
        fn has_active_appearance(&self) -> bool {
            crate::backend::capturing() || unsafe { msg_send![super(self), _hasActiveAppearance] }
        }

        #[unsafe(method(_hasActiveAppearanceIgnoringKeyFocus))]
        fn has_active_appearance_ignoring_key_focus(&self) -> bool {
            crate::backend::capturing() || unsafe { msg_send![super(self), _hasActiveAppearanceIgnoringKeyFocus] }
        }

        #[unsafe(method(hasKeyAppearance))]
        fn has_key_appearance(&self) -> bool {
            crate::backend::capturing() || unsafe { msg_send![super(self), hasKeyAppearance] }
        }

        #[unsafe(method(hasMainAppearance))]
        fn has_main_appearance(&self) -> bool {
            crate::backend::capturing() || unsafe { msg_send![super(self), hasMainAppearance] }
        }

        #[unsafe(method(keyDown:))]
        fn key_down(&self, event: &NSEvent) {
            let delegate = self.delegate();
            let ours = delegate.as_deref().and_then(|d| AsRef::<AnyObject>::as_ref(d).downcast_ref::<WindowDelegate>());
            if let Some(WindowIvars { id, events, modal, .. }) = ours.map(|d| d.ivars())
                && modal.get()
                && crate::keys::shortcut_of(event) == Some(Shortcut::new(Key::Escape))
            {
                events.emit(*id, UiEvent::WindowCloseRequested);
            } else {
                unsafe { msg_send![super(self), keyDown: event] }
            }
        }
    }
);

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = WindowIvars]
    pub(crate) struct WindowDelegate;

    impl WindowDelegate {
        /// KVO on the window's `firstResponder`: every focus change,
        /// whether it came from a click, Tab or code.
        #[unsafe(method(observeValueForKeyPath:ofObject:change:context:))]
        fn observe_value(
            &self,
            _key_path: Option<&NSString>,
            object: Option<&AnyObject>,
            _change: Option<&AnyObject>,
            _context: *mut c_void,
        ) {
            let Some(window) = object.and_then(|o| o.downcast_ref::<NSWindow>()) else { return };
            let now = self.focused_node(window);
            let WindowIvars { events, focused, .. } = self.ivars();
            let before = focused.replace(now);
            if before != now {
                if let Some(old) = before {
                    events.emit(old, UiEvent::FocusOut);
                }
                if let Some(new) = now {
                    events.emit(new, UiEvent::FocusIn);
                }
            }
        }
    }

    impl WindowDelegate {
        /// The content beside a sidebar changed size: the window's did, or
        /// the user moved the divider (`NSViewFrameDidChangeNotification`).
        #[unsafe(method(detailDidResize:))]
        fn detail_did_resize(&self, notification: &NSNotification) {
            let Some(view) = notification.object().and_then(|o| o.downcast::<NSView>().ok()) else { return };
            let size = view.frame().size;
            let size = Size::new(size.width as f32, size.height as f32);
            self.ivars().events.emit(self.ivars().id, UiEvent::WindowResized(size));
        }
    }

    impl WindowDelegate {
        /// Escape, from whatever has the focus and didn't use it: the
        /// window hands action messages nobody took to its delegate.
        #[unsafe(method(cancelOperation:))]
        fn cancel_operation(&self, _sender: Option<&AnyObject>) {
            if self.ivars().modal.get() {
                self.ivars().events.emit(self.ivars().id, UiEvent::WindowCloseRequested);
            }
        }
    }

    unsafe impl NSObjectProtocol for WindowDelegate {}

    unsafe impl NSWindowDelegate for WindowDelegate {
        /// The app decides whether a window closes (e.g. to ask about
        /// unsaved changes); the core destroys it if so.
        #[unsafe(method(windowShouldClose:))]
        fn window_should_close(&self, _sender: &NSWindow) -> bool {
            self.ivars().events.emit(self.ivars().id, UiEvent::WindowCloseRequested);
            false
        }

        // A window resigns key as its app stops being the active one too.
        #[unsafe(method(windowDidBecomeKey:))]
        fn window_did_become_key(&self, _notification: &NSNotification) {
            self.ivars().events.emit(self.ivars().id, UiEvent::WindowActiveChanged(true));
        }

        #[unsafe(method(windowDidResignKey:))]
        fn window_did_resign_key(&self, _notification: &NSNotification) {
            self.ivars().events.emit(self.ivars().id, UiEvent::WindowActiveChanged(false));
        }

        #[unsafe(method(windowDidResize:))]
        fn window_did_resize(&self, notification: &NSNotification) {
            let Some(object) = notification.object() else { return };
            let Some(window) = object.downcast_ref::<NSWindow>() else { return };
            let content = window.contentRectForFrameRect(window.frame()).size;
            let size = Size::new(content.width as f32, content.height as f32);
            // A locked height is locked at the new one.
            if self.ivars().height_locked.get() && !window.styleMask().contains(NSWindowStyleMask::FullScreen) {
                self.apply_min_size(window);
            }
            // Beside a sidebar, the content's own size is reported, once
            // the split lays it out (`detailDidResize:`).
            if self.ivars().detail.borrow().is_none() {
                self.ivars().events.emit(self.ivars().id, UiEvent::WindowResized(size));
            }
            // A zoom's steps on the way: reported where it ends.
            if self.zoom_under_way(window) {
                return;
            }
            // A zoom by the user, or one a resize undid; not the app's own frame
            // being applied (a window zoomed as it opens is zoomed again after).
            if !self.ivars().frame_held.get() {
                let zoomed = self.zoomed(window);
                if self.ivars().zoomed.replace(zoomed) != zoomed {
                    self.ivars().events.emit(self.ivars().id, UiEvent::MaximizedChanged(zoomed));
                }
            }
            self.report_frame(window);
        }

        #[unsafe(method(windowDidMove:))]
        fn window_did_move(&self, notification: &NSNotification) {
            if let Some(window) = notification.object().and_then(|o| o.downcast::<NSWindow>().ok()) {
                // A move (a drag) doesn't apply a pending frame: that would move the
                // window under the pointer.
                self.report_frame_with(&window, false);
            }
        }

        /// A zoom begins, the user's or the app's (`zoom:`): where it ends.
        #[unsafe(method(windowShouldZoom:toFrame:))]
        fn window_should_zoom(&self, window: &NSWindow, frame: NSRect) -> Bool {
            self.ivars().zooming.set(Some((frame, std::time::Instant::now())));
            // Already there (nothing will resize): no zoom under way.
            self.zoom_under_way(window);
            Bool::YES
        }

        /// Back from the Dock: a frame or centring asked for meanwhile applies.
        #[unsafe(method(windowDidDeminiaturize:))]
        fn window_did_deminiaturize(&self, notification: &NSNotification) {
            if let Some(window) = notification.object().and_then(|o| o.downcast::<NSWindow>().ok()) {
                self.report_frame(&window);
            }
        }

        /// Another screen, another cap on the minimum.
        #[unsafe(method(windowDidChangeScreen:))]
        fn window_did_change_screen(&self, notification: &NSNotification) {
            if let Some(window) = notification.object().and_then(|o| o.downcast::<NSWindow>().ok()) {
                self.apply_min_size(&window);
            }
        }

        #[unsafe(method(windowDidChangeBackingProperties:))]
        fn window_did_change_backing_properties(&self, _notification: &NSNotification) {
            self.ivars().events.emit(self.ivars().id, UiEvent::MetricsChanged);
        }

        // Full screen's transitions. `willEnter` and `willExit` come
        // inside `toggleFullScreen:`, from the app or from the title
        // bar's button; `did` ends the animation.

        #[unsafe(method(windowWillEnterFullScreen:))]
        fn window_will_enter_full_screen(&self, _notification: &NSNotification) {
            self.full_screen_starts(true);
        }

        #[unsafe(method(windowWillExitFullScreen:))]
        fn window_will_exit_full_screen(&self, _notification: &NSNotification) {
            self.full_screen_starts(false);
        }

        #[unsafe(method(windowDidEnterFullScreen:))]
        fn window_did_enter_full_screen(&self, notification: &NSNotification) {
            self.full_screen_ends(notification);
        }

        #[unsafe(method(windowDidExitFullScreen:))]
        fn window_did_exit_full_screen(&self, notification: &NSNotification) {
            self.full_screen_ends(notification);
        }

        #[unsafe(method(windowDidFailToEnterFullScreen:))]
        fn window_did_fail_to_enter_full_screen(&self, _window: &NSWindow) {
            self.full_screen_fails(false);
        }

        #[unsafe(method(windowDidFailToExitFullScreen:))]
        fn window_did_fail_to_exit_full_screen(&self, _window: &NSWindow) {
            self.full_screen_fails(true);
        }
    }
);

const FIRST_RESPONDER: &str = "firstResponder";

impl WindowDelegate {
    pub(crate) fn new(
        mtm: MainThreadMarker,
        id: NodeId,
        events: EventSink,
        views: ViewMap,
        shows: bool,
    ) -> Retained<WindowDelegate> {
        let this = WindowDelegate::alloc(mtm).set_ivars(WindowIvars {
            id,
            events,
            views,
            focused: Cell::new(None),
            modal: Cell::new(false),
            full_screen: Cell::new(false),
            full_screen_wanted: Cell::new(false),
            full_screen_moving: Cell::new(false),
            full_screen_ours: Cell::new(false),
            zoomed: Cell::new(false),
            min_size: Cell::new(None),
            height_locked: Cell::new(false),
            detail: RefCell::new(None),
            frame: Cell::new(None),
            framed: Cell::new(false),
            pending_frame: Cell::new(None),
            pending_centre: Cell::new(false),
            frame_held: Cell::new(false),
            shows,
            placement: Cell::new(None),
            zooming: Cell::new(None),
        });
        unsafe { msg_send![super(this), init] }
    }

    pub(crate) fn set_modal(&self, modal: bool) {
        self.ivars().modal.set(modal);
    }

    /// The app's minimum content size. AppKit keeps the user from resizing
    /// below it, but a window already smaller stays so: it grows here, as
    /// on the other platforms.
    pub(crate) fn set_min_size(&self, window: &NSWindow, min: Size) {
        self.ivars().min_size.set(Some(min));
        self.apply_min_size(window);
    }

    /// The content sets the height: a minimum and a maximum at the height
    /// it has, so the user resizes only the width, and AppKit's resize
    /// cursors say so.
    pub(crate) fn set_height_locked(&self, window: &NSWindow, locked: bool) {
        self.ivars().height_locked.set(locked);
        self.apply_min_size(window);
    }

    pub(crate) fn height_locked(&self, window: &NSWindow) -> bool {
        window.contentMaxSize().height < f32::MAX as f64
    }

    /// Puts the window's content beside a sidebar (`Some`), or back as
    /// the window's whole content area. Its size is reported from then on.
    pub(crate) fn set_detail(&self, detail: Option<&NSView>) {
        let center = NSNotificationCenter::defaultCenter();
        if let Some(old) = self.ivars().detail.replace(detail.map(|d| d.retain())) {
            unsafe { center.removeObserver_name_object(self, Some(NSViewFrameDidChangeNotification), Some(&old)) };
        }
        if let Some(detail) = detail {
            detail.setPostsFrameChangedNotifications(true);
            unsafe {
                center.addObserver_selector_name_object(
                    self,
                    sel!(detailDidResize:),
                    Some(NSViewFrameDidChangeNotification),
                    Some(detail),
                )
            };
        }
    }

    /// How much larger the window's content area is than its content: by
    /// the sidebar and the title bar, beside a sidebar; else not at all.
    pub(crate) fn extra(&self, window: &NSWindow) -> NSSize {
        let Some(detail) = self.ivars().detail.borrow().clone() else { return NSSize::ZERO };
        window.layoutIfNeeded();
        let area = window.contentRectForFrameRect(window.frame()).size;
        let content = detail.frame().size;
        NSSize::new((area.width - content.width).max(0.0), (area.height - content.height).max(0.0))
    }

    /// The minimum, no larger than the content of a window filling its
    /// screen's visible area (a machine's mode can be larger than a laptop's
    /// screen; AppKit would make a window as large as asked), and a locked
    /// height.
    fn apply_min_size(&self, window: &NSWindow) {
        let extra = self.extra(window);
        let min = self.min_size_on_screen(window).map(|m| NSSize::new(m.width + extra.width, m.height + extra.height));
        let content = window.contentRectForFrameRect(window.frame()).size;
        let (mut least, mut most) = (min.unwrap_or(NSSize::ZERO), NSSize::new(f32::MAX as f64, f32::MAX as f64));
        if self.ivars().height_locked.get() {
            least.height = content.height;
            most.height = content.height;
        }
        window.setContentMinSize(least);
        window.setContentMaxSize(most);
        let Some(min) = min else { return };
        let grown = NSSize::new(content.width.max(min.width), content.height.max(min.height));
        if grown != content && !window.styleMask().contains(NSWindowStyleMask::FullScreen) {
            window.setContentSize(grown);
        }
    }

    /// The content area for a content size the app asks for, no smaller
    /// than its minimum: AppKit's `setContentSize:` would go below it.
    pub(crate) fn at_least_min(&self, window: &NSWindow, size: Size) -> NSSize {
        let min = self.min_size_on_screen(window).unwrap_or(NSSize::ZERO);
        let extra = self.extra(window);
        NSSize::new(
            (size.width as f64).max(min.width) + extra.width,
            (size.height as f64).max(min.height) + extra.height,
        )
    }

    /// The app's minimum content size, no larger than a window filling its
    /// screen could give its content.
    fn min_size_on_screen(&self, window: &NSWindow) -> Option<NSSize> {
        let min = self.ivars().min_size.get()?;
        let screen = window.screen().or_else(|| NSScreen::mainScreen(MainThreadMarker::from(self)));
        let extra = self.extra(window);
        let most = screen.map_or(NSSize::new(f64::MAX, f64::MAX), |s| {
            let area = window.contentRectForFrameRect(s.visibleFrame()).size;
            NSSize::new(area.width - extra.width, area.height - extra.height)
        });
        Some(NSSize::new((min.width as f64).min(most.width), (min.height as f64).min(most.height)))
    }

    /// The minimum as AppKit has it: the app's, if AppKit holds it as
    /// capped by the screen. A locked height hides the minimum's.
    pub(crate) fn min_size(&self, window: &NSWindow) -> Size {
        let extra = self.extra(window);
        let now = window.contentMinSize();
        let now = NSSize::new((now.width - extra.width).max(0.0), (now.height - extra.height).max(0.0));
        let locked = self.height_locked(window);
        match (self.ivars().min_size.get(), self.min_size_on_screen(window)) {
            (Some(min), Some(capped)) if capped.width == now.width && (locked || capped.height == now.height) => min,
            _ => Size::new(now.width as f32, now.height as f32),
        }
    }

    /// Reports the window's restored frame if it changed: its top-left
    /// corner (AppKit's coordinates, from the bottom left of the main
    /// screen) and content size, while it's shown and neither zoomed,
    /// miniaturized nor in full screen.
    pub(crate) fn report_frame(&self, window: &NSWindow) {
        self.report_frame_with(window, true);
    }

    /// [`Self::report_frame`], applying first a frame or centring asked for while it
    /// wasn't at its own frame when `apply_pending` (it's back: un-zoomed,
    /// deminiaturized, out of full screen); else, with one pending, nothing.
    fn report_frame_with(&self, window: &NSWindow, apply_pending: bool) {
        if (self.ivars().shows && !window.isVisible())
            || self.away_from_its_frame(window)
            || self.ivars().frame_held.get()
            || self.zoom_under_way(window)
        {
            return;
        }
        let pending_frame = self.ivars().pending_frame.take();
        let pending_centre = self.ivars().pending_centre.get();
        if !apply_pending && (pending_frame.is_some() || pending_centre) {
            self.ivars().pending_frame.set(pending_frame);
            return;
        }
        if let Some(frame) = pending_frame {
            self.set_frame(window, frame);
            return;
        }
        if self.ivars().pending_centre.replace(false) {
            self.centre(window);
            return;
        }
        let outer = window.frame();
        let content = window.contentRectForFrameRect(outer).size;
        let extra = self.extra(window);
        let frame = WindowFrame {
            position: Some(Point::new(outer.origin.x as f32, (outer.origin.y + outer.size.height) as f32)),
            size: Size::new((content.width - extra.width) as f32, (content.height - extra.height) as f32),
        };
        if self.ivars().frame.replace(Some(frame)) != Some(frame) {
            self.ivars().events.emit(self.ivars().id, UiEvent::FrameChanged(frame));
        }
    }

    /// The frame as last reported or set, for the window's native state.
    pub(crate) fn frame(&self) -> Option<WindowFrame> {
        self.ivars().frame.get()
    }

    /// Whether the app's frame placed it, so showing it doesn't centre it.
    pub(crate) fn framed(&self) -> bool {
        self.ivars().framed.get()
    }

    pub(crate) fn set_placement(&self, placement: Placement) {
        self.ivars().placement.set(Some(placement));
    }

    pub(crate) fn placement(&self) -> Option<Placement> {
        self.ivars().placement.get()
    }

    /// Zoomed, miniaturized or in full screen (or on its way): not at its own frame.
    fn away_from_its_frame(&self, window: &NSWindow) -> bool {
        window.isMiniaturized()
            || self.zoomed(window)
            || window.styleMask().contains(NSWindowStyleMask::FullScreen)
            || self.ivars().full_screen_moving.get()
    }

    /// Whether a zoom is still on its way to its frame. AppKit animates it
    /// in steps, each a resize: none is where the window is restored to, and
    /// the first steps of a zoom aren't zoomed yet. Ended once the window is
    /// at the frame it zooms to, or after a second (a zoom interrupted, or
    /// ending off by a point).
    fn zoom_under_way(&self, window: &NSWindow) -> bool {
        let Some((to, since)) = self.ivars().zooming.get() else { return false };
        let at = window.frame();
        let near = |a: f64, b: f64| (a - b).abs() < 1.0;
        let arrived = near(at.origin.x, to.origin.x)
            && near(at.origin.y, to.origin.y)
            && near(at.size.width, to.size.width)
            && near(at.size.height, to.size.height);
        if arrived || since.elapsed() > std::time::Duration::from_secs(1) {
            self.ivars().zooming.set(None);
            return false;
        }
        true
    }

    /// Zoomed, or not shown yet and to open zoomed.
    pub(crate) fn zoomed_or_opening_zoomed(&self, window: &NSWindow) -> bool {
        self.zoomed(window) || (!window.isVisible() && !window.isMiniaturized() && self.ivars().zoomed.get())
    }

    /// The app's size for a zoomed window (or one to open zoomed): the size
    /// of the frame it un-zooms to, where that frame is.
    pub(crate) fn set_restored_size(&self, window: &NSWindow, size: Size) {
        let position = self.ivars().pending_frame.get().or(self.ivars().frame.get()).and_then(|f| f.position);
        self.set_frame(window, WindowFrame { position, size });
    }

    /// Places and sizes the window at the app's frame, no larger than the
    /// visible area of the screen it lands on, and moved onto it (a screen
    /// unplugged since the frame was saved takes it to the main one), as
    /// AppKit's saved frames are restored.
    pub(crate) fn set_frame(&self, window: &NSWindow, frame: WindowFrame) {
        self.ivars().frame.set(Some(frame));
        // Zoomed, miniaturized or in full screen: the frame it goes back to. (A
        // miniaturized window isn't visible, nor one not shown yet, which is placed
        // now: zoomed as it opens, it's zoomed again below.)
        let shown = window.isVisible() || window.isMiniaturized();
        if shown && self.away_from_its_frame(window) {
            self.ivars().pending_frame.set(Some(frame));
            return;
        }
        // Its moves and resizes as this applies are reported once, where it ends.
        self.ivars().frame_held.set(true);
        // Not shown yet and zoomed as it opens: un-zoomed first, the way
        // AppKit does it, so the zoom below keeps this frame as the one it
        // un-zooms to (resized while zoomed, AppKit would go back to the
        // frame it had before the first zoom).
        if !shown && self.zoomed(window) {
            toggle_zoom(window);
        }
        let extra = self.extra(window);
        let mtm = MainThreadMarker::from(self);
        let at = frame.position.map(|p| NSPoint::new(p.x as f64, p.y as f64)).unwrap_or_else(|| {
            let outer = window.frame();
            NSPoint::new(outer.origin.x, outer.origin.y + outer.size.height)
        });
        // The screen the frame's top-left corner is on, else the main one.
        let screens = NSScreen::screens(mtm);
        let screen = screens
            .iter()
            .find(|s| {
                let f = s.frame();
                at.x >= f.origin.x
                    && at.x < f.origin.x + f.size.width
                    && at.y > f.origin.y
                    && at.y <= f.origin.y + f.size.height
            })
            .or_else(|| NSScreen::mainScreen(mtm));
        let visible = screen.map(|s| s.visibleFrame());
        // One whose content sets its height keeps it: the frame gives its width.
        let height = if self.ivars().height_locked.get() {
            window.contentRectForFrameRect(window.frame()).size.height - extra.height
        } else {
            frame.size.height as f64
        };
        let mut size = NSSize::new(frame.size.width as f64 + extra.width, height + extra.height);
        if let Some(visible) = visible {
            let most = window.contentRectForFrameRect(visible).size;
            size = NSSize::new(size.width.min(most.width), size.height.min(most.height));
        }
        // Between its minimum and maximum, as a drag goes (`setContentSize:` alone
        // goes past them); the minimum wins.
        let (min, max) = (window.contentMinSize(), window.contentMaxSize());
        size = NSSize::new(size.width.min(max.width).max(min.width), size.height.min(max.height).max(min.height));
        window.setContentSize(size);
        if frame.position.is_some() {
            self.ivars().framed.set(true);
            let outer = window.frame().size;
            let at = match visible {
                Some(v) => NSPoint::new(
                    at.x.min(v.origin.x + v.size.width - outer.width).max(v.origin.x),
                    at.y.max(v.origin.y + outer.height).min(v.origin.y + v.size.height),
                ),
                None => at,
            };
            window.setFrameTopLeftPoint(at);
        } else if !shown && !self.ivars().framed.get() {
            // Not placed and not shown yet: centred, as showing it would (a
            // window zoomed as it opens isn't centred then, so its restored
            // frame is centred now, not left where the zoom put it).
            window.center();
        }
        // Not shown yet and to open zoomed: the frame is the one it un-zooms to.
        if !shown && self.ivars().zoomed.get() && !self.zoomed(window) {
            toggle_zoom(window);
        }
        self.ivars().frame_held.set(false);
        self.report_frame(window);
    }

    /// Centres the window on its screen now; one not shown yet is centred
    /// as it shows.
    pub(crate) fn centre(&self, window: &NSWindow) {
        self.ivars().framed.set(false);
        // Zoomed, miniaturized or in full screen: centred as it's back.
        if (window.isVisible() || window.isMiniaturized()) && self.away_from_its_frame(window) {
            self.ivars().pending_centre.set(true);
            return;
        }
        if window.isVisible() {
            window.center();
            self.report_frame(window);
        }
    }

    /// The content size of a window filling its screen's visible area.
    pub(crate) fn work_area(&self, window: &NSWindow) -> Option<Size> {
        let screen = window.screen().or_else(|| NSScreen::mainScreen(MainThreadMarker::from(self)))?;
        let area = window.contentRectForFrameRect(screen.visibleFrame()).size;
        let extra = self.extra(window);
        Some(Size::new((area.width - extra.width) as f32, (area.height - extra.height) as f32))
    }

    /// Zoomed, as AppKit maximizes a window: to its standard frame, the
    /// screen's visible area unless the window's delegate says otherwise.
    /// `zoom:` goes back to the frame it had before. In full screen, it
    /// isn't zoomed.
    pub(crate) fn set_zoomed(&self, window: &NSWindow, on: bool) {
        let was = self.zoomed(window);
        self.ivars().zoomed.set(on);
        if was != on {
            toggle_zoom(window);
        }
    }

    /// AppKit calls every window without the resizable style zoomed, so one
    /// the user can't resize is zoomed only if it was last set or reported
    /// so. Taken at AppKit's word, it kept the size it was made with: a new
    /// one was saved for when it un-zooms.
    pub(crate) fn zoomed(&self, window: &NSWindow) -> bool {
        let mask = window.styleMask();
        if mask.contains(NSWindowStyleMask::FullScreen) {
            return false;
        }
        if !mask.contains(NSWindowStyleMask::Resizable) {
            return self.ivars().zoomed.get();
        }
        window.isZoomed()
    }

    /// Full screen as the app wants it: applied once the window is shown
    /// (a hidden window would go into full screen unseen) and no
    /// transition is under way.
    pub(crate) fn set_full_screen(&self, window: &NSWindow, on: bool) {
        self.ivars().full_screen_wanted.set(on);
        self.apply_full_screen(window);
    }

    pub(crate) fn apply_full_screen(&self, window: &NSWindow) {
        let ivars = self.ivars();
        if ivars.full_screen_moving.get()
            || !window.isVisible()
            || ivars.full_screen.get() == ivars.full_screen_wanted.get()
        {
            return;
        }
        ivars.full_screen_ours.set(true);
        window.toggleFullScreen(None);
        // No transition started: AppKit refused (a sheet can't have full
        // screen). The window stays as it is, and the app hears so.
        if ivars.full_screen_ours.replace(false) {
            ivars.full_screen_wanted.set(ivars.full_screen.get());
            ivars.events.emit(ivars.id, UiEvent::FullScreenChanged(ivars.full_screen.get()));
        }
    }

    /// What the window shows: while it's hidden or moving, what it will.
    pub(crate) fn full_screen(&self, window: &NSWindow) -> bool {
        let ivars = self.ivars();
        if ivars.full_screen_moving.get() || !window.isVisible() {
            ivars.full_screen_wanted.get()
        } else {
            ivars.full_screen.get()
        }
    }

    fn full_screen_starts(&self, on: bool) {
        let ivars = self.ivars();
        ivars.full_screen.set(on);
        ivars.full_screen_moving.set(true);
        if !ivars.full_screen_ours.replace(false) {
            ivars.full_screen_wanted.set(on);
            ivars.events.emit(ivars.id, UiEvent::FullScreenChanged(on));
        }
    }

    /// The app may have changed its mind while it moved.
    fn full_screen_ends(&self, notification: &NSNotification) {
        self.ivars().full_screen_moving.set(false);
        if let Some(window) = notification.object().and_then(|o| o.downcast::<NSWindow>().ok()) {
            self.apply_full_screen(&window);
            // Out of full screen: a frame or centring asked for meanwhile applies,
            // and where it is now is reported.
            self.report_frame(&window);
        }
    }

    /// The window is back as it was: the app hears so.
    fn full_screen_fails(&self, was: bool) {
        let ivars = self.ivars();
        ivars.full_screen.set(was);
        ivars.full_screen_moving.set(false);
        if ivars.full_screen_wanted.replace(was) != was {
            ivars.events.emit(ivars.id, UiEvent::FullScreenChanged(was));
        }
    }

    pub(crate) fn observe_focus(&self, window: &NSWindow) {
        unsafe {
            window.addObserver_forKeyPath_options_context(
                self,
                &NSString::from_str(FIRST_RESPONDER),
                NSKeyValueObservingOptions::New,
                std::ptr::null_mut(),
            );
        }
    }

    pub(crate) fn stop_observing_focus(&self, window: &NSWindow) {
        unsafe { window.removeObserver_forKeyPath(self, &NSString::from_str(FIRST_RESPONDER)) };
        self.set_detail(None);
    }

    /// The node owning the first responder: the nearest known view among
    /// the responder and its superviews. While a text field is edited, the
    /// first responder is the window's field editor, which AppKit places
    /// inside the field (its delegate isn't set yet when focus moves).
    fn focused_node(&self, window: &NSWindow) -> Option<NodeId> {
        let responder = window.firstResponder()?;
        let views = self.ivars().views.borrow();
        let mut view: Option<Retained<NSView>> = responder.downcast::<NSView>().ok();
        while let Some(current) = view {
            if let Some(id) = views.get(&(&*current as *const NSView as usize)) {
                return Some(*id);
            }
            view = unsafe { current.superview() };
        }
        None
    }
}

pub(crate) struct ClosureIvars {
    handler: Box<dyn Fn(&AnyObject)>,
}

define_class!(
    /// A control target that runs a closure: how native renders and native
    /// views hear about their controls' actions.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = ClosureIvars]
    pub(crate) struct ClosureTarget;

    impl ClosureTarget {
        #[unsafe(method(fire:))]
        fn fire(&self, sender: &AnyObject) {
            (self.ivars().handler)(sender);
        }
    }

    unsafe impl NSObjectProtocol for ClosureTarget {}
);

impl ClosureTarget {
    pub(crate) fn new(mtm: MainThreadMarker, handler: impl Fn(&AnyObject) + 'static) -> Retained<ClosureTarget> {
        let this = ClosureTarget::alloc(mtm).set_ivars(ClosureIvars { handler: Box::new(handler) });
        unsafe { msg_send![super(this), init] }
    }
}

pub(crate) struct MenuOpenerIvars {
    on_open: RefCell<MenuOnOpen>,
    /// The target of its items, which only hold weak references to it.
    target: Retained<ClosureTarget>,
    /// What it holds, so the same entries aren't put in again while it's
    /// open.
    shown: RefCell<Vec<MenuEntry>>,
    /// Items at the start it leaves: a pull-down's title.
    keep: isize,
}

define_class!(
    /// The delegate of a context menu (or a pull-down's) built as it
    /// opens: AppKit asks it to fill the menu just before showing it
    /// (`menuNeedsUpdate:`), and it asks the app.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = MenuOpenerIvars]
    pub(crate) struct MenuOpener;

    unsafe impl NSObjectProtocol for MenuOpener {}

    unsafe impl NSMenuDelegate for MenuOpener {
        #[unsafe(method(menuNeedsUpdate:))]
        fn menu_needs_update(&self, menu: &NSMenu) {
            // Outside any core call: AppKit is handling a right-click or
            // a press.
            let entries = self.ivars().on_open.borrow().build();
            self.fill(menu, &entries);
        }
    }
);

impl MenuOpener {
    pub(crate) fn new(
        mtm: MainThreadMarker,
        on_open: MenuOnOpen,
        target: Retained<ClosureTarget>,
        keep: isize,
    ) -> Retained<MenuOpener> {
        let ivars = MenuOpenerIvars { on_open: RefCell::new(on_open), target, shown: RefCell::new(Vec::new()), keep };
        let this = MenuOpener::alloc(mtm).set_ivars(ivars);
        unsafe { msg_send![super(this), init] }
    }

    pub(crate) fn on_open(&self) -> MenuOnOpen {
        self.ivars().on_open.borrow().clone()
    }

    pub(crate) fn set(&self, on_open: MenuOnOpen) {
        *self.ivars().on_open.borrow_mut() = on_open;
    }

    /// Puts `entries` in `menu`, unless it holds them already.
    pub(crate) fn fill(&self, menu: &NSMenu, entries: &[MenuEntry]) {
        if *self.ivars().shown.borrow() == entries {
            return;
        }
        let keep = self.ivars().keep;
        while menu.numberOfItems() > keep {
            menu.removeItemAtIndex(keep);
        }
        let target = crate::services::ItemTarget { object: &self.ivars().target, action: sel!(fire:) };
        for item in crate::services::app_items(self.mtm(), entries, target) {
            menu.addItem(&item);
        }
        *self.ivars().shown.borrow_mut() = entries.to_vec();
    }

    /// Takes `menu`, which holds `entries` already, as its own.
    pub(crate) fn adopt(&self, menu: &NSMenu, entries: &[MenuEntry]) {
        menu.setDelegate(Some(ProtocolObject::from_ref(self)));
        *self.ivars().shown.borrow_mut() = entries.to_vec();
    }
}

pub(crate) struct HoverIvars {
    id: NodeId,
    events: EventSink,
}

define_class!(
    /// The owner of a node's tracking area: reports the pointer coming
    /// over the view and leaving. Tracking areas cover their view's
    /// visible rect, its subviews' too, so moving onto a child doesn't
    /// leave.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = HoverIvars]
    pub(crate) struct HoverTracker;

    impl HoverTracker {
        #[unsafe(method(mouseEntered:))]
        fn mouse_entered(&self, _event: &NSEvent) {
            self.ivars().events.emit(self.ivars().id, UiEvent::Hover(true));
        }

        #[unsafe(method(mouseExited:))]
        fn mouse_exited(&self, _event: &NSEvent) {
            self.ivars().events.emit(self.ivars().id, UiEvent::Hover(false));
        }
    }

    unsafe impl NSObjectProtocol for HoverTracker {}
);

impl HoverTracker {
    /// Tracks the pointer over `view` while the app is active, as AppKit's
    /// own controls track it for their hover looks.
    pub(crate) fn track(
        mtm: MainThreadMarker,
        view: &NSView,
        id: NodeId,
        events: EventSink,
    ) -> (Retained<HoverTracker>, Retained<NSTrackingArea>) {
        let this = HoverTracker::alloc(mtm).set_ivars(HoverIvars { id, events });
        let tracker: Retained<HoverTracker> = unsafe { msg_send![super(this), init] };
        let options = NSTrackingAreaOptions::MouseEnteredAndExited
            | NSTrackingAreaOptions::ActiveInActiveApp
            | NSTrackingAreaOptions::InVisibleRect;
        let area = unsafe {
            NSTrackingArea::initWithRect_options_owner_userInfo(
                NSTrackingArea::alloc(),
                zero_rect(),
                options,
                Some(&tracker),
                None,
            )
        };
        view.addTrackingArea(&area);
        (tracker, area)
    }

    /// What AppKit sends it when the pointer comes over its view
    /// (`entered`) or leaves.
    pub(crate) fn send(&self, view: &NSView, entered: bool) -> Option<()> {
        let window = view.window()?;
        let kind = if entered { NSEventType::MouseEntered } else { NSEventType::MouseExited };
        let event = unsafe {
            NSEvent::enterExitEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_trackingNumber_userData(
                kind,
                NSPoint::new(0.0, 0.0),
                NSEventModifierFlags::empty(),
                0.0,
                window.windowNumber(),
                None,
                0,
                0,
                std::ptr::null_mut(),
            )
        }?;
        let _: () = unsafe {
            if entered { msg_send![self, mouseEntered: &*event] } else { msg_send![self, mouseExited: &*event] }
        };
        Some(())
    }
}

pub(crate) struct ClickIvars {
    id: NodeId,
    events: EventSink,
    /// What a click reports: `Click` or `DoubleClick`.
    event: UiEvent,
}

define_class!(
    /// The target and delegate of a node's click or double-click
    /// recognizer: reports a click on the view, or on what's in it that
    /// isn't a control. A click on a control (a button or field) is left
    /// to it: a recognizer that took part in it kept the button from being
    /// pressed, even with `delaysPrimaryMouseButtonEvents` off (SourceGit's
    /// sidebar group buttons did nothing; a `swiftc` probe sending clicks
    /// with `sendEvent:` showed it).
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = ClickIvars]
    pub(crate) struct Clicker;

    impl Clicker {
        #[unsafe(method(clicked:))]
        fn clicked(&self, _recognizer: &NSClickGestureRecognizer) {
            self.fire();
        }
    }

    unsafe impl NSObjectProtocol for Clicker {}

    unsafe impl NSGestureRecognizerDelegate for Clicker {
        #[unsafe(method(gestureRecognizer:shouldAttemptToRecognizeWithEvent:))]
        fn should_attempt(&self, recognizer: &NSGestureRecognizer, event: &NSEvent) -> Bool {
            Bool::new(!on_control(recognizer, event))
        }
    }
);

/// Whether `event` lands on a control inside the recognizer's view.
fn on_control(recognizer: &NSGestureRecognizer, event: &NSEvent) -> bool {
    let Some(view) = recognizer.view() else { return false };
    let Some(superview) = (unsafe { view.superview() }) else { return false };
    let at = superview.convertPoint_fromView(event.locationInWindow(), None);
    let mut hit = view.hitTest(at);
    while let Some(v) = hit.filter(|v| **v != *view) {
        // A label is a text field too, one that takes no input.
        let label = v.downcast_ref::<NSTextField>().is_some_and(|f| !f.isEditable() && !f.isSelectable());
        if (v.isKindOfClass(NSControl::class()) && !label) || v.isKindOfClass(NSText::class()) {
            return true;
        }
        hit = unsafe { v.superview() };
    }
    false
}

impl Clicker {
    /// Recognizes clicks (`clicks` 1) or double clicks (2) on `view`, its
    /// subviews' too, without holding back the clicks its controls get.
    pub(crate) fn track(
        mtm: MainThreadMarker,
        view: &NSView,
        id: NodeId,
        events: EventSink,
        clicks: isize,
    ) -> (Retained<Clicker>, Retained<NSClickGestureRecognizer>) {
        let event = if clicks == 2 { UiEvent::DoubleClick } else { UiEvent::Click };
        let this = Clicker::alloc(mtm).set_ivars(ClickIvars { id, events, event });
        let target: Retained<Clicker> = unsafe { msg_send![super(this), init] };
        let recognizer = unsafe {
            NSClickGestureRecognizer::initWithTarget_action(
                NSClickGestureRecognizer::alloc(mtm),
                Some(&target),
                Some(sel!(clicked:)),
            )
        };
        recognizer.setNumberOfClicksRequired(clicks);
        recognizer.setDelaysPrimaryMouseButtonEvents(false);
        recognizer.setDelegate(Some(ProtocolObject::from_ref(&*target)));
        view.addGestureRecognizer(&recognizer);
        (target, recognizer)
    }

    /// What a recognized click reports, for `synthesize` too: AppKit
    /// can't be sent clicks without a window on screen.
    pub(crate) fn fire(&self) {
        self.ivars().events.emit(self.ivars().id, self.ivars().event.clone());
    }
}

pub(crate) struct DrawnIvars {
    id: NodeId,
    events: EventSink,
    drawing: RefCell<DisplayList>,
}

define_class!(
    /// A drawn custom widget: rasterizes the display list the core sends,
    /// and reports pointer events for the core to interpret.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = DrawnIvars]
    pub(crate) struct DrawnView;

    impl DrawnView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            crate::custom::rasterize(&self.ivars().drawing.borrow());
        }

        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&NSEvent>) -> bool {
            true
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            self.pointer(PointerKind::Down, event);
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, event: &NSEvent) {
            self.pointer(PointerKind::Up, event);
        }
    }
);

impl DrawnView {
    pub(crate) fn new(mtm: MainThreadMarker, id: NodeId, events: EventSink) -> Retained<DrawnView> {
        let this =
            DrawnView::alloc(mtm).set_ivars(DrawnIvars { id, events, drawing: RefCell::new(DisplayList::default()) });
        unsafe { msg_send![super(this), initWithFrame: zero_rect()] }
    }

    pub(crate) fn drawing(&self) -> DisplayList {
        self.ivars().drawing.borrow().clone()
    }

    pub(crate) fn set_drawing(&self, drawing: DisplayList) {
        *self.ivars().drawing.borrow_mut() = drawing;
        self.setNeedsDisplay(true);
    }

    fn pointer(&self, kind: PointerKind, event: &NSEvent) {
        let p = self.convertPoint_fromView(event.locationInWindow(), None);
        let position = Point::new(p.x as f32, p.y as f32);
        self.ivars().events.emit(self.ivars().id, UiEvent::Pointer(PointerEvent { kind, position }));
    }
}

/// Zooms a window, or un-zooms it. `zoom:` only nudges one without the
/// resizable style, so it has it meanwhile.
fn toggle_zoom(window: &NSWindow) {
    let mask = window.styleMask();
    let fixed = !mask.contains(NSWindowStyleMask::Resizable);
    if fixed {
        window.setStyleMask(mask | NSWindowStyleMask::Resizable);
    }
    window.zoom(None);
    if fixed {
        window.setStyleMask(mask);
    }
}
