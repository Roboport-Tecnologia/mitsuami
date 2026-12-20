//! The pointer over hosts: files dragged from Explorer (an OLE drop
//! target, `IDropTarget`), the pointer coming and going, clicks and double
//! clicks; and tooltips. A host counts what's in it: labels pass the
//! pointer to the host they're on (`STATIC`s without `SS_NOTIFY`), and
//! controls keep their own clicks.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Weak;

use mitsuami_core::{FileDrop, NodeId, UiEvent};
use windows_core::{PCWSTR, Ref, implement_decl};

use crate::bindings as w;
use crate::registry::{Shared, lookup, lookup_up};
use crate::runtime::wide;

thread_local! {
    /// The shared state the drop targets and the loop's hover checks
    /// report through.
    static SHARED: RefCell<Option<Weak<Shared>>> = const { RefCell::new(None) };
    /// One tooltip control for the app's windows.
    static TOOLTIP: std::cell::Cell<isize> = const { std::cell::Cell::new(0) };
}

pub(crate) fn attach(shared: &std::rc::Rc<Shared>) {
    SHARED.with_borrow_mut(|s| *s = Some(std::rc::Rc::downgrade(shared)));
}

fn shared() -> Option<std::rc::Rc<Shared>> {
    SHARED.with_borrow(|s| s.as_ref().and_then(Weak::upgrade))
}

// ------------------------------------------------------------- file drops

/// A host's drop target: it asks the node's `FileDrop` what it takes.
pub struct DropTarget {
    id: NodeId,
}

use w::IDropTarget;

implement_decl! {
    impl DropTarget as pub DropTarget_Impl: [IDropTarget]
}

/// The files of a drag from Explorer (`CF_HDROP`), in its order.
fn dragged(data: &w::IDataObject) -> Vec<PathBuf> {
    let format = w::FORMATETC {
        cfFormat: w::CF_HDROP as u16,
        ptd: std::ptr::null_mut(),
        dwAspect: w::DVASPECT_CONTENT as u32,
        lindex: -1,
        tymed: w::TYMED_HGLOBAL as u32,
    };
    let Ok(medium) = (unsafe { data.GetData(&format) }) else { return Vec::new() };
    let drop = unsafe { medium.Anonymous.hGlobal } as w::HDROP;
    let count = unsafe { w::DragQueryFileW(drop, u32::MAX, windows_core::PWSTR::null(), 0) };
    let paths = (0..count)
        .map(|i| {
            let len = unsafe { w::DragQueryFileW(drop, i, windows_core::PWSTR::null(), 0) } as usize;
            let mut buffer = vec![0u16; len + 1];
            unsafe { w::DragQueryFileW(drop, i, windows_core::PWSTR(buffer.as_mut_ptr()), buffer.len() as u32) };
            PathBuf::from(String::from_utf16_lossy(&buffer[..len]))
        })
        .collect();
    unsafe { w::ReleaseStgMedium(&medium) };
    paths
}

/// What the node takes of these: a copy shows while it takes some.
fn hover(shared: &Shared, id: NodeId, paths: &[PathBuf]) -> bool {
    let Some(drop) = shared.drops.borrow().get(&id).cloned() else { return false };
    let takes = !drop.accepted(paths).is_empty();
    let was = shared.drop_hover.get() == Some(id);
    if takes && !was {
        shared.drop_hover.set(Some(id));
        shared.emit(id, UiEvent::DropHover(true));
    } else if !takes && was {
        shared.drop_hover.set(None);
        shared.emit(id, UiEvent::DropHover(false));
    }
    takes
}

fn leave(shared: &Shared, id: NodeId) {
    if shared.drop_hover.get() == Some(id) {
        shared.drop_hover.set(None);
        shared.emit(id, UiEvent::DropHover(false));
    }
}

fn dropped(shared: &Shared, id: NodeId, paths: &[PathBuf]) {
    let accepted = shared.drops.borrow().get(&id).map(|d| d.accepted(paths)).unwrap_or_default();
    if !accepted.is_empty() {
        shared.emit(id, UiEvent::FilesDropped(accepted));
    }
    leave(shared, id);
}

fn effect(takes: bool) -> u32 {
    if takes { w::DROPEFFECT_COPY as u32 } else { w::DROPEFFECT_NONE as u32 }
}

thread_local! {
    /// The files a drag holds, read once as it enters.
    static DRAGGED: RefCell<Vec<PathBuf>> = const { RefCell::new(Vec::new()) };
}

