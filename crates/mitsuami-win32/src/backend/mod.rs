//! The backend: every node a window, placed where the core says.

mod apply;
mod capture;
pub(crate) mod fields;
mod fonts;
mod measure;
mod perform;
pub(crate) mod scroll;
mod state;
pub(crate) mod visual;
pub(crate) mod window;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use mitsuami_core::a11y::{A11yAction, ActionError};
use mitsuami_core::backend::{CaptureError, Image};
use mitsuami_core::services::Reply;
use mitsuami_core::units::SpacingScale;
use mitsuami_core::{
    AppInfo, Backend, Command, EventSink, Insets, MeasureRequest, NativeAppInfo, NativeIcon, NativeState, NodeId,
    PlatformMetrics, Prop, Rect, Size, SyntheticInput, WidgetKind,
};
use windows_core::PCWSTR;

pub(crate) use apply::resize_window;
pub(crate) use perform::click;

use crate::bindings as w;
use crate::registry::Shared;
use crate::runtime::{self, wide};
use fonts::FontKey;

/// How the backend is set up. Tests hide their windows, record commands,
/// keep the clipboard to themselves and fix the locale.
#[derive(Clone, Debug)]
pub struct BackendOptions {
    pub show_windows: bool,
    pub record_commands: bool,
    pub private_clipboard: bool,
    /// A BCP 47 tag to use in place of the user's languages and region
    /// (tests: `en-US`, with dates in UTC).
    pub locale: Option<String>,
}

impl Default for BackendOptions {
    fn default() -> Self {
        BackendOptions { show_windows: true, record_commands: false, private_clipboard: false, locale: None }
    }
}

pub(crate) struct Node {
    pub kind: WidgetKind,
    pub hwnd: w::HWND,
    /// The control inside that takes focus, its font and tweaks: the
    /// node's own window, but for a number input's field.
    pub inner: w::HWND,
    /// Every prop the core sent: what the control can't show or give back
    /// is reported from here.
    pub props: Vec<Prop>,
    pub frame: Rect,
    pub parent: Option<NodeId>,
    pub children: Vec<NodeId>,
    /// Checkboxes: whether it's checked underneath, while it shows mixed.
    pub checked: bool,
    /// Selects: the selection field's height and its item's, as the font
    /// makes them, in pixels.
    pub field: (i32, i32),
    /// The DPI its font was made for.
    pub dpi: u32,
}

impl Node {
    /// A system control, rather than a host of ours (a container, or a
    /// widget that isn't native yet).
    pub fn is_control(&self) -> bool {
        is_control(self.kind)
    }

    pub fn takes_focus(&self) -> bool {
        matches!(
            self.kind,
            WidgetKind::Button
                | WidgetKind::MenuButton
                | WidgetKind::Checkbox
                | WidgetKind::Switch
                | WidgetKind::List
                | WidgetKind::Table
                | WidgetKind::Sidebar
                | WidgetKind::Slider
                | WidgetKind::Select
                | WidgetKind::TextInput
                | WidgetKind::PasswordInput
                | WidgetKind::TextArea
                | WidgetKind::NumberInput
                | WidgetKind::GpuSurface
        )
    }
}

/// Whether Win32 makes a widget of a kind: the others are its known gaps
/// (`docs/ARCHITECTURE.md`), an empty host stands in for each. No `_`
/// arm, so a new kind is placed here when it's added.
pub(crate) fn makes(kind: WidgetKind) -> bool {
    match kind {
        WidgetKind::Window
        | WidgetKind::Container
        | WidgetKind::ToolbarItem
        | WidgetKind::Sidebar
        | WidgetKind::Text
        | WidgetKind::Button
        | WidgetKind::MenuButton
        | WidgetKind::TextInput
        | WidgetKind::PasswordInput
        | WidgetKind::TextArea
        | WidgetKind::Checkbox
        | WidgetKind::Switch
        | WidgetKind::Select
        | WidgetKind::Slider
        | WidgetKind::NumberInput
        | WidgetKind::Progress
        | WidgetKind::Spinner
        | WidgetKind::Separator
        | WidgetKind::Image
        | WidgetKind::Icon
        | WidgetKind::GpuSurface
        | WidgetKind::ScrollView
        | WidgetKind::List
        | WidgetKind::Table
        | WidgetKind::Group => true,
        WidgetKind::Fragment
        | WidgetKind::ToggleButton
        | WidgetKind::SplitButton
        | WidgetKind::SearchInput
        | WidgetKind::RadioGroup
        | WidgetKind::ColorWell
        | WidgetKind::FileIcon
        | WidgetKind::Tree
        | WidgetKind::Tabs
        | WidgetKind::DocumentTabs
        | WidgetKind::Split
        | WidgetKind::Popover
        | WidgetKind::Custom(_)
        | WidgetKind::Native => false,
    }
}

