//! Measuring controls: their ideal sizes where they have one, else Windows'
//! layout guidelines, in dialog units of the control's font.

use mitsuami_core::{AvailableSpace, MeasureRequest, NodeId, Orientation, Prop, Size, WidgetKind, find_prop};

use super::{Node, State, window_text};
use crate::bindings as w;
use crate::registry::{BS_AUTO3STATE, BS_TYPEMASK, scale};

const BCM_GETIDEALSIZE: u32 = 0x1601;
const CB_GETCOUNT: u32 = 0x146;
const CB_GETLBTEXT: u32 = 0x148;
const CB_GETLBTEXTLEN: u32 = 0x149;

/// Runs `f` with a DC that has the control's font.
pub(crate) fn with_dc<T>(hwnd: w::HWND, f: impl FnOnce(w::HDC) -> T) -> T {
    unsafe {
        let dc = w::GetDC(hwnd);
        let font = w::SendMessageW(hwnd, w::WM_GETFONT as u32, 0, 0);
        let old = w::SelectObject(dc, font as w::HGDIOBJ);
        let result = f(dc);
        w::SelectObject(dc, old);
        w::ReleaseDC(hwnd, dc);
        result
    }
}

/// Dialog base units: the average character width and the line height,
/// which Windows' layout guidelines measure controls in (dialog units:
/// a quarter of the one, an eighth of the other).
fn base_units(dc: w::HDC) -> Dlu {
    const ALPHABET: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
    unsafe {
        let mut metrics = w::TEXTMETRICW::default();
        _ = w::GetTextMetricsW(dc, &mut metrics);
        let text: Vec<u16> = ALPHABET.encode_utf16().collect();
        let mut size = w::SIZE::default();
        _ = w::GetTextExtentPoint32W(dc, windows_core::PCWSTR(text.as_ptr()), text.len() as i32, &mut size);
        Dlu((size.cx / 26 + 1) / 2, metrics.tmHeight)
    }
}

pub(crate) struct Dlu(i32, i32);

impl Dlu {
    fn x(&self, n: i32) -> i32 {
        (n * self.0 + 2) / 4
    }
    fn y(&self, n: i32) -> i32 {
        (n * self.1 + 4) / 8
    }
}

pub(crate) fn text_width(dc: w::HDC, text: &str) -> i32 {
    let text: Vec<u16> = text.encode_utf16().collect();
    let mut size = w::SIZE::default();
    unsafe { _ = w::GetTextExtentPoint32W(dc, windows_core::PCWSTR(text.as_ptr()), text.len() as i32, &mut size) };
    size.cx
}

fn ideal_size(hwnd: w::HWND) -> w::SIZE {
    let mut size = w::SIZE::default();
    unsafe { w::SendMessageW(hwnd, BCM_GETIDEALSIZE, 0, (&mut size as *mut w::SIZE) as isize) };
    size
}

thread_local! {
    /// A two-state checkbox out of sight, to measure three-state ones by.
    static PROBE: std::cell::Cell<w::HWND> = const { std::cell::Cell::new(std::ptr::null_mut()) };
}

/// A checkbox's ideal size. `BCM_GETIDEALSIZE` has none for a three-state
/// one (mixed), which is as large as a two-state one with its text.
fn checkbox_size(hwnd: w::HWND) -> w::SIZE {
    if super::style(hwnd) & BS_TYPEMASK != BS_AUTO3STATE {
        return ideal_size(hwnd);
    }
    let probe = PROBE.get();
    let probe = if probe.is_null() {
        let probe = super::apply::create_control(WidgetKind::Checkbox);
        unsafe { _ = w::ShowWindow(probe, w::SW_HIDE) };
        PROBE.set(probe);
        probe
    } else {
        probe
    };
    unsafe {
        let font = w::SendMessageW(hwnd, w::WM_GETFONT as u32, 0, 0);
        w::SendMessageW(probe, w::WM_SETFONT as u32, font as usize, 0);
    }
    super::set_window_text(probe, &window_text(hwnd));
    ideal_size(probe)
}

pub(crate) fn combo_options(hwnd: w::HWND) -> Vec<String> {
    let count = unsafe { w::SendMessageW(hwnd, CB_GETCOUNT, 0, 0) }.max(0) as usize;
    (0..count)
        .map(|i| unsafe {
            let len = w::SendMessageW(hwnd, CB_GETLBTEXTLEN, i, 0).max(0) as usize;
            let mut buffer = vec![0u16; len + 1];
            w::SendMessageW(hwnd, CB_GETLBTEXT, i, buffer.as_mut_ptr() as isize);
            String::from_utf16_lossy(&buffer[..len])
        })
        .collect()
}

