//! Clipboard, dialogs, the trash, launching, notifications and the menu
//! bar on macOS.

use mitsuami_core::l10n::{ToArg, tr};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};

use block2::RcBlock;
use dispatch2::{DispatchQoS, DispatchQueue, GlobalQueueIdentifier};
use mitsuami_core::services::{
    Alert, AlertStyle, DialogId, FileFilter, Launch, MenuBarData, MenuCheck, MenuData, MenuEntry, MenuItemData,
    MenuRole, Notification, OpenFile, Reply, SaveFile, ServiceError, Services, Shortcut, TrayData, existing_folder,
    menu_item_by_id,
};
use mitsuami_core::{Key, NodeId};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol, Sel};
use objc2::{ClassType, DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAccessibility, NSAlert, NSAlertFirstButtonReturn, NSAlertStyle, NSApplication, NSControlStateValueOff,
    NSControlStateValueOn, NSEvent, NSEventModifierFlags, NSMenu, NSMenuItem, NSModalResponse, NSModalResponseCancel,
    NSModalResponseOK, NSOpenPanel, NSPasteboard, NSPasteboardTypeString, NSPopUpButton, NSRunningApplication,
    NSSavePanel, NSView, NSWindow, NSWindowDidBecomeMainNotification, NSWindowDidResignMainNotification, NSWorkspace,
    NSWorkspaceOpenConfiguration,
};
use objc2_core_foundation::{CFRunLoop, kCFRunLoopCommonModes};
use objc2_foundation::{
    NSArray, NSCocoaErrorDomain, NSError, NSFeatureUnsupportedError, NSFileManager, NSNotification,
    NSNotificationCenter, NSOSStatusErrorDomain, NSPoint, NSRect, NSSize, NSString, NSURL, NSUserCancelledError,
};
use objc2_uniform_type_identifiers::UTType;

use crate::backend::AppKitHandle;
use crate::classes::ClosureTarget;

/// The menus the bar shows: the app's, and the main window's own.
struct Menus {
    mtm: MainThreadMarker,
    backend: AppKitHandle,
    app: MenuBarData,
    windows: HashMap<NodeId, MenuBarData>,
    /// The main window, the one the menus act on.
    main: Option<NodeId>,
    activate: Option<Rc<dyn Fn(u32)>>,
}

impl Menus {
    fn shown(&self) -> MenuBarData {
        self.shown_for(self.main)
    }

    fn shown_for(&self, main: Option<NodeId>) -> MenuBarData {
        match main.and_then(|main| self.windows.get(&main)) {
            Some(window) => self.app.merged(window),
            None => self.app.clone(),
        }
    }
}

pub(crate) struct MenuIvars {
    menus: Weak<RefCell<Menus>>,
}

define_class!(
    /// Target of the app's own menu items (the item's tag is its id), and
    /// observer of which window is main.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = MenuIvars]
    pub(crate) struct MenuTarget;

    impl MenuTarget {
        #[unsafe(method(choose:))]
        fn choose(&self, sender: &NSMenuItem) {
            let activate = self.ivars().menus.upgrade().and_then(|menus| menus.borrow().activate.clone());
            if let Some(activate) = activate {
                activate(sender.tag() as u32);
            }
        }

        #[unsafe(method(windowDidBecomeMain:))]
        fn window_did_become_main(&self, notification: &NSNotification) {
            self.main_changed(notification, true);
        }

        #[unsafe(method(windowDidResignMain:))]
        fn window_did_resign_main(&self, notification: &NSNotification) {
            self.main_changed(notification, false);
        }
    }

    unsafe impl NSObjectProtocol for MenuTarget {}
);

impl MenuTarget {
    fn new(mtm: MainThreadMarker, menus: Weak<RefCell<Menus>>) -> Retained<MenuTarget> {
        let this = MenuTarget::alloc(mtm).set_ivars(MenuIvars { menus });
        unsafe { msg_send![super(this), init] }
    }

    /// A window's menus are in the bar while it's main. AppKit posts
    /// these while a window closes, which the backend does while it applies
    /// commands, its state borrowed: look the window up once that's over.
    fn main_changed(&self, notification: &NSNotification, became: bool) {
        let Some(window) = notification.object().and_then(|o| o.downcast::<NSWindow>().ok()) else { return };
        let target = self.retain();
        later(move || target.main_changed_now(&window, became));
    }

    fn main_changed_now(&self, window: &NSWindow, became: bool) {
        let Some(menus) = self.ivars().menus.upgrade() else { return };
        let node = menus.borrow().backend.window_node(window);
        let changed = {
            let mut menus = menus.borrow_mut();
            let before = menus.main;
            if became {
                menus.main = node;
            } else if node.is_some() && before == node {
                menus.main = None;
            }
            let has_menus = |id: Option<NodeId>| id.is_some_and(|id| menus.windows.contains_key(&id));
            before != menus.main && (has_menus(before) || has_menus(menus.main))
        };
        if changed {
            self.install(&menus.borrow());
        }
    }

    /// A key a test presses in this window, offered to the menu bar as the
    /// keyboard's is before any view sees it. `None` if no item has it, or
    /// else whether its item ran. The bar has the main window's menus, and
    /// a test's window may not be main (its app isn't active, or the window
    /// opened this turn): the bar is then made as it would be if it were.
    pub(crate) fn press(&self, window: &NSWindow, shortcut: Shortcut, event: &NSEvent) -> Option<bool> {
        let menus = self.ivars().menus.upgrade()?;
        let bar = {
            let menus = menus.borrow();
            // No app set any: a test's own services stand in for these.
            menus.activate.as_ref()?;
            // A sheet leaves its window main.
            let main = menus.backend.window_node(&window.sheetParent().unwrap_or_else(|| window.retain()));
            let installed = NSApplication::sharedApplication(menus.mtm).mainMenu();
            match installed.filter(|_| main == menus.main) {
                Some(bar) => bar,
                None => menu_bar(menus.mtm, menus.shown_for(main), &menus.backend.app_name(), self),
            }
        };
        let item = item_with(&bar, shortcut)?;
        // AppKit answers yes for a disabled item's key too, and runs nothing.
        Some(item.isEnabled() && bar.performKeyEquivalent(event))
    }

