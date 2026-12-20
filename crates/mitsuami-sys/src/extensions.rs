//! The extensions a library may have in it (mitsuami-ffi-platform's), each
//! declared in a module of its own, generated with its header: a plug-in
//! builds on them as an app does, through an instance that enabled them
//! (`Functions::load`). Which a library has depends on its platform; the
//! declarations are all here, as the headers are.

pub mod appkit_native;
pub mod appkit_surface;
pub mod gtk_native;
pub mod qt_native;
pub mod testing;
pub mod wayland_surface;
pub mod win32_native;
pub mod win32_surface;
pub mod winui_native;
pub mod xcb_surface;
pub mod xlib_surface;