impl State {
    pub(crate) fn measure(&self, id: NodeId, request: MeasureRequest) -> Size {
        let known = |natural: Size| {
            Size::new(request.known_width.unwrap_or(natural.width), request.known_height.unwrap_or(natural.height))
        };
        let Some(node) = self.nodes.get(&id) else { return known(Size::ZERO) };
        // A list as high as its rows, and as wide as nothing.
        if matches!(node.kind, WidgetKind::List | WidgetKind::Table) {
            let natural = self.shared.lists.borrow().get(&id).map_or(0.0, |l| l.natural.max(0.0));
            let mut window = w::RECT::default();
            let mut client = w::RECT::default();
            unsafe {
                _ = w::GetWindowRect(node.hwnd, &mut window);
                _ = w::GetClientRect(node.hwnd, &mut client);
            }
            let border = ((window.bottom - window.top) - client.bottom).max(0) as f32 / scale(node.hwnd);
            return known(Size::new(0.0, (natural + border).ceil()));
        }
        // A group empty: its insets, and at least its heading.
        if node.kind == WidgetKind::Group {
            let titled = !super::window_text(node.inner).is_empty();
            let insets = group_insets(unsafe { w::GetDpiForWindow(node.inner) }.max(96), titled);
            let s = scale(node.hwnd);
            let heading = with_dc(node.inner, |dc| text_width(dc, &super::window_text(node.inner))) as f32 / s;
            let width = (insets.left + insets.right).max(heading + insets.left * 2.0);
            return known(Size::new(width.ceil(), (insets.top + insets.bottom).ceil()));
        }
        if !node.is_control() {
            return known(Size::ZERO);
        }
        let s = scale(node.hwnd);
        let (width, height) = with_dc(node.inner, |dc| measure_control(node, &request, dc, s));
        known(Size::new((width as f32 / s).ceil(), (height as f32 / s).ceil()))
    }
}

/// A control's natural size in pixels.
fn measure_control(node: &Node, request: &MeasureRequest, dc: w::HDC, s: f32) -> (i32, i32) {
    let hwnd = node.hwnd;
    let dlu = base_units(dc);
    // Text boxes' and buttons' height: the font's and 7 pixels, scaled, as
    // Windows' own are (23 for Segoe UI 9 point at 96 DPI). An edit control
    // draws its line at its top, so more would all be below the text.
    let control_height = {
        let mut metrics = w::TEXTMETRICW::default();
        unsafe { _ = w::GetTextMetricsW(dc, &mut metrics) };
        metrics.tmHeight + (7.0 * s).round() as i32
    };
    match node.kind {
        WidgetKind::Text => {
            let text = find_prop!(node.props, Text).unwrap_or_default();
            let wrap = request.known_width.or(match request.available_width {
                AvailableSpace::Definite(w) => Some(w),
                AvailableSpace::MinContent => Some(0.0),
                AvailableSpace::MaxContent => None,
            });
            let line = {
                let mut metrics = w::TEXTMETRICW::default();
                unsafe { _ = w::GetTextMetricsW(dc, &mut metrics) };
                metrics.tmHeight
            };
            if text.is_empty() {
                return (0, line);
            }
            let buffer: Vec<u16> = text.encode_utf16().collect();
            let mut rect =
                w::RECT { right: wrap.map_or(i32::MAX / 2, |w| ((w * s).floor() as i32).max(1)), ..Default::default() };
            let mut flags = (w::DT_CALCRECT | w::DT_NOPREFIX | w::DT_EXPANDTABS) as u32;
            if wrap.is_some() {
                flags |= w::DT_WORDBREAK as u32;
            }
            unsafe { w::DrawTextW(dc, windows_core::PCWSTR(buffer.as_ptr()), buffer.len() as i32, &mut rect, flags) };
            let lines = find_prop!(node.props, MaxLines).flatten();
            let height = lines.map_or(rect.bottom, |n| rect.bottom.min(n as i32 * line));
            (rect.right, height)
        }
        // Windows' guidelines: buttons at least 50 dialog units wide and as
        // high as a text box, check boxes 10 units high, sliders 15,
        // drop-down lists as their font makes them, progress bars 8.
        // An icon alone: a square as high as a button, round its glyph.
        WidgetKind::Button
            if find_prop!(node.props, IconOnly) == Some(true)
                && find_prop!(node.props, Icon).is_some_and(|i| !i.is_empty()) =>
        {
            let height = control_height;
            let width = ((16.0 * s).round() as i32 + dlu.x(6)).max(height);
            (width, height)
        }
        WidgetKind::Button | WidgetKind::MenuButton => {
            let ideal = ideal_size(hwnd);
            (ideal.cx.max(dlu.x(50)), ideal.cy.max(control_height))
        }
        // Without a caption, just the box: the check glyph's width, which
        // `BCM_GETIDEALSIZE` doesn't give for an empty one.
        WidgetKind::Checkbox | WidgetKind::Switch => {
            let ideal = checkbox_size(hwnd);
            let width = if window_text(hwnd).is_empty() {
                unsafe { w::GetSystemMetricsForDpi(w::SM_CXMENUCHECK, w::GetDpiForWindow(hwnd)) }
            } else {
                ideal.cx
            };
            (width, ideal.cy.max(dlu.y(10)))
        }
        WidgetKind::Slider => match find_prop!(node.props, Orientation).unwrap_or_default() {
            Orientation::Horizontal => (dlu.x(107), dlu.y(15)),
            Orientation::Vertical => (dlu.y(15), dlu.x(107)),
        },
        // As wide as its widest option, and its button.
        WidgetKind::Select => {
            let widest = combo_options(hwnd).iter().map(|o| text_width(dc, o)).max().unwrap_or(0);
            let dpi = unsafe { w::GetDpiForWindow(hwnd) };
            let chrome = unsafe {
                w::GetSystemMetricsForDpi(w::SM_CXVSCROLL, dpi) + 4 * w::GetSystemMetricsForDpi(w::SM_CXEDGE, dpi)
            } + dlu.x(4);
            (widest + chrome, node.field.0)
        }
        WidgetKind::Progress => (dlu.x(107), dlu.y(8)),
        // A marquee bar, smaller than a progress bar.
        WidgetKind::Spinner => (dlu.x(40), dlu.y(8)),
        // An etched line, two pixels across and nothing along.
        WidgetKind::Separator => {
            if find_prop!(node.props, Orientation).is_some_and(|o| o.vertical()) {
                (2, 0)
            } else {
                (0, 2)
            }
        }
        // A square of its size, 16 points unless the app chose.
        WidgetKind::Icon => {
            let side = (find_prop!(node.props, IconSize).unwrap_or(16.0) * s).round() as i32;
            (side, side)
        }
        // Its pixels at their scale; nothing for none.
        WidgetKind::Image => match find_prop!(node.props, Image) {
            Some(mitsuami_core::ImageSource::Pixels(pixels)) => {
                let size = pixels.size();
                ((size.width * s).round() as i32, (size.height * s).round() as i32)
            }
            _ => (0, 0),
        },
        // A width as the other platforms' fields have, which no guideline
        // sets.
        WidgetKind::TextInput | WidgetKind::PasswordInput => ((200.0 * s).round() as i32, control_height),
        // Its lines in its font, inside the border and the edit control's
        // own margins.
        WidgetKind::TextArea => {
            let lines = find_prop!(node.props, Lines).unwrap_or(1).max(1) as i32;
            let mut metrics = w::TEXTMETRICW::default();
            unsafe { _ = w::GetTextMetricsW(dc, &mut metrics) };
            let dpi = unsafe { w::GetDpiForWindow(hwnd) };
            let border = 2 * unsafe { w::GetSystemMetricsForDpi(w::SM_CYEDGE, dpi) };
            ((200.0 * s).round() as i32, lines * metrics.tmHeight + border + dlu.y(2))
        }
        // As wide as its widest number, with its arrows.
        WidgetKind::NumberInput => {
            let (min, max) = node
                .props
                .iter()
                .find_map(|p| match p {
                    Prop::Range { min, max } => Some((*min, *max)),
                    _ => None,
                })
                .unwrap_or((0.0, 100.0));
            let widest = [min, max].iter().map(|n| text_width(dc, &format!("{}", n.round()))).max().unwrap_or(0);
            let dpi = unsafe { w::GetDpiForWindow(hwnd) };
            let arrows = unsafe { w::GetSystemMetricsForDpi(w::SM_CXVSCROLL, dpi) } + 2;
            let border = 2 * unsafe { w::GetSystemMetricsForDpi(w::SM_CXEDGE, dpi) };
            ((widest + dlu.x(8) + border + arrows).max(dlu.x(50)), control_height)
        }
        _ => (0, 0),
    }
}

