//! Text fields (`EDIT`s) and number inputs (an `EDIT` with an up-down
//! control as its buddy, in a host of ours).

use mitsuami_core::{EventValue, NodeId, Prop, UiEvent, WidgetKind, find_prop};
use windows_core::PCWSTR;

use super::{State, set_style, set_window_text, style, window_text};
use crate::bindings as w;
use crate::registry::Shared;
use crate::runtime::{self, pcwstr, wide};

const ES_MULTILINE: u32 = 0x4;
const ES_PASSWORD: u32 = 0x20;
const ES_AUTOVSCROLL: u32 = 0x40;
const ES_AUTOHSCROLL: u32 = 0x80;
pub(crate) const ES_READONLY: u32 = 0x800;
const ES_WANTRETURN: u32 = 0x1000;
const WS_HSCROLL: u32 = 0x0010_0000;
const WS_EX_CLIENTEDGE: u32 = 0x200;
const EM_GETSEL: u32 = 0xB0;
pub(crate) const EM_SETSEL: u32 = 0xB1;
const EM_SETREADONLY: u32 = 0xCF;
const EM_SETCUEBANNER: u32 = 0x1501;
const UDS_WRAP: u32 = 0x1;
const UDS_SETBUDDYINT: u32 = 0x2;
const UDS_ALIGNRIGHT: u32 = 0x4;
const UDS_ARROWKEYS: u32 = 0x20;
const UDS_NOTHOUSANDS: u32 = 0x80;
const UDM_SETBUDDY: u32 = 0x469;
const UDM_SETACCEL: u32 = 0x46B;
const UDM_SETRANGE32: u32 = 0x46F;
const UDM_GETRANGE32: u32 = 0x470;
const UDM_SETPOS32: u32 = 0x471;
const UDM_GETPOS32: u32 = 0x472;

/// What a number input's procedures need: its field and arrows, and the
/// value last reported or set.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Number {
    pub edit: isize,
    pub arrows: isize,
    pub last: i32,
}

pub(crate) fn is_text(kind: WidgetKind) -> bool {
    matches!(kind, WidgetKind::TextInput | WidgetKind::PasswordInput | WidgetKind::TextArea)
}

/// A text field, out of any tree for now. A text area wraps unless its
/// first props say not: an edit control's wrapping is fixed when it's
/// made.
pub(crate) fn create_text(kind: WidgetKind, props: &[Prop]) -> w::HWND {
    let mut bits = w::WS_TABSTOP as u32;
    match kind {
        WidgetKind::TextArea => {
            bits |= ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN | w::WS_VSCROLL as u32;
            if find_prop!(props, LineWrap) == Some(false) {
                bits |= ES_AUTOHSCROLL | WS_HSCROLL;
            }
        }
        WidgetKind::PasswordInput => bits |= ES_AUTOHSCROLL | ES_PASSWORD,
        _ => bits |= ES_AUTOHSCROLL,
    }
    create("EDIT", bits, WS_EX_CLIENTEDGE, runtime::parking())
}

/// A number input: a host holding its field and, as the field's buddy,
/// its arrows. Returns the host and the field.
pub(crate) fn create_number(shared: &Shared, id: NodeId) -> (w::HWND, w::HWND) {
    let host = super::apply::create_control(WidgetKind::Container);
    let edit = create("EDIT", w::WS_TABSTOP as u32 | ES_AUTOHSCROLL, WS_EX_CLIENTEDGE, host);
    let arrows = create("msctls_updown32", UDS_SETBUDDYINT | UDS_ALIGNRIGHT | UDS_ARROWKEYS | UDS_NOTHOUSANDS, 0, host);
    unsafe {
        w::SendMessageW(arrows, UDM_SETBUDDY, edit as usize, 0);
        w::SendMessageW(arrows, UDM_SETRANGE32, 0, 100);
        w::SendMessageW(arrows, UDM_SETPOS32, 0, 0);
    }
    shared.numbers.borrow_mut().insert(id, Number { edit: edit as isize, arrows: arrows as isize, last: 0 });
    (host, edit)
}