pub(crate) fn is_control(kind: WidgetKind) -> bool {
    matches!(
        kind,
        WidgetKind::Text
            | WidgetKind::Button
            | WidgetKind::MenuButton
            | WidgetKind::Checkbox
            | WidgetKind::Switch
            | WidgetKind::Slider
            | WidgetKind::Select
            | WidgetKind::Progress
            | WidgetKind::TextInput
            | WidgetKind::PasswordInput
            | WidgetKind::TextArea
            | WidgetKind::NumberInput
            | WidgetKind::Image
            | WidgetKind::Icon
            | WidgetKind::Separator
            | WidgetKind::Spinner
    )
}

pub(crate) struct State {
    pub nodes: HashMap<NodeId, Node>,
    pub shared: Rc<Shared>,
    pub options: BackendOptions,
    pub log: Vec<Command>,
    pub pending_show: Vec<NodeId>,
    /// Fonts live as long as the thread: controls keep using them.
    pub fonts: HashMap<FontKey, w::HFONT>,
    pub icon: Option<w::HICON>,
}

/// The backend. Hand it to [`Ui::new`](mitsuami_core::Ui::new); keep a
/// [`Win32Handle`] for the run loop and tests.
pub struct Win32Backend {
    state: Rc<RefCell<State>>,
}

/// Shared access to a [`Win32Backend`] after it was moved into a `Ui`.
#[derive(Clone)]
pub struct Win32Handle {
    state: Rc<RefCell<State>>,
}

pub(crate) fn violation(command: &Command, problem: &str) -> ! {
    panic!("win32 backend: protocol violation in {command:?}: {problem}")
}

impl Win32Backend {
    pub fn new(options: BackendOptions) -> Win32Backend {
        runtime::init();
        let shared = Rc::new(Shared::default());
        crate::pointer::attach(&shared);
        let state = Rc::new(RefCell::new(State {
            nodes: HashMap::new(),
            shared: shared.clone(),
            options,
            log: Vec::new(),
            pending_show: Vec::new(),
            fonts: HashMap::new(),
            icon: None,
        }));
        // A window moved to a screen with another DPI: its controls get
        // fonts and places at the new one. Skipped if the backend is busy,
        // which a DPI change from the system never finds it.
        let weak = Rc::downgrade(&state);
        *shared.rescale.borrow_mut() = Some(Rc::new(move |window| {
            if let Some(state) = weak.upgrade()
                && let Ok(mut state) = state.try_borrow_mut()
            {
                state.rescale(window);
            }
        }));
        Win32Backend { state }
    }

    pub fn handle(&self) -> Win32Handle {
        Win32Handle { state: self.state.clone() }
    }
}

impl Win32Handle {
    /// Shows the windows made since the last call: after the first tick,
    /// so they're laid out when they appear.
    pub fn show_pending_windows(&self) {
        let (show, windows) = {
            let mut state = self.state.borrow_mut();
            let pending = std::mem::take(&mut state.pending_show);
            for id in &pending {
                state.place_new_window(*id);
            }
            let windows: Vec<(w::HWND, i32)> = pending
                .iter()
                .filter_map(|id| state.nodes.get(id).map(|n| (n.hwnd, state.show_command(*id))))
                .collect();
            if state.options.show_windows {
                for id in &pending {
                    if let Some(info) = state.shared.window(*id) {
                        info.shown.set(true);
                    }
                }
            }
            (state.options.show_windows, windows)
        };
        for (hwnd, command) in windows {
            unsafe {
                if show {
                    _ = w::ShowWindow(hwnd, command);
                    _ = w::SetForegroundWindow(hwnd);
                } else {
                    // Alive, but invisible and click-through.
                    _ = w::ShowWindow(hwnd, w::SW_SHOWNOACTIVATE);
                }
            }
        }
    }

