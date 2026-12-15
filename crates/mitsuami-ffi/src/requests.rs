//! Requests: what the platform answers later (alerts, file dialogs, the
//! clipboard, launching, the trash, notifications, captures). Each call
//! returns at once, with the request's handle if the app wants it, and its
//! answer comes as one event carrying the handle and the request's
//! `userData`: always exactly one, `MIMI_REQUEST_OUTCOME_CANCELLED` if the
//! app cancels it or the instance ends first.

use mitsuami::core::UiCore;
use std::cell::RefCell;
use std::future::Future;
use std::rc::Rc;

use mitsuami::core::WidgetKind;
use mitsuami::core::services::{Alert, AlertStyle, FileFilter, Launch, Notification, OpenFile, SaveFile, ServiceError};
use mitsuami::core::task::TaskHandle;

use super::*;

/// How a request ended.
pub type MimiRequestOutcome = i32;
/// Done: the answer has what was asked for.
pub const MIMI_REQUEST_OUTCOME_COMPLETED: MimiRequestOutcome = 0;
/// The user cancelled, the app did (`mimiCancelRequest`), or the instance
/// ended before the platform answered.
pub const MIMI_REQUEST_OUTCOME_CANCELLED: MimiRequestOutcome = 1;
/// The platform can't do it here (no notification server, no trash).
pub const MIMI_REQUEST_OUTCOME_UNAVAILABLE: MimiRequestOutcome = 2;
/// It failed: the event's message says why.
pub const MIMI_REQUEST_OUTCOME_FAILED: MimiRequestOutcome = 3;

/// Which request a `MIMI_TYPE_EVENT_DATA_REQUEST_FINISHED` answers.
pub type MimiRequestType = i32;
pub const MIMI_REQUEST_TYPE_LAUNCH: MimiRequestType = 1;
pub const MIMI_REQUEST_TYPE_TRASH: MimiRequestType = 2;
pub const MIMI_REQUEST_TYPE_NOTIFICATION: MimiRequestType = 3;
pub const MIMI_REQUEST_TYPE_CAPTURE: MimiRequestType = 4;
/// `mimiSetClipboardText`.
pub const MIMI_REQUEST_TYPE_CLIPBOARD: MimiRequestType = 5;

/// How serious an alert is.
pub type MimiAlertStyle = i32;
pub const MIMI_ALERT_STYLE_INFO: MimiAlertStyle = 0;
pub const MIMI_ALERT_STYLE_WARNING: MimiAlertStyle = 1;
pub const MIMI_ALERT_STYLE_CRITICAL: MimiAlertStyle = 2;

/// One of an alert's buttons.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct MimiAlertButton {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub title: *const c_char,
    /// It destroys something (Delete): drawn so where the platform's alerts
    /// draw one. At most one button is.
    pub destructive: MimiBool32,
}

/// `MimiAlertInfo`'s flags: none yet.
pub type MimiAlertFlags = MimiFlags64;

/// What `mimiShowAlert` shows.
#[repr(C)]
pub struct MimiAlertInfo {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// Reserved: 0.
    pub flags: MimiAlertFlags,
    /// The window it shows on; `MIMI_NULL_HANDLE`: the focused one.
    ///
    /// @optional
    pub window: MimiNode,
    /// Given back in its answer.
    pub userData: *mut c_void,
    pub title: *const c_char,
    pub message: *const c_char,
    pub style: MimiAlertStyle,
    /// In order of importance, the first the default. None: the platform's
    /// OK.
    pub buttonCount: u32,
    /// @len buttonCount
    pub buttons: *const MimiAlertButton,
}

/// A kind of file a dialog offers: its name, and its extensions (without
/// the dot); none: every file, as an "All files" choice.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct MimiFileFilter {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub name: *const c_char,
    pub extensionCount: u32,
    /// @len extensionCount
    pub extensions: *const *const c_char,
}

/// How an open dialog asks.
pub type MimiOpenFileDialogFlags = MimiFlags64;
/// Folders, not files.
pub const MIMI_OPEN_FILE_DIALOG_FOLDERS_BIT: MimiOpenFileDialogFlags = 0x1;
/// More than one.
pub const MIMI_OPEN_FILE_DIALOG_MULTIPLE_BIT: MimiOpenFileDialogFlags = 0x2;

/// What `mimiShowOpenFileDialog` asks for.
#[repr(C)]
pub struct MimiOpenFileDialogInfo {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// @optional
    pub window: MimiNode,
    pub userData: *mut c_void,
    pub flags: MimiOpenFileDialogFlags,
    pub title: *const c_char,
    /// Where it starts, if it's there: a path in the platform's own
    /// encoding (on Unix its bytes, on Windows WTF-8).
    ///
    /// @path
    pub startFolder: *const c_char,
    /// The kinds of file it offers, the first chosen to start with.
    pub filterCount: u32,
    /// @len filterCount
    pub filters: *const MimiFileFilter,
}

/// `MimiSaveFileDialogInfo`'s flags: none yet.
pub type MimiSaveFileDialogFlags = MimiFlags64;

/// What `mimiShowSaveFileDialog` asks for.
#[repr(C)]
pub struct MimiSaveFileDialogInfo {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// Reserved: 0.
    pub flags: MimiSaveFileDialogFlags,
    /// @optional
    pub window: MimiNode,
    pub userData: *mut c_void,
    pub title: *const c_char,
    /// The name it suggests.
    pub name: *const c_char,
    /// Where it starts, if it's there: a path in the platform's own
    /// encoding (on Unix its bytes, on Windows WTF-8).
    ///
    /// @path
    pub startFolder: *const c_char,
    /// The kinds of file it offers to save as, the first chosen to start
    /// with.
    pub filterCount: u32,
    /// @len filterCount
    pub filters: *const MimiFileFilter,
}

/// What `mimiLaunch` opens.
pub type MimiLaunchTarget = i32;
/// A file or folder, in the app the platform opens it with: `target` is a
/// path in the platform's own encoding (on Unix its bytes, on Windows
/// WTF-8).
///
/// @path
pub const MIMI_LAUNCH_TARGET_PATH: MimiLaunchTarget = 0;
/// A link, in the user's browser or the app for its scheme.
pub const MIMI_LAUNCH_TARGET_URL: MimiLaunchTarget = 1;

/// `MimiLaunchInfo`'s flags: none yet.
pub type MimiLaunchFlags = MimiFlags64;

/// What `mimiLaunch` opens.
#[repr(C)]
pub struct MimiLaunchInfo {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// Reserved: 0.
    pub flags: MimiLaunchFlags,
    /// @optional
    pub window: MimiNode,
    pub userData: *mut c_void,
    pub targetType: MimiLaunchTarget,
    pub target: *const c_char,
}