impl w::IDropTarget_Impl for DropTarget_Impl {
    fn DragEnter(
        &self,
        data: Ref<w::IDataObject>,
        _: u32,
        _: &w::POINTL,
        effect_out: *mut u32,
    ) -> windows_core::Result<()> {
        let paths = data.as_ref().map(dragged).unwrap_or_default();
        let takes = shared().is_some_and(|shared| hover(&shared, self.id, &paths));
        DRAGGED.with_borrow_mut(|d| *d = paths);
        unsafe { *effect_out = effect(takes) };
        Ok(())
    }

    fn DragOver(&self, _: u32, _: &w::POINTL, effect_out: *mut u32) -> windows_core::Result<()> {
        let takes = shared().is_some_and(|shared| shared.drop_hover.get() == Some(self.id));
        unsafe { *effect_out = effect(takes) };
        Ok(())
    }

    fn DragLeave(&self) -> windows_core::Result<()> {
        if let Some(shared) = shared() {
            leave(&shared, self.id);
        }
        Ok(())
    }

    fn Drop(&self, data: Ref<w::IDataObject>, _: u32, _: &w::POINTL, effect_out: *mut u32) -> windows_core::Result<()> {
        let paths = data.as_ref().map(dragged).unwrap_or_default();
        let takes = shared().is_some_and(|shared| {
            let takes = shared.drops.borrow().get(&self.id).is_some_and(|d| !d.accepted(&paths).is_empty());
            dropped(&shared, self.id, &paths);
            takes
        });
        unsafe { *effect_out = effect(takes) };
        Ok(())
    }
}

/// A host takes files, or stops: its drop target registered, or revoked.
pub(crate) fn set_file_drop(shared: &Shared, id: NodeId, hwnd: w::HWND, drop: Option<FileDrop>) {
    let had = shared.drops.borrow().contains_key(&id);
    match drop {
        Some(drop) => {
            shared.drops.borrow_mut().insert(id, drop);
            if !had {
                let target: w::IDropTarget = DropTarget { id }.into();
                unsafe { _ = w::RegisterDragDrop(hwnd, windows_core::Interface::as_raw(&target)) };
            }
        }
        None => {
            shared.drops.borrow_mut().remove(&id);
            leave(shared, id);
            if had {
                unsafe { _ = w::RevokeDragDrop(hwnd) };
            }
        }
    }
}

/// A synthesized drag: what the drop target does with the files a real
/// drag's data gives it.
pub(crate) fn synthesize_drag(shared: &Shared, id: NodeId, input: &mitsuami_core::SyntheticInput) -> Option<()> {
    use mitsuami_core::SyntheticInput as S;
    shared.drops.borrow().get(&id)?;
    match input {
        S::DragFiles(paths) => _ = hover(shared, id, paths),
        S::DragLeave => leave(shared, id),
        S::DropFiles(paths) => {
            hover(shared, id, paths);
            dropped(shared, id, paths);
        }
        _ => return None,
    }
    Some(())
}

// ------------------------------------------------------------ hover

/// The loop's mouse messages: hosts that report the pointer hear it come
/// over them or what's in them, and go. The window it's over reports when
/// it leaves (`TME_LEAVE`), for a move straight out of the app.
pub(crate) fn mouse_message(msg: &w::MSG) {
    const WM_MOUSEMOVE: u32 = 0x200;
    const WM_MOUSELEAVE: u32 = 0x2A3;
    if msg.message != WM_MOUSEMOVE && msg.message != WM_MOUSELEAVE {
        return;
    }
    if msg.message == WM_MOUSEMOVE {
        relay_from_rows(msg);
    }
    let Some(shared) = shared() else { return };
    if shared.hovers.borrow().is_empty() {
        return;
    }
    if msg.message == WM_MOUSEMOVE {
        let mut track = w::TRACKMOUSEEVENT {
            cbSize: size_of::<w::TRACKMOUSEEVENT>() as u32,
            dwFlags: w::TME_LEAVE as u32,
            hwndTrack: msg.hwnd,
            dwHoverTime: 0,
        };
        unsafe { _ = w::TrackMouseEvent(&mut track) };
    }
    let mut at = w::POINT::default();
    unsafe { _ = w::GetCursorPos(&mut at) };
    let under = crate::list::under_pointer(unsafe { w::WindowFromPoint(at) }, at);
    let hosts: Vec<(NodeId, bool)> = shared.hovers.borrow().iter().map(|(id, inside)| (*id, *inside)).collect();
    for (id, was) in hosts {
        let Some(host) = shared.hwnd(id) else { continue };
        let inside = !under.is_null()
            && unsafe { w::IsWindowVisible(host) }.as_bool()
            && (under == host || unsafe { w::IsChild(host, under) }.as_bool());
        if inside != was {
            set_hover(&shared, id, inside);
        }
    }
}

