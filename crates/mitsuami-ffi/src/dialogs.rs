//! Alerts, file dialogs and other services.

use super::*;

// Alerts and file dialogs. They never block: the answer comes to a
// callback, on the UI thread.

/// Shows an alert on `window` (0: the focused one), its buttons in order
/// of importance, the first the default; `style` is `Info`, `Warning` or
/// `Critical`, 0 to 2; `destructive` is the index of the button that
/// destroys something (Delete), drawn so where the platform's alerts draw
/// one, or negative for none. `answer(user, index)` gets the button chosen.
///
/// # Safety
/// The strings are as [`string`] and [`strings`] say.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_alert(
    window: u32,
    title: MitsuamiStr,
    message: MitsuamiStr,
    buttons: *const MitsuamiStr,
    count: usize,
    style: u32,
    destructive: isize,
    answer: extern "C" fn(*mut c_void, usize),
    user: *mut c_void,
) -> bool {
    let user = user as usize;
    guard(|| {
        let ui = ui()?;
        let (title, message) = unsafe { (string(title.ptr, title.len)?, string(message.ptr, message.len)?) };
        let mut alert = Alert::new(title);
        if !message.is_empty() {
            alert = alert.message(message);
        }
        alert.buttons = unsafe { strings(buttons, count)? };
        alert.style = match style {
            0 => AlertStyle::Info,
            1 => AlertStyle::Warning,
            2 => AlertStyle::Critical,
            _ => return Err(format!("bad alert style {style}")),
        };
        alert.destructive = match usize::try_from(destructive) {
            Ok(i) if i < count => Some(i),
            Ok(_) => return Err(format!("no button {destructive} of {count} to be destructive")),
            Err(_) => None,
        };
        let reply = ui.alert((window != 0).then(|| node(window)), alert);
        ui.spawn_local(async move {
            let index = reply.await;
            answer(user as *mut c_void, index);
        });
        Ok(())
    })
    .is_some()
}

/// Asks for files to open, or with `folders` for folders, on `window` (0:
/// the focused one), starting in `start_folder` if it's there.
/// `answer(user, paths, count)` gets what was chosen: none if cancelled.
///
/// # Safety
/// The strings are as [`string`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_open_file(
    window: u32,
    title: MitsuamiStr,
    folders: bool,
    multiple: bool,
    start_folder: MitsuamiStr,
    answer: extern "C" fn(*mut c_void, *const MitsuamiStr, usize),
    user: *mut c_void,
) -> bool {
    unsafe {
        mitsuami_open_file_filtered(window, title, folders, multiple, start_folder, std::ptr::null(), 0, answer, user)
    }
}

/// A kind of file an open dialog offers: its name, and its extensions
/// (without the dot); none: every file, as an "All files" choice after the
/// others.
#[repr(C)]
pub struct MitsuamiFileFilter {
    pub name: MitsuamiStr,
    pub extensions: *const MitsuamiStr,
    pub count: usize,
}

/// As [`mitsuami_open_file`], with the kinds of file the dialog offers, the
/// first chosen to start with.
///
/// # Safety
/// As [`mitsuami_open_file`]'s, and `filters` points to `filter_count`
/// filters, each to its `count` extensions.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn mitsuami_open_file_filtered(
    window: u32,
    title: MitsuamiStr,
    folders: bool,
    multiple: bool,
    start_folder: MitsuamiStr,
    filters: *const MitsuamiFileFilter,
    filter_count: usize,
    answer: extern "C" fn(*mut c_void, *const MitsuamiStr, usize),
    user: *mut c_void,
) -> bool {
    let user = user as usize;
    guard(|| {
        let ui = ui()?;
        let (title, start) = unsafe { (string(title.ptr, title.len)?, string(start_folder.ptr, start_folder.len)?) };
        let mut request = OpenFile::new();
        if !title.is_empty() {
            request = request.title(title);
        }
        request.directories = folders;
        request.multiple = multiple;
        request.start_folder = (!start.is_empty()).then(|| start.into());
        for filter in unsafe { file_filters(filters, filter_count)? } {
            request = request.filter(filter);
        }
        let reply = ui.open_file((window != 0).then(|| node(window)), request);
        ui.spawn_local(async move {
            let paths: Vec<String> =
                reply.await.unwrap_or_default().iter().map(|p| p.to_string_lossy().into_owned()).collect();
            let strs: Vec<MitsuamiStr> = paths.iter().map(|p| MitsuamiStr { ptr: p.as_ptr(), len: p.len() }).collect();
            answer(user as *mut c_void, strs.as_ptr(), strs.len());
        });
        Ok(())
    })
    .is_some()
}