    pub fn take_command_log(&self) -> Vec<Command> {
        std::mem::take(&mut self.state.borrow_mut().log)
    }

    pub fn node_count(&self) -> usize {
        self.state.borrow().nodes.len()
    }
}

impl mitsuami_core::TestHooks for Win32Handle {
    fn name(&self) -> &'static str {
        "win32"
    }

    /// As a drag of the window's border: no smaller than its minimum, no
    /// taller or shorter while its content sets its height, and not at all
    /// if it isn't resizable.
    fn resize_window(&self, window: NodeId, size: Size) {
        let state = self.state.borrow();
        let Some(info) = state.shared.window(window) else { return };
        if !info.resizable.get() {
            return;
        }
        let size = match (info.lock_height.get(), info.reported.get()) {
            (true, Some(now)) => Size::new(size.width, now.height),
            _ => size,
        };
        state.resize(window, size);
    }

    /// The close button's `SC_CLOSE`, which ends in `WM_CLOSE`.
    fn close_window(&self, window: NodeId) {
        let hwnd = self.state.borrow().shared.hwnd(window);
        if let Some(hwnd) = hwnd {
            unsafe { w::SendMessageW(hwnd, w::WM_SYSCOMMAND as u32, w::SC_CLOSE as usize, 0) };
        }
    }

    fn take_command_log(&self) -> Vec<Command> {
        Win32Handle::take_command_log(self)
    }

    fn node_count(&self) -> usize {
        Win32Handle::node_count(self)
    }

    /// The process's AppUserModelID and the window's icon. Windows keeps
    /// no name for the app.
    fn app_info(&self, window: NodeId) -> NativeAppInfo {
        let mut id = windows_core::PWSTR::null();
        let id =
            (unsafe { w::GetCurrentProcessExplicitAppUserModelID(&mut id) }.is_ok() && !id.is_null()).then(|| unsafe {
                let text = id.to_string().unwrap_or_default();
                w::CoTaskMemFree(id.0.cast());
                text
            });
        let hwnd = self.state.borrow().shared.hwnd(window);
        let icon = hwnd
            .map(|hwnd| unsafe { w::SendMessageW(hwnd, w::WM_GETICON as u32, w::ICON_BIG as usize, 0) })
            .filter(|icon| *icon != 0)
            .and_then(|icon| icon_size(icon as w::HICON));
        NativeAppInfo { id, name: None, icon: icon.map(|(width, height)| NativeIcon::Image { width, height }) }
    }

    fn dragged_files(&self, _node: NodeId) -> Option<Vec<std::path::PathBuf>> {
        None
    }

    /// Posted messages (a window shown, a close) are dispatched; the rest
    /// was synchronous.
    fn settle(&self) {
        self.show_pending_windows();
        runtime::pump();
    }
}

fn icon_size(icon: w::HICON) -> Option<(u32, u32)> {
    unsafe {
        let mut info = w::ICONINFO::default();
        if !w::GetIconInfo(icon, &mut info).as_bool() {
            return None;
        }
        let mut bitmap = w::BITMAP::default();
        let bits = if info.hbmColor.is_null() { info.hbmMask } else { info.hbmColor };
        let read = w::GetObjectW(bits as _, size_of::<w::BITMAP>() as i32, (&mut bitmap as *mut w::BITMAP).cast());
        _ = w::DeleteObject(info.hbmColor as _);
        _ = w::DeleteObject(info.hbmMask as _);
        (read != 0).then_some((bitmap.bmWidth as u32, bitmap.bmHeight as u32))
    }
}