fn create(class: &str, bits: u32, ex: u32, parent: w::HWND) -> w::HWND {
    let class = wide(class);
    unsafe {
        w::CreateWindowExW(
            ex,
            pcwstr(&class),
            PCWSTR::null(),
            (w::WS_CHILD | w::WS_VISIBLE | w::WS_CLIPSIBLINGS) as u32 | bits,
            0,
            0,
            0,
            0,
            parent,
            std::ptr::null_mut(),
            runtime::module(),
            std::ptr::null(),
        )
    }
}

/// The text a field shows, its lines ending in `\n`.
pub(crate) fn field_text(hwnd: w::HWND, kind: WidgetKind) -> String {
    let text = window_text(hwnd);
    if kind == WidgetKind::TextArea { text.replace("\r\n", "\n") } else { text }
}

/// A text in an edit control: a text area's lines end in `\r\n`.
fn control_text(text: &str, kind: WidgetKind) -> String {
    if kind == WidgetKind::TextArea { text.replace("\r\n", "\n").replace('\n', "\r\n") } else { text.to_owned() }
}

/// Characters of a field's text as the edit control's units: UTF-16, and
/// two for a text area's line ends.
fn units(text: &str, chars: usize, kind: WidgetKind) -> usize {
    text.chars().take(chars).map(|c| if c == '\n' && kind == WidgetKind::TextArea { 2 } else { c.len_utf16() }).sum()
}

/// The edit control's units back as characters.
fn chars(text: &str, units: usize, kind: WidgetKind) -> usize {
    let mut seen = 0;
    for (i, c) in text.chars().enumerate() {
        if seen >= units {
            return i;
        }
        seen += if c == '\n' && kind == WidgetKind::TextArea { 2 } else { c.len_utf16() };
    }
    text.chars().count()
}

/// Sets the field's text without reporting it.
pub(crate) fn set_text(shared: &Shared, hwnd: w::HWND, kind: WidgetKind, text: &str) {
    if field_text(hwnd, kind) == text.replace("\r\n", "\n") {
        return;
    }
    // New text scrolls an edit control back to its top: a text area keeps
    // the line it showed first.
    let first = (kind == WidgetKind::TextArea).then(|| unsafe { w::SendMessageW(hwnd, EM_GETFIRSTVISIBLELINE, 0, 0) });
    let muted = shared.muted.replace(true);
    set_window_text(hwnd, &control_text(text, kind));
    shared.muted.set(muted);
    if let Some(first) = first.filter(|first| *first > 0) {
        unsafe { w::SendMessageW(hwnd, EM_LINESCROLL, 0, first) };
    }
}

/// The selection, in characters, as `start..end`.
pub(crate) fn selection(hwnd: w::HWND, kind: WidgetKind) -> std::ops::Range<usize> {
    let (mut start, mut end) = (0u32, 0u32);
    unsafe { w::SendMessageW(hwnd, EM_GETSEL, &mut start as *mut u32 as usize, &mut end as *mut u32 as isize) };
    let text = field_text(hwnd, kind);
    chars(&text, start as usize, kind)..chars(&text, end as usize, kind)
}

/// Selects these characters.
pub(crate) fn select(hwnd: w::HWND, kind: WidgetKind, range: std::ops::Range<usize>) {
    let text = field_text(hwnd, kind);
    let (start, end) = (units(&text, range.start, kind), units(&text, range.end, kind));
    unsafe { w::SendMessageW(hwnd, EM_SETSEL, start, end as isize) };
}

/// The caret at the end, as typing into a field that wasn't focused puts
/// it (focusing an edit control selects all of it).
pub(crate) fn caret_to_end(hwnd: w::HWND) {
    let len = unsafe { w::GetWindowTextLengthW(hwnd) } as usize;
    unsafe { w::SendMessageW(hwnd, EM_SETSEL, len, len as isize) };
}