/// A key and its modifiers. `key` is a `MitsuamiKey`; `ch` is the
/// character for `Char` and the number for `F` (1 for F1).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MitsuamiShortcut {
    pub key: u32,
    pub ch: u32,
    /// ⌘ on macOS, Ctrl elsewhere.
    pub primary: bool,
    pub shift: bool,
    pub alt: bool,
}

#[repr(u32)]
pub enum MitsuamiKey {
    Char = 0,
    Enter = 1,
    Escape = 2,
    Tab = 3,
    /// The key that deletes backwards: Delete (⌫) on Apple keyboards.
    Backspace = 4,
    /// The key that deletes forwards.
    Delete = 5,
    Up = 6,
    Down = 7,
    Left = 8,
    Right = 9,
    Home = 10,
    End = 11,
    PageUp = 12,
    PageDown = 13,
    F = 14,
}

pub(crate) fn shortcut(s: &MitsuamiShortcut) -> Result<Shortcut, String> {
    let key = match s.key {
        0 => Key::Char(char::from_u32(s.ch).ok_or_else(|| format!("bad character {}", s.ch))?),
        1 => Key::Enter,
        2 => Key::Escape,
        3 => Key::Tab,
        4 => Key::Backspace,
        5 => Key::Delete,
        6 => Key::Up,
        7 => Key::Down,
        8 => Key::Left,
        9 => Key::Right,
        10 => Key::Home,
        11 => Key::End,
        12 => Key::PageUp,
        13 => Key::PageDown,
        14 => Key::F(u8::try_from(s.ch).map_err(|_| format!("bad function key {}", s.ch))?),
        key => return Err(format!("unknown key {key}")),
    };
    let mut shortcut = if s.primary { Shortcut::primary(key) } else { Shortcut::new(key) };
    if s.shift {
        shortcut = shortcut.shift();
    }
    if s.alt {
        shortcut = shortcut.alt();
    }
    Ok(shortcut)
}

/// The keys a container, list or table takes while it, or a control in
/// it, has keyboard focus and the focused control doesn't use them: each
/// is reported as a `Key` event with its index here. On a text input or
/// search field, the keys it takes before its own editing (the arrows,
/// Return, Escape). None: it takes none.
///
/// # Safety
/// `keys` points to `count` shortcuts.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_set_keys(id: u32, keys: *const MitsuamiShortcut, count: usize) -> bool {
    guard(|| {
        let keys = if count == 0 { &[][..] } else { unsafe { std::slice::from_raw_parts(keys, count) } };
        let keys = keys.iter().map(shortcut).collect::<Result<Vec<_>, _>>()?;
        ui()?.set_prop(node(id), Prop::Keys(keys));
        Ok(())
    })
    .is_some()
}

/// Asks where to save a file, on `window` (0: the focused one), named
/// `name` and starting in `start_folder` if they're given.
/// `answer(user, path, count)` gets the path chosen (`count` 1), or none
/// (`count` 0) if cancelled.
///
/// # Safety
/// The strings are as [`string`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_save_file(
    window: u32,
    title: MitsuamiStr,
    name: MitsuamiStr,
    start_folder: MitsuamiStr,
    answer: extern "C" fn(*mut c_void, *const MitsuamiStr, usize),
    user: *mut c_void,
) -> bool {
    unsafe { mitsuami_save_file_filtered(window, title, name, start_folder, std::ptr::null(), 0, answer, user) }
}