    fn install(&self, menus: &Menus) {
        let bar = menu_bar(menus.mtm, menus.shown(), &menus.backend.app_name(), self);
        NSApplication::sharedApplication(menus.mtm).setMainMenu(Some(&bar));
    }
}

pub struct AppKitServices {
    mtm: MainThreadMarker,
    backend: AppKitHandle,
    pasteboard: Retained<NSPasteboard>,
    menus: Rc<RefCell<Menus>>,
    /// Menu items only hold weak references to their target.
    menu_target: Retained<MenuTarget>,
    sheets: Rc<RefCell<Sheets>>,
    tray: crate::tray::Tray,
}

/// Alerts and panels the services put up, until they answer; and those
/// waiting for their window to be shown, with what answers them as
/// cancelled if they're dismissed first.
#[derive(Default)]
struct Sheets {
    waiting: Vec<(DialogId, Rc<dyn Fn()>)>,
    open: Vec<Sheet>,
}

/// A dialog that's up: the window it's on, and what ends it as its cancel
/// would.
struct Sheet {
    dialog: DialogId,
    window: Option<NodeId>,
    end: Rc<dyn Fn()>,
}

impl Drop for AppKitServices {
    fn drop(&mut self) {
        unsafe { NSNotificationCenter::defaultCenter().removeObserver(&self.menu_target) };
    }
}

fn ns(s: &str) -> Retained<NSString> {
    NSString::from_str(s)
}

/// The panel's start folder: its `directoryURL`, if the folder is there.
fn start_in(panel: &NSSavePanel, folder: &Option<PathBuf>) {
    if let Some(folder) = existing_folder(folder) {
        panel.setDirectoryURL(file_url(folder).as_deref());
    }
}

/// A file's URL, from its path's bytes as the file system has them (a
/// name that isn't UTF-8 stays itself). `None` for a path no URL can name,
/// empty or with a NUL in it, which `fileURLWithPath:` answers with nil.
pub(crate) fn file_url(path: &Path) -> Option<Retained<NSURL>> {
    use std::os::unix::ffi::OsStrExt;
    if path.as_os_str().is_empty() {
        return None;
    }
    // Relative to the working folder, as `fileURLWithPath:` takes it.
    let path = std::path::absolute(path).ok()?;
    let bytes = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
    let directory = path.is_dir();
    // SAFETY: a NUL-terminated path, and no base URL.
    unsafe {
        objc2::msg_send![
            NSURL::class(),
            fileURLWithFileSystemRepresentation: bytes.as_ptr(),
            isDirectory: objc2::runtime::Bool::new(directory),
            relativeToURL: std::ptr::null::<NSURL>()
        ]
    }
}

fn path(url: &NSURL) -> Option<PathBuf> {
    url.path().map(|p| PathBuf::from(p.to_string()))
}

/// The types these filters allow, all at once. Every file (`None`) when one
/// of them lets every file through.
fn content_types(filters: &[FileFilter]) -> Option<Retained<NSArray<UTType>>> {
    if filters.iter().any(FileFilter::is_all) {
        return None;
    }
    let types: Vec<Retained<UTType>> = filters
        .iter()
        .flat_map(|f| &f.extensions)
        .filter_map(|ext| UTType::typeWithFilenameExtension(&ns(ext.trim_start_matches('.'))))
        .collect();
    (!types.is_empty()).then(|| NSArray::from_retained_slice(&types))
}

/// Around the file type menu in an open panel.
const TYPE_MENU_INSET: f64 = 12.0;

/// The menu an open panel offers its filters in, the first one chosen, as
/// the other platforms' dialogs do. An `NSOpenPanel` has none of its own: an
/// app puts one in its accessory view and changes the types the panel
/// enables, as AppKit's header has it (`allowedContentTypes`). The menu only
/// holds a weak reference to the target returned.
fn add_type_menu(mtm: MainThreadMarker, panel: &NSOpenPanel, filters: &[FileFilter]) -> Retained<ClosureTarget> {
    let button = NSPopUpButton::initWithFrame_pullsDown(NSPopUpButton::alloc(mtm), NSRect::ZERO, false);
    if let Some(menu) = button.menu() {
        for filter in filters {
            // Not `addItemWithTitle:`, which drops an earlier item of the
            // same title.
            menu.addItem(&item(mtm, &filter.name, None, ""));
        }
    }
    button.selectItemAtIndex(0);
    button.setAccessibilityLabel(Some(&ns(&tr("mitsuami-file-types", &[]))));
    let types: Vec<_> = filters.iter().map(|f| content_types(std::slice::from_ref(f)).unwrap_or_default()).collect();
    let target = {
        let panel = panel.retain();
        ClosureTarget::new(mtm, move |sender| {
            let chosen = sender.downcast_ref::<NSPopUpButton>().map(|b| b.indexOfSelectedItem());
            if let Some(types) = chosen.and_then(|i| types.get(usize::try_from(i).ok()?)) {
                panel.setAllowedContentTypes(types);
            }
        })
    };
    // SAFETY: the target takes its sender, and the panel's answer keeps it.
    unsafe {
        button.setTarget(Some(&target));
        button.setAction(Some(sel!(fire:)));
    }
    button.sizeToFit();
    let size = button.frame().size;
    button.setFrameOrigin(NSPoint::new(TYPE_MENU_INSET, TYPE_MENU_INSET));
    let room = NSSize::new(size.width + 2.0 * TYPE_MENU_INSET, size.height + 2.0 * TYPE_MENU_INSET);
    let view = NSView::initWithFrame(NSView::alloc(mtm), NSRect::new(NSPoint::ZERO, room));
    view.addSubview(&button);
    panel.setAccessoryView(Some(&view));
    // Shown at once: AppKit keeps it behind an Options button otherwise.
    panel.setAccessoryViewDisclosed(true);
    target
}

