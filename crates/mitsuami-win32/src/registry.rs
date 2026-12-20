//! What window procedures see: a thread-local map from a window to its
//! node, and the little state they need to report events. They never
//! touch the backend's state, which may be borrowed while they run
//! (`SendMessage` calls them synchronously, from inside `apply`).

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use mitsuami_core::{ButtonRole, EventSink, EventValue, NodeId, Size, UiEvent, WidgetKind};

use crate::bindings as w;

/// A trackbar's messages (`WM_USER` + n), which the metadata lacks.
pub(crate) const TBM_GETPOS: u32 = 0x400;
pub(crate) const TBM_SETPOS: u32 = 0x405;

/// How a slider's positions (whole numbers, as trackbars have) map to its
/// values: each position is `unit` apart from `min`, and a vertical one
/// counts down, so that up is larger.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Scale {
    pub min: f64,
    pub max: f64,
    pub unit: f64,
    pub count: i32,
    pub vertical: bool,
    /// The last position reported or set: moves report only a change.
    pub last: isize,
}

impl Scale {
    /// One position per step; without one, per whole number where the
    /// range is wide enough for that, else a hundredth of it.
    pub fn new(min: f64, max: f64, step: Option<f64>, vertical: bool) -> Scale {
        let width = (max - min).max(0.0);
        let unit = match step.filter(|s| *s > 0.0) {
            Some(step) => step,
            None if width >= 10.0 && width.fract() == 0.0 => 1.0,
            None if width > 0.0 => width / 100.0,
            None => 1.0,
        };
        let count = (width / unit + 1e-9).floor().min(i32::MAX as f64) as i32;
        Scale { min, max, unit, count, vertical, last: 0 }
    }

    pub fn value(&self, pos: isize) -> f64 {
        let steps = if self.vertical { self.count as isize - pos } else { pos };
        (self.min + steps as f64 * self.unit).clamp(self.min, self.max.max(self.min))
    }

    pub fn pos(&self, value: f64) -> isize {
        let steps = ((value - self.min) / self.unit).round().clamp(0.0, self.count as f64) as isize;
        if self.vertical { self.count as isize - steps } else { steps }
    }
}

/// A top-level window's state its procedure needs.
#[derive(Default)]
pub(crate) struct WindowInfo {
    pub hwnd: isize,
    /// The content size last reported, and the one last asked for.
    pub reported: Cell<Option<Size>>,
    pub requested: Cell<Option<Size>>,
    pub min: Cell<Option<Size>>,
    pub lock_height: Cell<bool>,
    pub resizable: Cell<bool>,
    /// The control that had focus when the window was last active.
    pub last_focus: Cell<isize>,
    pub order: RefCell<Vec<NodeId>>,
    /// Whether it's active, as last reported.
    pub active: Cell<bool>,
    /// A modal window: Escape asks it to close.
    pub modal: Cell<bool>,
    /// Maximized, as the app asked or the user left it.
    pub maximized: Cell<bool>,
    pub full_screen: Cell<bool>,
    /// While the backend moves or sizes it for the app: not the user's.
    pub placing: Cell<bool>,
    /// Where full screen came from: its placement and its menu bar.
    pub restore: Cell<Option<w::WINDOWPLACEMENT>>,
    pub menu: Cell<isize>,
    /// Its restored frame, last reported or set; whether the app set one.
    pub frame: Cell<Option<mitsuami_core::WindowFrame>>,
    pub framed: Cell<bool>,
    /// Shown on screen, in its state: only then can the user change it.
    pub shown: Cell<bool>,
    /// Its chrome: toolbar items (with their sizes), its sidebar, and how
    /// far they push the content in, in pixels. The content's windows and
    /// frames, placed past them.
    pub toolbar: RefCell<Vec<(NodeId, isize, f32, f32)>>,
    pub sidebar: Cell<Option<NodeId>>,
    pub chrome_top: Cell<i32>,
    pub chrome_left: Cell<i32>,
    pub content: RefCell<Vec<(NodeId, isize, mitsuami_core::Rect)>>,
}

