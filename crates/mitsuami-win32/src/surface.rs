//! `GpuSurface`: a child window of our own class, which the app presents
//! to (Direct3D, Vulkan) from its own thread. The node's window is the
//! surface: the core places it as any control, and nothing of ours draws
//! over a child window.
//!
//! - Without `TakesInput` the pointer goes through it (`HTTRANSPARENT`) to
//!   the window under it. With it, it's a control that takes focus (a
//!   click, Tab): it reports its keys by where they are (scan codes), the
//!   pointer, buttons and wheel, and holds the pointer while a button is
//!   down (`SetCapture`). Keys held when it loses focus are reported
//!   released.
//! - Taking text (`TextInput`), a key reports what it typed: the message
//!   loop's `TranslateMessage` queues a key's `WM_CHAR`s before the key is
//!   dispatched, so at its `WM_KEYDOWN` they're taken off the queue and go
//!   out with it, with the layout's dead keys and AltGr in them. A dead
//!   key's accent (`WM_DEADCHAR`) is the preedit until the next key composes
//!   it. Characters no key came with are committed text. Input methods
//!   compose in it through IMM32 (`ime.rs`).
//! - The pointer lock hides the cursor (`ShowCursor`), clips it to the
//!   surface (`ClipCursor`) and puts it back in the middle after each move
//!   (`SetCursorPos`), reporting the move; the mouse is registered for Raw
//!   Input to the surface meanwhile, whose `WM_INPUT` gives the device's
//!   own counts. It takes only in the foreground window, and ends when
//!   the window stops being it.
//! - The keyboard grab is a low-level keyboard hook (`WH_KEYBOARD_LL`), as
//!   remote desktop clients take Alt+Tab and the Windows key: while the
//!   window is the foreground one and the surface has focus it swallows
//!   every key and reports it.
//! - The app's cursor is set on `WM_SETCURSOR`.
//! - The app's handles own the window: when the node goes it moves under a
//!   message-only parent, and the last handle closes it (`WM_CLOSE`, posted
//!   from wherever it's dropped).

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::num::NonZeroIsize;

use mitsuami_core::{
    Cursor, KeyCode, Modifiers, MouseButton, NodeId, Pixels, Point, Rect, ScrollDelta, SurfaceHandle, SurfaceInput,
    SurfaceSize, SystemCursor, UiEvent,
};
use raw_window_handle::{HandleError, RawDisplayHandle, RawWindowHandle, Win32WindowHandle, WindowsDisplayHandle};
use windows_core::PCWSTR;

use crate::bindings as w;
use crate::ime::{self, Ime};
use crate::registry::{Shared, lookup, scale};
use crate::runtime::{self, wide};

pub(crate) const SURFACE_CLASS: &str = "MitsuamiWin32Surface";

/// A surface's state, which its procedure needs.
pub(crate) struct Surface {
    pub hwnd: isize,
    pub handle: SurfaceHandle,
    pub takes_input: bool,
    /// Asked for, and in effect.
    pub lock_asked: bool,
    pub locked: bool,
    pub grab_asked: bool,
    pub grabbed: bool,
    pub raw: bool,
    pub cursor: Cursor,
    /// The app's image cursor, made once.
    pub image_cursor: Option<isize>,
    pub keys_down: HashSet<u32>,
    pub tracking: bool,
    pub text_input: bool,
    /// A dead key's accent is the preedit, until the next key composes it.
    pub dead_shown: bool,
    /// A `WM_CHAR`'s high surrogate, waiting for the low one.
    pub surrogate: Option<u16>,
    pub ime: Ime,
}

impl Surface {
    /// Takes text, and input methods compose in it.
    pub(crate) fn composes(&self) -> bool {
        self.takes_text() && self.ime.wanted
    }

    pub(crate) fn takes_text(&self) -> bool {
        self.takes_input && self.text_input
    }

    /// Ends a dead key's composition, if one shows: what to report.
    fn end_dead(&mut self) -> Option<SurfaceInput> {
        std::mem::take(&mut self.dead_shown).then(|| SurfaceInput::Preedit { text: String::new(), cursor: None })
    }
}

thread_local! {
    /// The surface that has the keyboard grab, and its hook.
    static GRAB: Cell<Option<(isize, NodeId)>> = const { Cell::new(None) };
    /// The shared state each surface's procedure reports through.
    static SHARED: RefCell<Option<std::rc::Weak<Shared>>> = const { RefCell::new(None) };
}

/// The app's share of the window, which closes it when it's the last.
struct ChildWindow(isize);

// SAFETY: the window leaves its parent for a message-only one when its
// node goes, and is closed only once this is dropped.
unsafe impl mitsuami_core::NativeSurface for ChildWindow {
    fn window_handle(&self) -> Result<RawWindowHandle, HandleError> {
        let mut handle = Win32WindowHandle::new(NonZeroIsize::new(self.0).ok_or(HandleError::Unavailable)?);
        handle.hinstance = NonZeroIsize::new(runtime::module() as isize);
        Ok(RawWindowHandle::Win32(handle))
    }

    fn display_handle(&self) -> Result<RawDisplayHandle, HandleError> {
        Ok(RawDisplayHandle::Windows(WindowsDisplayHandle::new()))
    }
}

impl Drop for ChildWindow {
    fn drop(&mut self) {
        // Windows are destroyed on their own thread: this may be another.
        unsafe { _ = w::PostMessageW(self.0 as w::HWND, w::WM_CLOSE as u32, 0, 0) };
    }
}