/// Moves an item to its disk's trash, where Finder's Put Back finds it.
fn trash_item(path: &Path) -> Result<(), ServiceError> {
    let Some(url) = file_url(path) else {
        return Err(ServiceError::Failed(format!("\u{201C}{}\u{201D} isn't a file's path", path.display())));
    };
    NSFileManager::defaultManager().trashItemAtURL_resultingItemURL_error(&url, None).map_err(|error| {
        if error.code() == NSFeatureUnsupportedError && error.domain().isEqualToString(unsafe { NSCocoaErrorDomain }) {
            ServiceError::Unavailable
        } else {
            ServiceError::Failed(error.localizedDescription().to_string())
        }
    })
}

thread_local! {
    /// Replies waiting for work done on another thread (`NSWorkspace`'s
    /// completion handlers, the trash), by ticket.
    static WAITING: RefCell<HashMap<u64, Reply<Result<(), ServiceError>>>> = RefCell::new(HashMap::new());
    static NEXT_TICKET: Cell<u64> = const { Cell::new(0) };
}

/// Keeps a reply, which stays on the main thread, until [`answer`].
pub(crate) fn wait(reply: Reply<Result<(), ServiceError>>) -> u64 {
    let ticket = NEXT_TICKET.replace(NEXT_TICKET.get() + 1);
    WAITING.with(|w| w.borrow_mut().insert(ticket, reply));
    ticket
}

/// Answers a kept reply from any thread, on the main one.
pub(crate) fn answer(ticket: u64, result: Result<(), ServiceError>) {
    DispatchQueue::main().exec_async(move || {
        if let Some(reply) = WAITING.with(|w| w.borrow_mut().remove(&ticket)) {
            reply(result);
        }
    });
}

/// Launch Services' "no application" and "the user cancelled".
const APPLICATION_NOT_FOUND: isize = -10814;
const USER_CANCELED: isize = -128;

fn launch_error(error: &NSError) -> ServiceError {
    let (domain, code) = (error.domain(), error.code());
    let cocoa = domain.isEqualToString(unsafe { NSCocoaErrorDomain });
    let status = domain.isEqualToString(unsafe { NSOSStatusErrorDomain });
    match code {
        APPLICATION_NOT_FOUND if status => ServiceError::Unavailable,
        USER_CANCELED if status => ServiceError::Cancelled,
        code if cocoa && code == NSUserCancelledError => ServiceError::Cancelled,
        _ => ServiceError::Failed(error.localizedDescription().to_string()),
    }
}

/// AppKit gives a sandboxed process no open or save panel without the
/// user-selected files entitlement (a child that inherits its parent's
/// sandbox never has it), and objc2-app-kit's bindings panic on that nil:
/// the request is answered as a cancel instead, and the reason said here,
/// since the user sees nothing happen.
fn no_panel(kind: &str) {
    eprintln!(
        "mitsuami: AppKit gave no {kind} panel; in the App Sandbox, the app needs the \
         com.apple.security.files.user-selected.read-only or .read-write entitlement"
    );
}

/// Runs `f` on the main run loop soon, outside whatever is calling us now.
pub(crate) fn later(f: impl Fn() + 'static) {
    let block = RcBlock::new(f);
    if let Some(run_loop) = CFRunLoop::main() {
        unsafe { run_loop.perform_block(kCFRunLoopCommonModes.map(|m| &**m), Some(&block)) };
        run_loop.wake_up();
    }
}

/// Wraps a one-shot reply for AppKit's (reusable) completion blocks.
fn once<T>(reply: Reply<T>) -> impl Fn(T) {
    let reply = Cell::new(Some(reply));
    move |value| {
        if let Some(reply) = reply.take() {
            reply(value);
        }
    }
}

impl AppKitServices {
    pub(crate) fn new(mtm: MainThreadMarker, backend: AppKitHandle, private_clipboard: bool) -> AppKitServices {
        let pasteboard = if private_clipboard {
            NSPasteboard::pasteboardWithUniqueName()
        } else {
            NSPasteboard::generalPasteboard()
        };
        let menus = Rc::new(RefCell::new(Menus {
            mtm,
            backend: backend.clone(),
            app: MenuBarData::default(),
            windows: HashMap::new(),
            main: None,
            activate: None,
        }));
        let menu_target = MenuTarget::new(mtm, Rc::downgrade(&menus));
        let center = NSNotificationCenter::defaultCenter();
        // SAFETY: the target is removed as an observer when the services go.
        unsafe {
            center.addObserver_selector_name_object(
                &menu_target,
                sel!(windowDidBecomeMain:),
                Some(NSWindowDidBecomeMainNotification),
                None,
            );
            center.addObserver_selector_name_object(
                &menu_target,
                sel!(windowDidResignMain:),
                Some(NSWindowDidResignMainNotification),
                None,
            );
        }
        backend.set_menu_target(menu_target.clone());
        let tray = crate::tray::Tray::new(mtm, backend.clone());
        AppKitServices { mtm, backend, pasteboard, menus, menu_target, sheets: Rc::default(), tray }
    }

