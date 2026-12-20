//! Top-level windows' state: maximized, full screen, the frame the app
//! remembers, and where a window opens.

use mitsuami_core::{NodeId, Placement, Point, UiEvent, WindowFrame};

use super::State;
use crate::bindings as w;
use crate::registry::{Shared, WindowInfo};

const WS_POPUP: u32 = 0x8000_0000;
const WS_OVERLAPPEDWINDOW: u32 = 0x00CF_0000;
const SW_MAXIMIZE: i32 = 3;
const SW_SHOWMAXIMIZED: i32 = 3;

impl State {
    /// Maximizes or restores the window, Windows' way. A window not shown
    /// yet takes it as it shows; a test window, which never shows for real,
    /// keeps it (maximizing activates a window: it would take the keys).
    pub(crate) fn set_maximized(&self, id: NodeId, on: bool) {
        let Some(info) = self.shared.window(id) else { return };
        if info.maximized.replace(on) == on || info.full_screen.get() {
            return;
        }
        if !self.options.show_windows || self.pending_show.contains(&id) {
            return;
        }
        let hwnd = info.hwnd as w::HWND;
        unsafe { _ = w::ShowWindow(hwnd, if on { SW_MAXIMIZE } else { w::SW_RESTORE }) };
    }

    /// Full screen as Windows apps do it: no frame, title bar or menu bar,
    /// over the whole monitor; back to the window as it was.
    pub(crate) fn set_full_screen(&self, id: NodeId, on: bool) {
        let Some(info) = self.shared.window(id) else { return };
        if info.full_screen.get() == on {
            return;
        }
        let hwnd = info.hwnd as w::HWND;
        info.placing.set(true);
        unsafe {
            if on {
                let mut placement =
                    w::WINDOWPLACEMENT { length: size_of::<w::WINDOWPLACEMENT>() as u32, ..Default::default() };
                _ = w::GetWindowPlacement(hwnd, &mut placement);
                info.restore.set(Some(placement));
                let menu = w::GetMenu(hwnd);
                info.menu.set(menu as isize);
                _ = w::SetMenu(hwnd, std::ptr::null_mut());
                let style = super::style(hwnd);
                w::SetWindowLongPtrW(hwnd, w::GWL_STYLE, ((style & !WS_OVERLAPPEDWINDOW) | WS_POPUP) as i32 as isize);
                let mut monitor = w::MONITORINFO { cbSize: size_of::<w::MONITORINFO>() as u32, ..Default::default() };
                _ = w::GetMonitorInfoW(w::MonitorFromWindow(hwnd, w::MONITOR_DEFAULTTONEAREST as u32), &mut monitor);
                let r = monitor.rcMonitor;
                info.full_screen.set(true);
                _ = w::SetWindowPos(
                    hwnd,
                    w::HWND_TOP,
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    (w::SWP_NOACTIVATE | w::SWP_FRAMECHANGED) as u32,
                );
            } else {
                info.full_screen.set(false);
                let style = super::style(hwnd);
                let resizable = if info.resizable.get() { 0 } else { 0x0005_0000 };
                w::SetWindowLongPtrW(
                    hwnd,
                    w::GWL_STYLE,
                    (((style & !WS_POPUP) | WS_OVERLAPPEDWINDOW) & !resizable) as i32 as isize,
                );
                _ = w::SetMenu(hwnd, info.menu.replace(0) as w::HMENU);
                if let Some(placement) = info.restore.take() {
                    _ = w::SetWindowPlacement(hwnd, &placement);
                }
                _ = w::SetWindowPos(
                    hwnd,
                    std::ptr::null_mut(),
                    0,
                    0,
                    0,
                    0,
                    (w::SWP_NOMOVE | w::SWP_NOSIZE | w::SWP_NOZORDER | w::SWP_NOACTIVATE | w::SWP_FRAMECHANGED) as u32,
                );
            }
        }
        info.placing.set(false);
        self.shared.report_size(id, &info);
    }

    /// Puts the window at the app's frame: its content at the size, no
    /// larger than the work area of the screen it lands on, its corner
    /// there, on the screen nearest (a display unplugged since).
    pub(crate) fn set_frame(&self, id: NodeId, frame: &WindowFrame) {
        let Some(info) = self.shared.window(id) else { return };
        let hwnd = info.hwnd as w::HWND;
        info.frame.set(Some(*frame));
        info.framed.set(true);
        info.placing.set(true);
        self.resize(id, frame.size);
        if let Some(position) = frame.position {
            unsafe {
                let mut r = w::RECT::default();
                _ = w::GetWindowRect(hwnd, &mut r);
                let (width, height) = (r.right - r.left, r.bottom - r.top);
                let target = w::RECT {
                    left: position.x as i32,
                    top: position.y as i32,
                    right: position.x as i32 + width,
                    bottom: position.y as i32 + height,
                };
                let mut monitor = w::MONITORINFO { cbSize: size_of::<w::MONITORINFO>() as u32, ..Default::default() };
                _ = w::GetMonitorInfoW(w::MonitorFromRect(&target, w::MONITOR_DEFAULTTONEAREST as u32), &mut monitor);
                let work = monitor.rcWork;
                let x = target.left.min(work.right - width).max(work.left);
                let y = target.top.min(work.bottom - height).max(work.top);
                _ = w::SetWindowPos(
                    hwnd,
                    std::ptr::null_mut(),
                    x,
                    y,
                    0,
                    0,
                    (w::SWP_NOSIZE | w::SWP_NOZORDER | w::SWP_NOACTIVATE) as u32,
                );
            }
        }
        info.placing.set(false);
        report_frame(&self.shared, id, &info);
    }

    /// Where a window opens, as it's about to show: centred if the app
    /// asked and no frame placed it.
    pub(crate) fn place_new_window(&self, id: NodeId) {
        let Some(info) = self.shared.window(id) else { return };
        let placement = self.nodes.get(&id).and_then(|n| mitsuami_core::find_prop!(n.props, Placement));
        if placement == Some(Placement::Centred) && !info.framed.get() {
            super::apply::centre(info.hwnd as w::HWND);
        }
    }

    /// How a window shows: maximized if the app asked.
    pub(crate) fn show_command(&self, id: NodeId) -> i32 {
        match self.shared.window(id) {
            Some(info) if info.maximized.get() && !info.full_screen.get() => SW_SHOWMAXIMIZED,
            _ => w::SW_SHOW,
        }
    }
}

/// The window's restored frame changed: report it, unless it's in full
/// screen, maximized or minimized, or the app is placing it.
pub(crate) fn report_frame(shared: &Shared, id: NodeId, info: &WindowInfo) {
    let hwnd = info.hwnd as w::HWND;
    if info.placing.get()
        || info.full_screen.get()
        || unsafe { w::IsZoomed(hwnd).as_bool() || w::IsIconic(hwnd).as_bool() }
    {
        return;
    }
    let mut r = w::RECT::default();
    unsafe { _ = w::GetWindowRect(hwnd, &mut r) };
    let Some(size) = info.reported.get() else { return };
    let frame = WindowFrame { position: Some(Point::new(r.left as f32, r.top as f32)), size };
    if info.frame.replace(Some(frame)) != Some(frame) {
        shared.emit(id, UiEvent::FrameChanged(frame));
    }
}
