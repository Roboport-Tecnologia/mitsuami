//! What controls draw: text colours, icons (Segoe Fluent Icons glyphs),
//! images (pixels in a window of our own), separators, spinners and
//! groups' boxes.

use std::cell::RefCell;
use std::collections::HashMap;

use mitsuami_core::{Color, ImageFit, ImageSource, Pixels};
use windows_core::PCWSTR;

use crate::bindings as w;
use crate::runtime::{self, pcwstr, wide};

pub(crate) const IMAGE_CLASS: &str = "MitsuamiWin32Image";
pub(crate) const SS_ETCHEDHORZ: u32 = 0x10;
pub(crate) const SS_ETCHEDVERT: u32 = 0x11;
const SS_CENTERIMAGE: u32 = 0x200;
pub(crate) const BS_GROUPBOX: u32 = 7;

/// A colour as Windows draws it now: the system's colours for the
/// semantic ones, which follow high contrast; Fluent's for those it has
/// no system colour for.
pub(crate) fn colorref(color: Color) -> u32 {
    let rgb = |r: u32, g: u32, b: u32| r | (g << 8) | (b << 16);
    let system = |index: i32| unsafe { w::GetSysColor(index) };
    match color {
        Color::Label => system(w::COLOR_WINDOWTEXT),
        Color::SecondaryLabel | Color::Placeholder => system(w::COLOR_GRAYTEXT),
        Color::Accent => system(w::COLOR_HOTLIGHT),
        Color::Separator => system(w::COLOR_3DSHADOW),
        Color::ControlBackground => system(w::COLOR_WINDOW),
        Color::WindowBackground => system(w::COLOR_BTNFACE),
        Color::OnAccent => system(w::COLOR_HIGHLIGHTTEXT),
        // Fluent's light critical, caution and success text.
        Color::Error => rgb(0xC4, 0x2B, 0x1C),
        Color::Warning => rgb(0x9D, 0x5D, 0x00),
        Color::Success => rgb(0x0F, 0x7B, 0x0F),
        Color::Rgba(r, g, b, _) => rgb(r.into(), g.into(), b.into()),
    }
}

thread_local! {
    /// Icon fonts by pixel size, for the thread's life.
    static ICON_FONTS: RefCell<HashMap<i32, w::HFONT>> = RefCell::new(HashMap::new());
    /// The icon font's face: Windows 11's, or Windows 10's.
    static ICON_FACE: RefCell<Option<&'static str>> = const { RefCell::new(None) };
    /// Each image window's bitmap (premultiplied BGRA), size and fit.
    static IMAGES: RefCell<HashMap<isize, Picture>> = RefCell::new(HashMap::new());
}

/// Segoe Fluent Icons where it's installed (Windows 11), else Segoe MDL2
/// Assets, which has the same code points for most glyphs.
fn icon_face() -> &'static str {
    if let Some(face) = ICON_FACE.with_borrow(|f| *f) {
        return face;
    }
    let installed = |face: &str| unsafe {
        let font = make_font(face, 16);
        let dc = w::GetDC(std::ptr::null_mut());
        let old = w::SelectObject(dc, font as w::HGDIOBJ);
        let mut name = [0u16; 32];
        let len = w::GetTextFaceW(dc, name.len() as i32, windows_core::PWSTR(name.as_mut_ptr()));
        w::SelectObject(dc, old);
        w::ReleaseDC(std::ptr::null_mut(), dc);
        _ = w::DeleteObject(font as w::HGDIOBJ);
        String::from_utf16_lossy(&name[..(len.max(1) - 1) as usize]) == face
    };
    let face = if installed("Segoe Fluent Icons") { "Segoe Fluent Icons" } else { "Segoe MDL2 Assets" };
    ICON_FACE.with_borrow_mut(|f| *f = Some(face));
    face
}