/// Where a group box puts its content, in points: Windows' guidelines'
/// margins in a group box, in dialog units of the message font (11 from
/// the top under a heading, 7 without; 6 at the sides and 7 at the
/// bottom).
pub(crate) fn group_insets(dpi: u32, titled: bool) -> mitsuami_core::Insets {
    let dlu = message_units(dpi);
    let s = dpi as f32 / 96.0;
    let top = if titled { dlu.y(11) } else { dlu.y(7) };
    mitsuami_core::Insets::new(top as f32 / s, dlu.x(6) as f32 / s, dlu.y(7) as f32 / s, dlu.x(6) as f32 / s)
}

/// The message font's dialog base units at `dpi`.
fn message_units(dpi: u32) -> Dlu {
    let mut metrics = w::NONCLIENTMETRICSW { cbSize: size_of::<w::NONCLIENTMETRICSW>() as u32, ..Default::default() };
    unsafe {
        _ = w::SystemParametersInfoForDpi(
            w::SPI_GETNONCLIENTMETRICS as u32,
            metrics.cbSize,
            (&mut metrics as *mut w::NONCLIENTMETRICSW).cast(),
            0,
            dpi,
        );
        let font = w::CreateFontIndirectW(&metrics.lfMessageFont);
        let dc = w::GetDC(std::ptr::null_mut());
        let old = w::SelectObject(dc, font as w::HGDIOBJ);
        let dlu = base_units(dc);
        w::SelectObject(dc, old);
        w::ReleaseDC(std::ptr::null_mut(), dc);
        _ = w::DeleteObject(font as w::HGDIOBJ);
        dlu
    }
}