/// `MimiTrashInfo`'s flags: none yet.
pub type MimiTrashFlags = MimiFlags64;

/// What `mimiMoveToTrash` moves.
#[repr(C)]
pub struct MimiTrashInfo {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// Reserved: 0.
    pub flags: MimiTrashFlags,
    /// @optional
    pub window: MimiNode,
    pub userData: *mut c_void,
    pub pathCount: u32,
    /// Paths in the platform's own encoding: on Unix their bytes, on
    /// Windows WTF-8.
    ///
    /// @len pathCount
    /// @path
    pub paths: *const *const c_char,
}

/// `MimiNotificationInfo`'s flags: none yet.
pub type MimiNotificationFlags = MimiFlags64;

/// What `mimiShowNotification` shows.
#[repr(C)]
pub struct MimiNotificationInfo {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// Reserved: 0.
    pub flags: MimiNotificationFlags,
    pub userData: *mut c_void,
    /// What it's known by: showing another with the same id replaces it,
    /// `mimiWithdrawNotification` takes it away, and a click on it sends
    /// `MIMI_TYPE_EVENT_DATA_NOTIFICATION_ACTIVATED` with it.
    pub id: *const c_char,
    pub title: *const c_char,
    pub body: *const c_char,
}

in_structure!(
    MimiAlertButton = MIMI_TYPE_ALERT_BUTTON,
    MimiFileFilter = MIMI_TYPE_FILE_FILTER,
    MimiAlertInfo = MIMI_TYPE_ALERT_INFO,
    MimiOpenFileDialogInfo = MIMI_TYPE_OPEN_FILE_DIALOG_INFO,
    MimiSaveFileDialogInfo = MIMI_TYPE_SAVE_FILE_DIALOG_INFO,
    MimiLaunchInfo = MIMI_TYPE_LAUNCH_INFO,
    MimiTrashInfo = MIMI_TYPE_TRASH_INFO,
    MimiNotificationInfo = MIMI_TYPE_NOTIFICATION_INFO,
);

/// Which answer event a request's is.
#[derive(Clone, Copy)]
pub(crate) enum Answer {
    Alert,
    FileDialog,
    Clipboard,
    Finished(MimiRequestType),
    /// An extension's, which answers with its own event.
    Extension,
}

/// A request waiting for its answer.
pub(crate) struct Pending {
    user: usize,
    answer: Answer,
    /// The app cancelled it: its answer, cancelled, is on its way.
    cancelled: bool,
    /// What waits for the platform's answer: cancelled, it drops what it
    /// awaits, which takes down an alert or a dialog.
    task: Option<TaskHandle>,
    /// An extension's request: what sends its cancelled answer.
    cancelled_answer: Option<Box<dyn FnOnce(MimiRequest, *mut c_void)>>,
    /// The node whose end cancels it, if any ([`cancel_with`]).
    node: Option<u64>,
}

impl Pending {
    /// Sends request `id`'s answer, cancelled.
    fn answer_cancelled(self, id: u64) {
        unlink(self.node, id);
        match self.cancelled_answer {
            Some(answer) => answer(MimiRequest(id), self.user as *mut c_void),
            None => answer(self.answer, id, self.user as *mut c_void, MIMI_REQUEST_OUTCOME_CANCELLED, ""),
        }
    }
}

/// Records a request, returning its id, which is its handle's: none once
/// the instance is ending.
fn begin(user: *mut c_void, answer: Answer) -> Result<u64> {
    crate::not_ending()?;
    Ok(record(user, answer))
}

/// Records a request, ending or not.
fn record(user: *mut c_void, answer: Answer) -> u64 {
    let id = next_handle();
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        let s = s.as_mut().expect("on the instance's thread");
        s.requests.insert(
            id,
            Pending { user: user as usize, answer, cancelled: false, task: None, cancelled_answer: None, node: None },
        );
    });
    id
}

/// Runs what waits for request `id`'s answer, which `mimiCancelRequest`
/// stops.
fn wait(ui: &Ui, id: u64, waiting: impl Future<Output = ()> + 'static) {
    let task = ui.spawn_local(waiting);
    STATE.with(|s| {
        if let Some(pending) = s.borrow_mut().as_mut().and_then(|s| s.requests.get_mut(&id)) {
            pending.task = Some(task);
        }
    });
}

/// Takes a request off the books, giving its user data, unless it's been
/// answered already (cancelled by the app, or as the instance ended): then
/// the platform's late answer goes nowhere.
fn finish(id: u64) -> Option<*mut c_void> {
    let pending = STATE.with(|s| {
        let mut s = s.borrow_mut();
        let requests = &mut s.as_mut()?.requests;
        if requests.get(&id)?.cancelled {
            return None;
        }
        requests.remove(&id)
    })?;
    unlink(pending.node, id);
    Some(pending.user as *mut c_void)
}

thread_local! {
    /// The requests each node's end cancels, by node, until they're
    /// answered.
    static OF_NODE: RefCell<HashMap<u64, Vec<u64>>> = RefCell::new(HashMap::new());
    /// Whether requests made now are only queued to be cancelled
    /// ([`cancel_all`]'s last round).
    static REFUSING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Those requests' cancelled answers, which `cancel_all` sends once the
    /// calls that made them have returned.
    static LATE: RefCell<Vec<Box<dyn FnOnce()>>> = RefCell::new(Vec::new());
}

/// Cancels request `id` when `node` goes, as the app's cancelling would.
fn cancel_with(node: NodeId, id: u64) {
    let linked = STATE.with(|s| {
        let mut s = s.borrow_mut();
        let pending = s.as_mut()?.requests.get_mut(&id)?;
        pending.node = Some(node.raw());
        Some(())
    });
    if linked.is_some() {
        OF_NODE.with(|o| o.borrow_mut().entry(node.raw()).or_default().push(id));
    }
}

/// Request `id` is answered: its node's end no longer cancels it.
fn unlink(node: Option<u64>, id: u64) {
    let Some(node) = node else { return };
    OF_NODE.with(|o| {
        let mut o = o.borrow_mut();
        if let Some(ids) = o.get_mut(&node) {
            ids.retain(|r| *r != id);
            if ids.is_empty() {
                o.remove(&node);
            }
        }
    });
}

/// Node `node` is gone: what was asked about it is cancelled.
pub(crate) fn node_gone(node: u64) {
    let Some(ids) = OF_NODE.with(|o| o.borrow_mut().remove(&node)) else { return };
    // Once the run has ended there's no `Ui`, and `cancel_all` answers them.
    let Ok(ui) = crate::ui() else { return };
    for id in ids {
        cancel(&ui, id);
    }
}

/// Lets go of what's kept for nodes' requests: the instance is gone.
pub(crate) fn forget_all() {
    OF_NODE.with(|o| o.borrow_mut().clear());
}