    /// What a dialog needs once it goes up, which may be after this call
    /// (`AppKitHandle::when_shown`).
    fn dialogs(&self) -> Dialogs {
        Dialogs { mtm: self.mtm, backend: self.backend.clone(), sheets: self.sheets.clone() }
    }

    /// Puts an open or save panel up, as a sheet on the window it belongs
    /// to or on its own, and answers with its response.
    fn present_panel(
        &self,
        id: DialogId,
        parent: Option<NodeId>,
        panel: Retained<NSSavePanel>,
        answer: Rc<dyn Fn(NSModalResponse)>,
    ) {
        let cancelled = {
            let answer = answer.clone();
            move || answer(NSModalResponseCancel)
        };
        self.dialogs().present(id, parent, cancelled, move |dialogs, window| {
            let forget = match &window {
                Some(window) => {
                    Box::new(dialogs.track_sheet(id, window, &panel, NSModalResponseCancel)) as Box<dyn Fn()>
                }
                None => Box::new(dialogs.track_panel(id, &panel)),
            };
            let done = RcBlock::new(move |response| {
                forget();
                answer(response)
            });
            match window {
                Some(window) => panel.beginSheetModalForWindow_completionHandler(&window, &done),
                None => panel.beginWithCompletionHandler(&done),
            }
        });
    }
}

/// Puts dialogs up: on the window they belong to, as sheets.
#[derive(Clone)]
struct Dialogs {
    mtm: MainThreadMarker,
    backend: AppKitHandle,
    sheets: Rc<RefCell<Sheets>>,
}

impl Dialogs {
    /// Remembers a dialog that's up until it answers, so it ends, with
    /// `end`, when its window goes or it's dismissed; returns what forgets
    /// it.
    fn track(&self, dialog: DialogId, window: Option<NodeId>, end: impl Fn() + 'static) -> impl Fn() + 'static {
        self.sheets.borrow_mut().open.push(Sheet { dialog, window, end: Rc::new(end) });
        let sheets = Rc::downgrade(&self.sheets);
        move || {
            if let Some(sheets) = sheets.upgrade() {
                sheets.borrow_mut().open.retain(|s| s.dialog != dialog);
            }
        }
    }

    /// [`track`](Dialogs::track) for a sheet on `parent`, which `cancel`
    /// ends as Escape would.
    fn track_sheet(
        &self,
        dialog: DialogId,
        parent: &NSWindow,
        sheet: &NSWindow,
        cancel: NSModalResponse,
    ) -> impl Fn() + 'static {
        let window = self.backend.window_node(parent);
        let (parent, sheet) = (parent.retain(), sheet.retain());
        self.track(dialog, window, move || parent.endSheet_returnCode(&sheet, cancel))
    }

    /// [`track`](Dialogs::track) for a panel on no window, which its
    /// `cancel:` ends.
    fn track_panel(&self, dialog: DialogId, panel: &NSSavePanel) -> impl Fn() + 'static {
        let panel = panel.retain();
        self.track(dialog, None, move || unsafe { panel.cancel(None) })
    }

    /// The window a dialog belongs to: the requested one, or the active one.
    fn parent(&self, parent: Option<NodeId>) -> Option<Retained<NSWindow>> {
        let app = NSApplication::sharedApplication(self.mtm);
        parent.and_then(|id| self.backend.ns_window(id)).or_else(|| app.keyWindow()).or_else(|| app.mainWindow())
    }

    /// Runs `show` with the window the dialog belongs to, once that window
    /// is on screen; dismissed before then, it runs `cancelled` instead,
    /// right away.
    fn present(
        self,
        dialog: DialogId,
        parent: Option<NodeId>,
        cancelled: impl Fn() + 'static,
        show: impl FnOnce(&Dialogs, Option<Retained<NSWindow>>) + 'static,
    ) {
        self.sheets.borrow_mut().waiting.push((dialog, Rc::new(cancelled)));
        let backend = self.backend.clone();
        backend.when_shown(parent, move || {
            let still = {
                let mut sheets = self.sheets.borrow_mut();
                let before = sheets.waiting.len();
                sheets.waiting.retain(|(d, _)| *d != dialog);
                sheets.waiting.len() < before
            };
            if still {
                show(&self, self.parent(parent));
            }
        });
    }
}

impl Services for AppKitServices {
    fn clipboard_text(&mut self, reply: Reply<Option<String>>) {
        // NSPasteboard reads synchronously: answer right away.
        reply(self.pasteboard.stringForType(unsafe { NSPasteboardTypeString }).map(|s| s.to_string()));
    }

    fn set_clipboard_text(&mut self, text: &str, reply: Reply<Result<(), ServiceError>>) {
        self.pasteboard.clearContents();
        let written = self.pasteboard.setString_forType(&ns(text), unsafe { NSPasteboardTypeString });
        reply(if written { Ok(()) } else { Err(ServiceError::Failed("the pasteboard refused the text".into())) });
    }