impl State {
    /// A text field's or number input's prop; false if it isn't one of
    /// theirs.
    pub(crate) fn set_field_prop(&mut self, id: NodeId, prop: &Prop) -> bool {
        let node = &self.nodes[&id];
        let (kind, inner) = (node.kind, node.inner);
        match (prop, kind) {
            // A log keeps its last line in view while it shows it.
            (Prop::Value(text), kind) if is_text(kind) => {
                let follows = kind == WidgetKind::TextArea && find_prop!(node.props, FollowsEnd) == Some(true);
                let follow = follows && at_end(inner);
                set_text(&self.shared, inner, kind, text);
                if follow {
                    scroll_to_end(inner);
                }
            }
            (Prop::FollowsEnd(true), WidgetKind::TextArea) => scroll_to_end(inner),
            // A disabled text area shows no selection: it collapses to its
            // start.
            (Prop::Enabled(on), WidgetKind::TextArea) => unsafe {
                if !*on {
                    let (mut start, mut end) = (0u32, 0u32);
                    w::SendMessageW(inner, EM_GETSEL, &mut start as *mut u32 as usize, &mut end as *mut u32 as isize);
                    w::SendMessageW(inner, EM_SETSEL, start as usize, start as isize);
                }
                _ = w::EnableWindow(inner, (*on).into());
            },
            // Edit controls show a cue banner on one line only.
            (Prop::Placeholder(text), WidgetKind::TextInput | WidgetKind::PasswordInput) => {
                let text = wide(text);
                unsafe { w::SendMessageW(inner, EM_SETCUEBANNER, 0, text.as_ptr() as isize) };
            }
            (Prop::ReadOnly(on), WidgetKind::TextInput | WidgetKind::TextArea) => unsafe {
                w::SendMessageW(inner, EM_SETREADONLY, *on as usize, 0);
            },
            (Prop::Enabled(on), WidgetKind::NumberInput) => {
                if let Some(number) = self.shared.numbers.borrow().get(&id) {
                    unsafe {
                        _ = w::EnableWindow(number.edit as w::HWND, (*on).into());
                        _ = w::EnableWindow(number.arrows as w::HWND, (*on).into());
                    }
                }
            }
            (Prop::Range { min, max }, WidgetKind::NumberInput) => {
                let arrows = self.arrows(id);
                let (min, max) = (min.round() as i32, max.round() as i32);
                unsafe { w::SendMessageW(arrows, UDM_SETRANGE32, min as usize, max as isize) };
            }
            (Prop::Number(value), WidgetKind::NumberInput) => {
                let value = value.round() as i32;
                let arrows = self.arrows(id);
                let muted = self.shared.muted.replace(true);
                unsafe { w::SendMessageW(arrows, UDM_SETPOS32, 0, value as isize) };
                self.shared.muted.set(muted);
                if let Some(number) = self.shared.numbers.borrow_mut().get_mut(&id) {
                    number.last = value;
                }
            }
            // What one press of an arrow adds, from the start.
            (Prop::Step(step), WidgetKind::NumberInput) => {
                let accel = w::UDACCEL { nSec: 0, nInc: step.unwrap_or(1.0).round().max(1.0) as u32 };
                unsafe { w::SendMessageW(self.arrows(id), UDM_SETACCEL, 1, &accel as *const w::UDACCEL as isize) };
            }
            (Prop::WrapAround(on), WidgetKind::NumberInput) => {
                set_style(self.arrows(id), UDS_WRAP, if *on { UDS_WRAP } else { 0 });
            }
            _ => return false,
        }
        true
    }

    fn arrows(&self, id: NodeId) -> w::HWND {
        self.shared.numbers.borrow().get(&id).map_or(std::ptr::null_mut(), |n| n.arrows as w::HWND)
    }