/// Answers every request still pending, cancelled, and takes down what
/// they show: the instance is ending. Those its answers make (an
/// extension's, which can't be refused) are answered too.
pub(crate) fn cancel_all() {
    // A cancelled answer may start another request (an extension's can't
    // be refused as the instance ends): those are cancelled too, but only
    // for so many rounds, so one that always starts another can't keep
    // the run from ending. In the last, what's made is queued and
    // answered after its call returns, never inside it.
    struct Last(bool);
    impl Drop for Last {
        fn drop(&mut self) {
            REFUSING.set(self.0);
        }
    }
    let _last = Last(REFUSING.get());
    for round in 0..=16 {
        if round == 16 {
            REFUSING.set(true);
        }
        let mut pending: Vec<(u64, Pending)> =
            STATE.with(|s| s.borrow_mut().as_mut().map(|s| s.requests.drain().collect()).unwrap_or_default());
        if pending.is_empty() {
            break;
        }
        pending.sort_by_key(|(id, _)| *id);
        for (id, mut p) in pending {
            if let Some(task) = p.task.take() {
                task.cancel();
            }
            p.answer_cancelled(id);
        }
    }
    // Those answers may queue more: as many rounds again, then what's left
    // is dropped unanswered, the end of a chain that would never end.
    for _ in 0..16 {
        let late = LATE.with(|l| std::mem::take(&mut *l.borrow_mut()));
        if late.is_empty() {
            return;
        }
        for answer in late {
            answer();
        }
    }
    LATE.with(|l| l.borrow_mut().clear());
}

/// Puts the request's handle where the app asked for it, if it did.
fn give(request: Option<&mut MimiRequest>, id: u64) {
    if let Some(request) = request {
        *request = MimiRequest(id);
    }
}

/// Sends a request's answer with nothing but an outcome and a message.
fn answer(kind: Answer, id: u64, user: *mut c_void, outcome: MimiRequestOutcome, message: &str) {
    let next = std::ptr::null();
    let request = MimiRequest(id);
    match kind {
        Answer::Alert => events::emit(&MimiEventDataAlertAnswered {
            r#type: MIMI_TYPE_EVENT_DATA_ALERT_ANSWERED,
            next,
            request,
            userData: user,
            outcome,
            buttonIndex: 0,
        }),
        Answer::FileDialog => events::emit(&MimiEventDataFileDialogAnswered {
            r#type: MIMI_TYPE_EVENT_DATA_FILE_DIALOG_ANSWERED,
            next,
            request,
            userData: user,
            outcome,
            pathCount: 0,
            paths: std::ptr::null(),
        }),
        Answer::Clipboard => events::emit(&MimiEventDataClipboardTextReceived {
            r#type: MIMI_TYPE_EVENT_DATA_CLIPBOARD_TEXT_RECEIVED,
            next,
            request,
            userData: user,
            outcome,
            text: std::ptr::null(),
        }),
        Answer::Extension => unreachable!("an extension's request answers through its own"),
        Answer::Finished(kind) => {
            let message = c_string(message);
            events::emit(&MimiEventDataRequestFinished {
                r#type: MIMI_TYPE_EVENT_DATA_REQUEST_FINISHED,
                next,
                request,
                userData: user,
                outcome,
                requestType: kind,
                message: message.as_ptr(),
            })
        }
    }
}

/// The window a request shows on: none, or a window.
fn owner(window: MimiNode) -> Result<Option<NodeId>> {
    if window.0 == 0 {
        return Ok(None);
    }
    let (ui, id) = node(window)?;
    match ui.kind(id) {
        Some(WidgetKind::Window) => Ok(Some(id)),
        kind => Err(Error::of("window", "kind", format!("window is a {kind:?}, not a window"))),
    }
}

/// # Safety
/// `values` points to `count` strings.
unsafe fn strings(values: *const *const c_char, count: u32, what: &str) -> Result<Vec<String>> {
    unsafe { array(values, count, what)? }.iter().map(|&s| unsafe { text(s, &format!("one of {what}")) }).collect()
}

/// # Safety
/// `filters` points to `count` filters, each to its extensions.
unsafe fn filters(filters: *const MimiFileFilter, count: u32) -> Result<Vec<FileFilter>> {
    unsafe { array(filters, count, "filters")? }
        .iter()
        .enumerate()
        .map(|(i, f)| {
            unsafe { input(f, &format!("filters[{i}]"), &[])? };
            let name = unsafe { text(f.name, "a filter's name")? };
            let extensions = unsafe { strings(f.extensions, f.extensionCount, "a filter's extensions")? };
            Ok(FileFilter::new(name, extensions))
        })
        .collect()
}

/// Sends a finished service's outcome once it's done, returning the
/// request's id.
fn report(
    ui: &Ui,
    request: MimiRequestType,
    user: *mut c_void,
    done: impl Future<Output = std::result::Result<(), ServiceError>> + 'static,
) -> Result<u64> {
    let id = begin(user, Answer::Finished(request))?;
    wait(ui, id, async move {
        let (outcome, message) = match done.await {
            Ok(()) => (MIMI_REQUEST_OUTCOME_COMPLETED, String::new()),
            Err(ServiceError::Cancelled) => (MIMI_REQUEST_OUTCOME_CANCELLED, String::new()),
            Err(ServiceError::Unavailable) => (MIMI_REQUEST_OUTCOME_UNAVAILABLE, String::new()),
            Err(ServiceError::Failed(why)) => (MIMI_REQUEST_OUTCOME_FAILED, why),
            Err(other) => (MIMI_REQUEST_OUTCOME_FAILED, other.to_string()),
        };
        if let Some(user) = finish(id) {
            answer(Answer::Finished(request), id, user, outcome, &message);
        }
    });
    Ok(id)
}