/// A surface's window, out of any tree for now, and its handle, which the
/// app hears of at once.
pub(crate) fn create(shared: &std::rc::Rc<Shared>, id: NodeId) -> w::HWND {
    SHARED.with_borrow_mut(|s| *s = Some(std::rc::Rc::downgrade(shared)));
    let class = wide(SURFACE_CLASS);
    let hwnd = unsafe {
        w::CreateWindowExW(
            0,
            PCWSTR(class.as_ptr()),
            PCWSTR::null(),
            (w::WS_CHILD | w::WS_VISIBLE | w::WS_CLIPSIBLINGS) as u32,
            0,
            0,
            0,
            0,
            runtime::parking(),
            std::ptr::null_mut(),
            runtime::module(),
            std::ptr::null(),
        )
    };
    let handle = SurfaceHandle::new(ChildWindow(hwnd as isize));
    shared.surfaces.borrow_mut().insert(
        id,
        Surface {
            hwnd: hwnd as isize,
            handle: handle.clone(),
            takes_input: false,
            lock_asked: false,
            locked: false,
            grab_asked: false,
            grabbed: false,
            raw: false,
            cursor: Cursor::Default,
            image_cursor: None,
            keys_down: HashSet::new(),
            tracking: false,
            text_input: false,
            dead_shown: false,
            surrogate: None,
            ime: Ime::default(),
        },
    );
    // No input method until it takes text.
    ime::sync(shared, id);
    shared.emit(id, UiEvent::SurfaceReady(handle));
    hwnd
}

/// The node went: the window stops showing and reporting, and waits for
/// the app's last handle under a message-only parent.
pub(crate) fn detach(shared: &Shared, id: NodeId) {
    let Some(mut surface) = shared.surfaces.borrow_mut().remove(&id) else { return };
    release_lock(&mut surface);
    release_grab(&mut surface);
    if let Some(cursor) = surface.image_cursor.take() {
        unsafe { _ = w::DestroyCursor(cursor as w::HCURSOR) };
    }
    ime::cancel(surface.hwnd as w::HWND);
    unsafe { w::SetParent(surface.hwnd as w::HWND, w::HWND_MESSAGE) };
}

/// The window has its new size: report it, in pixels and at its scale.
pub(crate) fn placed(shared: &Shared, id: NodeId, width: i32, height: i32) {
    let Some(handle) = shared.surfaces.borrow().get(&id).map(|s| (s.handle.clone(), s.hwnd)) else { return };
    let (handle, hwnd) = handle;
    let size = SurfaceSize { width: width.max(0) as u32, height: height.max(0) as u32, scale: scale(hwnd as w::HWND) };
    if handle.set_size(size) && !size.is_empty() {
        shared.emit(id, UiEvent::SurfaceResized(size));
    }
    // A lock or grab asked for before it had a place.
    try_pending(shared, id);
}

pub(crate) fn set_takes_input(shared: &Shared, id: NodeId, on: bool) {
    if let Some(surface) = shared.surfaces.borrow_mut().get_mut(&id) {
        surface.takes_input = on;
    }
    ime::sync(shared, id);
}

/// Whether keys report what they type.
pub(crate) fn set_text_input(shared: &Shared, id: NodeId, on: bool) {
    let ended = shared.surfaces.borrow_mut().get_mut(&id).and_then(|surface| {
        surface.text_input = on;
        surface.surrogate = None;
        if on { None } else { surface.end_dead() }
    });
    if let Some(input) = ended {
        shared.emit(id, UiEvent::SurfaceInput(input));
    }
    ime::sync(shared, id);
}

/// Whether input methods compose in it while it takes text.
pub(crate) fn set_input_method(shared: &Shared, id: NodeId, on: bool) {
    if let Some(surface) = shared.surfaces.borrow_mut().get_mut(&id) {
        surface.ime.wanted = on;
    }
    ime::sync(shared, id);
}

/// Where the app's caret is, which input methods open their windows by.
pub(crate) fn set_text_cursor(shared: &Shared, id: NodeId, caret: Option<Rect>) {
    if let Some(surface) = shared.surfaces.borrow_mut().get_mut(&id) {
        surface.ime.caret = caret;
    }
    ime::place(shared, id);
}

pub(crate) fn set_cursor(shared: &Shared, id: NodeId, cursor: &Cursor) {
    let (hwnd, shown, old) = {
        let mut surfaces = shared.surfaces.borrow_mut();
        let Some(surface) = surfaces.get_mut(&id) else { return };
        let old = surface.image_cursor.take();
        if let Cursor::Image { pixels, hotspot } = cursor {
            surface.image_cursor = make_cursor(pixels, *hotspot, scale(surface.hwnd as w::HWND)).map(|c| c as isize);
        }
        surface.cursor = cursor.clone();
        (surface.hwnd as w::HWND, cursor_of(surface), old)
    };
    // Shown now if the pointer is over it. Not while the surfaces are
    // borrowed: `WindowFromPoint` asks the window (`WM_NCHITTEST`), whose
    // procedure reads them, and a panic there ends the process (a guest's
    // cursor shapes, each set with the pointer over the surface).
    let mut at = w::POINT::default();
    unsafe {
        _ = w::GetCursorPos(&mut at);
        if w::WindowFromPoint(at) == hwnd {
            w::SetCursor(shown.unwrap_or(std::ptr::null_mut()));
        }
        // The old image goes once it's no longer the cursor.
        if let Some(old) = old {
            _ = w::DestroyCursor(old as w::HCURSOR);
        }
    }
}

pub(crate) fn set_pointer_lock(shared: &Shared, id: NodeId, on: bool) {
    {
        let mut surfaces = shared.surfaces.borrow_mut();
        let Some(surface) = surfaces.get_mut(&id) else { return };
        surface.lock_asked = on;
        if !on {
            // The app let go: no report.
            release_lock(surface);
            return;
        }
    }
    try_pending(shared, id);
}