/// As [`mitsuami_save_file`], with the kinds of file the dialog offers
/// to save as, the first chosen to start with, as
/// [`mitsuami_open_file_filtered`] takes them.
///
/// # Safety
/// As [`mitsuami_save_file`]'s, and `filters` as
/// [`mitsuami_open_file_filtered`]'s.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn mitsuami_save_file_filtered(
    window: u32,
    title: MitsuamiStr,
    name: MitsuamiStr,
    start_folder: MitsuamiStr,
    filters: *const MitsuamiFileFilter,
    filter_count: usize,
    answer: extern "C" fn(*mut c_void, *const MitsuamiStr, usize),
    user: *mut c_void,
) -> bool {
    let user = user as usize;
    guard(|| {
        let ui = ui()?;
        let (title, name, start) = unsafe {
            (string(title.ptr, title.len)?, string(name.ptr, name.len)?, string(start_folder.ptr, start_folder.len)?)
        };
        let mut request = SaveFile::new();
        if !title.is_empty() {
            request = request.title(title);
        }
        if !name.is_empty() {
            request = request.name(name);
        }
        request.start_folder = (!start.is_empty()).then(|| start.into());
        for filter in unsafe { file_filters(filters, filter_count)? } {
            request = request.filter(filter);
        }
        let reply = ui.save_file((window != 0).then(|| node(window)), request);
        ui.spawn_local(async move {
            let path = reply.await.map(|p| p.to_string_lossy().into_owned());
            let strs: Vec<MitsuamiStr> = path.iter().map(|p| MitsuamiStr { ptr: p.as_ptr(), len: p.len() }).collect();
            answer(user as *mut c_void, strs.as_ptr(), strs.len());
        });
        Ok(())
    })
    .is_some()
}

/// Puts `text` on the clipboard. The write is issued right away; one the
/// platform refuses is only logged, as there's nothing the app could do.
///
/// # Safety
/// The text is as [`string`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_set_clipboard_text(text: MitsuamiStr) -> bool {
    guard(|| {
        let ui = ui()?;
        let text = unsafe { string(text.ptr, text.len)? };
        let done = ui.set_clipboard_text(&text);
        ui.spawn_local(async move {
            if let Err(e) = done.await {
                eprintln!("mitsuami: the clipboard refused the text: {e:?}");
            }
        });
        Ok(())
    })
    .is_some()
}

/// Reads the clipboard's text: `answer(user, text, count)` gets it
/// (`count` 1), or none (`count` 0) if it holds no text.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_clipboard_text(
    answer: extern "C" fn(*mut c_void, *const MitsuamiStr, usize),
    user: *mut c_void,
) -> bool {
    let user = user as usize;
    guard(|| {
        let ui = ui()?;
        let reply = ui.clipboard_text();
        ui.spawn_local(async move {
            let text = reply.await;
            let strs: Vec<MitsuamiStr> = text.iter().map(|t| MitsuamiStr { ptr: t.as_ptr(), len: t.len() }).collect();
            answer(user as *mut c_void, strs.as_ptr(), strs.len());
        });
        Ok(())
    })
    .is_some()
}

/// Opens `target` in another app, for `window` (0: the focused one): with
/// `url`, a URL in the app set for its scheme (the browser for `https:`);
/// otherwise a path, a file in the app set for its type, a folder in the
/// file manager. A launch that fails is only logged.
///
/// # Safety
/// The target is as [`string`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_launch(window: u32, target: MitsuamiStr, url: bool) -> bool {
    guard(|| {
        let ui = ui()?;
        let target = unsafe { string(target.ptr, target.len)? };
        let target = match url {
            true => Launch::Url(target),
            false => Launch::Path(target.into()),
        };
        let done = ui.launch((window != 0).then(|| node(window)), target);
        ui.spawn_local(async move {
            if let Err(e) = done.await {
                eprintln!("mitsuami: launching failed: {e:?}");
            }
        });
        Ok(())
    })
    .is_some()
}

/// As [`mitsuami_launch`], then `done(user, outcome, message, len)` once the
/// platform has answered: `outcome` 0 opened, 1 the user cancelled (the
/// platform asked which app), 2 no app opens it, 3 it failed, `message`
/// saying why.
///
/// # Safety
/// As [`mitsuami_launch`]'s.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_launch_then(
    window: u32,
    target: MitsuamiStr,
    url: bool,
    done: extern "C" fn(*mut c_void, u32, *const u8, usize),
    user: *mut c_void,
) -> bool {
    let user = user as usize;
    guard(|| {
        let ui = ui()?;
        let target = unsafe { string(target.ptr, target.len)? };
        let target = match url {
            true => Launch::Url(target),
            false => Launch::Path(target.into()),
        };
        let opening = ui.launch((window != 0).then(|| node(window)), target);
        ui.spawn_local(report_service(opening, done, user, "launch"));
        Ok(())
    })
    .is_some()
}