/// Shows an alert; `MIMI_TYPE_EVENT_DATA_ALERT_ANSWERED` says which button
/// the user chose.
///
/// # Safety
/// `alertInfo` points to a valid `MimiAlertInfo`; `request` is null or
/// valid for a write.
///
/// @errors node
/// @answer MIMI_TYPE_EVENT_DATA_ALERT_ANSWERED
/// @param request optional
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiShowAlert(
    instance: MimiInstance,
    alertInfo: *const MimiAlertInfo,
    request: *mut MimiRequest,
) -> MimiResult {
    api("mimiShowAlert", &[("instance", instance.0)], || {
        let (info, _) = unsafe { input(alertInfo, "alertInfo", &[])? };
        crate::reserved_flags(info.flags, "alertInfo.flags")?;
        let ui = nodes::instance_ui(instance)?;
        // Before what it starts: its answer would never come.
        crate::not_ending()?;
        let window = owner(info.window)?;
        let title = unsafe { text(info.title, "alertInfo.title")? };
        let message = unsafe { text(info.message, "alertInfo.message")? };
        let mut alert = Alert::new(title);
        if !message.is_empty() {
            alert = alert.message(message);
        }
        alert.style = match info.style {
            MIMI_ALERT_STYLE_INFO => AlertStyle::Info,
            MIMI_ALERT_STYLE_WARNING => AlertStyle::Warning,
            MIMI_ALERT_STYLE_CRITICAL => AlertStyle::Critical,
            other => {
                return Err(Error::of(
                    "alertInfo.style",
                    "enum",
                    format!("alertInfo.style is {other}, which isn't a MimiAlertStyle"),
                ));
            }
        };
        let buttons = unsafe { array(info.buttons, info.buttonCount, "alertInfo.buttons")? };
        let mut destructive = None;
        for (i, button) in buttons.iter().enumerate() {
            unsafe { input(button, &format!("alertInfo.buttons[{i}]"), &[])? };
            alert.buttons.push(unsafe { text(button.title, &format!("alertInfo.buttons[{i}].title"))? });
            if boolean(button.destructive) {
                if destructive.is_some() {
                    return Err(Error::of(
                        "alertInfo.buttons",
                        "destructive",
                        "more than one of alertInfo.buttons is destructive",
                    ));
                }
                destructive = Some(i);
            }
        }
        alert.destructive = destructive;
        let reply = ui.alert(window, alert);
        let id = begin(info.userData, Answer::Alert)?;
        give(unsafe { request.as_mut() }, id);
        let shown_on = ui.clone();
        wait(&ui, id, async move {
            let index = reply.await;
            // The platform answers as its cancel would when the window goes:
            // with the last button, which the user didn't choose.
            let gone = window.is_some_and(|w| !shown_on.exists(w));
            if let Some(user) = finish(id) {
                events::emit(&MimiEventDataAlertAnswered {
                    r#type: MIMI_TYPE_EVENT_DATA_ALERT_ANSWERED,
                    next: std::ptr::null(),
                    request: MimiRequest(id),
                    userData: user,
                    outcome: if gone { MIMI_REQUEST_OUTCOME_CANCELLED } else { MIMI_REQUEST_OUTCOME_COMPLETED },
                    buttonIndex: if gone { 0 } else { u32::try_from(index).unwrap_or(u32::MAX) },
                });
            }
        });
        Ok(())
    })
}

/// Cancels a request that's still waiting: its answer comes after this
/// call, as `MIMI_REQUEST_OUTCOME_CANCELLED`, and whatever the platform
/// answers later goes nowhere. Cancelling it again before that answer does
/// nothing; after it, the handle is gone (`MIMI_ERROR_HANDLE_INVALID`).
///
/// An alert or a dialog it shows is taken down; the clipboard and the
/// others are no longer waited for.
///
/// @errors HANDLE_INVALID WRONG_THREAD CALL_ORDER_INVALID RUNTIME_FAILURE
#[unsafe(no_mangle)]
pub extern "C" fn mimiCancelRequest(request: MimiRequest) -> MimiResult {
    api("mimiCancelRequest", &[("request", request.0)], || {
        let ui = ui()?;
        if cancel(&ui, request.0) {
            Ok(())
        } else {
            Err(Error::new(
                MIMI_ERROR_HANDLE_INVALID,
                "request",
                format!("request {} doesn't exist: it was answered", request.0),
            ))
        }
    })
}

/// Cancels request `id`: what waits for it is dropped, which takes down
/// what it shows, and its answer comes after this call, cancelled, unless
/// the instance's end answers it first. Cancelling it again before that
/// does nothing. False: there's no such request (it was answered).
pub(crate) fn cancel(ui: &Ui, id: u64) -> bool {
    let task = STATE.with(|s| {
        let mut s = s.borrow_mut();
        let pending = s.as_mut()?.requests.get_mut(&id)?;
        Some(if pending.cancelled {
            None
        } else {
            pending.cancelled = true;
            Some(pending.task.take())
        })
    });
    let Some(task) = task else { return false };
    let Some(task) = task else { return true };
    if let Some(task) = task {
        task.cancel();
    }
    ui.spawn_local(async move {
        let pending = STATE.with(|s| s.borrow_mut().as_mut()?.requests.remove(&id));
        if let Some(pending) = pending {
            pending.answer_cancelled(id);
        }
    });
    true
}

/// An extension's request (`extend::request`): `waiting`'s value answers
/// it, through `answer`, with its handle, user data and outcome; cancelled
/// (by the app, the end of `node` if given, or of the instance), `answer`
/// gets none.
pub(crate) fn extension_request<T: 'static>(
    ui: &Ui,
    user: *mut c_void,
    request: Option<&mut MimiRequest>,
    node: Option<NodeId>,
    waiting: impl Future<Output = T> + 'static,
    answer: impl FnOnce(MimiRequest, *mut c_void, MimiRequestOutcome, Option<T>) + 'static,
) {
    type Answer<T> = Box<dyn FnOnce(MimiRequest, *mut c_void, MimiRequestOutcome, Option<T>)>;
    // Made by the instance's end's last answers: cancelled, after this
    // call returns, rather than never.
    if REFUSING.get() {
        let id = next_handle();
        give(request, id);
        LATE.with(|l| {
            l.borrow_mut().push(Box::new(move || answer(MimiRequest(id), user, MIMI_REQUEST_OUTCOME_CANCELLED, None)))
        });
        return;
    }
    let answer: Rc<RefCell<Option<Answer<T>>>> = Rc::new(RefCell::new(Some(Box::new(answer))));
    // It can't be refused (`extend::request` gives no error for it): one
    // made as the instance ends is answered by the end's last
    // `cancel_all`.
    let id = record(user, self::Answer::Extension);
    let cancelled = answer.clone();
    STATE.with(|s| {
        if let Some(pending) = s.borrow_mut().as_mut().and_then(|s| s.requests.get_mut(&id)) {
            pending.cancelled_answer = Some(Box::new(move |request, user| {
                if let Some(answer) = cancelled.borrow_mut().take() {
                    answer(request, user, MIMI_REQUEST_OUTCOME_CANCELLED, None);
                }
            }));
        }
    });
    give(request, id);
    wait(ui, id, async move {
        let value = waiting.await;
        if let Some(user) = finish(id)
            && let Some(answer) = answer.borrow_mut().take()
        {
            answer(MimiRequest(id), user, MIMI_REQUEST_OUTCOME_COMPLETED, Some(value));
        }
    });
    // Its node going ends it, as the app's cancelling would.
    if let Some(node) = node {
        cancel_with(node, id);
    }
}