/// One backend's state that its windows' procedures share.
#[derive(Default)]
pub(crate) struct Shared {
    pub events: RefCell<EventSink>,
    pub focus: Cell<Option<NodeId>>,
    pub hwnds: RefCell<HashMap<NodeId, isize>>,
    pub windows: RefCell<HashMap<NodeId, Rc<WindowInfo>>>,
    pub sliders: RefCell<HashMap<NodeId, Scale>>,
    pub roles: RefCell<HashMap<NodeId, ButtonRole>>,
    /// Number inputs' fields and arrows, and the value last reported.
    pub numbers: RefCell<HashMap<NodeId, crate::backend::fields::Number>>,
    /// Menu bars, and nodes' context menus and menu buttons' menus.
    pub menus: RefCell<crate::menus::Menus>,
    pub context_menus: RefCell<HashMap<NodeId, crate::menus::Popup>>,
    pub button_menus: RefCell<HashMap<NodeId, crate::menus::Popup>>,
    /// When a menu button last opened its menu, by its message's time:
    /// the click that follows the same press doesn't open it again.
    pub menu_opened: Cell<i32>,
    /// The keys nodes take (`Prop::Keys`).
    pub keys: RefCell<HashMap<NodeId, Vec<mitsuami_core::services::Shortcut>>>,
    /// Hosts that take dropped files, and the one a drag is over.
    pub drops: RefCell<HashMap<NodeId, mitsuami_core::FileDrop>>,
    pub drop_hover: Cell<Option<NodeId>>,
    /// Hosts that report the pointer, and whether it's over them.
    pub hovers: RefCell<HashMap<NodeId, bool>>,
    /// Hosts that report clicks and double clicks.
    pub clicks: RefCell<HashMap<NodeId, (bool, bool)>>,
    /// Windows with a tooltip of the app's.
    pub tooltips: RefCell<std::collections::HashSet<isize>>,
    /// Lists' and tables' rows, hosts and columns.
    pub lists: RefCell<HashMap<NodeId, crate::list::List>>,
    /// Lists to refresh again, asked for while one was under way.
    pub lists_again: RefCell<std::collections::HashSet<NodeId>>,
    /// Lists changed in the batch under way, refreshed once at its end.
    pub lists_pending: RefCell<std::collections::BTreeSet<NodeId>>,
    /// Sidebars' items and selection.
    pub sidebars: RefCell<HashMap<NodeId, crate::chrome::Sidebar>>,
    /// GPU surfaces' input, lock, grab and cursor.
    pub surfaces: RefCell<HashMap<NodeId, crate::surface::Surface>>,
    /// Scroll views' content and offsets.
    pub scrolls: RefCell<HashMap<NodeId, crate::backend::scroll::Scroll>>,
    /// The app's window that was active last: dialogs with no window go
    /// on it.
    pub last_active: Cell<isize>,
    /// Labels' and icons' colours, drawn as their parent is asked for them.
    pub colors: RefCell<HashMap<NodeId, mitsuami_core::Color>>,
    /// While the core sets a control's text or value: its change
    /// notifications (`EN_CHANGE`) aren't the user's.
    pub muted: Cell<bool>,
    /// Places a window's controls again at its new DPI; set by the backend.
    #[allow(clippy::type_complexity)]
    pub rescale: RefCell<Option<Rc<dyn Fn(NodeId)>>>,
}

impl Shared {
    pub fn emit(&self, id: NodeId, event: UiEvent) {
        self.events.borrow().emit(id, event);
    }

    pub fn hwnd(&self, id: NodeId) -> Option<w::HWND> {
        self.hwnds.borrow().get(&id).map(|h| *h as w::HWND)
    }

    /// The window that takes a node's focus: a number input's field, the
    /// node's own window otherwise.
    pub fn focus_target(&self, id: NodeId) -> Option<w::HWND> {
        match self.numbers.borrow().get(&id) {
            Some(number) => Some(number.edit as w::HWND),
            None => self.hwnd(id),
        }
    }

    pub fn window(&self, id: NodeId) -> Option<Rc<WindowInfo>> {
        self.windows.borrow().get(&id).cloned()
    }

    /// The window whose top-level `HWND` this is.
    pub fn window_of_root(&self, root: w::HWND) -> Option<(NodeId, Rc<WindowInfo>)> {
        self.windows.borrow().iter().find(|(_, w)| w.hwnd == root as isize).map(|(id, w)| (*id, w.clone()))
    }

    pub fn focus_in(&self, id: NodeId) {
        if self.focus.get() == Some(id) {
            return;
        }
        if let Some(old) = self.focus.replace(Some(id)) {
            self.emit(old, UiEvent::FocusOut);
        }
        self.emit(id, UiEvent::FocusIn);
    }

    pub fn focus_out(&self, id: NodeId) {
        if self.focus.get() == Some(id) {
            self.focus.set(None);
            self.emit(id, UiEvent::FocusOut);
        }
    }