    fn alert(&mut self, id: DialogId, parent: Option<NodeId>, alert: &Alert, reply: Reply<usize>) {
        let ns_alert = NSAlert::new(self.mtm);
        ns_alert.setMessageText(&ns(&alert.title));
        if let Some(message) = &alert.message {
            ns_alert.setInformativeText(&ns(message));
        }
        ns_alert.setAlertStyle(match alert.style {
            AlertStyle::Info => NSAlertStyle::Informational,
            AlertStyle::Warning => NSAlertStyle::Warning,
            AlertStyle::Critical => NSAlertStyle::Critical,
        });
        let buttons = alert.effective_buttons();
        for (i, button) in buttons.iter().enumerate() {
            let button = ns_alert.addButtonWithTitle(&ns(button));
            // An alert draws it red; a window's button doesn't.
            button.setHasDestructiveAction(alert.destructive == Some(i));
        }
        let reply = once(reply);
        // The last button is the cancel one, as Escape chooses.
        let last = buttons.len().saturating_sub(1);
        let cancel = NSAlertFirstButtonReturn + last as NSModalResponse;
        // A response that's no button's (`NSModalResponseStop` when the app
        // quits during an app-modal alert, which stops its loop) cancels.
        let answer = Rc::new(move |response: NSModalResponse| {
            let button = usize::try_from(response - NSAlertFirstButtonReturn).ok().filter(|&b| b <= last);
            reply(button.unwrap_or(last))
        });
        let cancelled = {
            let answer = answer.clone();
            move || answer(cancel)
        };
        let mtm = self.mtm;
        self.dialogs().present(id, parent, cancelled, move |dialogs, window| match window {
            // A sheet on the window it belongs to.
            Some(window) => {
                let forget = dialogs.track_sheet(id, &window, &ns_alert.window(), cancel);
                let done = RcBlock::new(move |response| {
                    forget();
                    answer(response)
                });
                ns_alert.beginSheetModalForWindow_completionHandler(&window, Some(&done));
            }
            // No window: an app-modal alert, run once the caller has
            // returned. Dismissed, it stops, or doesn't start.
            None => {
                let skip = Rc::new(Cell::new(false));
                let forget = {
                    let (skip, ours) = (skip.clone(), ns_alert.window());
                    dialogs.track(id, None, move || {
                        let app = NSApplication::sharedApplication(mtm);
                        match app.modalWindow() {
                            // `stopModal` only works from an event handler,
                            // and this runs in a tick: the empty event makes
                            // the loop notice.
                            Some(modal) if std::ptr::eq(&*modal, &*ours) => {
                                app.stopModalWithCode(cancel);
                                crate::backend::post_empty_event(&app);
                            }
                            _ => skip.set(true),
                        }
                    })
                };
                later(move || {
                    let response = if skip.get() { cancel } else { ns_alert.runModal() };
                    forget();
                    answer(response)
                })
            }
        });
    }

    fn open_file(
        &mut self,
        id: DialogId,
        parent: Option<NodeId>,
        request: &OpenFile,
        reply: Reply<Option<Vec<PathBuf>>>,
    ) {
        let panel: Option<Retained<NSOpenPanel>> = unsafe { msg_send![NSOpenPanel::class(), openPanel] };
        let Some(panel) = panel else {
            no_panel("open");
            return reply(None);
        };
        panel.setCanChooseFiles(!request.directories);
        panel.setCanChooseDirectories(request.directories);
        // A folder can be made where one is chosen, as GTK's, Qt's and
        // Windows' folder dialogs offer and Mac apps' folder panels do;
        // AppKit's open panel leaves New Folder off (§14.9).
        panel.setCanCreateDirectories(request.directories);
        panel.setAllowsMultipleSelection(request.multiple);
        if let Some(title) = &request.title {
            panel.setMessage(Some(&ns(title)));
        }
        // Folders have no types.
        let filters = if request.directories { &[][..] } else { &request.filters[..] };
        // The first filter's, which the menu starts on.
        if let Some(types) = filters.first().and_then(|first| content_types(std::slice::from_ref(first))) {
            panel.setAllowedContentTypes(&types);
        }
        let menu = (filters.len() > 1).then(|| add_type_menu(self.mtm, &panel, filters));
        start_in(&panel, &request.start_folder);
        let reply = once(reply);
        let chosen = panel.clone();
        let answer = Rc::new(move |response: NSModalResponse| {
            let _kept = &menu;
            reply((response == NSModalResponseOK).then(|| chosen.URLs().iter().filter_map(|u| path(&u)).collect()));
        });
        self.present_panel(id, parent, panel.into_super(), answer);
    }

    fn save_file(&mut self, id: DialogId, parent: Option<NodeId>, request: &SaveFile, reply: Reply<Option<PathBuf>>) {
        let panel: Option<Retained<NSSavePanel>> = unsafe { msg_send![NSSavePanel::class(), savePanel] };
        let Some(panel) = panel else {
            no_panel("save");
            return reply(None);
        };
        if let Some(title) = &request.title {
            panel.setMessage(Some(&ns(title)));
        }
        if let Some(name) = &request.default_name {
            panel.setNameFieldStringValue(&ns(name));
        }
        if let Some(types) = content_types(&request.filters) {
            panel.setAllowedContentTypes(&types);
            // The panel's own menu of the types it saves, which gives the
            // name its extension (macOS 15).
            if types.count() > 1 && panel.respondsToSelector(sel!(setShowsContentTypes:)) {
                panel.setShowsContentTypes(true);
            }
        }
        start_in(&panel, &request.start_folder);
        let reply = once(reply);
        let chosen = panel.clone();
        let answer = Rc::new(move |response: NSModalResponse| {
            reply(if response == NSModalResponseOK { chosen.URL().and_then(|u| path(&u)) } else { None });
        });
        self.present_panel(id, parent, panel, answer);
    }

