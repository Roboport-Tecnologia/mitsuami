//! Scroll views: a host of ours with the window's own scroll bars,
//! holding the content's window, which it moves as it scrolls. The core
//! frames the content in content coordinates; the host places it at that
//! frame less the offset.

use mitsuami_core::{Insets, NodeId, Point, Rect, ScrollAxes, UiEvent};

use crate::bindings as w;
use crate::registry::{Shared, pixels, scale};

/// A scroll view's state, which its procedure needs.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Scroll {
    pub hwnd: isize,
    pub content: isize,
    /// The content's frame, in points, from the viewport's top left.
    pub frame: Rect,
    pub offset: Point,
    pub axes: ScrollAxes,
    pub bars: bool,
    pub insets: Insets,
}

impl Scroll {
    pub(crate) fn new(hwnd: w::HWND) -> Scroll {
        Scroll {
            hwnd: hwnd as isize,
            content: 0,
            frame: Rect::ZERO,
            offset: Point::ZERO,
            axes: ScrollAxes::Vertical,
            bars: true,
            insets: Insets::ZERO,
        }
    }
}

const SB_LINEUP: u32 = 0;
const SB_LINEDOWN: u32 = 1;
const SB_PAGEUP: u32 = 2;
const SB_PAGEDOWN: u32 = 3;
const SB_THUMBTRACK: u32 = 5;
const SB_TOP: u32 = 6;
const SB_BOTTOM: u32 = 7;
/// How far a scroll bar's arrows and a wheel's line go, in points.
const LINE: f32 = 16.0;

fn viewport(hwnd: w::HWND) -> (i32, i32) {
    let mut client = w::RECT::default();
    unsafe { _ = w::GetClientRect(hwnd, &mut client) };
    (client.right, client.bottom)
}

/// Where the viewport would be with every bar it may show shown: the
/// system's bars at its DPI, on the axes it scrolls. Rounded as the
/// insets `update` reports are, so the two agree when they show.
pub(crate) fn bar_room(shared: &Shared, id: NodeId) -> Insets {
    let Some(scroll) = shared.scrolls.borrow().get(&id).copied().filter(|s| s.bars) else { return Insets::ZERO };
    let hwnd = scroll.hwnd as w::HWND;
    let dpi = unsafe { w::GetDpiForWindow(hwnd) }.max(96);
    let s = scale(hwnd);
    let bar = |metric, shown: bool| match shown {
        true => (unsafe { w::GetSystemMetricsForDpi(metric, dpi) }) as f32 / s,
        false => 0.0,
    };
    Insets::new(0.0, bar(w::SM_CXVSCROLL, scroll.axes.vertical()), bar(w::SM_CYHSCROLL, scroll.axes.horizontal()), 0.0)
}

/// Shows the bars the content needs, keeps the offset in range, places the
/// content, and reports what changed: the viewport's insets, the offset.
pub(crate) fn update(shared: &Shared, id: NodeId) {
    let Some(mut scroll) = shared.scrolls.borrow().get(&id).copied() else { return };
    let hwnd = scroll.hwnd as w::HWND;
    let s = scale(hwnd);
    let (content_w, content_h) = (pixels(scroll.frame.max_x(), s), pixels(scroll.frame.max_y(), s));
    // A bar takes room from the other axis: twice settles it.
    for _ in 0..2 {
        let (view_w, view_h) = viewport(hwnd);
        let vertical = scroll.bars && scroll.axes.vertical() && content_h > view_h;
        let horizontal = scroll.bars && scroll.axes.horizontal() && content_w > view_w;
        unsafe {
            _ = w::ShowScrollBar(hwnd, w::SB_VERT, vertical.into());
            _ = w::ShowScrollBar(hwnd, w::SB_HORZ, horizontal.into());
        }
    }
    let (view_w, view_h) = viewport(hwnd);
    let max = Point::new(
        if scroll.axes.horizontal() { ((content_w - view_w).max(0)) as f32 / s } else { 0.0 },
        if scroll.axes.vertical() { ((content_h - view_h).max(0)) as f32 / s } else { 0.0 },
    );
    let offset = Point::new(scroll.offset.x.clamp(0.0, max.x), scroll.offset.y.clamp(0.0, max.y));
    if scroll.bars {
        set_bar(hwnd, w::SB_VERT, content_h, view_h, pixels(offset.y, s));
        set_bar(hwnd, w::SB_HORZ, content_w, view_w, pixels(offset.x, s));
    }
    let mut window = w::RECT::default();
    unsafe { _ = w::GetWindowRect(hwnd, &mut window) };
    let insets = Insets::new(
        0.0,
        (window.right - window.left - view_w) as f32 / s,
        (window.bottom - window.top - view_h) as f32 / s,
        0.0,
    );
    let moved = offset != scroll.offset;
    scroll.offset = offset;
    let insets_changed = insets != scroll.insets;
    scroll.insets = insets;
    shared.scrolls.borrow_mut().insert(id, scroll);
    place_content(&scroll);
    if insets_changed {
        shared.emit(id, UiEvent::ViewportInsets(insets));
    }
    if moved {
        shared.emit(id, UiEvent::Scrolled(offset));
    }
}

