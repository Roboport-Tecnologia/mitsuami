//! The clipboard, alerts, file dialogs, launching, notifications and menus.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;

use mitsuami_core::NodeId;
use mitsuami_core::services::{
    Alert, AlertStyle, DialogId, Launch, MenuBarData, Notification, OpenFile, Reply, SaveFile, ServiceError, Services,
};
use windows_core::PCWSTR;

use crate::bindings as w;
use crate::registry::Shared;
use crate::runtime::{comctl, later, pcwstr, wide};

/// The platform's services. With `private_clipboard`, copying and pasting
/// stay in the process (tests).
pub(crate) struct Win32Services {
    shared: Rc<Shared>,
    private: Option<String>,
    private_clipboard: bool,
}

impl Win32Services {
    pub(crate) fn new(shared: Rc<Shared>, private_clipboard: bool) -> Win32Services {
        Win32Services { shared, private: None, private_clipboard }
    }

    /// The window a dialog goes on: the one asked for (0: one chosen as it
    /// shows).
    fn owner(&self, parent: Option<NodeId>) -> isize {
        parent.and_then(|p| self.shared.hwnd(p)).map_or(0, |h| h as isize)
    }
}

/// The window a dialog asked for with none goes on, as it shows: the
/// active one, else the app's window that was active last, else any of
/// its windows; none only without windows. A dialog on no window outlives
/// the app's windows, its modal loop with it.
fn owner_or_active(shared: &Shared, owner: isize) -> w::HWND {
    if owner != 0 {
        return owner as w::HWND;
    }
    let active = unsafe { w::GetActiveWindow() };
    let windows = shared.windows.borrow();
    if windows.values().any(|w| w.hwnd == active as isize) {
        return active;
    }
    let last = shared.last_active.get();
    if last != 0 && windows.values().any(|w| w.hwnd == last) {
        return last as w::HWND;
    }
    windows.values().map(|w| w.hwnd as w::HWND).next().unwrap_or(active)
}

/// Custom buttons' ids start here, past the common ones (`IDOK`, …).
const FIRST_BUTTON: i32 = 100;

thread_local! {
    /// The alerts and file dialogs not answered yet, and those of them
    /// the app stopped waiting for before they showed: never shown.
    static PENDING: RefCell<HashSet<DialogId>> = RefCell::default();
    static DISMISSED: RefCell<HashSet<DialogId>> = RefCell::default();
    /// The task dialogs showing, by the request they answer.
    static TASKS: RefCell<HashMap<DialogId, isize>> = RefCell::default();
}

/// A request's answer is due: it's no longer pending, and whether it was
/// dismissed before it showed.
fn answering(id: DialogId) -> bool {
    PENDING.with_borrow_mut(|p| p.remove(&id));
    DISMISSED.with_borrow_mut(|d| d.remove(&id))
}

/// Sends `answer` unless the app stopped waiting before it showed, when
/// `cancel` is the answer, as its cancel's would be.
fn shown_unless_dismissed<T: 'static>(id: DialogId, cancel: T, show: impl FnOnce() -> T + 'static, reply: Reply<T>) {
    PENDING.with_borrow_mut(|p| p.insert(id));
    later(move || {
        if DISMISSED.with_borrow(|d| d.contains(&id)) {
            answering(id);
            return reply(cancel);
        }
        let answer = show();
        answering(id);
        reply(answer)
    });
}

impl Services for Win32Services {
    fn clipboard_text(&mut self, reply: Reply<Option<String>>) {
        if self.private_clipboard {
            return reply(self.private.clone());
        }
        reply(read_clipboard());
    }

    fn set_clipboard_text(&mut self, text: &str, reply: Reply<Result<(), ServiceError>>) {
        if self.private_clipboard {
            self.private = Some(text.to_owned());
            return reply(Ok(()));
        }
        reply(write_clipboard(text));
    }

    /// A task dialog, the platform's message box with buttons of its own,
    /// shown from the message loop: it runs a modal loop, which mustn't
    /// run inside a tick.
    fn alert(&mut self, id: DialogId, parent: Option<NodeId>, alert: &Alert, reply: Reply<usize>) {
        let owner = self.owner(parent);
        let alert = alert.clone();
        let shared = self.shared.clone();
        let last = alert.effective_buttons().len() - 1;
        shown_unless_dismissed(id, last, move || task_dialog(owner_or_active(&shared, owner), id, &alert), reply);
    }

    /// The shell's open dialog, modal on the window, shown from the
    /// message loop as alerts are.
    fn open_file(
        &mut self,
        id: DialogId,
        parent: Option<NodeId>,
        request: &OpenFile,
        reply: Reply<Option<Vec<PathBuf>>>,
    ) {
        let owner = self.owner(parent);
        let request = request.clone();
        let shared = self.shared.clone();
        shown_unless_dismissed(
            id,
            None,
            move || crate::dialogs::open(owner_or_active(&shared, owner), id, &request),
            reply,
        );
    }