    /// `NSFileManager` trashes synchronously, so on a queue of its own, as
    /// Finder does: within a disk it's a move, but each item on a network
    /// disk is a round trip to the server, which would stall the window.
    fn trash(&mut self, _parent: Option<NodeId>, paths: &[PathBuf], reply: Reply<Result<(), ServiceError>>) {
        let (ticket, paths) = (wait(reply), paths.to_vec());
        let queue = GlobalQueueIdentifier::QualityOfService(DispatchQoS::UserInitiated);
        // The shared file manager is safe to use from any thread.
        DispatchQueue::global_queue(queue)
            .exec_async(move || answer(ticket, paths.iter().try_for_each(|path| trash_item(path))));
    }

    /// `NSWorkspace` opens it as Finder would, asking which app (or
    /// saying there's none) itself when no app is set.
    fn launch(&mut self, _parent: Option<NodeId>, target: &Launch, reply: Reply<Result<(), ServiceError>>) {
        let url = match target {
            Launch::Path(path) => match file_url(path) {
                Some(url) => url,
                None => {
                    return reply(Err(ServiceError::Failed(format!(
                        "\u{201C}{}\u{201D} isn't a file's path",
                        path.display()
                    ))));
                }
            },
            Launch::Url(url) => match NSURL::URLWithString(&ns(url)) {
                Some(url) => url,
                None => return reply(Err(ServiceError::Failed(format!("\u{201C}{url}\u{201D} isn't a URL")))),
            },
        };
        let ticket = wait(reply);
        let done = RcBlock::new(move |_app: *mut NSRunningApplication, error: *mut NSError| {
            // SAFETY: AppKit passes a valid error or null.
            answer(ticket, unsafe { error.as_ref() }.map_or(Ok(()), |error| Err(launch_error(error))));
        });
        let configuration = NSWorkspaceOpenConfiguration::configuration();
        NSWorkspace::sharedWorkspace().openURL_configuration_completionHandler(&url, &configuration, Some(&done));
    }

    fn notify(
        &mut self,
        notification: &Notification,
        activated: Rc<dyn Fn(String)>,
        reply: Reply<Result<(), ServiceError>>,
    ) {
        crate::notifications::notify(notification, activated, reply);
    }

    fn withdraw_notification(&mut self, id: &str) {
        crate::notifications::withdraw(id);
    }

    /// Each sheet on the window ends with its cancel response, as Escape
    /// would end it, while the window is still there to end it on.
    fn window_destroyed(&mut self, window: NodeId) {
        let gone: Vec<Rc<dyn Fn()>> = {
            let sheets = self.sheets.borrow();
            sheets.open.iter().filter(|s| s.window == Some(window)).map(|s| s.end.clone()).collect()
        };
        gone.iter().for_each(|end| end());
    }

    /// Ended as Escape would; one still waiting for its window answers
    /// cancelled now and is never shown.
    fn dismiss(&mut self, dialog: DialogId) {
        let end = {
            let mut sheets = self.sheets.borrow_mut();
            let waiting = sheets.waiting.iter().position(|(d, _)| *d == dialog);
            match waiting {
                Some(i) => Some(sheets.waiting.remove(i).1),
                None => sheets.open.iter().find(|s| s.dialog == dialog).map(|s| s.end.clone()),
            }
        };
        if let Some(end) = end {
            end();
        }
    }

    fn set_menu(&mut self, window: Option<NodeId>, menu: &MenuBarData, activate: Rc<dyn Fn(u32)>) {
        {
            let mut menus = self.menus.borrow_mut();
            menus.activate = Some(activate);
            match window {
                None => menus.app = menu.clone(),
                Some(window) if menu.menus.is_empty() => _ = menus.windows.remove(&window),
                Some(window) => _ = menus.windows.insert(window, menu.clone()),
            }
            if menus.main.is_none() {
                let main = NSApplication::sharedApplication(self.mtm).mainWindow();
                menus.main = main.and_then(|w| self.backend.window_node(&w));
            }
            // Another window's menus aren't in the bar.
            if window.is_some() && window != menus.main {
                return;
            }
        }
        self.menu_target.install(&self.menus.borrow());
    }
    fn set_tray(&mut self, tray: Option<&TrayData>, activate: Rc<dyn Fn(u32)>, shown: Rc<dyn Fn(bool)>) {
        let app_id = self.backend.app_id();
        self.tray.set(tray, app_id.as_deref(), activate, shown);
    }
}

fn item(mtm: MainThreadMarker, title: &str, action: Option<Sel>, key: &str) -> Retained<NSMenuItem> {
    unsafe { NSMenuItem::initWithTitle_action_keyEquivalent(NSMenuItem::alloc(mtm), &ns(title), action, &ns(key)) }
}

/// `auto_enable`: let AppKit enable items by responder chain (standard
/// menus); otherwise the app's `enabled` state decides.
fn menu_of(
    mtm: MainThreadMarker,
    title: &str,
    items: Vec<Retained<NSMenuItem>>,
    auto_enable: bool,
) -> Retained<NSMenuItem> {
    let menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), &ns(title));
    menu.setAutoenablesItems(auto_enable);
    for item in items {
        menu.addItem(&item);
    }
    let holder = item(mtm, title, None, "");
    holder.setSubmenu(Some(&menu));
    holder
}

/// The character AppKit names a key by, in key equivalents and key
/// events: the key's own for those that type one, a function key's
/// (`NSUpArrowFunctionKey`) for the others.
pub(crate) fn key_character(key: Key) -> char {
    match key {
        Key::Char(c) => c,
        Key::Enter => '\r',
        Key::Escape => '\u{1b}',
        Key::Tab => '\t',
        // `NSBackspaceCharacter`, as Finder's Move to Trash has it.
        Key::Backspace => '\u{8}',
        Key::Delete => '\u{f728}',
        Key::Up => '\u{f700}',
        Key::Down => '\u{f701}',
        Key::Left => '\u{f702}',
        Key::Right => '\u{f703}',
        Key::Home => '\u{f729}',
        Key::End => '\u{f72b}',
        Key::PageUp => '\u{f72c}',
        Key::PageDown => '\u{f72d}',
        Key::F(n) => char::from_u32(0xf703 + u32::from(n)).unwrap_or('\u{f704}'),
    }
}

