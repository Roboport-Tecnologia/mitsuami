//! The app's own icons as SVG files, which Kirigami's icons and Qt Quick's
//! buttons take as their source: written once per icon to the user's cache,
//! named by their content, and reused for as long as they're there. The
//! folder is on Qt's icon search path, so buttons show them by name: the
//! desktop style colours icons it finds by name, and draws files as they
//! are.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io::Write;
use std::path::{Path, PathBuf};

use mitsuami_core::VectorIcon;

/// The side the file is drawn at; it's a vector, so it scales to any size.
const SIDE: f32 = 16.0;

/// A `file://` URL of the icon's SVG, written if it isn't there yet; empty
/// if it can't be written, which shows no icon.
pub(super) fn file_url(icon: &VectorIcon) -> String {
    // Filled as Breeze's symbolic icons are: KDE's icon loader colours
    // only `ColorScheme-Text`, with the icon's colour or the text's.
    let svg = icon.svg(SIDE).replacen(
        "<path fill=\"#000\"",
        "<style id=\"current-color-scheme\">.ColorScheme-Text{color:#232629;}</style>\
         <path class=\"ColorScheme-Text\" fill=\"currentColor\"",
        1,
    );
    let mut hasher = DefaultHasher::new();
    svg.hash(&mut hasher);
    let Some(dir) = icon_dir() else { return String::new() };
    // `-symbolic`, as icon themes name the icons that take the text colour.
    let path = dir.join(format!("{:016x}-symbolic.svg", hasher.finish()));
    if !path.exists() && write(&dir, &path, &svg).is_err() {
        return String::new();
    }
    crate::ffi::add_icon_fallback_path(&dir);
    crate::list::file_url(&path)
}

/// Writes the file whole or not at all: to a new file of ours first, then
/// renamed over, which replaces whatever is at `path` rather than writing
/// through it.
fn write(dir: &Path, path: &Path, svg: &str) -> std::io::Result<()> {
    use std::sync::atomic::{AtomicU32, Ordering};
    static NEXT: AtomicU32 = AtomicU32::new(0);
    std::fs::create_dir_all(dir)?;
    let temporary = dir.join(format!(".{}-{}.tmp", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    let written = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .and_then(|mut file| file.write_all(svg.as_bytes()))
        .and_then(|()| std::fs::rename(&temporary, path));
    if written.is_err() {
        _ = std::fs::remove_file(&temporary);
    }
    written
}

/// The folder for the icons: in XDG's cache folder, as KDE's apps keep
/// theirs, or without one a folder of this process's own, made once: a
/// shared one in `/tmp` could hold anyone's files, which Qt would show.
fn icon_dir() -> Option<PathBuf> {
    thread_local! {
        static DIR: Option<PathBuf> = std::env::var_os("XDG_CACHE_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache")))
            .map(|cache| cache.join("mitsuami").join("icons"))
            .or_else(|| crate::app::private_dir("mitsuami-icons").ok());
    }
    DIR.with(Clone::clone)
}