    fn save_file(&mut self, id: DialogId, parent: Option<NodeId>, request: &SaveFile, reply: Reply<Option<PathBuf>>) {
        let owner = self.owner(parent);
        let request = request.clone();
        let shared = self.shared.clone();
        shown_unless_dismissed(
            id,
            None,
            move || crate::dialogs::save(owner_or_active(&shared, owner), id, &request),
            reply,
        );
    }

    /// The app stopped waiting: a task dialog showing answers its last
    /// button, as closing it does; a file dialog closes as a cancel does;
    /// one not shown yet never shows.
    fn dismiss(&mut self, id: DialogId) {
        if let Some(hwnd) = TASKS.with_borrow(|t| t.get(&id).copied()) {
            let last = TASK_LAST.with_borrow(|l| l.get(&id).copied()).unwrap_or(0);
            unsafe { _ = w::PostMessageW(hwnd as w::HWND, TDM_CLICK_BUTTON, (FIRST_BUTTON + last) as usize, 0) };
        } else if !crate::dialogs::dismiss(id) && PENDING.with_borrow(|p| p.contains(&id)) {
            DISMISSED.with_borrow_mut(|d| d.insert(id));
        }
    }

    /// A file dialog on the window closes as a cancel does, and answers
    /// `None`. Task dialogs close with their owner, answering their last
    /// button.
    fn window_destroyed(&mut self, window: NodeId) {
        if let Some(hwnd) = self.shared.hwnd(window) {
            crate::dialogs::close_on(hwnd);
        }
    }

    /// `IFileOperation`, as Explorer sends a selection to the Recycle Bin.
    fn trash(&mut self, parent: Option<NodeId>, paths: &[PathBuf], reply: Reply<Result<(), ServiceError>>) {
        let owner = self.owner(parent);
        let paths = paths.to_vec();
        later(move || reply(crate::dialogs::recycle((owner != 0).then_some(owner as w::HWND), &paths)));
    }

    /// As Explorer's double-click: `ShellExecuteExW`'s default verb, from
    /// the message loop (it may ask which app).
    fn launch(&mut self, parent: Option<NodeId>, target: &Launch, reply: Reply<Result<(), ServiceError>>) {
        let owner = self.owner(parent);
        let target = match target {
            Launch::Path(path) => match crate::dialogs::absolute(path) {
                Ok(path) => path,
                Err(error) => return reply(Err(error)),
            },
            Launch::Url(url) if crate::dialogs::refused(url) => return reply(Err(ServiceError::Unavailable)),
            Launch::Url(url) if crate::dialogs::is_url(url) => windows_core::HSTRING::from(url.as_str()),
            Launch::Url(url) => {
                return reply(Err(ServiceError::Failed(format!("\u{201C}{url}\u{201D} isn't a URL"))));
            }
        };
        later(move || reply(crate::dialogs::shell_open((owner != 0).then_some(owner as w::HWND), &target)));
    }

    fn notify(
        &mut self,
        _notification: &Notification,
        _activated: Rc<dyn Fn(String)>,
        reply: Reply<Result<(), ServiceError>>,
    ) {
        reply(Err(ServiceError::Unavailable));
    }

    fn withdraw_notification(&mut self, _id: &str) {}

    /// Each window's menu bar: the app's menus with the window's own, or
    /// a dialog's own only.
    fn set_menu(&mut self, window: Option<NodeId>, menu: &MenuBarData, activate: Rc<dyn Fn(u32)>) {
        crate::menus::set(&self.shared, window, menu, activate);
    }
}