pub(crate) fn set_keyboard_grab(shared: &Shared, id: NodeId, on: bool) {
    {
        let mut surfaces = shared.surfaces.borrow_mut();
        let Some(surface) = surfaces.get_mut(&id) else { return };
        surface.grab_asked = on;
        if !on {
            release_grab(surface);
            return;
        }
    }
    try_pending(shared, id);
}

/// What's in effect, for `native_state`: the lock, the grab.
pub(crate) fn in_effect(shared: &Shared, id: NodeId) -> Option<(bool, bool)> {
    shared.surfaces.borrow().get(&id).map(|s| (s.locked, s.grabbed))
}

/// The surface on screen, in pixels; `None` while it has no size.
fn screen_rect(hwnd: w::HWND) -> Option<w::RECT> {
    let mut r = w::RECT::default();
    unsafe { _ = w::GetWindowRect(hwnd, &mut r) };
    (r.right > r.left && r.bottom > r.top).then_some(r)
}

/// Takes a lock or grab that's asked for, once the surface is in the
/// foreground window and has a size; else reports it ended.
fn try_pending(shared: &Shared, id: NodeId) {
    let mut ended: Vec<(NodeId, UiEvent)> = Vec::new();
    let mut focus = None;
    {
        let mut surfaces = shared.surfaces.borrow_mut();
        let Some(surface) = surfaces.get(&id) else { return };
        let hwnd = surface.hwnd as w::HWND;
        let (lock, grab) = (surface.lock_asked && !surface.locked, surface.grab_asked && !surface.grabbed);
        let root = unsafe { w::GetAncestor(hwnd, w::GA_ROOT as u32) };
        let foreground = unsafe { w::GetForegroundWindow() } == root && root != runtime::parking();
        let Some(rect) = screen_rect(hwnd) else { return };
        if foreground {
            // A process has one cursor clip, one mouse Raw Input registration
            // and one grab: they're taken from another surface, which hears
            // it. Left with it, that one took this one's away as it let go.
            for (other, surface) in surfaces.iter_mut().filter(|(other, _)| **other != id) {
                if lock && surface.locked {
                    release_lock(surface);
                    surface.lock_asked = false;
                    ended.push((*other, UiEvent::PointerLockEnded));
                }
                if grab && surface.grabbed {
                    release_grab(surface);
                    surface.grab_asked = false;
                    ended.push((*other, UiEvent::KeyboardGrabEnded));
                }
            }
        }
        let Some(surface) = surfaces.get_mut(&id) else { return };
        if lock {
            if foreground {
                surface.locked = true;
                unsafe {
                    w::ShowCursor(false.into());
                    _ = w::ClipCursor(&rect);
                }
                warp_to_middle(hwnd);
                register_raw(surface, true);
            } else {
                surface.lock_asked = false;
                ended.push((id, UiEvent::PointerLockEnded));
            }
        }
        if grab {
            if foreground && hook(surface, id) {
                focus = Some(hwnd);
            } else {
                surface.grab_asked = false;
                ended.push((id, UiEvent::KeyboardGrabEnded));
            }
        }
    }
    // Once the surfaces are free: the window losing focus hears it at once
    // (`WM_KILLFOCUS`), and another surface's reads them.
    if let Some(hwnd) = focus {
        unsafe { w::SetFocus(hwnd) };
    }
    for (id, event) in ended {
        shared.emit(id, event);
    }
}

fn warp_to_middle(hwnd: w::HWND) {
    if let Some(r) = screen_rect(hwnd) {
        unsafe { _ = w::SetCursorPos(r.left + (r.right - r.left) / 2, r.top + (r.bottom - r.top) / 2) };
    }
}

/// Lets go of the pointer, without a report.
fn release_lock(surface: &mut Surface) {
    if std::mem::take(&mut surface.locked) {
        unsafe {
            _ = w::ClipCursor(std::ptr::null());
            w::ShowCursor(true.into());
        }
        register_raw(surface, false);
    }
}

/// Registers the mouse (generic desktop page, mouse usage) for Raw Input
/// to the surface, or takes it off. Without `RIDEV_INPUTSINK`: the lock
/// only holds while the window is the foreground one.
fn register_raw(surface: &mut Surface, on: bool) {
    if on == surface.raw {
        return;
    }
    let device = w::RAWINPUTDEVICE {
        usUsagePage: 0x01,
        usUsage: 0x02,
        dwFlags: if on { 0 } else { w::RIDEV_REMOVE as u32 },
        hwndTarget: if on { surface.hwnd as w::HWND } else { std::ptr::null_mut() },
    };
    let done = unsafe { w::RegisterRawInputDevices(&device, 1, size_of::<w::RAWINPUTDEVICE>() as u32) };
    surface.raw = on && done.as_bool();
}

/// Installs the keyboard hook for this surface: whether Windows let it.
fn hook(surface: &mut Surface, id: NodeId) -> bool {
    let hook = unsafe { w::SetWindowsHookExW(w::WH_KEYBOARD_LL, Some(keyboard_hook), runtime::module(), 0) };
    if !hook.is_null() {
        surface.grabbed = true;
        GRAB.set(Some((hook as isize, id)));
    }
    surface.grabbed
}

/// Lets go of the keyboard, without a report.
fn release_grab(surface: &mut Surface) {
    if std::mem::take(&mut surface.grabbed)
        && let Some((hook, _)) = GRAB.take()
    {
        unsafe { _ = w::UnhookWindowsHookEx(hook as w::HHOOK) };
    }
}