/// Sends a file dialog's answer.
fn answer_paths(id: u64, paths: Option<Vec<std::path::PathBuf>>) {
    let Some(user) = finish(id) else { return };
    let outcome = if paths.as_ref().is_some_and(|p| !p.is_empty()) {
        MIMI_REQUEST_OUTCOME_COMPLETED
    } else {
        MIMI_REQUEST_OUTCOME_CANCELLED
    };
    let paths: Vec<std::ffi::CString> = paths.unwrap_or_default().iter().map(|p| paths::c_path(p)).collect();
    let pointers: Vec<*const c_char> = paths.iter().map(|p| p.as_ptr()).collect();
    events::emit(&MimiEventDataFileDialogAnswered {
        r#type: MIMI_TYPE_EVENT_DATA_FILE_DIALOG_ANSWERED,
        next: std::ptr::null(),
        request: MimiRequest(id),
        userData: user,
        outcome,
        pathCount: pointers.len() as u32,
        paths: if pointers.is_empty() { std::ptr::null() } else { pointers.as_ptr() },
    });
}

/// Asks for files or folders to open; `MIMI_TYPE_EVENT_DATA_FILE_DIALOG_ANSWERED`
/// has them.
///
/// # Safety
/// `dialogInfo` points to a valid `MimiOpenFileDialogInfo`; `request` is null or valid
/// for a write.
///
/// @errors node
/// @answer MIMI_TYPE_EVENT_DATA_FILE_DIALOG_ANSWERED
/// @param request optional
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiShowOpenFileDialog(
    instance: MimiInstance,
    dialogInfo: *const MimiOpenFileDialogInfo,
    request: *mut MimiRequest,
) -> MimiResult {
    api("mimiShowOpenFileDialog", &[("instance", instance.0)], || {
        let (info, _) = unsafe { input(dialogInfo, "dialogInfo", &[])? };
        let ui = nodes::instance_ui(instance)?;
        // Before what it starts: its answer would never come.
        crate::not_ending()?;
        let window = owner(info.window)?;
        let known = MIMI_OPEN_FILE_DIALOG_FOLDERS_BIT | MIMI_OPEN_FILE_DIALOG_MULTIPLE_BIT;
        if info.flags & !known != 0 {
            return Err(Error::of(
                "dialogInfo.flags",
                "bits",
                format!("dialogInfo.flags has unknown bits {:#x}", info.flags & !known),
            ));
        }
        let title = unsafe { text(info.title, "dialogInfo.title")? };
        let start = unsafe { paths::path(info.startFolder, "dialogInfo.startFolder")? };
        let mut asked = OpenFile::new();
        if !title.is_empty() {
            asked = asked.title(title);
        }
        asked.directories = info.flags & MIMI_OPEN_FILE_DIALOG_FOLDERS_BIT != 0;
        asked.multiple = info.flags & MIMI_OPEN_FILE_DIALOG_MULTIPLE_BIT != 0;
        asked.start_folder = (!start.as_os_str().is_empty()).then_some(start);
        for filter in unsafe { filters(info.filters, info.filterCount)? } {
            asked = asked.filter(filter);
        }
        let reply = ui.open_file(window, asked);
        let id = begin(info.userData, Answer::FileDialog)?;
        give(unsafe { request.as_mut() }, id);
        wait(&ui, id, async move { answer_paths(id, reply.await) });
        Ok(())
    })
}

/// Asks where to save a file; `MIMI_TYPE_EVENT_DATA_FILE_DIALOG_ANSWERED` has
/// the path.
///
/// # Safety
/// `dialogInfo` points to a valid `MimiSaveFileDialogInfo`; `request` is null or valid
/// for a write.
///
/// @errors node
/// @answer MIMI_TYPE_EVENT_DATA_FILE_DIALOG_ANSWERED
/// @param request optional
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiShowSaveFileDialog(
    instance: MimiInstance,
    dialogInfo: *const MimiSaveFileDialogInfo,
    request: *mut MimiRequest,
) -> MimiResult {
    api("mimiShowSaveFileDialog", &[("instance", instance.0)], || {
        let (info, _) = unsafe { input(dialogInfo, "dialogInfo", &[])? };
        crate::reserved_flags(info.flags, "dialogInfo.flags")?;
        let ui = nodes::instance_ui(instance)?;
        // Before what it starts: its answer would never come.
        crate::not_ending()?;
        let window = owner(info.window)?;
        let title = unsafe { text(info.title, "dialogInfo.title")? };
        let name = unsafe { text(info.name, "dialogInfo.name")? };
        let start = unsafe { paths::path(info.startFolder, "dialogInfo.startFolder")? };
        let mut asked = SaveFile::new();
        if !title.is_empty() {
            asked = asked.title(title);
        }
        if !name.is_empty() {
            asked = asked.name(name);
        }
        asked.start_folder = (!start.as_os_str().is_empty()).then_some(start);
        for filter in unsafe { filters(info.filters, info.filterCount)? } {
            asked = asked.filter(filter);
        }
        let reply = ui.save_file(window, asked);
        let id = begin(info.userData, Answer::FileDialog)?;
        give(unsafe { request.as_mut() }, id);
        wait(&ui, id, async move { answer_paths(id, reply.await.map(|p| vec![p])) });
        Ok(())
    })
}

/// Puts text on the clipboard; `MIMI_TYPE_EVENT_DATA_REQUEST_FINISHED`
/// says whether it's there (`MIMI_REQUEST_TYPE_CLIPBOARD`), with why not
/// in its message, for the app to tell the user as it tells of any copy
/// that failed.
///
/// # Safety
/// `text` is a NUL-terminated string; `request` is null or valid for a
/// write.
///
/// @errors node
/// @answer MIMI_TYPE_EVENT_DATA_REQUEST_FINISHED
/// @param userData optional
/// @param request optional
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiSetClipboardText(
    instance: MimiInstance,
    text: *const c_char,
    userData: *mut c_void,
    request: *mut MimiRequest,
) -> MimiResult {
    api("mimiSetClipboardText", &[("instance", instance.0)], || {
        let ui = nodes::instance_ui(instance)?;
        // Before what it starts: its answer would never come.
        crate::not_ending()?;
        let text = unsafe { crate::text(text, "text")? };
        let id = report(&ui, MIMI_REQUEST_TYPE_CLIPBOARD, userData, ui.set_clipboard_text(&text))?;
        give(unsafe { request.as_mut() }, id);
        Ok(())
    })
}