/// The pointer over a list's rows is the list view's: what's in a row
/// under it has its moves passed to the tooltip, which shows the row's
/// tips from them.
fn relay_from_rows(msg: &w::MSG) {
    const TTM_RELAYEVENT: u32 = 0x407;
    let tip = TOOLTIP.get();
    if tip == 0 {
        return;
    }
    let mut at = w::POINT::default();
    unsafe { _ = w::GetCursorPos(&mut at) };
    let under = crate::list::under_pointer(msg.hwnd, at);
    if under == msg.hwnd {
        return;
    }
    unsafe { _ = w::ScreenToClient(under, &mut at) };
    let relayed = w::MSG { hwnd: under, lParam: ((at.y as u16 as isize) << 16) | (at.x as u16 as isize), ..*msg };
    unsafe { w::SendMessageW(tip as w::HWND, TTM_RELAYEVENT, 0, &relayed as *const w::MSG as isize) };
}

pub(crate) fn set_hover(shared: &Shared, id: NodeId, inside: bool) {
    if let Some(was) = shared.hovers.borrow_mut().get_mut(&id) {
        if *was == inside {
            return;
        }
        *was = inside;
    } else {
        return;
    }
    shared.emit(id, UiEvent::Hover(inside));
}

// ------------------------------------------------------------ clicks

/// A host's click or double click: the nearest node up that asked for it
/// hears it.
pub(crate) fn clicked(hwnd: w::HWND, double: bool) {
    let Some((shared, _, _, _)) = lookup_up(hwnd) else { return };
    let mut at = hwnd;
    while !at.is_null() {
        if let Some((_, id, _)) = lookup(at) {
            let (click, double_click) = shared.clicks.borrow().get(&id).copied().unwrap_or_default();
            if double && double_click {
                shared.emit(id, UiEvent::DoubleClick);
                return;
            }
            if !double && click {
                shared.emit(id, UiEvent::Click);
                return;
            }
        }
        at = unsafe { w::GetParent(at) };
    }
}

// ------------------------------------------------------------ tooltips

const TTM_ADDTOOLW: u32 = 0x432;
const TTM_DELTOOLW: u32 = 0x433;
const TTM_UPDATETIPTEXTW: u32 = 0x439;
const TTM_SETMAXTIPWIDTH: u32 = 0x418;
const TTF_IDISHWND: u32 = 0x1;
const TTF_SUBCLASS: u32 = 0x10;
const TTS_ALWAYSTIP: u32 = 0x1;
const TTS_NOPREFIX: u32 = 0x2;

fn tooltip() -> w::HWND {
    let existing = TOOLTIP.get();
    if existing != 0 {
        return existing as w::HWND;
    }
    let class = wide("tooltips_class32");
    let hwnd = unsafe {
        w::CreateWindowExW(
            0,
            PCWSTR(class.as_ptr()),
            PCWSTR::null(),
            w::WS_POPUP | TTS_ALWAYSTIP | TTS_NOPREFIX,
            w::CW_USEDEFAULT,
            w::CW_USEDEFAULT,
            w::CW_USEDEFAULT,
            w::CW_USEDEFAULT,
            crate::runtime::parking(),
            std::ptr::null_mut(),
            crate::runtime::module(),
            std::ptr::null(),
        )
    };
    // Long tips wrap.
    unsafe { w::SendMessageW(hwnd, TTM_SETMAXTIPWIDTH, 0, 400) };
    TOOLTIP.set(hwnd as isize);
    hwnd
}

/// The platform's tooltip on a control's window; empty takes it away.
pub(crate) fn set_tooltip(hwnd: w::HWND, text: &str, had: bool) {
    let tip = tooltip();
    let text = wide(text);
    let mut info = w::TTTOOLINFOW {
        cbSize: size_of::<w::TTTOOLINFOW>() as u32,
        uFlags: TTF_IDISHWND | TTF_SUBCLASS,
        hwnd: crate::runtime::parking(),
        uId: hwnd as usize,
        lpszText: windows_core::PWSTR(text.as_ptr() as *mut u16),
        ..Default::default()
    };
    let message = match (had, text.len() > 1) {
        (false, true) => TTM_ADDTOOLW,
        (true, true) => TTM_UPDATETIPTEXTW,
        (true, false) => TTM_DELTOOLW,
        (false, false) => return,
    };
    unsafe { w::SendMessageW(tip, message, 0, &mut info as *mut w::TTTOOLINFOW as isize) };
}