/// The character a key event of this key carries, as the keyboard sends
/// it: the Delete (⌫) key's is `NSDeleteCharacter`.
pub(crate) fn event_character(key: Key) -> char {
    match key {
        Key::Backspace => '\u{7f}',
        key => key_character(key),
    }
}

/// The key AppKit names by this character (see [`key_character`]).
/// `NSDeleteCharacter` is the Delete (⌫) key's own.
pub(crate) fn key_of(c: char) -> Key {
    match c {
        '\r' | '\u{3}' => Key::Enter,
        '\u{1b}' => Key::Escape,
        '\t' => Key::Tab,
        '\u{8}' | '\u{7f}' => Key::Backspace,
        '\u{f728}' => Key::Delete,
        '\u{f700}' => Key::Up,
        '\u{f701}' => Key::Down,
        '\u{f702}' => Key::Left,
        '\u{f703}' => Key::Right,
        '\u{f729}' => Key::Home,
        '\u{f72b}' => Key::End,
        '\u{f72c}' => Key::PageUp,
        '\u{f72d}' => Key::PageDown,
        '\u{f704}'..='\u{f726}' => Key::F((c as u32 - 0xf703) as u8),
        c => Key::Char(c),
    }
}

pub(crate) fn modifiers(shortcut: &Shortcut) -> NSEventModifierFlags {
    let mut mask = NSEventModifierFlags::empty();
    if shortcut.primary {
        mask |= NSEventModifierFlags::Command;
    }
    if shortcut.shift {
        mask |= NSEventModifierFlags::Shift;
    }
    if shortcut.alt {
        mask |= NSEventModifierFlags::Option;
    }
    mask
}

/// Where menu items send their action: the item's tag is its id.
#[derive(Clone, Copy)]
pub(crate) struct ItemTarget<'a> {
    pub(crate) object: &'a AnyObject,
    pub(crate) action: Sel,
}

impl<'a> From<&'a MenuTarget> for ItemTarget<'a> {
    fn from(target: &'a MenuTarget) -> ItemTarget<'a> {
        ItemTarget { object: target as &AnyObject, action: sel!(choose:) }
    }
}

/// One of the app's items. The check mark is AppKit's for radio items
/// too: its menus show a group's choice with one.
fn app_item(
    mtm: MainThreadMarker,
    data: &MenuItemData,
    title: &str,
    shortcut: Option<Shortcut>,
    target: ItemTarget,
) -> Retained<NSMenuItem> {
    let key = shortcut.map(|s| key_character(s.key).to_string()).unwrap_or_default();
    let item = item(mtm, title, Some(target.action), &key);
    unsafe { item.setTarget(Some(target.object)) };
    item.setTag(data.id as isize);
    item.setEnabled(data.enabled);
    if let Some(shortcut) = shortcut {
        item.setKeyEquivalentModifierMask(modifiers(&shortcut));
    }
    if let MenuCheck::Check(on) | MenuCheck::Radio(on) = data.check {
        item.setState(if on { NSControlStateValueOn } else { NSControlStateValueOff });
    }
    item
}

pub(crate) fn app_items(mtm: MainThreadMarker, entries: &[MenuEntry], target: ItemTarget) -> Vec<Retained<NSMenuItem>> {
    entries
        .iter()
        .map(|entry| match entry {
            MenuEntry::Separator => NSMenuItem::separatorItem(mtm),
            MenuEntry::Item(data) => app_item(mtm, data, &data.title, data.shortcut, target),
            MenuEntry::Submenu(menu) => menu_of(mtm, &menu.title, app_items(mtm, &menu.entries, target), false),
        })
        .collect()
}

/// A context menu: the app's entries, enabled as the app says.
pub(crate) fn context_menu(mtm: MainThreadMarker, entries: &[MenuEntry], target: ItemTarget) -> Retained<NSMenu> {
    let menu = NSMenu::new(mtm);
    menu.setAutoenablesItems(false);
    for item in app_items(mtm, entries, target) {
        menu.addItem(&item);
    }
    menu
}

/// What a context menu shows, read back from AppKit. It can't tell a
/// radio item from a check item, nor keep a role: those come from `sent`.
pub(crate) fn context_menu_entries(menu: &NSMenu, sent: &[MenuEntry]) -> Vec<MenuEntry> {
    fn read(menu: &NSMenu, sent: &[MenuEntry]) -> Vec<MenuEntry> {
        menu.itemArray()
            .iter()
            .map(|item| {
                if item.isSeparatorItem() {
                    return MenuEntry::Separator;
                }
                if let Some(submenu) = item.submenu() {
                    return MenuEntry::Submenu(MenuData {
                        title: item.title().to_string(),
                        entries: read(&submenu, sent),
                    });
                }
                let id = item.tag() as u32;
                let original = menu_item_by_id(sent, id);
                let on = item.state() == NSControlStateValueOn;
                MenuEntry::Item(MenuItemData {
                    id,
                    title: item.title().to_string(),
                    shortcut: item_shortcut(&item),
                    enabled: item.isEnabled(),
                    check: match original.map(|s| s.check) {
                        Some(MenuCheck::Radio(_)) => MenuCheck::Radio(on),
                        Some(MenuCheck::Check(_)) => MenuCheck::Check(on),
                        _ if on => MenuCheck::Check(true),
                        _ => MenuCheck::None,
                    },
                    role: original.map(|s| s.role).unwrap_or_default(),
                })
            })
            .collect()
    }
    read(menu, sent)
}

