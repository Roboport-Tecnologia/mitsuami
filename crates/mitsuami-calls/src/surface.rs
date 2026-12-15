//! A GPU surface's native surface, through the calls: acquired once the
//! node says it's ready, with its handles from whichever platform
//! extension the instance has (`MIMI_ROP_wayland_surface` and the
//! others), and released when the last `SurfaceHandle` to it goes.

use std::ffi::{CStr, c_void};
use std::num::NonZeroU32;
use std::ptr::NonNull;

use mitsuami_model::raw_window_handle::{
    AppKitWindowHandle, HandleError, RawDisplayHandle, RawWindowHandle, WaylandDisplayHandle, WaylandWindowHandle,
    Win32WindowHandle, WindowsDisplayHandle, XcbDisplayHandle, XcbWindowHandle, XlibDisplayHandle, XlibWindowHandle,
};
use mitsuami_model::surface::{NativeSurface, SurfaceHandle};
use mitsuami_sys as sys;
use mitsuami_sys::extensions::{appkit_surface, wayland_surface, win32_surface, xcb_surface, xlib_surface};

/// A surface the calls acquired.
struct Acquired {
    release: unsafe extern "C" fn(sys::MimiSurface) -> sys::MimiResult,
    surface: sys::MimiSurface,
    /// The window's and the display's; none where the instance enabled no
    /// surface extension, as a surface with nothing to present to has.
    handles: Option<(RawWindowHandle, RawDisplayHandle)>,
}

// The handles are the platform's, which a render thread presents to: what
// `NativeSurface` promises, as the core's backends' surfaces do.
unsafe impl Send for Acquired {}
unsafe impl Sync for Acquired {}

unsafe impl NativeSurface for Acquired {
    fn window_handle(&self) -> Result<RawWindowHandle, HandleError> {
        self.handles.map(|(window, _)| window).ok_or(HandleError::NotSupported)
    }

    fn display_handle(&self) -> Result<RawDisplayHandle, HandleError> {
        self.handles.map(|(_, display)| display).ok_or(HandleError::NotSupported)
    }
}

impl Drop for Acquired {
    fn drop(&mut self) {
        unsafe { (self.release)(self.surface) };
    }
}

/// An extension's function, by name, as the instance has it.
fn find(api: &sys::Api, instance: sys::MimiInstance, name: &CStr) -> Option<unsafe extern "C" fn()> {
    let mut function: sys::PFN_mimiVoidFunction = None;
    unsafe { (api.mimiGetInstanceProcAddr)(instance, name.as_ptr(), &mut function) };
    function
}

/// The ready surface of `node`, with its handles if the instance enabled a
/// surface extension (`.1` is whether it did); `None` where the node's
/// isn't ready.
pub(crate) fn acquire(
    api: &sys::Api,
    instance: sys::MimiInstance,
    node: sys::MimiNode,
) -> Option<(SurfaceHandle, bool)> {
    let mut surface = sys::MimiSurface::NULL;
    if unsafe { (api.mimiAcquireSurface)(node, &mut surface) } != sys::MIMI_SUCCESS {
        return None;
    }
    let handles = unsafe { handles(api, instance, surface) };
    let has = handles.is_some();
    Some((SurfaceHandle::new(Acquired { release: api.mimiReleaseSurface, surface, handles }), has))
}

/// The surface's handles, from the first extension the instance has that
/// gives them.
unsafe fn handles(
    api: &sys::Api,
    instance: sys::MimiInstance,
    surface: sys::MimiSurface,
) -> Option<(RawWindowHandle, RawDisplayHandle)> {
    let enabled = |name: &CStr| {
        let mut on = sys::MIMI_FALSE;
        let asked = unsafe { (api.mimiIsExtensionEnabled)(instance, name.as_ptr(), &mut on) };
        asked == sys::MIMI_SUCCESS && on != sys::MIMI_FALSE
    };
    // Each extension's arm gives its handles or nothing: one that fails
    // (its function missing, a null handle) leaves the next to try.
    macro_rules! get {
        ($extension:expr, $name:literal, $info:ty) => {{
            if !enabled($extension) {
                None
            } else {
                find(api, instance, $name).and_then(|function| {
                    let get = unsafe {
                        std::mem::transmute::<
                            unsafe extern "C" fn(),
                            unsafe extern "C" fn(sys::MimiSurface, *mut $info) -> sys::MimiResult,
                        >(function)
                    };
                    let mut info = <$info>::default();
                    (unsafe { get(surface, &mut info) } == sys::MIMI_SUCCESS).then_some(info)
                })
            }
        }};
    }
    let nonnull = |p: *mut c_void| NonNull::new(p);
    let wayland = || {
        let w =
            get!(wayland_surface::EXTENSION_NAME, c"mimiGetWaylandSurfaceROP", wayland_surface::MimiWaylandSurfaceROP)?;
        Some((
            RawWindowHandle::Wayland(WaylandWindowHandle::new(nonnull(w.surface)?)),
            RawDisplayHandle::Wayland(WaylandDisplayHandle::new(nonnull(w.display)?)),
        ))
    };
    let xlib = || {
        let x = get!(xlib_surface::EXTENSION_NAME, c"mimiGetXlibSurfaceROP", xlib_surface::MimiXlibSurfaceROP)?;
        // Window 0 is X's None: no window.
        if x.window == 0 {
            return None;
        }
        Some((
            RawWindowHandle::Xlib(XlibWindowHandle::new(x.window as std::ffi::c_ulong)),
            RawDisplayHandle::Xlib(XlibDisplayHandle::new(nonnull(x.display), 0)),
        ))
    };
    let xcb = || {
        let x = get!(xcb_surface::EXTENSION_NAME, c"mimiGetXcbSurfaceROP", xcb_surface::MimiXcbSurfaceROP)?;
        Some((
            RawWindowHandle::Xcb(XcbWindowHandle::new(NonZeroU32::new(x.window)?)),
            RawDisplayHandle::Xcb(XcbDisplayHandle::new(nonnull(x.connection), 0)),
        ))
    };
    let appkit = || {
        let a = get!(appkit_surface::EXTENSION_NAME, c"mimiGetAppKitSurfaceROP", appkit_surface::MimiAppKitSurfaceROP)?;
        Some((
            RawWindowHandle::AppKit(AppKitWindowHandle::new(nonnull(a.view)?)),
            RawDisplayHandle::AppKit(mitsuami_model::raw_window_handle::AppKitDisplayHandle::new()),
        ))
    };
    let win32 = || {
        let w = get!(win32_surface::EXTENSION_NAME, c"mimiGetWin32SurfaceROP", win32_surface::MimiWin32SurfaceROP)?;
        let hwnd = std::num::NonZeroIsize::new(w.hwnd as isize)?;
        let mut window = Win32WindowHandle::new(hwnd);
        window.hinstance = std::num::NonZeroIsize::new(w.hinstance as isize);
        Some((RawWindowHandle::Win32(window), RawDisplayHandle::Windows(WindowsDisplayHandle::new())))
    };
    wayland().or_else(xlib).or_else(xcb).or_else(appkit).or_else(win32)
}