/// What a service's callback gets: 0 done, 1 the user cancelled, 2 the
/// platform doesn't offer it here, 3 it failed, with a message.
pub(crate) async fn report_service(
    service: impl std::future::Future<Output = Result<(), ServiceError>>,
    done: extern "C" fn(*mut c_void, u32, *const u8, usize),
    user: usize,
    what: &str,
) {
    let (outcome, message) = match service.await {
        Ok(()) => (0, String::new()),
        Err(ServiceError::Cancelled) => (1, String::new()),
        Err(ServiceError::Unavailable) => (2, String::new()),
        Err(ServiceError::Failed(why)) => (3, why),
        Err(other) => (3, other.to_string()),
    };
    if guard(|| {
        done(user as *mut c_void, outcome, message.as_ptr(), message.len());
        Ok(())
    })
    .is_none()
    {
        eprintln!("mitsuami: a {what} callback panicked");
    }
}

/// Moves files and folders to the platform's trash, as its file manager
/// would (`window` 0: no window), then `done(user, outcome, message,
/// len)` as for [`mitsuami_launch_then`]: 2 when their disk has no trash,
/// those before the one that failed being in it already.
///
/// # Safety
/// `paths` points to `count` strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_trash(
    window: u32,
    paths: *const MitsuamiStr,
    count: usize,
    done: extern "C" fn(*mut c_void, u32, *const u8, usize),
    user: *mut c_void,
) -> bool {
    let user = user as usize;
    guard(|| {
        let ui = ui()?;
        let paths = unsafe { strings(paths, count)? }.into_iter().map(Into::into).collect();
        let trashing = ui.trash((window != 0).then(|| node(window)), paths);
        ui.spawn_local(report_service(trashing, done, user, "trash"));
        Ok(())
    })
    .is_some()
}

/// Gives a control keyboard focus, as a click or Tab would: a form's field
/// left empty, say. Done at the next commit.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_focus(id: u32) -> bool {
    guard(|| {
        ui()?.focus(node(id));
        Ok(())
    })
    .is_some()
}

/// Focuses a text field or text area and selects its text from `start`
/// to `end`, counted in characters as people see them (grapheme
/// clusters); past its end is cut to it, so `SIZE_MAX` selects to the end.
/// Other controls are only focused. What's typed then replaces the
/// selection. Done at the next commit, so a field just made, in a window
/// just opened, takes it once it's there.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_select_text(id: u32, start: usize, end: usize) -> bool {
    guard(|| {
        if start > end {
            return Err(format!("an empty range {start}..{end}"));
        }
        ui()?.select_text(node(id), start..end);
        Ok(())
    })
    .is_some()
}

/// Captures a window's content, offscreen, as the platform draws it, and
/// writes it to `path` as a PNG, in pixels (the window's scale); then
/// `done(user, ok)`. For tests and tools: no screen-recording permission
/// is needed.
///
/// # Safety
/// The path is as [`string`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_capture_png(
    window: u32,
    path: MitsuamiStr,
    done: extern "C" fn(*mut c_void, bool),
    user: *mut c_void,
) -> bool {
    let user = user as usize;
    guard(|| {
        let ui = ui()?;
        let path = unsafe { string(path.ptr, path.len)? };
        let image = ui.capture(node(window));
        ui.spawn_local(async move {
            let ok = match image.await {
                Ok(image) => write_png(&path, image.width, image.height, &image.rgba).is_ok(),
                Err(e) => {
                    eprintln!("mitsuami: capture failed: {e:?}");
                    false
                }
            };
            done(user as *mut c_void, ok);
        });
        Ok(())
    })
    .is_some()
}

pub(crate) fn write_png(path: &str, width: u32, height: u32, rgba: &[u8]) -> Result<(), png::EncodingError> {
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut encoder = png::Encoder::new(file, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(rgba)
}

/// The C ABI's file filters as the dialogs take them.
///
/// # Safety
/// `filters` points to `count` filters, each to its `count` extensions.
pub(crate) unsafe fn file_filters(filters: *const MitsuamiFileFilter, count: usize) -> Result<Vec<FileFilter>, String> {
    let filters = if count == 0 { &[][..] } else { unsafe { std::slice::from_raw_parts(filters, count) } };
    filters
        .iter()
        .map(|filter| {
            let name = unsafe { string(filter.name.ptr, filter.name.len)? };
            let extensions = unsafe { strings(filter.extensions, filter.count)? };
            Ok(FileFilter::new(name, extensions))
        })
        .collect()
}