/// The window stopped being the active one: locks and grabs end, and keys
/// held are released.
pub(crate) fn window_deactivated(shared: &Shared, root: w::HWND) {
    let ids: Vec<NodeId> = shared
        .surfaces
        .borrow()
        .iter()
        .filter(|(_, s)| unsafe { w::GetAncestor(s.hwnd as w::HWND, w::GA_ROOT as u32) } == root)
        .map(|(id, _)| *id)
        .collect();
    for id in ids {
        focus_lost(shared, id);
    }
}

/// The surface lost focus, or its window did.
fn focus_lost(shared: &Shared, id: NodeId) {
    // Before the keys: what it was composing came before.
    ime::complete(shared, id);
    let mut events = Vec::new();
    {
        let mut surfaces = shared.surfaces.borrow_mut();
        let Some(surface) = surfaces.get_mut(&id) else { return };
        if surface.locked {
            release_lock(surface);
            surface.lock_asked = false;
            events.push(UiEvent::PointerLockEnded);
        }
        if surface.grabbed {
            release_grab(surface);
            surface.grab_asked = false;
            events.push(UiEvent::KeyboardGrabEnded);
        }
        surface.surrogate = None;
        events.extend(surface.end_dead().map(UiEvent::SurfaceInput));
        // Their releases would go elsewhere: the app would think them held.
        for native in surface.keys_down.drain() {
            events.push(UiEvent::SurfaceInput(SurfaceInput::Key {
                code: KeyCode::from_windows_scancode(native),
                native,
                pressed: false,
                repeat: false,
                modifiers: Modifiers::default(),
                text: None,
                unmodified: None,
            }));
        }
    }
    for event in events {
        shared.emit(id, event);
    }
}

fn modifiers() -> Modifiers {
    let down = |vk: i32| unsafe { w::GetKeyState(vk) } < 0;
    Modifiers {
        shift: down(w::VK_SHIFT),
        control: down(w::VK_CONTROL),
        alt: down(w::VK_MENU),
        meta: down(w::VK_LWIN) || down(w::VK_RWIN),
    }
}

/// A key's scan code from its message: set 1, `0xE000` for extended keys.
fn scan_code(lparam: w::LPARAM) -> u32 {
    let scan = ((lparam >> 16) & 0xFF) as u32;
    scan | if lparam & (1 << 24) != 0 { 0xE000 } else { 0 }
}

/// The character a key types with no modifiers in the thread's layout:
/// `ToUnicodeEx` with nothing held, leaving the keyboard's state (a dead
/// key pressed before) as it is.
fn unmodified(virtual_key: u32, scan_code: u32) -> Option<char> {
    // Bit 2: the keyboard's state stays as it is (Windows 10 1607).
    const KEEP_STATE: u32 = 0x4;
    let held = [0u8; 256];
    let mut out = [0u16; 8];
    let written = unsafe {
        let layout = w::GetKeyboardLayout(0);
        w::ToUnicodeEx(
            virtual_key,
            scan_code,
            held.as_ptr(),
            windows_core::PWSTR(out.as_mut_ptr()),
            out.len() as i32,
            KEEP_STATE,
            layout,
        )
    };
    let len = (written.unsigned_abs() as usize).min(out.len());
    char::decode_utf16(out[..len].iter().copied()).next()?.ok().filter(|c| !c.is_control())
}

/// Text from `WM_CHAR`s: control characters (Control+letters, Enter, Tab,
/// Backspace, Escape) aren't text.
fn typed_text(units: &[u16]) -> String {
    char::decode_utf16(units.iter().copied()).filter_map(Result::ok).filter(|c| !c.is_control()).collect()
}

/// Takes off the queue the `WM_CHAR`s `TranslateMessage` queued for the
/// key going down in `hwnd` (two for a dead key that didn't compose, or a
/// character outside the BMP), and a dead key's `WM_DEADCHAR`, whose accent
/// comes back on its own.
fn typed_after_key(hwnd: w::HWND) -> (String, Option<char>) {
    let mut units = Vec::new();
    let mut dead = None;
    loop {
        let mut message = w::MSG::default();
        let (first, last) = (w::WM_KEYFIRST as u32, w::WM_KEYLAST as u32);
        let queued = unsafe { w::PeekMessageW(&mut message, hwnd, first, last, w::PM_NOREMOVE as u32) };
        let kind = message.message;
        if !queued.as_bool() || (kind != w::WM_CHAR as u32 && kind != w::WM_DEADCHAR as u32) {
            break;
        }
        unsafe { _ = w::PeekMessageW(&mut message, hwnd, kind, kind, w::PM_REMOVE as u32) };
        if kind == w::WM_CHAR as u32 {
            units.push(message.wParam as u16);
        } else {
            dead = char::from_u32(message.wParam as u32).filter(|c| !c.is_control());
        }
    }
    (typed_text(&units), dead)
}

/// A `WM_CHAR` no key down came with, an input method's: one UTF-16 unit at
/// a time.
fn char_typed(shared: &Shared, id: NodeId, unit: u16) {
    let units = {
        let mut surfaces = shared.surfaces.borrow_mut();
        let Some(surface) = surfaces.get_mut(&id) else { return };
        match (surface.surrogate.take(), unit) {
            (_, 0xD800..=0xDBFF) => {
                surface.surrogate = Some(unit);
                return;
            }
            (Some(high), 0xDC00..=0xDFFF) => vec![high, unit],
            _ => vec![unit],
        }
    };
    let text = typed_text(&units);
    if !text.is_empty() {
        shared.emit(id, UiEvent::SurfaceInput(SurfaceInput::Text(text)));
    }
}