    /// Reports a window's content size if it changed: the one asked for,
    /// when that's what it got in pixels.
    pub fn report_size(&self, id: NodeId, info: &WindowInfo) {
        let hwnd = info.hwnd as w::HWND;
        let mut client = w::RECT::default();
        unsafe { _ = w::GetClientRect(hwnd, &mut client) };
        let scale = scale(hwnd);
        // The content's: what the chrome leaves.
        let width = client.right - client.left - info.chrome_left.get();
        let height = client.bottom - client.top - info.chrome_top.get();
        let size = match info.requested.get() {
            Some(asked) if pixels(asked.width, scale) == width && pixels(asked.height, scale) == height => asked,
            _ => Size::new(width as f32 / scale, height as f32 / scale),
        };
        if info.reported.replace(Some(size)) != Some(size) {
            self.emit(id, UiEvent::WindowResized(size));
        }
    }
}

struct Entry {
    shared: Rc<Shared>,
    id: NodeId,
    kind: WidgetKind,
}

thread_local! {
    static REGISTRY: RefCell<HashMap<isize, Entry>> = RefCell::new(HashMap::new());
    /// Controls' own procedures, which ours call on to.
    static ORIGINAL: RefCell<HashMap<isize, w::WNDPROC>> = RefCell::new(HashMap::new());
}

pub(crate) fn register(hwnd: w::HWND, shared: &Rc<Shared>, id: NodeId, kind: WidgetKind) {
    shared.hwnds.borrow_mut().insert(id, hwnd as isize);
    REGISTRY.with_borrow_mut(|r| r.insert(hwnd as isize, Entry { shared: shared.clone(), id, kind }));
}

pub(crate) fn unregister(hwnd: w::HWND) {
    let entry = REGISTRY.with_borrow_mut(|r| r.remove(&(hwnd as isize)));
    if let Some(entry) = entry {
        entry.shared.hwnds.borrow_mut().remove(&entry.id);
    }
}

pub(crate) fn lookup(hwnd: w::HWND) -> Option<(Rc<Shared>, NodeId, WidgetKind)> {
    REGISTRY.with_borrow(|r| r.get(&(hwnd as isize)).map(|e| (e.shared.clone(), e.id, e.kind)))
}

/// The node `hwnd` is, or is part of.
pub(crate) fn lookup_up(mut hwnd: w::HWND) -> Option<(Rc<Shared>, NodeId, WidgetKind, w::HWND)> {
    while !hwnd.is_null() {
        if let Some((shared, id, kind)) = lookup(hwnd) {
            return Some((shared, id, kind, hwnd));
        }
        hwnd = unsafe { w::GetParent(hwnd) };
    }
    None
}

/// Hears a control's focus changes, which go to the control itself.
pub(crate) fn subclass(hwnd: w::HWND) {
    let original = unsafe { w::SetWindowLongPtrW(hwnd, w::GWLP_WNDPROC, control_proc as *const () as isize) };
    let original: w::WNDPROC = unsafe { std::mem::transmute(original) };
    ORIGINAL.with_borrow_mut(|o| o.insert(hwnd as isize, original));
}

/// A group's box erases its inside, which nothing else paints: the box
/// draws only its frame and heading, and its host leaves out the windows
/// in it (`WS_CLIPCHILDREN`). Unpainted, it showed white, then what was
/// there before a resize or a window passing over it.
pub(crate) fn subclass_group_box(hwnd: w::HWND) {
    let original = unsafe { w::SetWindowLongPtrW(hwnd, w::GWLP_WNDPROC, group_box_proc as *const () as isize) };
    let original: w::WNDPROC = unsafe { std::mem::transmute(original) };
    ORIGINAL.with_borrow_mut(|o| o.insert(hwnd as isize, original));
}

unsafe extern "system" fn group_box_proc(
    hwnd: w::HWND,
    message: u32,
    wparam: w::WPARAM,
    lparam: w::LPARAM,
) -> w::LRESULT {
    const WM_ERASEBKGND: u32 = 0x14;
    if message == WM_ERASEBKGND {
        let mut client = w::RECT::default();
        unsafe {
            _ = w::GetClientRect(hwnd, &mut client);
            w::FillRect(wparam as w::HDC, &client, w::GetSysColorBrush(w::COLOR_BTNFACE));
        }
        return 1;
    }
    let original = ORIGINAL.with_borrow(|o| o.get(&(hwnd as isize)).copied().flatten());
    if message == w::WM_NCDESTROY as u32 {
        ORIGINAL.with_borrow_mut(|o| o.remove(&(hwnd as isize)));
    }
    unsafe { w::CallWindowProcW(original, hwnd, message, wparam, lparam) }
}

