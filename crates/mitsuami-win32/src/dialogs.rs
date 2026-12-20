//! The shell's file dialogs (`IFileOpenDialog`, `IFileSaveDialog`),
//! launching (`ShellExecuteExW`) and the Recycle Bin (`IFileOperation`).

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use mitsuami_core::services::{DialogId, FileFilter, OpenFile, SaveFile, ServiceError, existing_folder};
use windows_core::{HSTRING, Interface, PCWSTR};

use crate::bindings as w;

thread_local! {
    /// The dialogs showing, by the window they're on (closed if it goes)
    /// and the request they answer (closed if the app stops waiting).
    static SHOWING: RefCell<Vec<(isize, DialogId, w::IFileDialog)>> = const { RefCell::new(Vec::new()) };
}

/// Closes the dialogs on this window, as a cancel does.
pub(crate) fn close_on(owner: w::HWND) {
    let dialogs: Vec<w::IFileDialog> =
        SHOWING.with_borrow(|s| s.iter().filter(|(o, _, _)| *o == owner as isize).map(|(_, _, d)| d.clone()).collect());
    for dialog in dialogs {
        cancel(&dialog);
    }
}

/// Closes the dialog answering `id`, as a cancel does; whether it's
/// showing.
pub(crate) fn dismiss(id: DialogId) -> bool {
    let dialog = SHOWING.with_borrow(|s| s.iter().find(|(_, d, _)| *d == id).map(|(_, _, d)| d.clone()));
    dialog.inspect(cancel).is_some()
}

/// A dialog showing, cancelled as its close button does: `IFileDialog::Close`
/// takes effect only from the dialog's own callbacks.
fn cancel(dialog: &w::IFileDialog) {
    if let Ok(window) = dialog.cast::<w::IOleWindow>()
        && let Ok(hwnd) = unsafe { window.GetWindow() }
    {
        unsafe { _ = w::PostMessageW(hwnd, w::WM_CLOSE as u32, 0, 0) };
    }
}

/// Closes every dialog showing, as a cancel does: the app is ending, and
/// a dialog's modal loop would keep it from returning to its own.
pub(crate) fn close_all() {
    let dialogs: Vec<w::IFileDialog> = SHOWING.with_borrow(|s| s.iter().map(|(_, _, d)| d.clone()).collect());
    for dialog in dialogs {
        cancel(&dialog);
    }
}

fn create<T: Interface>(class: &windows_core::GUID) -> Option<T> {
    unsafe {
        let mut raw = std::ptr::null_mut();
        w::CoCreateInstance(class, std::ptr::null_mut(), w::CLSCTX_INPROC_SERVER, &T::IID, &mut raw).ok().ok()?;
        Some(T::from_raw(raw))
    }
}

/// What a dialog starts in and lets through.
fn prepare(dialog: &w::IFileDialog, title: Option<&str>, start: &Option<PathBuf>, filters: &[FileFilter]) {
    unsafe {
        if let Some(title) = title {
            _ = dialog.SetTitle(&HSTRING::from(title));
        }
        // Where it opens: a folder that's there, else the shell's choice.
        if let Some(folder) = existing_folder(start) {
            let path = HSTRING::from(folder.as_os_str());
            let mut raw = std::ptr::null_mut();
            if w::SHCreateItemFromParsingName(
                PCWSTR(path.as_ptr()),
                std::ptr::null_mut(),
                &w::IShellItem::IID,
                &mut raw,
            )
            .is_ok()
            {
                let item = w::IShellItem::from_raw(raw);
                _ = dialog.SetFolder(&item);
            }
        }
        if !filters.is_empty() {
            let texts: Vec<(HSTRING, HSTRING)> = filters
                .iter()
                .map(|f| {
                    let spec = if f.is_all() {
                        "*.*".to_owned()
                    } else {
                        f.extensions.iter().map(|e| format!("*.{e}")).collect::<Vec<_>>().join(";")
                    };
                    (HSTRING::from(f.name.as_str()), HSTRING::from(spec))
                })
                .collect();
            let specs: Vec<w::COMDLG_FILTERSPEC> = texts
                .iter()
                .map(|(name, spec)| w::COMDLG_FILTERSPEC {
                    pszName: PCWSTR(name.as_ptr()),
                    pszSpec: PCWSTR(spec.as_ptr()),
                })
                .collect();
            _ = dialog.SetFileTypes(specs.len() as u32, specs.as_ptr());
        }
    }
}