fn set_bar(hwnd: w::HWND, bar: i32, content: i32, view: i32, pos: i32) {
    let info = w::SCROLLINFO {
        cbSize: size_of::<w::SCROLLINFO>() as u32,
        fMask: (w::SIF_RANGE | w::SIF_PAGE | w::SIF_POS) as u32,
        nMin: 0,
        nMax: (content - 1).max(0),
        nPage: view.max(0) as u32,
        nPos: pos,
        nTrackPos: 0,
    };
    unsafe { w::SetScrollInfo(hwnd, bar, &info, true.into()) };
}

/// The content where its frame is, less the offset.
fn place_content(scroll: &Scroll) {
    let content = scroll.content as w::HWND;
    if content.is_null() {
        return;
    }
    let s = scale(scroll.hwnd as w::HWND);
    let frame = scroll.frame;
    let (left, top) = (pixels(frame.x() - scroll.offset.x, s), pixels(frame.y() - scroll.offset.y, s));
    let (right, bottom) = (pixels(frame.max_x() - scroll.offset.x, s), pixels(frame.max_y() - scroll.offset.y, s));
    unsafe {
        _ = w::SetWindowPos(
            content,
            std::ptr::null_mut(),
            left,
            top,
            right - left,
            bottom - top,
            (w::SWP_NOZORDER | w::SWP_NOACTIVATE) as u32,
        );
    }
}

/// Scrolls to this offset (clamped), as the user or `ScrollTo` does, and
/// reports it.
pub(crate) fn scroll_to(shared: &Shared, id: NodeId, offset: Point, always: bool) {
    let before = {
        let mut scrolls = shared.scrolls.borrow_mut();
        let Some(scroll) = scrolls.get_mut(&id) else { return };
        std::mem::replace(&mut scroll.offset, offset)
    };
    // `update` reports an offset that moved from the one set: compare
    // with the one before.
    update(shared, id);
    let Some(now) = shared.scrolls.borrow().get(&id).map(|s| s.offset) else { return };
    let reported = now != offset;
    if !reported && (always || now != before) {
        shared.emit(id, UiEvent::Scrolled(now));
    }
}

pub(crate) fn scroll_by(shared: &Shared, id: NodeId, dx: f32, dy: f32) {
    let Some(scroll) = shared.scrolls.borrow().get(&id).copied() else { return };
    let (dx, dy) = if scroll.axes == ScrollAxes::Horizontal && dx == 0.0 { (dy, 0.0) } else { (dx, dy) };
    scroll_to(shared, id, Point::new(scroll.offset.x + dx, scroll.offset.y + dy), false);
}

/// A scroll bar's own message: its arrows, its page areas, its thumb.
pub(crate) fn scrolled(shared: &Shared, id: NodeId, vertical: bool, code: u32) {
    let Some(scroll) = shared.scrolls.borrow().get(&id).copied() else { return };
    let hwnd = scroll.hwnd as w::HWND;
    let s = scale(hwnd);
    let (view_w, view_h) = viewport(hwnd);
    let page = (if vertical { view_h } else { view_w }) as f32 / s;
    let now = if vertical { scroll.offset.y } else { scroll.offset.x };
    let to = match code {
        SB_LINEUP => now - LINE,
        SB_LINEDOWN => now + LINE,
        SB_PAGEUP => now - page,
        SB_PAGEDOWN => now + page,
        SB_TOP => 0.0,
        SB_BOTTOM => f32::MAX,
        SB_THUMBTRACK => {
            let mut info = w::SCROLLINFO {
                cbSize: size_of::<w::SCROLLINFO>() as u32,
                fMask: w::SIF_TRACKPOS as u32,
                ..Default::default()
            };
            let bar = if vertical { w::SB_VERT } else { w::SB_HORZ };
            unsafe { _ = w::GetScrollInfo(hwnd, bar, &mut info) };
            info.nTrackPos as f32 / s
        }
        _ => return,
    };
    let offset = if vertical { Point::new(scroll.offset.x, to) } else { Point::new(to, scroll.offset.y) };
    scroll_to(shared, id, offset, false);
}

/// A wheel's notches, `WHEEL_DELTA` each: the user's lines each.
pub(crate) fn wheel(shared: &Shared, id: NodeId, delta: i16, horizontal: bool) {
    let mut lines = 3u32;
    unsafe {
        _ = w::SystemParametersInfoW(w::SPI_GETWHEELSCROLLLINES as u32, 0, (&mut lines as *mut u32).cast(), 0);
    }
    let notches = f32::from(delta) / 120.0;
    let by = notches * lines as f32 * LINE;
    if horizontal {
        scroll_by(shared, id, by, 0.0);
    } else {
        scroll_by(shared, id, 0.0, -by);
    }
}