/// The shortcut an item shows.
fn item_shortcut(item: &NSMenuItem) -> Option<Shortcut> {
    let mask = item.keyEquivalentModifierMask();
    item.keyEquivalent().to_string().chars().next().map(|key| Shortcut {
        key: key_of(key),
        primary: mask.contains(NSEventModifierFlags::Command),
        shift: mask.contains(NSEventModifierFlags::Shift),
        alt: mask.contains(NSEventModifierFlags::Option),
    })
}

/// The first item with this shortcut, submenus' included, as AppKit looks
/// for a key's. Standard menus enable their items as they're asked to.
fn item_with(menu: &NSMenu, shortcut: Shortcut) -> Option<Retained<NSMenuItem>> {
    menu.update();
    menu.itemArray().iter().find_map(|item| match item.submenu() {
        Some(submenu) => item_with(&submenu, shortcut),
        // A capital's key equivalent is the letter with Shift (Redo's Z).
        None => {
            let shown = item_shortcut(&item).map(|s| match s.key {
                Key::Char(c) if c.is_ascii_uppercase() => {
                    Shortcut { key: Key::Char(c.to_ascii_lowercase()), shift: true, ..s }
                }
                _ => s,
            });
            (shown == Some(shortcut)).then_some(item)
        }
    })
}

/// The item of a context menu with this id, submenus' included, and the
/// menu holding it.
pub(crate) fn find_tagged(menu: &NSMenu, id: u32) -> Option<(Retained<NSMenuItem>, Retained<NSMenu>)> {
    menu.itemArray().iter().find_map(|item| match item.submenu() {
        Some(submenu) => find_tagged(&submenu, id),
        None if !item.isSeparatorItem() && item.tag() as u32 == id => Some((item, menu.retain())),
        None => None,
    })
}

/// The app menu, the app's File menu (if any), Edit (what makes ⌘C/⌘V/⌘Z
/// work in text fields), then the app's other menus. Items with a role go
/// to the app menu, with AppKit's titles and shortcuts, as Qt puts them,
/// and so do the items of a menu titled with the app's name.
/// Titles of our own are in the app's language (`mitsuami.ftl`), and so
/// is the File menu's, which the app's File menu is known by.
fn menu_bar(mtm: MainThreadMarker, mut menus: MenuBarData, name: &str, target: &MenuTarget) -> Retained<NSMenu> {
    let target = ItemTarget::from(target);
    let bar = NSMenu::new(mtm);
    let command = |key| Some(Shortcut::primary(key));
    let app = |id: &str| tr(id, &[("app", name.to_arg())]);
    let mut app_menu = Vec::new();
    if let Some(about) = menus.take_role(MenuRole::About) {
        app_menu.push(app_item(mtm, &about, &app("mitsuami-menu-about"), None, target));
        app_menu.push(NSMenuItem::separatorItem(mtm));
    }
    if let Some(settings) = menus.take_role(MenuRole::Settings) {
        app_menu.push(app_item(mtm, &settings, &tr("mitsuami-menu-settings", &[]), command(','), target));
        app_menu.push(NSMenuItem::separatorItem(mtm));
    }
    // The app's own menu, titled with its name, joins the app menu, where
    // macOS apps put their app-wide commands (Check for Updates…).
    let (own, others): (Vec<_>, Vec<_>) = std::mem::take(&mut menus.menus).into_iter().partition(|m| m.title == name);
    menus.menus = others;
    for menu in own {
        app_menu.extend(app_items(mtm, &menu.entries, target));
        app_menu.push(NSMenuItem::separatorItem(mtm));
    }
    app_menu.push(item(mtm, &app("mitsuami-menu-hide"), Some(sel!(hide:)), "h"));
    app_menu.push(NSMenuItem::separatorItem(mtm));
    let quit = app("mitsuami-menu-quit-app");
    app_menu.push(match menus.take_role(MenuRole::Quit) {
        Some(item) => app_item(mtm, &item, &quit, command('q'), target),
        None => item(mtm, &quit, Some(sel!(terminate:)), "q"),
    });
    bar.addItem(&menu_of(mtm, name, app_menu, true));
    let file_title = tr("mitsuami-menu-file", &[]);
    let (file, others): (Vec<_>, Vec<_>) = menus.menus.iter().partition(|m| m.title == file_title);
    for menu in file {
        bar.addItem(&menu_of(mtm, &menu.title, app_items(mtm, &menu.entries, target), false));
    }
    bar.addItem(&menu_of(
        mtm,
        &tr("mitsuami-menu-edit", &[]),
        vec![
            item(mtm, &tr("mitsuami-menu-undo", &[]), Some(sel!(undo:)), "z"),
            item(mtm, &tr("mitsuami-menu-redo", &[]), Some(sel!(redo:)), "Z"),
            NSMenuItem::separatorItem(mtm),
            item(mtm, &tr("mitsuami-menu-cut", &[]), Some(sel!(cut:)), "x"),
            item(mtm, &tr("mitsuami-menu-copy", &[]), Some(sel!(copy:)), "c"),
            item(mtm, &tr("mitsuami-menu-paste", &[]), Some(sel!(paste:)), "v"),
            item(mtm, &tr("mitsuami-menu-select-all", &[]), Some(sel!(selectAll:)), "a"),
        ],
        true,
    ));
    for menu in others {
        bar.addItem(&menu_of(mtm, &menu.title, app_items(mtm, &menu.entries, target), false));
    }
    bar
}