/// Shows a dialog on `owner`, modal there, and whether it was accepted.
fn show(dialog: &w::IFileDialog, owner: w::HWND, id: DialogId) -> bool {
    SHOWING.with_borrow_mut(|s| s.push((owner as isize, id, dialog.clone())));
    // `IModalWindow`'s `Show`, through the dialog's own pointer: Windows
    // 11's dialog crashes in `Show` called through the `IModalWindow` it
    // hands out for one.
    let shown = unsafe { dialog.Show((!owner.is_null()).then_some(owner)) };
    SHOWING.with_borrow_mut(|s| s.retain(|(_, _, d)| d != dialog));
    shown.is_ok()
}

fn path_of(item: &w::IShellItem) -> Option<PathBuf> {
    unsafe {
        let name = item.GetDisplayName(w::SIGDN_FILESYSPATH).ok()?;
        let path = name.to_string().ok().map(PathBuf::from);
        w::CoTaskMemFree(name.0.cast());
        path
    }
}

/// The open dialog: files or folders, one or several. `None` if the user
/// cancelled.
pub(crate) fn open(owner: w::HWND, id: DialogId, request: &OpenFile) -> Option<Vec<PathBuf>> {
    let dialog: w::IFileOpenDialog = create(&w::FileOpenDialog)?;
    let base: w::IFileDialog = dialog.cast().ok()?;
    unsafe {
        let mut options = base.GetOptions().unwrap_or_default();
        options |= w::FOS_FORCEFILESYSTEM | w::FOS_PATHMUSTEXIST;
        if request.directories {
            options |= w::FOS_PICKFOLDERS;
        } else {
            options |= w::FOS_FILEMUSTEXIST;
        }
        if request.multiple {
            options |= w::FOS_ALLOWMULTISELECT;
        }
        _ = base.SetOptions(options);
    }
    let filters = if request.directories { &[][..] } else { &request.filters[..] };
    prepare(&base, request.title.as_deref(), &request.start_folder, filters);
    if !show(&base, owner, id) {
        return None;
    }
    unsafe {
        let results = dialog.GetResults().ok()?;
        let count = results.GetCount().unwrap_or(0);
        let paths = (0..count).filter_map(|i| path_of(&results.GetItemAt(i).ok()?)).collect();
        Some(paths)
    }
}

/// The save dialog. `None` if the user cancelled.
pub(crate) fn save(owner: w::HWND, id: DialogId, request: &SaveFile) -> Option<PathBuf> {
    let dialog: w::IFileSaveDialog = create(&w::FileSaveDialog)?;
    let base: w::IFileDialog = dialog.cast().ok()?;
    unsafe {
        let options = base.GetOptions().unwrap_or_default();
        _ = base.SetOptions(options | w::FOS_FORCEFILESYSTEM | w::FOS_OVERWRITEPROMPT);
        if let Some(name) = &request.default_name {
            _ = base.SetFileName(&HSTRING::from(name.as_str()));
        }
        // What it adds to a name typed without one: the first filter's.
        if let Some(extension) = request.filters.iter().find(|f| !f.is_all()).and_then(|f| f.extensions.first()) {
            _ = base.SetDefaultExtension(&HSTRING::from(extension.as_str()));
        }
    }
    prepare(&base, request.title.as_deref(), &request.start_folder, &request.filters);
    if !show(&base, owner, id) {
        return None;
    }
    unsafe { path_of(&base.GetResult().ok()?) }
}

/// Whether `ShellExecuteExW` may take `url` as a URL: it runs anything else
/// as a path, programs included, where AppKit and GTK only open URLs. A
/// scheme of one letter is a drive (`C:\…`), and `file:` URLs run programs
/// too: files go through `Launch::Path`.
pub(crate) fn is_url(url: &str) -> bool {
    let Some((scheme, rest)) = url.split_once(':') else { return false };
    let mut chars = scheme.chars();
    let well_formed = chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    well_formed && scheme.len() > 1 && !scheme.eq_ignore_ascii_case("file") && !rest.is_empty()
}

