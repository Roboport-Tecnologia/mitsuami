//! Captures: the window's client area as it prints itself, cropped to the
//! node.

use mitsuami_core::backend::{CaptureError, Image};

use crate::bindings as w;
use crate::registry::scale;

const PW_CLIENTONLY: u32 = 1;
const PW_RENDERFULLCONTENT: u32 = 2;

pub(crate) fn capture(hwnd: w::HWND, is_window: bool) -> Result<Image, CaptureError> {
    let window = unsafe { w::GetAncestor(hwnd, w::GA_ROOT as u32) };
    let mut client = w::RECT::default();
    unsafe { _ = w::GetClientRect(window, &mut client) };
    let mut area = client;
    if !is_window {
        unsafe {
            _ = w::GetWindowRect(hwnd, &mut area);
            w::MapWindowPoints(std::ptr::null_mut(), window, (&mut area as *mut w::RECT).cast(), 2);
        }
    }
    // What the compositor has may be older than the window: it draws
    // itself now, and the next composition takes it.
    unsafe {
        _ = w::RedrawWindow(
            window,
            std::ptr::null(),
            std::ptr::null_mut(),
            (w::RDW_INVALIDATE | w::RDW_ERASE | w::RDW_UPDATENOW | w::RDW_ALLCHILDREN) as u32,
        );
        _ = w::DwmFlush();
    }
    print_window(window, client, area, scale(window))
}

fn print_window(window: w::HWND, client: w::RECT, area: w::RECT, scale: f32) -> Result<Image, CaptureError> {
    let (width, height) = (client.right - client.left, client.bottom - client.top);
    if width <= 0 || height <= 0 {
        return Err(CaptureError::Failed("the window has no size".into()));
    }
    unsafe {
        let screen = w::GetDC(std::ptr::null_mut());
        let dc = w::CreateCompatibleDC(screen);
        w::ReleaseDC(std::ptr::null_mut(), screen);
        let info = w::BITMAPINFO {
            bmiHeader: w::BITMAPINFOHEADER {
                biSize: size_of::<w::BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: w::BI_RGB as u32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let bitmap = w::CreateDIBSection(dc, &info, w::DIB_RGB_COLORS as u32, &mut bits, std::ptr::null_mut(), 0);
        if bitmap.is_null() {
            _ = w::DeleteDC(dc);
            return Err(CaptureError::Failed("no bitmap".into()));
        }
        let old = w::SelectObject(dc, bitmap as w::HGDIOBJ);
        let printed = w::PrintWindow(window, dc, PW_CLIENTONLY | PW_RENDERFULLCONTENT).as_bool();
        let pixels = std::slice::from_raw_parts(bits as *const u8, (width * height * 4) as usize);
        let left = area.left.clamp(0, width);
        let top = area.top.clamp(0, height);
        let right = area.right.clamp(left, width);
        let bottom = area.bottom.clamp(top, height);
        let mut rgba = Vec::with_capacity(((right - left) * (bottom - top) * 4) as usize);
        for y in top..bottom {
            for x in left..right {
                let i = ((y * width + x) * 4) as usize;
                rgba.extend_from_slice(&[pixels[i + 2], pixels[i + 1], pixels[i], 255]);
            }
        }
        w::SelectObject(dc, old);
        _ = w::DeleteObject(bitmap as w::HGDIOBJ);
        _ = w::DeleteDC(dc);
        if !printed {
            return Err(CaptureError::Failed("PrintWindow failed".into()));
        }
        Ok(Image { width: (right - left) as u32, height: (bottom - top) as u32, scale_factor: scale, rgba })
    }
}