/// Asks for the clipboard's text; `MIMI_TYPE_EVENT_DATA_CLIPBOARD_TEXT_RECEIVED`
/// has it.
///
/// # Safety
/// `request` is null or valid for a write.
///
/// @errors node
/// @answer MIMI_TYPE_EVENT_DATA_CLIPBOARD_TEXT_RECEIVED
/// @param userData optional
/// @param request optional
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiRequestClipboardText(
    instance: MimiInstance,
    userData: *mut c_void,
    request: *mut MimiRequest,
) -> MimiResult {
    api("mimiRequestClipboardText", &[("instance", instance.0)], || {
        let ui = nodes::instance_ui(instance)?;
        // Before what it starts: its answer would never come.
        crate::not_ending()?;
        let reply = ui.clipboard_text();
        let id = begin(userData, Answer::Clipboard)?;
        give(unsafe { request.as_mut() }, id);
        wait(&ui, id, async move {
            let text = reply.await;
            let Some(user) = finish(id) else { return };
            let text = text.map(|t| c_string(&t));
            events::emit(&MimiEventDataClipboardTextReceived {
                r#type: MIMI_TYPE_EVENT_DATA_CLIPBOARD_TEXT_RECEIVED,
                next: std::ptr::null(),
                request: MimiRequest(id),
                userData: user,
                outcome: MIMI_REQUEST_OUTCOME_COMPLETED,
                text: text.as_ref().map_or(std::ptr::null(), |t| t.as_ptr()),
            });
        });
        Ok(())
    })
}

/// Opens a file, folder or link as the platform does;
/// `MIMI_TYPE_EVENT_DATA_REQUEST_FINISHED` says how it went.
///
/// # Safety
/// `launchInfo` points to a valid `MimiLaunchInfo`; `request` is null or valid
/// for a write.
///
/// @errors node
/// @answer MIMI_TYPE_EVENT_DATA_REQUEST_FINISHED
/// @param request optional
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiLaunch(
    instance: MimiInstance,
    launchInfo: *const MimiLaunchInfo,
    request: *mut MimiRequest,
) -> MimiResult {
    api("mimiLaunch", &[("instance", instance.0)], || {
        let (info, _) = unsafe { input(launchInfo, "launchInfo", &[])? };
        crate::reserved_flags(info.flags, "launchInfo.flags")?;
        let ui = nodes::instance_ui(instance)?;
        // Before what it starts: its answer would never come.
        crate::not_ending()?;
        let window = owner(info.window)?;
        if info.target.is_null() || unsafe { *info.target } == 0 {
            return Err(Error::of("launchInfo.target", "empty", "launchInfo.target is empty"));
        }
        // A path is the platform's bytes, a URL text.
        let target = match info.targetType {
            MIMI_LAUNCH_TARGET_PATH => Launch::Path(unsafe { paths::path(info.target, "launchInfo.target")? }),
            MIMI_LAUNCH_TARGET_URL => Launch::Url(unsafe { text(info.target, "launchInfo.target")? }),
            other => {
                return Err(Error::of(
                    "launchInfo.targetType",
                    "enum",
                    format!("launchInfo.targetType is {other}, which isn't a MimiLaunchTarget"),
                ));
            }
        };
        let id = report(&ui, MIMI_REQUEST_TYPE_LAUNCH, info.userData, ui.launch(window, target))?;
        give(unsafe { request.as_mut() }, id);
        Ok(())
    })
}

/// Moves files and folders to the trash; `MIMI_TYPE_EVENT_DATA_REQUEST_FINISHED`
/// says how it went.
///
/// # Safety
/// `trashInfo` points to a valid `MimiTrashInfo`; `request` is null or valid
/// for a write.
///
/// @errors node
/// @answer MIMI_TYPE_EVENT_DATA_REQUEST_FINISHED
/// @param request optional
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiMoveToTrash(
    instance: MimiInstance,
    trashInfo: *const MimiTrashInfo,
    request: *mut MimiRequest,
) -> MimiResult {
    api("mimiMoveToTrash", &[("instance", instance.0)], || {
        let (info, _) = unsafe { input(trashInfo, "trashInfo", &[])? };
        crate::reserved_flags(info.flags, "trashInfo.flags")?;
        let ui = nodes::instance_ui(instance)?;
        // Before what it starts: its answer would never come.
        crate::not_ending()?;
        let window = owner(info.window)?;
        let paths = unsafe { array(info.paths, info.pathCount, "trashInfo.paths")? }
            .iter()
            .map(|&p| unsafe { paths::path(p, "one of trashInfo.paths") })
            .collect::<Result<Vec<_>>>()?;
        if paths.iter().any(|p| p.as_os_str().is_empty()) {
            return Err(Error::of("trashInfo.paths", "empty", "one of trashInfo.paths is empty"));
        }
        let trashing = ui.trash(window, paths);
        let id = report(&ui, MIMI_REQUEST_TYPE_TRASH, info.userData, trashing)?;
        give(unsafe { request.as_mut() }, id);
        Ok(())
    })
}

/// Shows a notification, as the platform shows an app's;
/// `MIMI_TYPE_EVENT_DATA_REQUEST_FINISHED` says whether it could.
///
/// # Safety
/// `notificationInfo` points to a valid `MimiNotificationInfo`; `request` is null or valid
/// for a write.
///
/// @errors node
/// @answer MIMI_TYPE_EVENT_DATA_REQUEST_FINISHED
/// @param request optional
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiShowNotification(
    instance: MimiInstance,
    notificationInfo: *const MimiNotificationInfo,
    request: *mut MimiRequest,
) -> MimiResult {
    api("mimiShowNotification", &[("instance", instance.0)], || {
        let (info, _) = unsafe { input(notificationInfo, "notificationInfo", &[])? };
        crate::reserved_flags(info.flags, "notificationInfo.flags")?;
        let ui = nodes::instance_ui(instance)?;
        // Before what it starts: its answer would never come.
        crate::not_ending()?;
        let id = unsafe { text(info.id, "notificationInfo.id")? };
        let title = unsafe { text(info.title, "notificationInfo.title")? };
        let body = unsafe { text(info.body, "notificationInfo.body")? };
        let mut notification = Notification::new(title);
        if !body.is_empty() {
            notification = notification.body(body);
        }
        notification.id = (!id.is_empty()).then_some(id);
        let id = report(&ui, MIMI_REQUEST_TYPE_NOTIFICATION, info.userData, ui.notify(notification))?;
        give(unsafe { request.as_mut() }, id);
        Ok(())
    })
}

/// Takes away the notification shown with this id, if it's still there.
///
/// # Safety
/// `id` is a NUL-terminated string.
///
/// @errors node
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiWithdrawNotification(instance: MimiInstance, id: *const c_char) -> MimiResult {
    api("mimiWithdrawNotification", &[("instance", instance.0)], || {
        let ui = nodes::instance_ui(instance)?;
        let id = unsafe { text(id, "id")? };
        ui.withdraw_notification(&id);
        Ok(())
    })
}

