//! Paths at the boundary: in the platform's own encoding, not UTF-8, so
//! every file the platform names reaches the app as it is, and the app can
//! name every file (`docs/paths-and-fatal-errors.md`). On Unix that's the
//! path's bytes; on Windows, WTF-8, UTF-8 that may also carry the lone
//! surrogates a UTF-16 name can hold. Marked `@path` in the source,
//! `path="true"` in the registry.

use std::ffi::{CStr, CString, OsString, c_char};
use std::path::{Path, PathBuf};

use super::*;

/// A path the app passed, NUL-terminated; null is empty.
///
/// # Safety
/// `ptr` is null or points to a NUL-terminated string.
pub(crate) unsafe fn path(ptr: *const c_char, what: &str) -> Result<PathBuf> {
    if ptr.is_null() {
        return Ok(PathBuf::new());
    }
    from_bytes(unsafe { CStr::from_ptr(ptr) }.to_bytes(), what)
}

/// A path from its bytes in the platform's encoding.
pub(crate) fn from_bytes(bytes: &[u8], what: &str) -> Result<PathBuf> {
    #[cfg(unix)]
    {
        let _ = what;
        use std::os::unix::ffi::OsStringExt;
        Ok(PathBuf::from(OsString::from_vec(bytes.to_vec())))
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStringExt;
        let wide = wtf8_to_wide(bytes).ok_or_else(|| Error::of(what, "wtf8", format!("{what} isn't WTF-8")))?;
        Ok(PathBuf::from(OsString::from_wide(&wide)))
    }
}

/// `path` as the app gets it: its bytes in the platform's encoding,
/// NUL-terminated. No platform's paths hold a NUL.
pub(crate) fn c_path(path: &Path) -> CString {
    c_os(path.as_os_str())
}

/// The platform's own string as the app gets it, as a path (a launch's
/// argument): its bytes in the platform's encoding, cut at a NUL, which
/// none holds.
pub(crate) fn c_os(text: &std::ffi::OsStr) -> CString {
    #[cfg(unix)]
    let bytes = {
        use std::os::unix::ffi::OsStrExt;
        text.as_bytes().to_vec()
    };
    #[cfg(windows)]
    let bytes = {
        use std::os::windows::ffi::OsStrExt;
        wide_to_wtf8(&text.encode_wide().collect::<Vec<u16>>())
    };
    let end = bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len());
    CString::new(&bytes[..end]).expect("no NUL left")
}

/// UTF-16 that may hold lone surrogates, as WTF-8: each code point as
/// UTF-8 does, a lone surrogate as the three bytes its value would take.
#[cfg(windows)]
fn wide_to_wtf8(wide: &[u16]) -> Vec<u8> {
    let mut out = Vec::with_capacity(wide.len());
    for unit in char::decode_utf16(wide.iter().copied()) {
        match unit {
            Ok(c) => out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes()),
            Err(lone) => {
                let s = u32::from(lone.unpaired_surrogate());
                out.extend_from_slice(&[
                    0xE0 | (s >> 12) as u8,
                    0x80 | ((s >> 6) & 0x3F) as u8,
                    0x80 | (s & 0x3F) as u8,
                ]);
            }
        }
    }
    out
}

/// WTF-8 as UTF-16, or `None` if it isn't WTF-8: UTF-8, but for three-byte
/// surrogates, which mustn't pair (a pair is one four-byte code point).
#[cfg(windows)]
fn wtf8_to_wide(bytes: &[u8]) -> Option<Vec<u16>> {
    let mut wide = Vec::with_capacity(bytes.len());
    let mut i = 0;
    let continuation = |at: usize| bytes.get(at).filter(|b| *b & 0xC0 == 0x80).map(|b| u32::from(b & 0x3F));
    while i < bytes.len() {
        let b = u32::from(bytes[i]);
        let (point, len) = match b {
            0x00..=0x7F => (b, 1),
            0xC2..=0xDF => ((b & 0x1F) << 6 | continuation(i + 1)?, 2),
            0xE0..=0xEF => {
                let point = (b & 0x0F) << 12 | continuation(i + 1)? << 6 | continuation(i + 2)?;
                if point < 0x800 {
                    return None;
                }
                (point, 3)
            }
            0xF0..=0xF4 => {
                let point =
                    (b & 0x07) << 18 | continuation(i + 1)? << 12 | continuation(i + 2)? << 6 | continuation(i + 3)?;
                if !(0x10000..=0x10FFFF).contains(&point) {
                    return None;
                }
                (point, 4)
            }
            _ => return None,
        };
        if point >= 0x10000 {
            let v = point - 0x10000;
            wide.push(0xD800 | (v >> 10) as u16);
            wide.push(0xDC00 | (v & 0x3FF) as u16);
        } else {
            // A low surrogate right after a lone high one would be a pair,
            // which WTF-8 writes as one four-byte code point. (A four-byte
            // code point's last unit is a low surrogate, so the high one
            // before this can only be lone.)
            let low = (0xDC00..=0xDFFF).contains(&point);
            if low && wide.last().is_some_and(|w| (0xD800..=0xDBFF).contains(w)) {
                return None;
            }
            wide.push(point as u16);
        }
        i += len;
    }
    Some(wide)
}