/// Schemes Microsoft disabled or warned against after attacks used them
/// from links and documents: `ms-msdt:` (Follina, CVE-2022-30190),
/// `search-ms:` and `search:` (Explorer searches of remote shares that
/// pass for folders), `ms-officecmd:` (Office's launcher, which ran
/// commands from a link) and `ms-appinstaller:` (installs apps; off by
/// default since December 2023). Refused as no app opening them, as
/// Windows answers once a scheme's handler is turned off.
const REFUSED_SCHEMES: [&str; 5] = ["ms-msdt", "search-ms", "search", "ms-officecmd", "ms-appinstaller"];

pub(crate) fn refused(url: &str) -> bool {
    let scheme = url.split_once(':').map_or("", |(scheme, _)| scheme);
    REFUSED_SCHEMES.iter().any(|refused| scheme.eq_ignore_ascii_case(refused))
}

/// Opens a file, folder or URL as Explorer's double-click does.
pub(crate) fn shell_open(owner: Option<w::HWND>, target: &HSTRING) -> Result<(), ServiceError> {
    let mut info = w::SHELLEXECUTEINFOW {
        cbSize: size_of::<w::SHELLEXECUTEINFOW>() as u32,
        hwnd: owner.unwrap_or(std::ptr::null_mut()),
        lpFile: PCWSTR(target.as_ptr()),
        nShow: w::SW_SHOWNORMAL,
        ..Default::default()
    };
    if unsafe { w::ShellExecuteExW(&mut info) }.as_bool() {
        return Ok(());
    }
    match unsafe { w::GetLastError() } as i32 {
        w::ERROR_NO_ASSOCIATION => Err(ServiceError::Unavailable),
        w::ERROR_CANCELLED => Err(ServiceError::Cancelled),
        _ => Err(ServiceError::Failed(windows_core::HRESULT::from_thread().message())),
    }
}

/// A file as `ShellExecuteExW` must have it: absolute, or it searches the
/// path for the name (`notepad` ran Notepad) and runs one with a scheme as
/// a URL.
pub(crate) fn absolute(path: &Path) -> Result<HSTRING, ServiceError> {
    std::path::absolute(path).map(|p| HSTRING::from(p.as_os_str())).map_err(|e| ServiceError::Failed(e.to_string()))
}

/// The files to the Recycle Bin, in one operation, as Explorer sends a
/// selection: Windows may ask the user first.
pub(crate) fn recycle(owner: Option<w::HWND>, paths: &[PathBuf]) -> Result<(), ServiceError> {
    let cancelled = |hr: windows_core::HRESULT| {
        // HRESULT_FROM_WIN32(ERROR_CANCELLED) too, from the confirmation.
        hr == w::COPYENGINE_E_USER_CANCELLED || hr.0 as u32 == 0x8007_0000 | w::ERROR_CANCELLED as u32
    };
    let failed = |hr: windows_core::HRESULT| {
        if cancelled(hr) { ServiceError::Cancelled } else { ServiceError::Failed(hr.message()) }
    };
    unsafe {
        let operation: w::IFileOperation =
            create(&w::FileOperation).ok_or_else(|| ServiceError::Failed("no file operation".into()))?;
        // Undo is what sends deletes to the Recycle Bin.
        let flags = (w::FOF_ALLOWUNDO | w::FOFX_RECYCLEONDELETE) as u32;
        operation.SetOperationFlags(flags).ok().map_err(|e| failed(e.code()))?;
        if let Some(owner) = owner {
            operation.SetOwnerWindow(owner).ok().map_err(|e| failed(e.code()))?;
        }
        for path in paths {
            let path = absolute(path)?;
            let mut raw = std::ptr::null_mut();
            w::SHCreateItemFromParsingName(PCWSTR(path.as_ptr()), std::ptr::null_mut(), &w::IShellItem::IID, &mut raw)
                .ok()
                .map_err(|e| failed(e.code()))?;
            let item = w::IShellItem::from_raw(raw);
            operation.DeleteItem(&item, None).ok().map_err(|e| failed(e.code()))?;
        }
        operation.PerformOperations().ok().map_err(|e| failed(e.code()))?;
        let aborted = operation.GetAnyOperationsAborted().unwrap_or_default();
        if aborted.as_bool() { Err(ServiceError::Cancelled) } else { Ok(()) }
    }
}