pub(crate) fn set_icon(hwnd: w::HWND, icon: w::HICON) {
    unsafe {
        w::SendMessageW(hwnd, w::WM_SETICON as u32, w::ICON_BIG as usize, icon as isize);
        w::SendMessageW(hwnd, w::WM_SETICON as u32, w::ICON_SMALL as usize, icon as isize);
    }
}

impl Backend for Win32Backend {
    fn init(&mut self, events: EventSink) {
        *self.state.borrow().shared.events.borrow_mut() = events;
    }

    /// Not the target's own (WinUI): views that ask (`Ui::toolkit`) pick
    /// the classic controls' strings.
    fn toolkit(&self) -> Option<mitsuami_core::backend::Toolkit> {
        Some(mitsuami_core::backend::Toolkit::Win32)
    }

    /// Spacing from Windows' layout guidelines (in dialog units: 4 between
    /// related controls, 7 from a dialog's edge), at 96 DPI; classic
    /// controls have no dark mode.
    fn metrics(&self) -> PlatformMetrics {
        let dpi = unsafe { w::GetDpiForSystem() }.max(96);
        PlatformMetrics {
            scale_factor: dpi as f32 / 96.0,
            spacing: SpacingScale { xs: 4.0, sm: 7.0, md: 11.0, lg: 14.0, xl: 21.0, indent: 19.0 },
            font_sizes: fonts::font_sizes(),
            dark_mode: false,
            high_contrast: false,
            reduced_motion: false,
            tab_insets: Insets::new(24.0, 4.0, 4.0, 4.0),
            group_insets: measure::group_insets(dpi, false),
            titled_group_insets: measure::group_insets(dpi, true),
            split_divider: 4.0,
            text_area_insets: Insets::new(3.0, 4.0, 3.0, 4.0),
        }
    }

    fn scroll_bar_room(&self, id: NodeId) -> Insets {
        scroll::bar_room(&self.state.borrow().shared, id)
    }

    fn apply(&mut self, batch: &[Command]) {
        let mut state = self.state.borrow_mut();
        let frozen =
            if batch.len() >= crate::list::FREEZE_AT { crate::list::freeze(&state.shared) } else { Vec::new() };
        for command in batch {
            if state.options.record_commands {
                state.log.push(command.clone());
            }
            state.apply(command);
        }
        // Lists the batch changed, once each.
        crate::list::flush(&state.shared);
        crate::list::thaw(&frozen);
    }

    fn measure(&mut self, id: NodeId, request: MeasureRequest) -> Size {
        self.state.borrow().measure(id, request)
    }

    fn perform(&mut self, id: NodeId, action: &A11yAction) -> Result<(), ActionError> {
        self.handle().show_pending_windows();
        perform::perform(&self.state, id, action)
    }

    fn synthesize(&mut self, id: NodeId, input: &SyntheticInput) -> Result<(), ActionError> {
        // Input goes to windows that show, as a user's does; a window made
        // this turn shows only as the loop ends it.
        self.handle().show_pending_windows();
        perform::synthesize(&self.state, id, input)
    }

    /// Visible, with its parent windows (`IsWindowVisible`). Not said for
    /// a kind Win32 doesn't make: its stand-in refuses what it's asked
    /// because the widget is missing, wherever it sits (a toolbar hides
    /// one with no size), and that stays `Unsupported`.
    fn shown(&self, id: NodeId) -> Option<bool> {
        let state = self.state.borrow();
        let node = state.nodes.get(&id)?;
        if !makes(node.kind) {
            return None;
        }
        Some(unsafe { w::IsWindowVisible(node.hwnd) }.as_bool())
    }

    fn native_state(&self, id: NodeId) -> Option<NativeState> {
        self.state.borrow().native_state(id)
    }

    fn work_area(&self, window: Option<NodeId>) -> Option<Size> {
        let state = self.state.borrow();
        let hwnd = window.and_then(|id| state.shared.hwnd(id));
        Some(apply::work_area(hwnd))
    }