unsafe extern "system" fn control_proc(
    hwnd: w::HWND,
    message: u32,
    wparam: w::WPARAM,
    lparam: w::LPARAM,
) -> w::LRESULT {
    match message {
        // A list view's timer of ours.
        m if m == w::WM_TIMER as u32
            && let Some((shared, id, WidgetKind::List | WidgetKind::Table)) = lookup(hwnd)
            && crate::list::timer(&shared, id, hwnd, wparam) =>
        {
            return 0;
        }
        m if m == w::WM_SETFOCUS as u32 => {
            if let Some((shared, id, _, _)) = lookup_up(hwnd) {
                shared.focus_in(id);
                let root = unsafe { w::GetAncestor(hwnd, w::GA_ROOT as u32) };
                if let Some((_, window)) = shared.window_of_root(root) {
                    window.last_focus.set(hwnd as isize);
                }
            }
        }
        m if m == w::WM_KILLFOCUS as u32 => {
            if let Some((shared, id, _, _)) = lookup_up(hwnd) {
                shared.focus_out(id);
            }
        }
        _ => {}
    }
    let original = ORIGINAL.with_borrow(|o| o.get(&(hwnd as isize)).copied().flatten());
    if message == w::WM_NCDESTROY as u32 {
        ORIGINAL.with_borrow_mut(|o| o.remove(&(hwnd as isize)));
    }
    let result = unsafe { w::CallWindowProcW(original, hwnd, message, wparam, lparam) };
    // A list view scrolled, resized or had a column resized: its rows
    // shown and its hosts' places follow.
    const WM_MOUSEWHEEL: u32 = 0x20A;
    const WM_NOTIFY: u32 = 0x4E;
    let header = message == WM_NOTIFY && {
        let code = unsafe { (*(lparam as *const w::NMHDR)).code };
        code == crate::list::HDN_ENDTRACKW || code == crate::list::HDN_ITEMCHANGEDW
    };
    if let Some((shared, id, WidgetKind::List | WidgetKind::Table)) = lookup(hwnd) {
        // Keys go to rows (End to the last), so their rows come at once;
        // a wheel or a scroll bar waits for the scroll to rest.
        if header || message == w::WM_SIZE as u32 || message == w::WM_KEYDOWN as u32 {
            crate::list::refresh(&shared, id);
        } else if [w::WM_VSCROLL as u32, w::WM_HSCROLL as u32, WM_MOUSEWHEEL].contains(&message) {
            crate::list::scrolled(&shared, id);
        }
    }
    if let Some((shared, id, WidgetKind::List | WidgetKind::Table)) = lookup(hwnd) {
        crate::list::looked(&shared, id, message);
    }
    result
}

/// Draws the row a window is in as its background: the row's highlight
/// (selected, under the pointer, the list focused or not), as the list
/// view draws it.
fn row_background(hwnd: w::HWND, dc: w::HDC) {
    if let Some(list) = list_of(hwnd)
        && let Some((shared, _, _)) = lookup(list)
    {
        crate::list::row_background(&shared, list, hwnd, dc);
    }
}

/// The list view a window is in a row of.
fn list_of(mut hwnd: w::HWND) -> Option<w::HWND> {
    loop {
        hwnd = unsafe { w::GetParent(hwnd) };
        match lookup(hwnd) {
            _ if hwnd.is_null() => return None,
            Some((_, _, WidgetKind::List | WidgetKind::Table)) => return Some(hwnd),
            Some((_, _, WidgetKind::Window)) => return None,
            _ => {}
        }
    }
}

/// Whether a window is in a list's row: its hosts and what they hold draw
/// the list view's background (a selected row's highlight) as theirs.
fn in_list(mut hwnd: w::HWND) -> bool {
    loop {
        hwnd = unsafe { w::GetParent(hwnd) };
        match lookup(hwnd) {
            _ if hwnd.is_null() => return false,
            Some((_, _, WidgetKind::List | WidgetKind::Table)) => return true,
            Some((_, _, WidgetKind::Window)) => return false,
            _ => {}
        }
    }
}

