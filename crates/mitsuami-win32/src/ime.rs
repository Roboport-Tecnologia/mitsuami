//! Input methods on a `GpuSurface` that takes text, through IMM32, which
//! Windows keeps for windows that draw their own text and through which its
//! text services reach them.
//!
//! - A surface's window has an input context only while it takes text and
//!   input methods are wanted: on any other they'd eat its keys.
//! - The app draws the composition (`Preedit`), so the default window for it
//!   is never shown; what's committed is `Text`, once the preedit has ended.
//! - The candidates open by the app's caret.
//! - A composition is completed, as an edit control does, when focus or the
//!   window goes, or input methods are turned off.
//!
//! IMM32 calls the surface's procedure back from inside its own calls, so
//! none is made with the surfaces borrowed.

use mitsuami_core::{NodeId, Rect, SurfaceInput, UiEvent};

use crate::bindings as w;
use crate::registry::{Shared, scale};

/// A composition's text so far, and its caret in bytes.
type Preedit = (String, Option<usize>);

/// What a surface keeps for its input method.
pub(crate) struct Ime {
    /// What the app asks (`InputMethod`): on unless it says otherwise.
    pub wanted: bool,
    /// Whether the window has an input context: a new one does.
    pub context: bool,
    pub caret: Option<Rect>,
    /// The composition last reported.
    preedit: Option<Preedit>,
}

impl Default for Ime {
    fn default() -> Ime {
        Ime { wanted: true, context: true, caret: None, preedit: None }
    }
}

fn report(shared: &Shared, id: NodeId, input: SurfaceInput) {
    shared.emit(id, UiEvent::SurfaceInput(input));
}

/// The surface's window, if input methods compose in it now.
fn composing_window(shared: &Shared, id: NodeId) -> Option<w::HWND> {
    shared.surfaces.borrow().get(&id).filter(|s| s.composes()).map(|s| s.hwnd as w::HWND)
}

/// Gives the surface's window an input context, or takes it, as what it
/// takes changes.
pub(crate) fn sync(shared: &Shared, id: NodeId) {
    let Some((hwnd, had, on)) =
        shared.surfaces.borrow().get(&id).map(|s| (s.hwnd as w::HWND, s.ime.context, s.composes()))
    else {
        return;
    };
    if had == on {
        return;
    }
    if !on {
        complete(shared, id);
    }
    let flags = if on { w::IACE_DEFAULT as u32 } else { 0 };
    unsafe { _ = w::ImmAssociateContextEx(hwnd, std::ptr::null_mut(), flags) };
    if let Some(surface) = shared.surfaces.borrow_mut().get_mut(&id) {
        surface.ime.context = on;
    }
    place(shared, id);
}

/// Runs `f` on a window's input context, if it has one.
fn with_context<R>(hwnd: w::HWND, f: impl FnOnce(w::HIMC) -> R) -> Option<R> {
    let context = unsafe { w::ImmGetContext(hwnd) };
    if context.is_null() {
        return None;
    }
    let result = f(context);
    unsafe { _ = w::ImmReleaseContext(hwnd, context) };
    Some(result)
}

/// Completes the composition going on, if any: what it has is committed,
/// and nothing is left composing.
pub(crate) fn complete(shared: &Shared, id: NodeId) {
    let Some(hwnd) = shared.surfaces.borrow().get(&id).filter(|s| s.ime.preedit.is_some()).map(|s| s.hwnd as w::HWND)
    else {
        return;
    };
    with_context(hwnd, |context| unsafe {
        w::ImmNotifyIME(context, w::NI_COMPOSITIONSTR as u32, w::CPS_COMPLETE as u32, 0)
    });
    // It answers through the window's messages; an input method that doesn't
    // still leaves nothing on the app's screen.
    set_preedit(shared, id, None);
}

/// Drops a gone surface's composition, unreported.
pub(crate) fn cancel(hwnd: w::HWND) {
    with_context(hwnd, |context| unsafe {
        w::ImmNotifyIME(context, w::NI_COMPOSITIONSTR as u32, w::CPS_CANCEL as u32, 0)
    });
}

/// Reports the composition as it changes, empty as it ends.
pub(crate) fn set_preedit(shared: &Shared, id: NodeId, preedit: Option<Preedit>) {
    let preedit = preedit.filter(|(text, _)| !text.is_empty());
    {
        let mut surfaces = shared.surfaces.borrow_mut();
        let Some(surface) = surfaces.get_mut(&id) else { return };
        if surface.ime.preedit == preedit {
            return;
        }
        surface.ime.preedit = preedit.clone();
    }
    let (text, cursor) = preedit.unwrap_or_default();
    report(shared, id, SurfaceInput::Preedit { text, cursor });
}

/// What the input method commits, once its composition has ended.
pub(crate) fn commit(shared: &Shared, id: NodeId, text: &str) {
    set_preedit(shared, id, None);
    let text: String = text.chars().filter(|c| !c.is_control()).collect();
    if !text.is_empty() && shared.surfaces.borrow().get(&id).is_some_and(|s| s.takes_text()) {
        report(shared, id, SurfaceInput::Text(text));
    }
}