    /// A number input's field and arrows at its frame: the arrows at its
    /// end, as wide as a scroll bar.
    pub(crate) fn place_number(&self, id: NodeId, width: i32, height: i32) {
        let Some(number) = self.shared.numbers.borrow().get(&id).copied() else { return };
        let dpi = unsafe { w::GetDpiForWindow(number.edit as w::HWND) };
        let arrows = unsafe { w::GetSystemMetricsForDpi(w::SM_CXVSCROLL, dpi) } + 2;
        let flags = (w::SWP_NOZORDER | w::SWP_NOACTIVATE) as u32;
        unsafe {
            _ = w::SetWindowPos(number.edit as w::HWND, std::ptr::null_mut(), 0, 0, width - arrows, height, flags);
            _ = w::SetWindowPos(
                number.arrows as w::HWND,
                std::ptr::null_mut(),
                width - arrows,
                0,
                arrows,
                height,
                flags,
            );
        }
    }

    /// What a field shows, for `native_state`.
    pub(crate) fn field_props(&self, id: NodeId, show: &mut impl FnMut(Prop)) {
        let node = &self.nodes[&id];
        let (kind, inner) = (node.kind, node.inner);
        if is_text(kind) {
            // The core's own text while the control shows it: a text area
            // gives its lines back ending in `\n`, whatever they were set
            // with (`\r\n`, a file read on Windows).
            let shown = field_text(inner, kind);
            let given = find_prop!(node.props, Value).filter(|v| v.replace("\r\n", "\n") == shown);
            show(Prop::Value(given.unwrap_or(shown)));
            if find_prop!(node.props, ReadOnly).is_some() {
                show(Prop::ReadOnly(style(inner) & ES_READONLY != 0));
            }
        }
        if kind == WidgetKind::NumberInput
            && let Some(number) = self.shared.numbers.borrow().get(&id)
        {
            let pos = unsafe { w::SendMessageW(number.arrows as w::HWND, UDM_GETPOS32, 0, 0) } as i32;
            show(Prop::Number(f64::from(pos)));
            if find_prop!(node.props, WrapAround).is_some() {
                show(Prop::WrapAround(style(number.arrows as w::HWND) & UDS_WRAP != 0));
            }
            if find_prop!(node.props, Enabled).is_some() {
                show(Prop::Enabled(unsafe { w::IsWindowEnabled(number.edit as w::HWND) }.as_bool()));
            }
        }
    }
}

/// The arrows moved the number: report it if it changed.
pub(crate) fn number_stepped(shared: &Shared, id: NodeId) {
    let Some(number) = shared.numbers.borrow().get(&id).copied() else { return };
    let pos = unsafe { w::SendMessageW(number.arrows as w::HWND, UDM_GETPOS32, 0, 0) } as i32;
    report_number(shared, id, pos);
}

fn report_number(shared: &Shared, id: NodeId, value: i32) {
    let changed = match shared.numbers.borrow_mut().get_mut(&id) {
        Some(number) if number.last != value => {
            number.last = value;
            true
        }
        _ => false,
    };
    if changed {
        shared.emit(id, UiEvent::Changed(EventValue::Number(f64::from(value))));
    }
}

/// What's typed in a number input counts: rounded to a whole number and
/// kept in its range, shown so, and reported if it changed. Text that
/// isn't a number goes back to the value.
pub(crate) fn commit_number(shared: &Shared, id: NodeId) {
    let Some(number) = shared.numbers.borrow().get(&id).copied() else { return };
    let text = window_text(number.edit as w::HWND);
    let value = text.trim().replace([',', '\u{a0}', ' '], "").parse::<f64>().ok().map(f64::round);
    set_number(shared, id, value.unwrap_or(f64::from(number.last)));
}