/// Windows and hosts: their controls' notifications come here.
pub(crate) unsafe extern "system" fn window_proc(
    hwnd: w::HWND,
    message: u32,
    wparam: w::WPARAM,
    lparam: w::LPARAM,
) -> w::LRESULT {
    const WM_COMMAND: u32 = w::WM_COMMAND as u32;
    const WM_HSCROLL: u32 = w::WM_HSCROLL as u32;
    const WM_VSCROLL: u32 = w::WM_VSCROLL as u32;
    const WM_CLOSE: u32 = w::WM_CLOSE as u32;
    const WM_SIZE: u32 = w::WM_SIZE as u32;
    const WM_GETMINMAXINFO: u32 = w::WM_GETMINMAXINFO as u32;
    const WM_DPICHANGED: u32 = w::WM_DPICHANGED as u32;
    const WM_ACTIVATE: u32 = w::WM_ACTIVATE as u32;
    const WM_SETFOCUS: u32 = w::WM_SETFOCUS as u32;
    const WM_CTLCOLORSTATIC: u32 = w::WM_CTLCOLORSTATIC as u32;
    const WM_MOUSEWHEEL: u32 = 0x20A;
    const WM_MOVE: u32 = 0x3;
    const WM_CONTEXTMENU: u32 = 0x7B;
    const WM_LBUTTONUP: u32 = 0x202;
    const WM_LBUTTONDBLCLK: u32 = 0x203;
    const WM_ERASEBKGND: u32 = 0x14;
    const WM_PRINTCLIENT: u32 = 0x318;
    const WM_NCHITTEST: u32 = 0x84;
    const HTTRANSPARENT: w::LRESULT = -1;
    const WM_NOTIFY: u32 = w::WM_NOTIFY as u32;
    const SIZE_MAXIMIZED: usize = 2;
    const WM_MOUSEHWHEEL: u32 = 0x20E;
    match message {
        // A menu bar's item, or one of its shortcuts.
        WM_COMMAND if lparam == 0 => {
            if let Some((shared, id, WidgetKind::Window)) = lookup(hwnd) {
                crate::menus::chosen(&shared, id, (wparam & 0xffff) as u16);
                return 0;
            }
        }
        // A right click, Shift+F10 or the menu key: the nearest context
        // menu up from where it was.
        WM_CONTEXTMENU => {
            let target = wparam as w::HWND;
            let at = w::POINT {
                x: (lparam & 0xffff) as u16 as i16 as i32,
                y: ((lparam >> 16) & 0xffff) as u16 as i16 as i32,
            };
            if let Some((shared, _, _, _)) = lookup_up(target)
                && (crate::chrome::context_menu(&shared, target, at) || crate::menus::context_menu(&shared, target, at))
            {
                return 0;
            }
        }
        // A menu button's drop-down, by the mouse or Alt+Down; a list's
        // selection, activation, scrolling and header.
        WM_NOTIFY => {
            let header = unsafe { &*(lparam as *const w::NMHDR) };
            if let Some((shared, _, _)) = lookup(header.hwndFrom)
                && (crate::list::notified(&shared, header.hwndFrom, header.code, lparam)
                    || crate::chrome::notified(&shared, header.hwndFrom, header.code))
            {
                return 0;
            }
            if header.code == BCN_DROPDOWN
                && let Some((shared, id, WidgetKind::MenuButton)) = lookup(header.hwndFrom)
            {
                shared.menu_opened.set(unsafe { w::GetMessageTime() });
                crate::menus::button_menu(&shared, id, header.hwndFrom);
                return 0;
            }
        }
        WM_COMMAND if lparam != 0 => {
            let control = lparam as w::HWND;
            let code = ((wparam >> 16) & 0xffff) as u32;
            // A number input's field: what's typed counts once committed.
            if lookup(control).is_none()
                && let Some((shared, id, WidgetKind::NumberInput, _)) = lookup_up(control)
            {
                if code == EN_KILLFOCUS {
                    crate::backend::fields::commit_number(&shared, id);
                }
                return 0;
            }
            if let Some((shared, id, kind)) = lookup(control) {
                match (kind, code) {
                    (WidgetKind::Button, BN_CLICKED) => shared.emit(id, UiEvent::Click),
                    // Space on it, or a click that didn't open it already.
                    (WidgetKind::MenuButton, BN_CLICKED) => {
                        if shared.menu_opened.get() != unsafe { w::GetMessageTime() } {
                            crate::menus::button_menu(&shared, id, control);
                        }
                    }
                    (WidgetKind::Checkbox | WidgetKind::Switch, BN_CLICKED) => {
                        let checked = checkbox_clicked(control);
                        shared.emit(id, UiEvent::Changed(EventValue::Bool(checked)));
                    }
                    (WidgetKind::TextInput | WidgetKind::PasswordInput | WidgetKind::TextArea, EN_CHANGE)
                        if !shared.muted.get() =>
                    {
                        let text = crate::backend::fields::field_text(control, kind);
                        shared.emit(id, UiEvent::Changed(EventValue::Text(text)));
                    }
                    (WidgetKind::Select, CBN_SELCHANGE) => {
                        let index = unsafe { w::SendMessageW(control, CB_GETCURSEL, 0, 0) };
                        if index >= 0 {
                            shared.emit(id, UiEvent::Changed(EventValue::Index(index as usize)));
                        }
                    }
                    _ => {}
                }
                return 0;
            }
        }
        // A scroll view's own bars.
        WM_HSCROLL | WM_VSCROLL if lparam == 0 => {
            if let Some((shared, id, WidgetKind::ScrollView)) = lookup(hwnd) {
                crate::backend::scroll::scrolled(&shared, id, message == WM_VSCROLL, (wparam & 0xffff) as u32);
                return 0;
            }
        }
        // A wheel over what a scroll view holds comes up to it.
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
            if let Some((shared, id, WidgetKind::ScrollView)) = lookup(hwnd) {
                let delta = ((wparam >> 16) & 0xffff) as u16 as i16;
                crate::backend::scroll::wheel(&shared, id, delta, message == WM_MOUSEHWHEEL);
                return 0;
            }
        }
        WM_HSCROLL | WM_VSCROLL if lparam != 0 => {
            let control = lparam as w::HWND;
            if let Some((shared, id, WidgetKind::Slider)) = lookup(control) {
                slider_moved(&shared, id, control);
                return 0;
            }
            // A number input's arrows, once they've moved it.
            if lookup(control).is_none()
                && (wparam & 0xffff) as u32 == SB_THUMBPOSITION
                && let Some((shared, id, WidgetKind::NumberInput, _)) = lookup_up(control)
            {
                crate::backend::fields::number_stepped(&shared, id);
                return 0;
            }
        }
        WM_CLOSE => {
            if let Some((shared, id, WidgetKind::Window)) = lookup(hwnd) {
                // The app decides.
                shared.emit(id, UiEvent::WindowCloseRequested);
                return 0;
            }
        }
        WM_SIZE if wparam != w::SIZE_MINIMIZED as usize => {
            if let Some((shared, id, WidgetKind::Window)) = lookup(hwnd)
                && let Some(info) = shared.window(id)
            {
                // The user maximized or restored it (the app's own is
                // already in `maximized`).
                let zoomed = wparam == SIZE_MAXIMIZED;
                if info.shown.get()
                    && !info.full_screen.get()
                    && !info.placing.get()
                    && info.maximized.replace(zoomed) != zoomed
                {
                    shared.emit(id, UiEvent::MaximizedChanged(zoomed));
                }
                crate::chrome::layout(&shared, id);
                crate::backend::window::report_frame(&shared, id, &info);
            }
            if lookup(hwnd).is_none() {
                crate::list::frame_sized(hwnd);
            }
        }
        WM_MOVE => {
            if let Some((shared, id, WidgetKind::Window)) = lookup(hwnd)
                && let Some(info) = shared.window(id)
            {
                crate::backend::window::report_frame(&shared, id, &info);
            }
        }
        WM_GETMINMAXINFO => {
            if let Some((shared, id, WidgetKind::Window)) = lookup(hwnd)
                && let Some(info) = shared.window(id)
            {
                let limits = unsafe { &mut *(lparam as *mut w::MINMAXINFO) };
                let scale = scale(hwnd);
                if let Some(min) = info.min.get().map(|min| screen_bound(hwnd, min)) {
                    let (w, h) = outer_size(hwnd, pixels(min.width, scale), pixels(min.height, scale));
                    limits.ptMinTrackSize.x = w;
                    limits.ptMinTrackSize.y = h;
                }
                if info.lock_height.get() {
                    let mut client = w::RECT::default();
                    unsafe { _ = w::GetClientRect(hwnd, &mut client) };
                    let (_, h) = outer_size(hwnd, 0, client.bottom - client.top);
                    limits.ptMinTrackSize.y = h;
                    limits.ptMaxTrackSize.y = h;
                }
                return 0;
            }
        }
        // The window moved to a screen with another DPI: take the size
        // Windows suggests, and place and size the controls again.
        WM_DPICHANGED => {
            if let Some((shared, id, WidgetKind::Window)) = lookup(hwnd) {
                let r = unsafe { &*(lparam as *const w::RECT) };
                unsafe {
                    _ = w::SetWindowPos(
                        hwnd,
                        std::ptr::null_mut(),
                        r.left,
                        r.top,
                        r.right - r.left,
                        r.bottom - r.top,
                        (w::SWP_NOZORDER | w::SWP_NOACTIVATE) as u32,
                    )
                };
                let rescale = shared.rescale.borrow().clone();
                if let Some(rescale) = rescale {
                    rescale(id);
                }
                shared.emit(id, UiEvent::MetricsChanged);
                return 0;
            }
        }
        WM_ACTIVATE => {
            let active = (wparam & 0xffff) as i32 != w::WA_INACTIVE;
            if active && let Some((shared, _, WidgetKind::Window)) = lookup(hwnd) {
                shared.last_active.set(hwnd as isize);
            }
            if let Some((shared, id, WidgetKind::Window)) = lookup(hwnd)
                && let Some(info) = shared.window(id)
                && info.active.replace(active) != active
            {
                if !active {
                    crate::surface::window_deactivated(&shared, hwnd);
                }
                shared.emit(id, UiEvent::WindowActiveChanged(active));
            }
            // As a dialog does: focus goes back to the control that had it.
            if active && restore_focus(hwnd) {
                return 0;
            }
        }
        WM_SETFOCUS if restore_focus(hwnd) => return 0,
        // A host's click or double click, for the nearest node that asked.
        WM_LBUTTONUP if !in_list(hwnd) => crate::pointer::clicked(hwnd, false),
        WM_LBUTTONDBLCLK if !in_list(hwnd) => crate::pointer::clicked(hwnd, true),
        m if m == w::WM_PAINT as u32 && lookup(hwnd).is_none() && crate::list::paint_frame(hwnd) => return 0,
        WM_ERASEBKGND if lookup(hwnd).is_none() && crate::list::erase_frame(hwnd, wparam as w::HDC) => return 1,
        // A row's background is the list view's, the highlight with it.
        WM_ERASEBKGND if in_list(hwnd) => {
            row_background(hwnd, wparam as w::HDC);
            return 1;
        }
        WM_PRINTCLIENT if in_list(hwnd) => {
            row_background(hwnd, wparam as w::HDC);
            return 0;
        }
        // The pointer over a row is the list view's, which tracks, selects,
        // activates and right-clicks its rows: a host (and the labels on
        // it, which pass the pointer to it) lets it through. Controls in a
        // row take their own.
        WM_NCHITTEST if in_list(hwnd) => return HTTRANSPARENT,
        // A label's or icon's colour, on the dialog colour it's drawn on.
        WM_CTLCOLORSTATIC if in_list(lparam as w::HWND) => {
            let (control, dc) = (lparam as w::HWND, wparam as w::HDC);
            unsafe {
                row_background(control, dc);
                w::SetBkMode(dc, w::TRANSPARENT);
                if let Some((shared, id, _)) = lookup(control)
                    && let Some(color) = shared.colors.borrow().get(&id).copied()
                {
                    w::SetTextColor(dc, crate::backend::visual::colorref(color));
                }
                return w::GetStockObject(w::NULL_BRUSH) as w::LRESULT;
            }
        }
        // A label's or icon's colour, on the dialog colour it's drawn on.
        WM_CTLCOLORSTATIC => {
            let control = lparam as w::HWND;
            if let Some((shared, id, _)) = lookup(control)
                && let Some(color) = shared.colors.borrow().get(&id).copied()
            {
                let dc = wparam as w::HDC;
                unsafe {
                    w::SetTextColor(dc, crate::backend::visual::colorref(color));
                    w::SetBkColor(dc, w::GetSysColor(w::COLOR_BTNFACE));
                    return w::GetSysColorBrush(w::COLOR_BTNFACE) as w::LRESULT;
                }
            }
        }
        _ => {}
    }
    unsafe { w::DefWindowProcW(hwnd, message, wparam, lparam) }
}

