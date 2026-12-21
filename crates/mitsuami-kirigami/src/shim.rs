//! Loading the C++ layer's own library (the `dlopen` feature), which links
//! Qt: the program links none, so it starts where Qt isn't installed.
//!
//! The crate carries the library, so the app is still one file and no
//! folder is searched for it, where another could be put in its place. It's
//! loaded from memory (a `memfd`) and stays loaded for the process.

use std::ffi::{CStr, c_char, c_void};
use std::io::Write;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};

static LIBRARY: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/libmitsuami_kirigami_shim.so"));

/// Loads the library, and Qt's with it: a handle to it, or why not.
pub(crate) fn open() -> Result<*mut c_void, String> {
    if LIBRARY.is_empty() {
        return Err("the C++ layer wasn't built (MITSUAMI_SKIP_QT)".into());
    }
    let fd = unsafe { libc::memfd_create(c"mitsuami-kirigami-shim".as_ptr(), libc::MFD_CLOEXEC) };
    if fd < 0 {
        return Err(format!("memfd_create: {}", std::io::Error::last_os_error()));
    }
    // SAFETY: a descriptor memfd_create just gave, owned by no one else.
    let fd = unsafe { OwnedFd::from_raw_fd(fd) };
    std::fs::File::from(fd.try_clone().map_err(|e| e.to_string())?)
        .write_all(LIBRARY)
        .map_err(|e| format!("writing the C++ layer: {e}"))?;
    let path = format!("/proc/self/fd/{}\0", fd.as_raw_fd());
    // Now: a function Qt's libraries lack is said here, not when called.
    // Local: its symbols aren't the program's to find.
    let library = unsafe { libc::dlopen(path.as_ptr().cast(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
    if library.is_null() {
        return Err(dlerror());
    }
    Ok(library)
}

/// The function `name` (NUL-terminated) in `library`.
pub(crate) fn symbol(library: *mut c_void, name: &str) -> Result<*mut c_void, String> {
    let symbol = unsafe { libc::dlsym(library, name.as_ptr().cast()) };
    if symbol.is_null() {
        return Err(format!("the C++ layer has no {}", name.trim_end_matches('\0')));
    }
    Ok(symbol)
}

fn dlerror() -> String {
    let why: *const c_char = unsafe { libc::dlerror() };
    if why.is_null() {
        return "dlopen failed".into();
    }
    unsafe { CStr::from_ptr(why) }.to_string_lossy().into_owned()
}