/// Keys that change what others type, rather than typing.
fn is_modifier(code: KeyCode) -> bool {
    use KeyCode::*;
    matches!(
        code,
        ShiftLeft | ShiftRight | ControlLeft | ControlRight | AltLeft | AltRight | MetaLeft | MetaRight | CapsLock
    )
}

/// Reports a key from its message, its repeat from the keys seen down, and
/// what it typed. A dead key's accent shows as a composition, as it does in
/// a text field, until the next key (not a modifier, which may be what it
/// composes with) composes it in or types it on its own: it ends before
/// that key's text.
fn key(shared: &Shared, id: NodeId, hwnd: w::HWND, wparam: w::WPARAM, lparam: w::LPARAM, pressed: bool) {
    let native = scan_code(lparam);
    let code = KeyCode::from_windows_scancode(native);
    let takes_text = shared.surfaces.borrow().get(&id).is_some_and(Surface::takes_text);
    let (typed, dead) = if pressed && takes_text { typed_after_key(hwnd) } else { Default::default() };
    let text = Some(typed).filter(|t| !t.is_empty());
    let mut ended = None;
    let repeat = {
        let mut surfaces = shared.surfaces.borrow_mut();
        let Some(surface) = surfaces.get_mut(&id) else { return };
        if pressed {
            if text.is_some() || dead.is_some() || !is_modifier(code) {
                ended = surface.end_dead();
            }
            surface.dead_shown |= dead.is_some();
            !surface.keys_down.insert(native)
        } else {
            // A release whose press went elsewhere isn't reported.
            if !surface.keys_down.remove(&native) {
                return;
            }
            false
        }
    };
    let unmodified = unmodified(wparam as u32, native & 0xFF);
    let key = SurfaceInput::Key { code, native, pressed, repeat, modifiers: modifiers(), text, unmodified };
    let preedit = dead.map(|c| SurfaceInput::Preedit { text: c.to_string(), cursor: Some(c.len_utf8()) });
    for input in ended.into_iter().chain([key]).chain(preedit) {
        shared.emit(id, UiEvent::SurfaceInput(input));
    }
}

/// A key the hook took: reported, its modifiers from the keys it saw. False
/// for the release of a key Windows has down (pressed before the grab
/// began), which Windows must have too, or it holds the key down after the
/// window goes. The hook runs before Windows notes the key, and a press it
/// takes is never noted.
fn hooked_key(shared: &Shared, id: NodeId, key: &w::KBDLLHOOKSTRUCT) -> bool {
    let native = key.scanCode | if key.flags & w::LLKHF_EXTENDED as u32 != 0 { 0xE000 } else { 0 };
    let pressed = key.flags & w::LLKHF_UP as u32 == 0;
    let swallow = pressed || unsafe { w::GetAsyncKeyState(key.vkCode as i32) } >= 0;
    let (repeat, modifiers) = {
        let mut surfaces = shared.surfaces.borrow_mut();
        let Some(surface) = surfaces.get_mut(&id) else { return swallow };
        let repeat = pressed && !surface.keys_down.insert(native);
        if !pressed {
            surface.keys_down.remove(&native);
        }
        let held = |codes: [KeyCode; 2]| {
            surface.keys_down.iter().any(|scan| codes.contains(&KeyCode::from_windows_scancode(*scan)))
        };
        let modifiers = Modifiers {
            shift: held([KeyCode::ShiftLeft, KeyCode::ShiftRight]),
            control: held([KeyCode::ControlLeft, KeyCode::ControlRight]),
            alt: held([KeyCode::AltLeft, KeyCode::AltRight]),
            meta: held([KeyCode::MetaLeft, KeyCode::MetaRight]),
        };
        (repeat, modifiers)
    };
    let code = KeyCode::from_windows_scancode(native);
    let unmodified = unmodified(key.vkCode, key.scanCode);
    // The hook comes before keys are translated: they type nothing.
    shared.emit(
        id,
        UiEvent::SurfaceInput(SurfaceInput::Key { code, native, pressed, repeat, modifiers, text: None, unmodified }),
    );
    swallow
}