/// Notification codes and messages the metadata keeps as other types.
const BN_CLICKED: u32 = 0;
const CBN_SELCHANGE: u32 = 1;
const EN_CHANGE: u32 = 0x300;
/// `BCN_FIRST + 2`.
const BCN_DROPDOWN: u32 = (-1248i32) as u32;
const EN_KILLFOCUS: u32 = 0x200;
const SB_THUMBPOSITION: u32 = 4;
pub(crate) const CB_GETCURSEL: u32 = 0x147;

fn restore_focus(hwnd: w::HWND) -> bool {
    let Some((shared, id, WidgetKind::Window)) = lookup(hwnd) else { return false };
    let Some(info) = shared.window(id) else { return false };
    let last = info.last_focus.get() as w::HWND;
    if last.is_null() || !unsafe { w::IsWindow(last) }.as_bool() || lookup_up(last).is_none() {
        return false;
    }
    if unsafe { w::GetFocus() } != last {
        unsafe { w::SetFocus(last) };
    }
    true
}

pub(crate) const BM_GETCHECK: u32 = 0xF0;
pub(crate) const BM_SETCHECK: u32 = 0xF1;
pub(crate) const BST_UNCHECKED: usize = 0;
pub(crate) const BST_CHECKED: usize = 1;
pub(crate) const BST_INDETERMINATE: usize = 2;
pub(crate) const BS_TYPEMASK: u32 = 0xF;
pub(crate) const BS_AUTOCHECKBOX: u32 = 3;
pub(crate) const BS_AUTO3STATE: u32 = 6;