/// Sets a number input to this value as the user would, clamped to its
/// range, and reports it if it changed.
pub(crate) fn set_number(shared: &Shared, id: NodeId, value: f64) {
    let Some(number) = shared.numbers.borrow().get(&id).copied() else { return };
    let arrows = number.arrows as w::HWND;
    let (mut min, mut max) = (0i32, 0i32);
    unsafe { w::SendMessageW(arrows, UDM_GETRANGE32, &mut min as *mut i32 as usize, &mut max as *mut i32 as isize) };
    let value = value.max(f64::from(min.min(max))).min(f64::from(max.max(min))) as i32;
    let muted = shared.muted.replace(true);
    unsafe { w::SendMessageW(arrows, UDM_SETPOS32, 0, value as isize) };
    shared.muted.set(muted);
    report_number(shared, id, value);
}

/// One step up or down, as an arrow does: by its step, past an end to the
/// other if it wraps.
pub(crate) fn step_number(shared: &Shared, id: NodeId, step: i32) {
    let Some(number) = shared.numbers.borrow().get(&id).copied() else { return };
    let arrows = number.arrows as w::HWND;
    let (mut min, mut max) = (0i32, 0i32);
    unsafe { w::SendMessageW(arrows, UDM_GETRANGE32, &mut min as *mut i32 as usize, &mut max as *mut i32 as isize) };
    let next = number.last.saturating_add(step);
    let wraps = style(arrows) & UDS_WRAP != 0;
    let next = match (wraps, next) {
        (true, n) if n > max => min,
        (true, n) if n < min => max,
        (_, n) => n,
    };
    set_number(shared, id, f64::from(next));
}

const EM_LINESCROLL: u32 = 0xB6;
const EM_GETLINECOUNT: u32 = 0xBA;
const EM_GETFIRSTVISIBLELINE: u32 = 0xCE;

/// A text area's line height, in pixels.
fn line_height(hwnd: w::HWND) -> i32 {
    super::measure::with_dc(hwnd, |dc| {
        let mut metrics = w::TEXTMETRICW::default();
        unsafe { _ = w::GetTextMetricsW(dc, &mut metrics) };
        metrics.tmHeight.max(1)
    })
}

/// How far a text area is scrolled, in points: an edit control scrolls
/// by whole lines down, and by pixels across.
pub(crate) fn scroll_offset(hwnd: w::HWND) -> mitsuami_core::Point {
    let first = unsafe { w::SendMessageW(hwnd, EM_GETFIRSTVISIBLELINE, 0, 0) }.max(0) as i32;
    let across = unsafe { w::GetScrollPos(hwnd, w::SB_HORZ) };
    let s = crate::registry::scale(hwnd);
    mitsuami_core::Point::new(across as f32 / s, (first * line_height(hwnd)) as f32 / s)
}

/// Whether a text area shows its last line (or has none to show).
pub(crate) fn at_end(hwnd: w::HWND) -> bool {
    let lines = unsafe { w::SendMessageW(hwnd, EM_GETLINECOUNT, 0, 0) }.max(1) as i32;
    let first = unsafe { w::SendMessageW(hwnd, EM_GETFIRSTVISIBLELINE, 0, 0) }.max(0) as i32;
    let mut client = w::RECT::default();
    unsafe { _ = w::GetClientRect(hwnd, &mut client) };
    let shown = ((client.bottom - client.top) / line_height(hwnd)).max(1);
    first + shown >= lines
}

/// Scrolls a text area's last line into view, across where it was.
pub(crate) fn scroll_to_end(hwnd: w::HWND) {
    let lines = unsafe { w::SendMessageW(hwnd, EM_GETLINECOUNT, 0, 0) }.max(1);
    unsafe { w::SendMessageW(hwnd, EM_LINESCROLL, 0, lines) };
}

/// Scrolls a text area by `dy` points, as a wheel does: by whole lines,
/// no further than its ends.
pub(crate) fn scroll_by(hwnd: w::HWND, dy: f32) {
    let lines = (dy * crate::registry::scale(hwnd) / line_height(hwnd) as f32).round() as isize;
    unsafe { w::SendMessageW(hwnd, EM_LINESCROLL, 0, lines) };
}