/// The index of the button chosen; closing the dialog chooses the last.
/// Task dialogs have no destructive style: that button shows as the others.
fn task_dialog(owner: w::HWND, id: DialogId, alert: &Alert) -> usize {
    type TaskDialogIndirect =
        unsafe extern "system" fn(*const w::TASKDIALOGCONFIG, *mut i32, *mut i32, *mut windows_core::BOOL) -> i32;
    let buttons = alert.effective_buttons();
    let last = buttons.len() - 1;
    let Some(show) = comctl(c"TaskDialogIndirect") else { return last };
    let show: TaskDialogIndirect = unsafe { std::mem::transmute(show) };
    let titles: Vec<Vec<u16>> = buttons.iter().map(|b| wide(b)).collect();
    let native: Vec<w::TASKDIALOG_BUTTON> = titles
        .iter()
        .enumerate()
        .map(|(i, t)| w::TASKDIALOG_BUTTON { nButtonID: FIRST_BUTTON + i as i32, pszButtonText: pcwstr(t) })
        .collect();
    let title = wide(&alert.title);
    let message = alert.message.as_deref().map(wide);
    let caption = wide(
        &std::env::current_exe()
            .ok()
            .and_then(|p| Some(p.file_stem()?.to_string_lossy().into_owned()))
            .unwrap_or_default(),
    );
    let mut config = w::TASKDIALOGCONFIG {
        cbSize: size_of::<w::TASKDIALOGCONFIG>() as u32,
        hwndParent: owner,
        pszWindowTitle: pcwstr(&caption),
        pszMainInstruction: pcwstr(&title),
        pszContent: message.as_ref().map_or(PCWSTR::null(), |m| pcwstr(m)),
        cButtons: native.len() as u32,
        pButtons: native.as_ptr(),
        nDefaultButton: FIRST_BUTTON,
        // To find its window, which `dismiss` presses the last button of.
        pfCallback: Some(task_dialog_callback),
        lpCallbackData: id.0 as isize,
        ..Default::default()
    };
    TASK_LAST.with_borrow_mut(|l| l.insert(id, last as i32));
    config.Anonymous.pszMainIcon = match alert.style {
        AlertStyle::Warning => w::TD_WARNING_ICON,
        AlertStyle::Critical => w::TD_ERROR_ICON,
        _ => w::TD_INFORMATION_ICON,
    };
    let mut chosen = 0;
    let shown = unsafe { show(&config, &mut chosen, std::ptr::null_mut(), std::ptr::null_mut()) };
    TASKS.with_borrow_mut(|t| t.remove(&id));
    TASK_LAST.with_borrow_mut(|l| l.remove(&id));
    if shown < 0 {
        return last;
    }
    usize::try_from(chosen - FIRST_BUTTON).ok().filter(|i| *i <= last).unwrap_or(last)
}

/// `TDM_CLICK_BUTTON` (`WM_USER + 102`): presses a task dialog's button.
const TDM_CLICK_BUTTON: u32 = 0x0400 + 102;
/// `TDN_CREATED`: a task dialog's window exists.
const TDN_CREATED: u32 = 0;

thread_local! {
    /// Each task dialog's last button, the one `dismiss` presses.
    static TASK_LAST: RefCell<HashMap<DialogId, i32>> = RefCell::default();
}

/// Notes a task dialog's window as it's made, by the request it answers.
unsafe extern "system" fn task_dialog_callback(
    hwnd: w::HWND,
    msg: u32,
    _wparam: w::WPARAM,
    _lparam: w::LPARAM,
    data: isize,
) -> windows_core::HRESULT {
    if msg == TDN_CREATED {
        TASKS.with_borrow_mut(|t| t.insert(DialogId(data as u64), hwnd as isize));
    }
    windows_core::HRESULT(0)
}

fn read_clipboard() -> Option<String> {
    unsafe {
        if !w::OpenClipboard(std::ptr::null_mut()).as_bool() {
            return None;
        }
        let data = w::GetClipboardData(w::CF_UNICODETEXT as u32);
        let text = (!data.is_null()).then(|| {
            let ptr = w::GlobalLock(data as _) as *const u16;
            // Up to its first NUL, within the block: another app's text
            // may have none.
            let units = w::GlobalSize(data as _) / 2;
            let text = (!ptr.is_null()).then(|| {
                let block = std::slice::from_raw_parts(ptr, units);
                let len = block.iter().position(|c| *c == 0).unwrap_or(units);
                String::from_utf16_lossy(&block[..len])
            });
            _ = w::GlobalUnlock(data as _);
            text
        });
        _ = w::CloseClipboard();
        text.flatten()
    }
}

fn write_clipboard(text: &str) -> Result<(), ServiceError> {
    let text = wide(text);
    unsafe {
        if !w::OpenClipboard(std::ptr::null_mut()).as_bool() {
            return Err(ServiceError::Failed("another app has the clipboard open".into()));
        }
        _ = w::EmptyClipboard();
        let memory = w::GlobalAlloc(w::GMEM_MOVEABLE as u32, text.len() * 2);
        let ok = !memory.is_null() && {
            let ptr = w::GlobalLock(memory) as *mut u16;
            std::ptr::copy_nonoverlapping(text.as_ptr(), ptr, text.len());
            _ = w::GlobalUnlock(memory);
            !w::SetClipboardData(w::CF_UNICODETEXT as u32, memory as _).is_null()
        };
        if !ok && !memory.is_null() {
            _ = w::GlobalFree(memory);
        }
        _ = w::CloseClipboard();
        if ok { Ok(()) } else { Err(ServiceError::Failed("the clipboard refused the text".into())) }
    }
}