/// A click on a checkbox: it has toggled itself. One that was mixed took
/// three states for that, and landed where Windows lands (from mixed,
/// unchecked); it takes two from now on, so it doesn't come back to mixed.
fn checkbox_clicked(control: w::HWND) -> bool {
    unsafe {
        let style = w::GetWindowLongPtrW(control, w::GWL_STYLE) as u32;
        if style & BS_TYPEMASK == BS_AUTO3STATE {
            w::SetWindowLongPtrW(control, w::GWL_STYLE, ((style & !BS_TYPEMASK) | BS_AUTOCHECKBOX) as isize);
            _ = w::InvalidateRect(control, std::ptr::null(), true.into());
        }
        w::SendMessageW(control, BM_GETCHECK, 0, 0) == BST_CHECKED as isize
    }
}

fn slider_moved(shared: &Shared, id: NodeId, control: w::HWND) {
    let pos = unsafe { w::SendMessageW(control, TBM_GETPOS, 0, 0) };
    let value = {
        let mut sliders = shared.sliders.borrow_mut();
        let Some(scale) = sliders.get_mut(&id) else { return };
        if scale.last == pos {
            return;
        }
        scale.last = pos;
        scale.value(pos)
    };
    shared.emit(id, UiEvent::Changed(EventValue::Number(value)));
}