/// Captures a window's content as the platform draws it, offscreen, and
/// writes it to `path` (in the platform's own encoding: on Unix its bytes,
/// on Windows WTF-8) as a PNG in pixels (the window's scale), for tests
/// and tools; `MIMI_TYPE_EVENT_DATA_REQUEST_FINISHED` says how it went.
/// It has the toolkit's widgets, not what a GPU surface's renderer draws:
/// on Wayland a surface is a subsurface the toolkit doesn't draw, and
/// elsewhere it's the platform's to include.
///
/// # Safety
/// `path` is a NUL-terminated string; `request` is null or valid for a
/// write.
///
/// @errors node
/// @answer MIMI_TYPE_EVENT_DATA_REQUEST_FINISHED
/// @param path path
/// @param userData optional
/// @param request optional
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiCaptureWindow(
    window: MimiNode,
    path: *const c_char,
    userData: *mut c_void,
    request: *mut MimiRequest,
) -> MimiResult {
    api("mimiCaptureWindow", &[("window", window.0)], || {
        kinds::node("mimiCaptureWindow", "window", window)?;
        let (ui, id) = windows::window(window, "window")?;
        let path = unsafe { paths::path(path, "path")? };
        if path.as_os_str().is_empty() {
            return Err(Error::of("path", "empty", "path is empty"));
        }
        crate::not_ending()?;
        let image = ui.core().capture(id);
        let done = async move {
            let image = image.await.map_err(|e| ServiceError::Failed(format!("the capture failed: {e:?}")))?;
            write_png(&path, image.width, image.height, &image.rgba)
                .map_err(|e| ServiceError::Failed(format!("{} can't be written: {e}", path.display())))
        };
        let id = report(&ui, MIMI_REQUEST_TYPE_CAPTURE, userData, done)?;
        give(unsafe { request.as_mut() }, id);
        Ok(())
    })
}

