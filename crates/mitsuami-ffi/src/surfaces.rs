//! GPU surfaces: their handles, size and input.

use super::*;

/// The surfaces handed out, by handle: any thread reads them.
pub(crate) static SURFACES: Mutex<Option<HashMap<u64, mitsuami::core::SurfaceHandle>>> = Mutex::new(None);
pub(crate) static NEXT_SURFACE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

pub(crate) fn keep_surface(handle: mitsuami::core::SurfaceHandle) -> u64 {
    let id = NEXT_SURFACE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    SURFACES.lock().unwrap().get_or_insert_with(HashMap::new).insert(id, handle);
    id
}

pub(crate) fn surface<T>(id: u64, f: impl FnOnce(&mitsuami::core::SurfaceHandle) -> T) -> Result<T, String> {
    SURFACES.lock().unwrap().as_ref().and_then(|s| s.get(&id)).map(f).ok_or_else(|| format!("no surface {id}"))
}

/// A GPU surface's native handles, as `raw-window-handle` describes them,
/// for a GPU API to make its surface on: `platform` is `None`, `Wayland`
/// (`display` the `wl_display`, `window` the `wl_surface`), `Xlib`
/// (`display` the `Display`, `window_id` the window), `Xcb` (`display` the
/// connection, `window_id` the window), `AppKit` (`window` the `NSView`,
/// layer-backed), `Win32` (`window` the `HWND`, `display` the
/// `HINSTANCE`), 0 to 5.
#[repr(C)]
pub struct MitsuamiSurfaceHandles {
    pub platform: u32,
    pub display: *mut c_void,
    pub window: *mut c_void,
    pub window_id: u64,
}

/// A GPU surface's native handles, from any thread; they stay valid until
/// `mitsuami_surface_release`, even after the widget is gone. False if the
/// handle is unknown or the platform's is none of these (a headless one).
///
/// # Safety
/// `out` is valid for a write.
#[unsafe(no_mangle)]
#[allow(clippy::useless_conversion, reason = "an Xlib window is a c_ulong, 32 bits on Windows")]
pub unsafe extern "C" fn mitsuami_surface_handles(id: u64, out: *mut MitsuamiSurfaceHandles) -> bool {
    use mitsuami::raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
    guard(|| {
        let handles = surface(id, |s| {
            let window = s.window_handle().map(|w| w.as_raw()).map_err(|e| e.to_string())?;
            let display = s.display_handle().map(|d| d.as_raw()).map_err(|e| e.to_string())?;
            let null = std::ptr::null_mut::<c_void>();
            let opt = |p: Option<std::ptr::NonNull<c_void>>| p.map_or(null, |p| p.as_ptr());
            Ok::<_, String>(match (window, display) {
                (RawWindowHandle::Wayland(w), RawDisplayHandle::Wayland(d)) => MitsuamiSurfaceHandles {
                    platform: 1,
                    display: d.display.as_ptr(),
                    window: w.surface.as_ptr(),
                    window_id: 0,
                },
                (RawWindowHandle::Xlib(w), RawDisplayHandle::Xlib(d)) => MitsuamiSurfaceHandles {
                    platform: 2,
                    display: opt(d.display),
                    window: null,
                    window_id: u64::from(w.window),
                },
                (RawWindowHandle::Xcb(w), RawDisplayHandle::Xcb(d)) => MitsuamiSurfaceHandles {
                    platform: 3,
                    display: opt(d.connection),
                    window: null,
                    window_id: u64::from(w.window.get()),
                },
                (RawWindowHandle::AppKit(w), _) => {
                    MitsuamiSurfaceHandles { platform: 4, display: null, window: w.ns_view.as_ptr(), window_id: 0 }
                }
                (RawWindowHandle::Win32(w), _) => MitsuamiSurfaceHandles {
                    platform: 5,
                    display: w.hinstance.map_or(null, |h| h.get() as *mut c_void),
                    window: w.hwnd.get() as *mut c_void,
                    window_id: 0,
                },
                _ => return Err("the platform's surface isn't one the C ABI describes".to_string()),
            })
        })??;
        unsafe { out.write(handles) };
        Ok(())
    })
    .is_some()
}

/// A GPU surface's size in pixels, and its scale (pixels to a point), into
/// `out` (width, height, scale), from any thread: a render thread reads it
/// before each frame. False if the handle is unknown.
///
/// # Safety
/// `out` holds three floats.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_surface_size(id: u64, out: *mut f32) -> bool {
    guard(|| {
        let size = surface(id, |s| s.size())?;
        let values = [size.width as f32, size.height as f32, size.scale];
        unsafe { std::ptr::copy_nonoverlapping(values.as_ptr(), out, 3) };
        Ok(())
    })
    .is_some()
}

/// Lets a GPU surface's handle go, once the app's GPU surface on it is
/// gone: the native surface lives until then. Any thread.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_surface_release(id: u64) -> bool {
    guard(|| match SURFACES.lock().unwrap().as_mut().and_then(|s| s.remove(&id)) {
        Some(_) => Ok(()),
        None => Err(format!("no surface {id}")),
    })
    .is_some()
}