/// Moves a slider without reporting it.
pub(crate) fn set_slider(shared: &Shared, id: NodeId, control: w::HWND, pos: isize) {
    if let Some(scale) = shared.sliders.borrow_mut().get_mut(&id) {
        scale.last = pos;
    }
    unsafe { w::SendMessageW(control, TBM_SETPOS, 1, pos) };
}

/// Logical units to pixels, at the window's DPI.
pub(crate) fn scale(hwnd: w::HWND) -> f32 {
    let dpi = unsafe { w::GetDpiForWindow(hwnd) };
    if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 }
}

pub(crate) fn pixels(logical: f32, scale: f32) -> i32 {
    (logical * scale).round() as i32
}

/// A minimum content size no larger than the content of a window filling
/// the screen's work area (the screen less the taskbar).
pub(crate) fn screen_bound(hwnd: w::HWND, size: Size) -> Size {
    unsafe {
        let mut monitor = w::MONITORINFO { cbSize: size_of::<w::MONITORINFO>() as u32, ..Default::default() };
        if !w::GetMonitorInfoW(w::MonitorFromWindow(hwnd, w::MONITOR_DEFAULTTONEAREST as u32), &mut monitor).as_bool() {
            return size;
        }
        let work = monitor.rcWork;
        let (frame_w, frame_h) = outer_size(hwnd, 0, 0);
        let s = scale(hwnd);
        let width = (work.right - work.left - frame_w) as f32 / s;
        let height = (work.bottom - work.top - frame_h) as f32 / s;
        Size::new(size.width.min(width.floor()), size.height.min(height.floor()))
    }
}

/// A window's size for a client area this large.
pub(crate) fn outer_size(hwnd: w::HWND, width: i32, height: i32) -> (i32, i32) {
    let mut rect = w::RECT { left: 0, top: 0, right: width, bottom: height };
    unsafe {
        let style = w::GetWindowLongPtrW(hwnd, w::GWL_STYLE) as u32;
        let ex_style = w::GetWindowLongPtrW(hwnd, w::GWL_EXSTYLE) as u32;
        let menu = !w::GetMenu(hwnd).is_null();
        _ = w::AdjustWindowRectExForDpi(&mut rect, style, menu.into(), ex_style, w::GetDpiForWindow(hwnd));
    }
    (rect.right - rect.left, rect.bottom - rect.top)
}