fn write_png(
    path: &std::path::Path,
    width: u32,
    height: u32,
    rgba: &[u8],
) -> std::result::Result<(), png::EncodingError> {
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut encoder = png::Encoder::new(file, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(rgba)
}

/// Tells the user the app can't go on, the platform's own way (a dialog
/// where there's a screen), for errors before or outside the instance: it
/// needs none. Call it on the main thread, or the instance's, if there's
/// one: elsewhere AppKit can't show it and GTK and Qt would make that
/// thread theirs, so it fails with `MIMI_ERROR_WRONG_THREAD`, the title
/// and message written to stderr instead.
///
/// # Safety
/// `title` and `message` are NUL-terminated strings.
///
/// @errors VALIDATION_FAILURE WRONG_THREAD RUNTIME_FAILURE
/// @global
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiShowFatalError(title: *const c_char, message: *const c_char) -> MimiResult {
    api("mimiShowFatalError", &[], || {
        let title = unsafe { text(title, "title")? };
        let message = unsafe { text(message, "message")? };
        let instance = SHARED.lock().map(|s| s.is_some()).unwrap_or(false);
        // AppKit shows it only on the main thread, wherever the instance is.
        let right = if instance {
            on_instance_thread().is_ok() && (!cfg!(target_os = "macos") || on_main_thread())
        } else {
            on_main_thread()
        };
        if !right {
            // Still where a person running it from a terminal sees it.
            eprintln!("{title}: {message}");
            let whose = if instance { "the instance's" } else { "the main one" };
            return Err(Error::new(
                MIMI_ERROR_WRONG_THREAD,
                "thread",
                format!("called on another thread than {whose}: written to stderr"),
            ));
        }
        mitsuami::fatal_error(&title, &message);
        Ok(())
    })
}

/// Whether this is the process's main thread, which the platforms' toolkits
/// take for theirs: on Linux the one whose id is the process's, on macOS
/// the one pthreads says. Windows shows a message box from any thread.
fn on_main_thread() -> bool {
    #[cfg(target_os = "linux")]
    {
        // SAFETY: both only read the calling thread's and process's ids.
        unsafe { libc::gettid() == libc::getpid() }
    }
    #[cfg(target_os = "macos")]
    {
        // SAFETY: it only reads whether the calling thread is the main one.
        unsafe { libc::pthread_main_np() == 1 }
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        true
    }
}

/// `MimiRequestCreateInfo`'s flags: none yet.
pub type MimiRequestCreateFlags = MimiFlags64;

/// Called when a request `mimiCreateRequest` made is cancelled (by the
/// app, the end of its node, or of the instance), before its cancelled
/// answer is sent: what waits for it stops. It must not answer it.
pub type PFN_mimiRequestCancelled = Option<unsafe extern "C" fn(request: MimiRequest, extensionData: *mut c_void)>;

/// What `mimiCreateRequest` makes: a request of an extension's, answered
/// by an event of its own.
#[repr(C)]
pub struct MimiRequestCreateInfo {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// Reserved: 0.
    pub flags: MimiRequestCreateFlags,
    /// The node the request is about: destroyed, the request is
    /// cancelled. `MIMI_NULL_HANDLE`: none.
    ///
    /// @optional
    pub node: MimiNode,
    /// The app's, given back in the answer.
    pub userData: *mut c_void,
    /// The answer's `type`: an event of the extension's, 200 to 299 in
    /// its range.
    pub answerType: MimiStructureType,
    /// The answer's size in bytes: a cancelled answer is that many, zero
    /// after its header (`MimiEventDataRequestHeader`).
    pub answerSize: u32,
    /// @optional
    pub pfnCancelled: PFN_mimiRequestCancelled,
    /// Given to `pfnCancelled`.
    pub extensionData: *mut c_void,
}

in_structure!(MimiRequestCreateInfo = MIMI_TYPE_REQUEST_CREATE_INFO);

/// The most an extension's answer may be, in bytes: far more than any
/// event's fields, and little to allocate.
const MAX_ANSWER_SIZE: usize = 64 * 1024;

thread_local! {
    /// The requests `mimiCreateRequest` made that wait, with their
    /// answers' types.
    static CREATED: RefCell<std::collections::HashMap<u64, MimiStructureType>> =
        RefCell::new(std::collections::HashMap::new());
}

/// Makes a request for an extension's call, as the core's alerts and
/// dialogs are (the app may cancel it, and exactly one answer comes): the
/// extension gives `*request` to the app, and answers it with
/// `mimiAnswerRequest` when it has what was asked for. If it's cancelled
/// first, by the app (`mimiCancelRequest`), the end of
/// `createInfo->node` or of the instance, the library calls
/// `pfnCancelled`, then sends the answer itself: `answerSize` bytes,
/// zero but for its header, whose outcome is
/// `MIMI_REQUEST_OUTCOME_CANCELLED`. An answer the extension sends after
/// that goes nowhere.
///
/// # Safety
/// `createInfo` points to a valid `MimiRequestCreateInfo`; `request` is
/// valid for a write.
///
/// @answers createInfo.answerType
/// @errors VALIDATION_FAILURE HANDLE_INVALID WRONG_THREAD CALL_ORDER_INVALID RUNTIME_FAILURE
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiCreateRequest(
    instance: MimiInstance,
    createInfo: *const MimiRequestCreateInfo,
    request: *mut MimiRequest,
) -> MimiResult {
    api("mimiCreateRequest", &[("instance", instance.0)], || {
        let out = unsafe { out_ref(request, "request")? };
        *out = MimiRequest(0);
        crate::instance::check(instance)?;
        ui()?;
        crate::not_ending()?;
        let (info, _) = unsafe { input(createInfo, "createInfo", &[])? };
        reserved_flags(info.flags, "createInfo.flags")?;
        crate::plugins::check_owned(instance, info.answerType, "createInfo.answerType")?;
        if !events::is_request_answer(info.answerType) {
            return Err(Error::of(
                "createInfo.answerType",
                "answer",
                format!("createInfo.answerType is {}: answers are 200 to 299 in their range", info.answerType),
            ));
        }
        let size = info.answerSize as usize;
        // The library allocates it to answer a cancelled request.
        if size > MAX_ANSWER_SIZE {
            return Err(Error::of(
                "createInfo.answerSize",
                "large",
                format!("createInfo.answerSize is {size}: an answer is at most {MAX_ANSWER_SIZE} bytes"),
            ));
        }
        if size < std::mem::size_of::<MimiEventDataRequestHeader>() {
            return Err(Error::of(
                "createInfo.answerSize",
                "small",
                format!(
                    "createInfo.answerSize is {size}: an answer starts as MimiEventDataRequestHeader, {} bytes",
                    std::mem::size_of::<MimiEventDataRequestHeader>()
                ),
            ));
        }
        let node = if info.node.0 == 0 { None } else { Some(crate::node(info.node)?.1) };
        let id = begin(info.userData, self::Answer::Extension)?;
        let (ty, cancelled, data) = (info.answerType, info.pfnCancelled, info.extensionData as usize);
        CREATED.with(|c| c.borrow_mut().insert(id, ty));
        STATE.with(|s| {
            if let Some(pending) = s.borrow_mut().as_mut().and_then(|s| s.requests.get_mut(&id)) {
                pending.cancelled_answer = Some(Box::new(move |request, user| {
                    CREATED.with(|c| c.borrow_mut().remove(&request.0));
                    if let Some(cancelled) = cancelled {
                        unsafe { cancelled(request, data as *mut c_void) };
                    }
                    // Aligned as any event is: its header's pointers.
                    let mut answer = vec![0u64; size.div_ceil(8)];
                    let header = answer.as_mut_ptr().cast::<MimiEventDataRequestHeader>();
                    // Field by field: the header's padding is where the
                    // answer's next field may be.
                    unsafe {
                        (&raw mut (*header).r#type).write(ty);
                        (&raw mut (*header).request).write(request);
                        (&raw mut (*header).userData).write(user);
                        (&raw mut (*header).outcome).write(MIMI_REQUEST_OUTCOME_CANCELLED);
                    }
                    events::emit_raw(answer.as_ptr().cast());
                }));
            }
        });
        if let Some(node) = node {
            cancel_with(node, id);
        }
        *out = MimiRequest(id);
        Ok(())
    })
}

/// Answers a request `mimiCreateRequest` made: sends `answer`, an event
/// of the extension's that starts as `MimiEventDataRequestHeader` does
/// (its `type` the request's `answerType`, its `request` this one, the
/// `userData` the request was made with, and how it ended), to the app's
/// callback, now. It's the app's until the callback returns. After it
/// the request's handle is gone. One already cancelled has had its
/// answer, or is about to: this one goes nowhere, and the call succeeds.
///
/// # Safety
/// `answer` points to an event that starts as
/// `MimiEventDataRequestHeader` does.
///
/// @errors VALIDATION_FAILURE HANDLE_INVALID WRONG_THREAD CALL_ORDER_INVALID RUNTIME_FAILURE
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiAnswerRequest(request: MimiRequest, answer: *const MimiEventDataBaseHeader) -> MimiResult {
    api("mimiAnswerRequest", &[("request", request.0)], || {
        ui()?;
        let header = unsafe { answer.cast::<MimiEventDataRequestHeader>().as_ref() }
            .ok_or_else(|| Error::of("answer", "null", "answer is NULL"))?;
        let Some(ty) = CREATED.with(|c| c.borrow().get(&request.0).copied()) else {
            return Err(Error::new(
                MIMI_ERROR_HANDLE_INVALID,
                "request",
                format!("request {} isn't one mimiCreateRequest made that still waits", request.0),
            ));
        };
        if header.r#type != ty {
            return Err(Error::of(
                "answer.type",
                "type",
                format!("answer.type is {}, and the request was made to be answered by {ty}", header.r#type),
            ));
        }
        if header.request != request {
            return Err(Error::of(
                "answer.request",
                "request",
                format!("answer.request is {}, not the request answered, {}", header.request.0, request.0),
            ));
        }
        // Cancelled, its answer is the library's, on its way.
        let Some(user) = finish(request.0) else { return Ok(()) };
        CREATED.with(|c| c.borrow_mut().remove(&request.0));
        if header.userData != user {
            warn(
                "mimiAnswerRequest",
                "userData",
                None,
                "answer.userData isn't the userData the request was made with, which the app expects back",
            );
        }
        events::emit_raw(answer);
        Ok(())
    })
}

/// Sends a request's answer to `pfnListener`, and not to the app's
/// callback: for a request that isn't the app's (a dialog or the
/// clipboard an extension asks for), whose `userData` the app wouldn't
/// know. Called once, with the answer the request's call names, as the
/// app's callback would be; `userData` is the listener's, and the answer
/// has the request's. Set it as the request is made: an answer never
/// comes inside the call that makes it.
///
/// @errors VALIDATION_FAILURE HANDLE_INVALID WRONG_THREAD CALL_ORDER_INVALID RUNTIME_FAILURE
/// @param userData optional
#[unsafe(no_mangle)]
pub extern "C" fn mimiSetRequestListener(
    request: MimiRequest,
    pfnListener: PFN_mimiNodeListener,
    userData: *mut c_void,
) -> MimiResult {
    api("mimiSetRequestListener", &[("request", request.0)], || {
        ui()?;
        let listener = pfnListener.ok_or_else(|| Error::of("pfnListener", "null", "pfnListener is NULL"))?;
        STATE.with(|s| {
            let mut s = s.borrow_mut();
            let s = s.as_mut().expect("checked");
            if !s.requests.contains_key(&request.0) {
                return Err(Error::new(
                    MIMI_ERROR_HANDLE_INVALID,
                    "request",
                    format!("request {} doesn't exist: it was answered", request.0),
                ));
            }
            s.request_listeners.insert(request.0, (listener, userData as usize));
            Ok(())
        })
    })
}