fn make_font(face: &str, pixels: i32) -> w::HFONT {
    let mut font = w::LOGFONTW { lfHeight: -pixels, lfWeight: w::FW_NORMAL, ..Default::default() };
    for (slot, c) in font.lfFaceName.iter_mut().zip(face.encode_utf16()) {
        *slot = c;
    }
    unsafe { w::CreateFontIndirectW(&font) }
}

/// The icon font at this many pixels.
pub(crate) fn icon_font(pixels: i32) -> w::HFONT {
    let face = icon_face();
    ICON_FONTS.with_borrow_mut(|fonts| *fonts.entry(pixels).or_insert_with(|| make_font(face, pixels)))
}

/// An icon: its glyph, centred in its frame.
pub(crate) const ICON_STYLE: u32 = (w::SS_CENTER | w::SS_NOPREFIX) as u32 | SS_CENTERIMAGE;

struct Picture {
    bitmap: w::HBITMAP,
    width: i32,
    height: i32,
    fit: Option<ImageFit>,
}

/// Shows these pixels, or a file's (not read yet: nothing).
pub(crate) fn set_image(hwnd: w::HWND, source: &ImageSource) {
    let bitmap = match source {
        ImageSource::Pixels(pixels) => bitmap(pixels),
        ImageSource::File(_) => None,
    };
    IMAGES.with_borrow_mut(|images| {
        let fit = images.get(&(hwnd as isize)).and_then(|p| p.fit);
        if let Some(old) = images.remove(&(hwnd as isize)) {
            unsafe { _ = w::DeleteObject(old.bitmap as w::HGDIOBJ) };
        }
        if let Some((bitmap, width, height)) = bitmap {
            images.insert(hwnd as isize, Picture { bitmap, width, height, fit });
        }
    });
    unsafe { _ = w::InvalidateRect(hwnd, std::ptr::null(), true.into()) };
}

pub(crate) fn set_fit(hwnd: w::HWND, fit: ImageFit) {
    IMAGES.with_borrow_mut(|images| {
        if let Some(picture) = images.get_mut(&(hwnd as isize)) {
            picture.fit = Some(fit);
        }
    });
    unsafe { _ = w::InvalidateRect(hwnd, std::ptr::null(), true.into()) };
}

pub(crate) fn forget_image(hwnd: w::HWND) {
    if let Some(old) = IMAGES.with_borrow_mut(|images| images.remove(&(hwnd as isize))) {
        unsafe { _ = w::DeleteObject(old.bitmap as w::HGDIOBJ) };
    }
}

/// A top-down 32-bit DIB of the pixels, premultiplied, as `AlphaBlend`
/// takes them.
fn bitmap(pixels: &Pixels) -> Option<(w::HBITMAP, i32, i32)> {
    // Sizes a bitmap can have, and a length that fits in memory.
    let (width, height) = (i32::try_from(pixels.width()).ok()?, i32::try_from(pixels.height()).ok()?);
    let len = (pixels.width() as usize).checked_mul(pixels.height() as usize)?.checked_mul(4)?;
    if width == 0 || height == 0 || pixels.rgba().len() < len {
        return None;
    }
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
    let bitmap = unsafe {
        w::CreateDIBSection(std::ptr::null_mut(), &info, w::DIB_RGB_COLORS as u32, &mut bits, std::ptr::null_mut(), 0)
    };
    if bitmap.is_null() {
        return None;
    }
    let out = unsafe { std::slice::from_raw_parts_mut(bits as *mut u8, len) };
    for (to, from) in out.chunks_exact_mut(4).zip(pixels.rgba().chunks_exact(4)) {
        let a = u16::from(from[3]);
        let pre = |c: u8| ((u16::from(c) * a + 127) / 255) as u8;
        to.copy_from_slice(&[pre(from[2]), pre(from[1]), pre(from[0]), from[3]]);
    }
    Some((bitmap, width, height))
}