unsafe extern "system" fn keyboard_hook(code: i32, wparam: w::WPARAM, lparam: w::LPARAM) -> w::LRESULT {
    const HC_ACTION: i32 = 0;
    if code == HC_ACTION
        && let Some((_, id)) = GRAB.get()
        && let Some(shared) = SHARED.with_borrow(|s| s.as_ref().and_then(std::rc::Weak::upgrade))
        && let Some(hwnd) = shared.surfaces.try_borrow().ok().and_then(|s| s.get(&id).map(|s| s.hwnd as w::HWND))
        && unsafe { w::GetFocus() } == hwnd
        && unsafe { w::GetForegroundWindow() } == unsafe { w::GetAncestor(hwnd, w::GA_ROOT as u32) }
    {
        // SAFETY: a low-level keyboard hook's `lparam` is its event.
        let key = unsafe { &*(lparam as *const w::KBDLLHOOKSTRUCT) };
        if hooked_key(&shared, id, key) {
            return 1;
        }
    }
    unsafe { w::CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
}

/// The cursor to show over the surface: `None` for none.
fn cursor_of(surface: &Surface) -> Option<w::HCURSOR> {
    let system = |id: u16| unsafe { w::LoadCursorW(std::ptr::null_mut(), PCWSTR(id as usize as _)) };
    match &surface.cursor {
        Cursor::Default => Some(system(32512)),
        Cursor::Hidden => None,
        Cursor::Image { .. } => Some(surface.image_cursor.map_or_else(|| system(32512), |c| c as w::HCURSOR)),
        Cursor::System(shape) => Some(system(system_cursor_id(*shape))),
    }
}

/// Win32's `IDC_*` for a platform cursor.
fn system_cursor_id(shape: SystemCursor) -> u16 {
    match shape {
        SystemCursor::Text => 32513,
        SystemCursor::Wait => 32514,
        SystemCursor::Crosshair => 32515,
        SystemCursor::ResizeNorthWestSouthEast => 32642,
        SystemCursor::ResizeNorthEastSouthWest => 32643,
        SystemCursor::ResizeEastWest => 32644,
        SystemCursor::ResizeNorthSouth => 32645,
        SystemCursor::Move => 32646,
        SystemCursor::NotAllowed => 32648,
        SystemCursor::Pointer => 32649,
        SystemCursor::Progress => 32650,
        SystemCursor::Help => 32651,
    }
}

/// A cursor from the app's image, drawn at the display's scale (nearest
/// pixel), its hotspot in points scaled with it. Straight alpha, as a
/// 32-bit cursor's colour bitmap has it; the mask is unused.
fn make_cursor(pixels: &Pixels, hotspot: Point, scale: f32) -> Option<w::HCURSOR> {
    if pixels.width() == 0 || pixels.height() == 0 {
        return None;
    }
    let size = pixels.size();
    let width = ((size.width * scale).round() as i32).clamp(1, 1024);
    let height = ((size.height * scale).round() as i32).clamp(1, 1024);
    let info = w::BITMAPINFO {
        bmiHeader: w::BITMAPINFOHEADER {
            biSize: size_of::<w::BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: w::BI_RGB as u32,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits = std::ptr::null_mut();
    let colour = unsafe {
        w::CreateDIBSection(std::ptr::null_mut(), &info, w::DIB_RGB_COLORS as u32, &mut bits, std::ptr::null_mut(), 0)
    };
    if colour.is_null() || bits.is_null() {
        return None;
    }
    let len = width as usize * height as usize * 4;
    let out = unsafe { std::slice::from_raw_parts_mut(bits.cast::<u8>(), len) };
    let (from_w, from_h) = (pixels.width() as usize, pixels.height() as usize);
    let rgba = pixels.rgba();
    if rgba.len() < from_w * from_h * 4 {
        unsafe { _ = w::DeleteObject(colour as w::HGDIOBJ) };
        return None;
    }
    for y in 0..height as usize {
        for x in 0..width as usize {
            let from = ((y * from_h / height as usize) * from_w + x * from_w / width as usize) * 4;
            let to = (y * width as usize + x) * 4;
            out[to..to + 4].copy_from_slice(&[rgba[from + 2], rgba[from + 1], rgba[from], rgba[from + 3]]);
        }
    }
    let mask_row = (width as usize).div_ceil(16) * 2;
    let zeros = vec![0u8; mask_row * height as usize];
    let mask = unsafe { w::CreateBitmap(width, height, 1, 1, zeros.as_ptr().cast()) };
    let spot = |v: f32, max: i32| ((v * scale).round() as i32).clamp(0, max - 1) as u32;
    let icon = w::ICONINFO {
        fIcon: false.into(),
        xHotspot: spot(hotspot.x, width),
        yHotspot: spot(hotspot.y, height),
        hbmMask: mask,
        hbmColor: colour,
    };
    let cursor = unsafe { w::CreateIconIndirect(&icon) };
    unsafe {
        _ = w::DeleteObject(colour as w::HGDIOBJ);
        _ = w::DeleteObject(mask as w::HGDIOBJ);
    }
    (!cursor.is_null()).then_some(cursor as w::HCURSOR)
}

/// A surface's window: its input while it takes it, its cursor, and the
/// locked mouse's Raw Input. Anything else is `DefWindowProc`'s.
pub(crate) unsafe extern "system" fn surface_proc(
    hwnd: w::HWND,
    message: u32,
    wparam: w::WPARAM,
    lparam: w::LPARAM,
) -> w::LRESULT {
    const WM_MOUSEMOVE: u32 = 0x200;
    const WM_LBUTTONDOWN: u32 = 0x201;
    const WM_LBUTTONUP: u32 = 0x202;
    const WM_RBUTTONDOWN: u32 = 0x204;
    const WM_RBUTTONUP: u32 = 0x205;
    const WM_MBUTTONDOWN: u32 = 0x207;
    const WM_MBUTTONUP: u32 = 0x208;
    const WM_MOUSEWHEEL: u32 = 0x20A;
    const WM_XBUTTONDOWN: u32 = 0x20B;
    const WM_XBUTTONUP: u32 = 0x20C;
    const WM_MOUSEHWHEEL: u32 = 0x20E;
    const WM_MOUSELEAVE: u32 = 0x2A3;
    const WM_INPUT: u32 = 0xFF;
    const WM_SETCURSOR: u32 = 0x20;
    const WM_NCHITTEST: u32 = 0x84;
    const WM_KEYDOWN: u32 = 0x100;
    const WM_KEYUP: u32 = 0x101;
    const WM_CHAR: u32 = 0x102;
    const WM_SYSKEYDOWN: u32 = 0x104;
    const WM_SYSKEYUP: u32 = 0x105;
    const WM_GETDLGCODE: u32 = 0x87;
    const WM_KILLFOCUS: u32 = 0x8;
    const WM_SETFOCUS: u32 = 0x7;
    const WM_ERASEBKGND: u32 = 0x14;
    const HTTRANSPARENT: isize = -1;
    const HTCLIENT: isize = 1;
    const DLGC_WANTALLKEYS: isize = 4;

    let found = lookup(hwnd);
    let Some((shared, id, _)) = found else {
        return unsafe { w::DefWindowProcW(hwnd, message, wparam, lparam) };
    };
    // Busy: the surfaces are being changed, from a call that asked this
    // window something; it answers as it would without input.
    let takes_input = shared.surfaces.try_borrow().is_ok_and(|s| s.get(&id).is_some_and(|s| s.takes_input));
    match message {
        // The app draws all of it.
        WM_ERASEBKGND => return 1,
        WM_NCHITTEST if !takes_input => return HTTRANSPARENT,
        WM_GETDLGCODE if takes_input => return DLGC_WANTALLKEYS,
        WM_SETCURSOR if takes_input && (lparam & 0xFFFF) == HTCLIENT => {
            let cursor = shared.surfaces.try_borrow().ok().and_then(|s| s.get(&id).and_then(cursor_of));
            unsafe { w::SetCursor(cursor.unwrap_or(std::ptr::null_mut())) };
            return 1;
        }
        // An input method's own keys, as in a text field.
        WM_KEYDOWN | WM_SYSKEYDOWN | WM_KEYUP | WM_SYSKEYUP
            if ime::is_key(wparam) && shared.surfaces.borrow().get(&id).is_some_and(Surface::composes) => {}
        WM_KEYDOWN | WM_SYSKEYDOWN if takes_input => {
            key(&shared, id, hwnd, wparam, lparam, true);
            // Alt+F4 still closes the window, and Alt alone still reaches
            // the menu bar, unless the keyboard is grabbed.
            let grabbed = shared.surfaces.borrow().get(&id).is_some_and(|s| s.grabbed);
            if message == WM_SYSKEYDOWN && !grabbed {
                return unsafe { w::DefWindowProcW(hwnd, message, wparam, lparam) };
            }
            return 0;
        }
        WM_KEYUP | WM_SYSKEYUP if takes_input => {
            key(&shared, id, hwnd, wparam, lparam, false);
            let grabbed = shared.surfaces.borrow().get(&id).is_some_and(|s| s.grabbed);
            if message == WM_SYSKEYUP && !grabbed {
                return unsafe { w::DefWindowProcW(hwnd, message, wparam, lparam) };
            }
            return 0;
        }
        WM_CHAR if shared.surfaces.borrow().get(&id).is_some_and(Surface::takes_text) => {
            char_typed(&shared, id, wparam as u16);
            return 0;
        }
        WM_SETFOCUS => shared.focus_in(id),
        WM_KILLFOCUS => {
            shared.focus_out(id);
            focus_lost(&shared, id);
        }
        WM_INPUT => {
            if shared.surfaces.borrow().get(&id).is_some_and(|s| s.locked) {
                raw_input(&shared, id, lparam as w::HRAWINPUT);
            }
        }
        WM_MOUSEMOVE | WM_MOUSELEAVE | WM_MOUSEWHEEL | WM_MOUSEHWHEEL | WM_LBUTTONDOWN | WM_LBUTTONUP
        | WM_RBUTTONDOWN | WM_RBUTTONUP | WM_MBUTTONDOWN | WM_MBUTTONUP | WM_XBUTTONDOWN | WM_XBUTTONUP
            if takes_input =>
        {
            mouse(&shared, id, hwnd, message, wparam, lparam);
            return (message == WM_XBUTTONDOWN || message == WM_XBUTTONUP) as isize;
        }
        _ => {
            // While it has a context: one being turned off completes its
            // composition first.
            if shared.surfaces.try_borrow().is_ok_and(|s| s.get(&id).is_some_and(|s| s.ime.context))
                && let Some(answer) = ime::message(&shared, id, hwnd, message, wparam, lparam)
            {
                return answer;
            }
        }
    }
    unsafe { w::DefWindowProcW(hwnd, message, wparam, lparam) }
}

fn mouse(shared: &Shared, id: NodeId, hwnd: w::HWND, message: u32, wparam: w::WPARAM, lparam: w::LPARAM) {
    const WM_MOUSEMOVE: u32 = 0x200;
    const WM_MOUSELEAVE: u32 = 0x2A3;
    const WM_MOUSEWHEEL: u32 = 0x20A;
    const WM_MOUSEHWHEEL: u32 = 0x20E;
    let (x, y) = ((lparam & 0xFFFF) as u16 as i16 as i32, ((lparam >> 16) & 0xFFFF) as u16 as i16 as i32);
    let s = scale(hwnd);
    let position = Point::new(x as f32 / s, y as f32 / s);
    let modifiers = modifiers();
    let report = |input| shared.emit(id, UiEvent::SurfaceInput(input));
    match message {
        WM_MOUSEMOVE => {
            let (locked, tracking) =
                shared.surfaces.borrow().get(&id).map_or((false, true), |s| (s.locked, s.tracking));
            if !tracking {
                let mut track = w::TRACKMOUSEEVENT {
                    cbSize: size_of::<w::TRACKMOUSEEVENT>() as u32,
                    dwFlags: w::TME_LEAVE as u32,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                let on = unsafe { w::TrackMouseEvent(&mut track) }.as_bool();
                if let Some(surface) = shared.surfaces.borrow_mut().get_mut(&id) {
                    surface.tracking = on;
                }
            }
            if locked {
                // How far from the middle; the warp back to it comes as a
                // move too, of nothing.
                let mut client = w::RECT::default();
                unsafe { _ = w::GetClientRect(hwnd, &mut client) };
                let (dx, dy) = (x - client.right / 2, y - client.bottom / 2);
                if dx != 0 || dy != 0 {
                    report(SurfaceInput::Motion { dx: dx as f32 / s, dy: dy as f32 / s });
                    warp_to_middle(hwnd);
                }
            } else {
                report(SurfaceInput::PointerMoved { position, modifiers });
            }
        }
        WM_MOUSELEAVE => {
            let locked = shared.surfaces.borrow_mut().get_mut(&id).is_some_and(|s| {
                s.tracking = false;
                s.locked
            });
            if !locked {
                report(SurfaceInput::PointerLeft);
            }
        }
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
            // A notch is 120; up (away) is positive, and right is.
            let notches = ((wparam >> 16) & 0xFFFF) as u16 as i16 as f32 / 120.0;
            let delta = if message == WM_MOUSEHWHEEL {
                ScrollDelta::Lines { x: notches, y: 0.0 }
            } else {
                ScrollDelta::Lines { x: 0.0, y: -notches }
            };
            report(SurfaceInput::Scroll { delta, modifiers });
        }
        _ => {
            let (button, pressed) = match message {
                0x201 => (MouseButton::Primary, true),
                0x202 => (MouseButton::Primary, false),
                0x204 => (MouseButton::Secondary, true),
                0x205 => (MouseButton::Secondary, false),
                0x207 => (MouseButton::Middle, true),
                0x208 => (MouseButton::Middle, false),
                _ => {
                    let back = ((wparam >> 16) & 0xFFFF) == 1;
                    (if back { MouseButton::Back } else { MouseButton::Forward }, message == 0x20B)
                }
            };
            if pressed {
                unsafe {
                    w::SetFocus(hwnd);
                    // Its moves keep coming while a button is held.
                    w::SetCapture(hwnd);
                }
            } else if wparam & 0x73 == 0 {
                unsafe { _ = w::ReleaseCapture() };
            }
            report(SurfaceInput::Button { button, pressed, position, modifiers });
        }
    }
}

/// A mouse's `WM_INPUT` while locked: its relative move, in counts.
/// Absolute moves (remote desktop, tablets) are left to `Motion`.
fn raw_input(shared: &Shared, id: NodeId, input: w::HRAWINPUT) {
    let mut raw = w::RAWINPUT::default();
    let mut size = size_of::<w::RAWINPUT>() as u32;
    let header = size_of::<w::RAWINPUTHEADER>() as u32;
    let read = unsafe {
        w::GetRawInputData(input, w::RID_INPUT as u32, (&mut raw as *mut w::RAWINPUT).cast(), &mut size, header)
    };
    if read == u32::MAX || raw.header.dwType != w::RIM_TYPEMOUSE as u32 {
        return;
    }
    // SAFETY: a mouse's input, as its header says.
    let mouse = unsafe { raw.data.mouse };
    if mouse.usFlags & w::MOUSE_MOVE_ABSOLUTE as u16 != 0 || (mouse.lLastX == 0 && mouse.lLastY == 0) {
        return;
    }
    shared
        .emit(id, UiEvent::SurfaceInput(SurfaceInput::RawMotion { dx: mouse.lLastX as f32, dy: mouse.lLastY as f32 }));
}

/// A synthesized click, key or scroll, through the same reports as real
/// ones: the surface takes focus first.
pub(crate) fn synthesize(
    shared: &Shared,
    id: NodeId,
    input: &mitsuami_core::SyntheticInput,
) -> Result<(), mitsuami_core::a11y::ActionError> {
    use mitsuami_core::SyntheticInput as S;
    use mitsuami_core::a11y::ActionError;
    let (hwnd, takes, takes_text, composes) = shared
        .surfaces
        .borrow()
        .get(&id)
        .map(|s| (s.hwnd as w::HWND, s.takes_input, s.takes_text(), s.composes()))
        .ok_or(ActionError::Unsupported)?;
    if !takes {
        return Err(ActionError::Unsupported);
    }
    let report = |input| shared.emit(id, UiEvent::SurfaceInput(input));
    match input {
        S::Click(point) => {
            unsafe { w::SetFocus(hwnd) };
            for pressed in [true, false] {
                let modifiers = Modifiers::default();
                report(SurfaceInput::Button { button: MouseButton::Primary, pressed, position: *point, modifiers });
            }
        }
        S::Key(key) => {
            let vk = crate::keys::virtual_key(*key).ok_or(ActionError::Unsupported)?;
            unsafe { w::SetFocus(hwnd) };
            // Its scan code on a US keyboard, as the key's message has it.
            let mapped = unsafe { w::MapVirtualKeyW(vk as u32, w::MAPVK_VK_TO_VSC_EX as u32) };
            let native = (mapped & 0xFF) | if mapped & 0xFF00 != 0 { 0xE000 } else { 0 };
            let code = KeyCode::from_windows_scancode(native);
            for pressed in [true, false] {
                let text = match key {
                    mitsuami_core::Key::Char(c) if pressed && takes_text && !c.is_control() => Some(c.to_string()),
                    _ => None,
                };
                report(SurfaceInput::Key {
                    code,
                    native,
                    pressed,
                    repeat: false,
                    modifiers: Modifiers::default(),
                    text,
                    unmodified: code.us_char(),
                });
            }
        }
        // As an input method commits, or shows its composition so far.
        S::Text(text) if composes => ime::commit(shared, id, text),
        S::Compose(text) if composes => ime::set_preedit(shared, id, Some((text.clone(), Some(text.len())))),
        S::Scroll { dx, dy } => report(SurfaceInput::Scroll {
            delta: ScrollDelta::Points { x: *dx, y: *dy },
            modifiers: Modifiers::default(),
        }),
        _ => return Err(ActionError::Unsupported),
    }
    Ok(())
}

/// The surfaces' keys: what the window's menus don't take is theirs, Tab
/// included.
pub(crate) fn takes_keys(shared: &Shared, id: NodeId) -> bool {
    shared.surfaces.borrow().get(&id).is_some_and(|s| s.takes_input)
}