/// A string of the composition's, in UTF-16.
fn composition(context: w::HIMC, which: i32) -> Vec<u16> {
    let bytes = unsafe { w::ImmGetCompositionStringW(context, which as u32, std::ptr::null_mut(), 0) };
    let mut units = vec![0u16; usize::try_from(bytes).unwrap_or(0) / 2];
    if !units.is_empty() {
        let size = (units.len() * 2) as u32;
        let got = unsafe { w::ImmGetCompositionStringW(context, which as u32, units.as_mut_ptr().cast(), size) };
        units.truncate(usize::try_from(got).unwrap_or(0) / 2);
    }
    units
}

/// The app's caret in its window, in pixels.
fn caret(shared: &Shared, id: NodeId) -> Option<w::RECT> {
    let surfaces = shared.surfaces.borrow();
    let surface = surfaces.get(&id)?;
    let caret = surface.ime.caret?;
    let s = scale(surface.hwnd as w::HWND);
    let px = |v: f32| (v * s).round() as i32;
    let (left, top) = (px(caret.origin.x), px(caret.origin.y));
    let (width, height) = (px(caret.size.width).max(1), px(caret.size.height).max(1));
    Some(w::RECT { left, top, right: left + width, bottom: top + height })
}

/// Opens the candidates by the app's caret: below it, never over it.
pub(crate) fn place(shared: &Shared, id: NodeId) {
    let (Some(hwnd), Some(area)) = (composing_window(shared, id), caret(shared, id)) else { return };
    let at = w::POINT { x: area.left, y: area.top };
    let composition = w::COMPOSITIONFORM { dwStyle: w::CFS_POINT as u32, ptCurrentPos: at, rcArea: area };
    let candidates = w::CANDIDATEFORM {
        dwIndex: 0,
        dwStyle: w::CFS_EXCLUDE as u32,
        ptCurrentPos: w::POINT { x: area.left, y: area.bottom },
        rcArea: area,
    };
    with_context(hwnd, |context| unsafe {
        _ = w::ImmSetCompositionWindow(context, &composition);
        _ = w::ImmSetCandidateWindow(context, &candidates);
    });
}

/// Whether a key is the input method's own, which it takes or is told by
/// (`VK_PROCESSKEY`, its toggles and conversions), not the surface's.
pub(crate) fn is_key(virtual_key: usize) -> bool {
    matches!(virtual_key, 0x15..=0x1A | 0x1C..=0x1F | 0xE5)
}

/// An input method's message to a surface it composes in; `None` leaves it
/// to `DefWindowProc`.
pub(crate) fn message(
    shared: &Shared,
    id: NodeId,
    hwnd: w::HWND,
    message: u32,
    wparam: w::WPARAM,
    lparam: w::LPARAM,
) -> Option<w::LRESULT> {
    match message as i32 {
        // The app draws the composition: without its default window.
        w::WM_IME_SETCONTEXT => {
            let lparam = lparam & !(w::ISC_SHOWUICOMPOSITIONWINDOW as isize);
            Some(unsafe { w::DefWindowProcW(hwnd, message, wparam, lparam) })
        }
        w::WM_IME_STARTCOMPOSITION => {
            place(shared, id);
            Some(0)
        }
        // Not `DefWindowProc`'s, which would send the result again, as
        // characters.
        w::WM_IME_COMPOSITION => {
            let has = |which: i32| lparam as i32 & which != 0;
            let read = with_context(hwnd, |context| {
                let result = has(w::GCS_RESULTSTR).then(|| composition(context, w::GCS_RESULTSTR));
                let text = has(w::GCS_COMPSTR).then(|| composition(context, w::GCS_COMPSTR));
                let cursor =
                    unsafe { w::ImmGetCompositionStringW(context, w::GCS_CURSORPOS as u32, std::ptr::null_mut(), 0) };
                (result, text, cursor)
            });
            let (result, text, cursor) = read?;
            if let Some(result) = result {
                commit(shared, id, &String::from_utf16_lossy(&result));
            }
            match text {
                Some(units) => {
                    // Its caret counts UTF-16 units.
                    let before = usize::try_from(cursor & 0xFFFF).unwrap_or(0).min(units.len());
                    let cursor = String::from_utf16_lossy(&units[..before]).len();
                    set_preedit(shared, id, Some((String::from_utf16_lossy(&units), Some(cursor))));
                }
                // Nothing in it any more.
                None if lparam == 0 => set_preedit(shared, id, None),
                None => {}
            }
            Some(0)
        }
        w::WM_IME_ENDCOMPOSITION => {
            set_preedit(shared, id, None);
            Some(0)
        }
        // Where the composition's text is, on screen, for the input methods
        // that ask rather than go by what `place` told them.
        w::WM_IME_REQUEST if wparam == w::IMR_QUERYCHARPOSITION as usize && lparam != 0 => {
            let area = caret(shared, id)?;
            // SAFETY: the request's `lparam` is this struct, for us to fill.
            let answer = unsafe { &mut *(lparam as *mut w::IMECHARPOSITION) };
            let mut at = w::POINT { x: area.left, y: area.top };
            unsafe {
                _ = w::ClientToScreen(hwnd, &mut at);
                _ = w::GetWindowRect(hwnd, &mut answer.rcDocument);
            }
            answer.pt = at;
            answer.cLineHeight = (area.bottom - area.top) as u32;
            Some(1)
        }
        _ => None,
    }
}