/// Paints an image window: the picture as large as fits, keeping its
/// proportions (`Contain`, the default), or over the whole frame.
pub(crate) unsafe extern "system" fn image_proc(
    hwnd: w::HWND,
    message: u32,
    wparam: w::WPARAM,
    lparam: w::LPARAM,
) -> w::LRESULT {
    if message != w::WM_PAINT as u32 {
        return unsafe { w::DefWindowProcW(hwnd, message, wparam, lparam) };
    }
    unsafe {
        let mut paint = w::PAINTSTRUCT::default();
        let dc = w::BeginPaint(hwnd, &mut paint);
        let mut client = w::RECT::default();
        _ = w::GetClientRect(hwnd, &mut client);
        IMAGES.with_borrow(|images| {
            let Some(picture) = images.get(&(hwnd as isize)) else { return };
            let (fw, fh) = (client.right, client.bottom);
            let (x, y, dw, dh) = match picture.fit.unwrap_or(ImageFit::Contain) {
                ImageFit::Stretch => (0, 0, fw, fh),
                ImageFit::Contain => {
                    let scale = (fw as f32 / picture.width as f32).min(fh as f32 / picture.height as f32);
                    let (dw, dh) =
                        ((picture.width as f32 * scale).round() as i32, (picture.height as f32 * scale).round() as i32);
                    ((fw - dw) / 2, (fh - dh) / 2, dw, dh)
                }
            };
            let memory = w::CreateCompatibleDC(dc);
            let old = w::SelectObject(memory, picture.bitmap as w::HGDIOBJ);
            let blend = w::BLENDFUNCTION {
                BlendOp: w::AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: w::AC_SRC_ALPHA as u8,
            };
            _ = w::AlphaBlend(dc, x, y, dw, dh, memory, 0, 0, picture.width, picture.height, blend);
            w::SelectObject(memory, old);
            _ = w::DeleteDC(memory);
        });
        _ = w::EndPaint(hwnd, &paint);
    }
    0
}

/// A window of a class of ours, out of any tree for now.
pub(crate) fn create_child(class: &str, style: u32) -> w::HWND {
    let class = wide(class);
    unsafe {
        w::CreateWindowExW(
            0,
            pcwstr(&class),
            PCWSTR::null(),
            (w::WS_CHILD | w::WS_VISIBLE | w::WS_CLIPSIBLINGS) as u32 | style,
            0,
            0,
            0,
            0,
            runtime::parking(),
            std::ptr::null_mut(),
            runtime::module(),
            std::ptr::null(),
        )
    }
}

thread_local! {
    /// The icon each button shows, to free when it changes.
    static BUTTON_ICONS: RefCell<HashMap<isize, w::HICON>> = RefCell::new(HashMap::new());
}

const BM_SETIMAGE: u32 = 0xF7;
const IMAGE_ICON: usize = 1;
pub(crate) const BS_ICON: u32 = 0x40;
const ANTIALIASED_QUALITY: u8 = 4;

/// Shows a glyph on a button, before its caption, or alone with
/// `alone` (its caption stays its accessible name); an empty one, none.
pub(crate) fn set_button_icon(hwnd: w::HWND, glyph: &str, color: Option<Color>, alone: bool) {
    let dpi = unsafe { w::GetDpiForWindow(hwnd) }.max(96);
    let pixels = (16.0 * dpi as f32 / 96.0).round() as i32;
    let color = colorref(color.unwrap_or(Color::Label));
    let icon = if glyph.is_empty() { std::ptr::null_mut() } else { glyph_icon(glyph, pixels, color) };
    let shows = !icon.is_null();
    super::set_style(hwnd, BS_ICON, if alone && shows { BS_ICON } else { 0 });
    unsafe { w::SendMessageW(hwnd, BM_SETIMAGE, IMAGE_ICON, icon as isize) };
    let old = BUTTON_ICONS.with_borrow_mut(|icons| {
        if shows { icons.insert(hwnd as isize, icon) } else { icons.remove(&(hwnd as isize)) }
    });
    if let Some(old) = old {
        unsafe { _ = w::DestroyIcon(old) };
    }
}