    fn capture(&mut self, id: NodeId, reply: Reply<Result<Image, CaptureError>>) {
        let target = {
            let state = self.state.borrow();
            state.nodes.get(&id).map(|n| (n.hwnd, n.kind))
        };
        let Some((hwnd, kind)) = target else { return reply(Err(CaptureError::UnknownNode)) };
        reply(capture::capture(hwnd, kind == WidgetKind::Window));
    }

    fn services(&self) -> Box<dyn mitsuami_core::services::Services> {
        let state = self.state.borrow();
        Box::new(crate::services::Win32Services::new(state.shared.clone(), state.options.private_clipboard))
    }

    /// The AppUserModelID groups the app's windows on the taskbar; each
    /// window gets the icon, as a Win32 app's get its class's.
    fn set_app_info(&mut self, info: &AppInfo) {
        if let Some(id) = &info.id {
            let id = wide(id);
            unsafe { _ = w::SetCurrentProcessExplicitAppUserModelID(PCWSTR(id.as_ptr())) };
        }
        let Some(bytes) = info.icon.as_ref().and_then(|icon| icon.read()) else { return };
        // PNG bits make an icon as they are, as in an .ico file.
        let icon = unsafe {
            w::CreateIconFromResourceEx(
                bytes.as_ptr(),
                bytes.len() as u32,
                true.into(),
                0x0003_0000,
                0,
                0,
                w::LR_DEFAULTCOLOR as u32,
            )
        };
        if icon.is_null() {
            return;
        }
        let mut state = self.state.borrow_mut();
        for node in state.nodes.values().filter(|n| n.kind == WidgetKind::Window) {
            set_icon(node.hwnd, icon);
        }
        if let Some(old) = state.icon.replace(icon) {
            unsafe { _ = w::DestroyIcon(old) };
        }
    }

    fn locale(&self) -> Rc<dyn mitsuami_core::l10n::PlatformLocale> {
        Rc::new(crate::locale::WinLocale::new(self.state.borrow().options.locale.as_deref()))
    }

    /// Classic windows draw their own title bars and menus; nothing of
    /// ours to turn around yet.
    fn set_locale(&mut self, _language: &mitsuami_core::l10n::LanguageIdentifier, _right_to_left: bool) {}
}

/// The body font's size, in points: what rows are sized by before they
/// have content.
pub(crate) fn body_font_size() -> f32 {
    fonts::font_sizes().body
}

/// `GetWindowTextW`, whole.
pub(crate) fn window_text(hwnd: w::HWND) -> String {
    unsafe {
        let len = w::GetWindowTextLengthW(hwnd);
        let mut buffer = vec![0u16; len as usize + 1];
        let read = w::GetWindowTextW(hwnd, windows_core::PWSTR(buffer.as_mut_ptr()), buffer.len() as i32);
        String::from_utf16_lossy(&buffer[..read.max(0) as usize])
    }
}

pub(crate) fn set_window_text(hwnd: w::HWND, text: &str) {
    let text = wide(text);
    unsafe { _ = w::SetWindowTextW(hwnd, PCWSTR(text.as_ptr())) };
}

pub(crate) fn style(hwnd: w::HWND) -> u32 {
    unsafe { w::GetWindowLongPtrW(hwnd, w::GWL_STYLE) as u32 }
}

/// Changes some of a window's style bits, and has it draw itself again.
pub(crate) fn set_style(hwnd: w::HWND, mask: u32, bits: u32) {
    let old = style(hwnd);
    let new = (old & !mask) | bits;
    if new != old {
        unsafe {
            w::SetWindowLongPtrW(hwnd, w::GWL_STYLE, new as i32 as isize);
            _ = w::SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                0,
                0,
                0,
                0,
                (w::SWP_NOMOVE | w::SWP_NOSIZE | w::SWP_NOZORDER | w::SWP_NOACTIVATE | w::SWP_FRAMECHANGED) as u32,
            );
            _ = w::InvalidateRect(hwnd, std::ptr::null(), true.into());
        }
    }
}

/// Button captions take `&` as a mnemonic's mark; ours are literal.
pub(crate) fn caption(label: &str) -> String {
    label.replace('&', "&&")
}

pub(crate) fn uncaption(text: &str) -> String {
    text.replace("&&", "&")
}