pub(crate) fn forget_button_icon(hwnd: w::HWND) {
    if let Some(old) = BUTTON_ICONS.with_borrow_mut(|icons| icons.remove(&(hwnd as isize))) {
        unsafe { _ = w::DestroyIcon(old) };
    }
}

/// A glyph as an icon of this many pixels, in the window text's colour;
/// none for none.
pub(crate) fn glyph(glyph: &str, pixels: i32) -> w::HICON {
    if glyph.is_empty() {
        return std::ptr::null_mut();
    }
    glyph_icon(glyph, pixels, colorref(Color::Label))
}

/// A glyph of the icon font as an icon of this many pixels, in a colour:
/// drawn white on black, its brightness then the icon's alpha.
fn glyph_icon(glyph: &str, pixels: i32, color: u32) -> w::HICON {
    unsafe {
        let info = w::BITMAPINFO {
            bmiHeader: w::BITMAPINFOHEADER {
                biSize: size_of::<w::BITMAPINFOHEADER>() as u32,
                biWidth: pixels,
                biHeight: -pixels,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: w::BI_RGB as u32,
                ..Default::default()
            },
            ..Default::default()
        };
        let dc = w::CreateCompatibleDC(std::ptr::null_mut());
        let mut bits = std::ptr::null_mut();
        let color_bitmap = w::CreateDIBSection(dc, &info, w::DIB_RGB_COLORS as u32, &mut bits, std::ptr::null_mut(), 0);
        if color_bitmap.is_null() {
            _ = w::DeleteDC(dc);
            return std::ptr::null_mut();
        }
        let old = w::SelectObject(dc, color_bitmap as w::HGDIOBJ);
        let mut font = w::LOGFONTW { lfHeight: -pixels, lfWeight: w::FW_NORMAL, ..Default::default() };
        font.lfQuality = ANTIALIASED_QUALITY;
        for (slot, c) in font.lfFaceName.iter_mut().zip(icon_face().encode_utf16()) {
            *slot = c;
        }
        let font = w::CreateFontIndirectW(&font);
        let old_font = w::SelectObject(dc, font as w::HGDIOBJ);
        w::SetBkMode(dc, w::TRANSPARENT);
        w::SetTextColor(dc, 0x00FF_FFFF);
        let text: Vec<u16> = glyph.encode_utf16().collect();
        let mut rect = w::RECT { left: 0, top: 0, right: pixels, bottom: pixels };
        w::DrawTextW(
            dc,
            PCWSTR(text.as_ptr()),
            text.len() as i32,
            &mut rect,
            (w::DT_CENTER | w::DT_VCENTER | w::DT_SINGLELINE | w::DT_NOPREFIX) as u32,
        );
        w::SelectObject(dc, old_font);
        _ = w::DeleteObject(font as w::HGDIOBJ);
        w::SelectObject(dc, old);
        _ = w::DeleteDC(dc);
        let out = std::slice::from_raw_parts_mut(bits as *mut u8, (pixels * pixels * 4) as usize);
        let (r, g, b) = ((color & 0xff) as u8, ((color >> 8) & 0xff) as u8, ((color >> 16) & 0xff) as u8);
        for pixel in out.chunks_exact_mut(4) {
            let alpha = pixel[0].max(pixel[1]).max(pixel[2]);
            pixel.copy_from_slice(&[b, g, r, alpha]);
        }
        let mask = w::CreateBitmap(pixels, pixels, 1, 1, std::ptr::null());
        let icon_info = w::ICONINFO { fIcon: true.into(), hbmMask: mask, hbmColor: color_bitmap, ..Default::default() };
        let icon = w::CreateIconIndirect(&icon_info);
        _ = w::DeleteObject(mask as w::HGDIOBJ);
        _ = w::DeleteObject(color_bitmap as w::HGDIOBJ);
        icon
    }
}
