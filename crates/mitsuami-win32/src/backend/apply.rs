//! Commands: creating, placing and changing the nodes' windows.

use std::rc::Rc;

use mitsuami_core::{
    ButtonRole, Command, HorizontalAlign, Modality, NodeId, Orientation, Prop, Rect, Size, UiEvent, WidgetKind,
    find_prop,
};
use windows_core::PCWSTR;

use super::{
    Node, State, caption, fields, is_control, scroll, set_icon, set_style, set_window_text, violation, visual,
};
use crate::bindings as w;
use crate::registry::{
    self, BM_GETCHECK, BM_SETCHECK, BS_AUTO3STATE, BS_AUTOCHECKBOX, BS_TYPEMASK, BST_CHECKED, BST_INDETERMINATE,
    BST_UNCHECKED, CB_GETCURSEL, Scale, TBM_GETPOS, WindowInfo, outer_size, pixels, scale,
};
use crate::runtime::{self, HOST_CLASS, WINDOW_CLASS, pcwstr, wide};
use crate::tweak::TweakFn;

/// `SetWindowPos`'s: the window is painted whole, not its old pixels moved.
const SWP_NOCOPYBITS: u32 = 0x100;

const BS_PUSHBUTTON: u32 = 0;
const BS_SPLITBUTTON: u32 = 0xC;
const BS_DEFPUSHBUTTON: u32 = 1;
const CB_ADDSTRING: u32 = 0x143;
const BCM_SETSPLITINFO: u32 = 0x1607;
const BCSIF_STYLE: u32 = 4;
const BCSIF_SIZE: u32 = 8;
const BCSS_NOSPLIT: u32 = 1;
const BCSS_STRETCH: u32 = 2;
const CB_RESETCONTENT: u32 = 0x14B;
const CB_SETCURSEL: u32 = 0x14E;
const CB_SETITEMHEIGHT: u32 = 0x153;
const CBS_DROPDOWNLIST: u32 = 3;
const TBM_SETRANGEMIN: u32 = 0x407;
const TBM_SETRANGEMAX: u32 = 0x408;
const TBM_SETTICFREQ: u32 = 0x414;
const TBS_AUTOTICKS: u32 = 1;
const TBS_VERT: u32 = 2;
const TBS_NOTICKS: u32 = 0x10;
const PBM_SETPOS: u32 = 0x402;
const PBM_SETRANGE32: u32 = 0x406;
const PBM_SETMARQUEE: u32 = 0x40A;
pub(crate) const PBS_MARQUEE: u32 = 8;
const WS_THICKFRAME: u32 = 0x0004_0000;
const WS_MAXIMIZEBOX: u32 = 0x0001_0000;

/// The window that owns a dialog's. (`GetParent` gives it only for pop-ups.)
fn owner(hwnd: w::HWND) -> w::HWND {
    unsafe { w::GetWindow(hwnd, w::GW_OWNER as u32) }
}

/// A frame's pixels, edges rounded, so frames that meet still meet.
pub(crate) fn pixel_rect(frame: Rect, scale: f32) -> w::RECT {
    w::RECT {
        left: pixels(frame.x(), scale),
        top: pixels(frame.origin.y, scale),
        right: pixels(frame.x() + frame.width(), scale),
        bottom: pixels(frame.origin.y + frame.size.height, scale),
    }
}

/// The content size of a window filling the work area of `hwnd`'s screen
/// (the primary one for none): the screen less the taskbar, less a
/// window's frame and title bar.
pub(crate) fn work_area(hwnd: Option<w::HWND>) -> Size {
    unsafe {
        let monitor = match hwnd {
            Some(hwnd) => w::MonitorFromWindow(hwnd, w::MONITOR_DEFAULTTONEAREST as u32),
            None => w::MonitorFromPoint(w::POINT::default(), w::MONITOR_DEFAULTTOPRIMARY as u32),
        };
        let mut info = w::MONITORINFO { cbSize: size_of::<w::MONITORINFO>() as u32, ..Default::default() };
        _ = w::GetMonitorInfoW(monitor, &mut info);
        let work = info.rcWork;
        let dpi = match hwnd {
            Some(hwnd) => w::GetDpiForWindow(hwnd),
            None => w::GetDpiForSystem(),
        }
        .max(96);
        let mut frame = w::RECT::default();
        _ = w::AdjustWindowRectExForDpi(&mut frame, w::WS_OVERLAPPEDWINDOW as u32, false.into(), 0, dpi);
        let s = dpi as f32 / 96.0;
        Size::new(
            ((work.right - work.left - (frame.right - frame.left)) as f32 / s).floor(),
            ((work.bottom - work.top - (frame.bottom - frame.top)) as f32 / s).floor(),
        )
    }
}

impl State {
    fn create(&mut self, id: NodeId, kind: WidgetKind, props: &[Prop], command: &Command) {
        if self.nodes.contains_key(&id) {
            violation(command, "node already exists");
        }
        if kind == WidgetKind::Fragment {
            violation(command, "fragments are core-only");
        }
        let (hwnd, inner) = match kind {
            WidgetKind::Window => {
                let hwnd = self.create_window(id, props);
                (hwnd, hwnd)
            }
            WidgetKind::NumberInput => fields::create_number(&self.shared, id),
            // A host, with the box behind what it holds.
            WidgetKind::Group => {
                let host = create_control(WidgetKind::Group);
                let class = wide("BUTTON");
                let group = unsafe {
                    w::CreateWindowExW(
                        0,
                        pcwstr(&class),
                        PCWSTR::null(),
                        // Under what the group holds, which it mustn't
                        // paint over when it's redrawn alone.
                        (w::WS_CHILD | w::WS_VISIBLE | w::WS_CLIPSIBLINGS) as u32 | visual::BS_GROUPBOX,
                        0,
                        0,
                        0,
                        0,
                        host,
                        std::ptr::null_mut(),
                        runtime::module(),
                        std::ptr::null(),
                    )
                };
                registry::subclass_group_box(group);
                (host, group)
            }
            WidgetKind::GpuSurface => {
                let hwnd = crate::surface::create(&self.shared, id);
                (hwnd, hwnd)
            }
            WidgetKind::List | WidgetKind::Table => {
                let hwnd = crate::list::create(&self.shared, id, kind);
                (hwnd, hwnd)
            }
            WidgetKind::Sidebar => {
                let hwnd = crate::chrome::create_sidebar(&self.shared, id);
                (hwnd, hwnd)
            }
            kind if fields::is_text(kind) => {
                let hwnd = fields::create_text(kind, props);
                (hwnd, hwnd)
            }
            kind => {
                let hwnd = create_control(kind);
                (hwnd, hwnd)
            }
        };
        registry::register(hwnd, &self.shared, id, kind);
        let node = Node {
            kind,
            hwnd,
            inner,
            props: Vec::new(),
            frame: Rect::ZERO,
            parent: None,
            children: Vec::new(),
            checked: false,
            field: (0, 0),
            dpi: 0,
        };
        let focusable = node.takes_focus();
        self.nodes.insert(id, node);
        // A surface's procedure is ours: it reports its focus itself.
        if focusable && kind != WidgetKind::GpuSurface {
            registry::subclass(inner);
        }
        if kind == WidgetKind::Slider {
            self.shared.sliders.borrow_mut().insert(id, Scale::new(0.0, 1.0, None, false));
        }
        // A drop-down button: Windows' split button with no split, which
        // opens its menu wherever it's pressed.
        if kind == WidgetKind::MenuButton {
            split_arrow(hwnd);
        }
        if kind == WidgetKind::ScrollView {
            self.shared.scrolls.borrow_mut().insert(id, scroll::Scroll::new(hwnd));
        }
        self.set_font(id);
        for prop in props {
            self.set_prop(id, prop);
        }
        self.run_tweak(id);
    }

    /// A top-level window. A modal one is owned by its owner, as a dialog
    /// is (above it, never on the taskbar on its own), and disables what
    /// it blocks: its owner, or every other window of the app.
    fn create_window(&mut self, id: NodeId, props: &[Prop]) -> w::HWND {
        let modal = props.iter().find_map(|p| match p {
            Prop::Modal { owner, modality } => Some((*owner, *modality)),
            _ => None,
        });
        let owner = modal.and_then(|(owner, _)| owner).and_then(|o| self.shared.hwnd(o));
        let hidden = !self.options.show_windows;
        let ex_style = if hidden { (w::WS_EX_LAYERED | w::WS_EX_TRANSPARENT | w::WS_EX_TOOLWINDOW) as u32 } else { 0 };
        let mut window_style = (w::WS_OVERLAPPEDWINDOW | w::WS_CLIPCHILDREN) as u32;
        // A dialog has no maximize button.
        if modal.is_some() {
            window_style &= !WS_MAXIMIZEBOX;
        }
        let class = wide(WINDOW_CLASS);
        let hwnd = unsafe {
            w::CreateWindowExW(
                ex_style | w::WS_EX_CONTROLPARENT as u32,
                pcwstr(&class),
                PCWSTR::null(),
                window_style,
                w::CW_USEDEFAULT,
                w::CW_USEDEFAULT,
                w::CW_USEDEFAULT,
                w::CW_USEDEFAULT,
                owner.unwrap_or(std::ptr::null_mut()),
                std::ptr::null_mut(),
                runtime::module(),
                std::ptr::null(),
            )
        };
        if hidden {
            // Alpha 1, not 0: a fully transparent window isn't drawn at
            // all, and captures would come out empty.
            unsafe { _ = w::SetLayeredWindowAttributes(hwnd, 0, 1, w::LWA_ALPHA as u32) };
        }
        if let Some(icon) = self.icon {
            set_icon(hwnd, icon);
        }
        let info = WindowInfo { hwnd: hwnd as isize, resizable: true.into(), ..WindowInfo::default() };
        if let Some((_, modality)) = modal {
            info.modal.set(true);
            let blocked: Vec<w::HWND> = match modality {
                Modality::Window => owner.into_iter().collect(),
                Modality::Application => self.shared.windows.borrow().values().map(|w| w.hwnd as w::HWND).collect(),
            };
            for window in blocked {
                unsafe { _ = w::EnableWindow(window, false.into()) };
            }
        }
        self.shared.windows.borrow_mut().insert(id, Rc::new(info));
        self.pending_show.push(id);
        // Its menus may have come before it.
        crate::menus::refresh(&self.shared, id);
        hwnd
    }

    pub(crate) fn node(&self, id: NodeId, command: &Command) -> &Node {
        self.nodes.get(&id).unwrap_or_else(|| violation(command, &format!("node {id} does not exist")))
    }

    fn set_prop(&mut self, id: NodeId, prop: &Prop) {
        let Some(node) = self.nodes.get_mut(&id) else { return };
        node.props.retain(|p| p.key() != prop.key());
        node.props.push(prop.clone());
        let (hwnd, kind) = (node.hwnd, node.kind);
        if (fields::is_text(kind) || kind == WidgetKind::NumberInput) && self.set_field_prop(id, prop) {
            return;
        }
        match (prop, kind) {
            (Prop::Title(title), WidgetKind::Window) => set_window_text(hwnd, title),
            (Prop::MinSize(min), WidgetKind::Window) => {
                let Some(info) = self.shared.window(id) else { return };
                info.min.set(Some(*min));
                // A window smaller than its new minimum grows to it.
                if let Some(now) = info.reported.get().or(info.requested.get())
                    && (now.width < min.width || now.height < min.height)
                {
                    self.resize(id, now);
                }
            }
            (Prop::Maximized(on), WidgetKind::Window) => self.set_maximized(id, *on),
            (Prop::FullScreen(on), WidgetKind::Window) => self.set_full_screen(id, *on),
            (Prop::Frame(frame), WidgetKind::Window) => self.set_frame(id, frame),
            (Prop::HeightFollowsContent(on), WidgetKind::Window) => {
                if let Some(info) = self.shared.window(id) {
                    info.lock_height.set(*on);
                }
            }
            // A window that isn't resizable has no sizing border and no
            // maximize button, as Windows' fixed dialogs.
            (Prop::Resizable(on), WidgetKind::Window) => {
                if let Some(info) = self.shared.window(id) {
                    info.resizable.set(*on);
                }
                let bits = if *on && !self.shared.window(id).is_some_and(|i| i.modal.get()) {
                    WS_THICKFRAME | WS_MAXIMIZEBOX
                } else if *on {
                    WS_THICKFRAME
                } else {
                    0
                };
                set_style(hwnd, WS_THICKFRAME | WS_MAXIMIZEBOX, bits);
            }
            (Prop::Text(text), WidgetKind::Text) => set_window_text(hwnd, text),
            (Prop::ContextMenu(entries), _) => {
                let mut menus = self.shared.context_menus.borrow_mut();
                let popup = menus.entry(id).or_default();
                popup.entries = entries.clone();
                if entries.is_empty() && popup.on_open.is_none() {
                    menus.remove(&id);
                }
            }
            (Prop::ContextMenuOnOpen(build), _) => {
                let mut menus = self.shared.context_menus.borrow_mut();
                let popup = menus.entry(id).or_default();
                popup.on_open = build.clone();
                if popup.entries.is_empty() && popup.on_open.is_none() {
                    menus.remove(&id);
                }
            }
            (Prop::Menu(entries), WidgetKind::MenuButton) => {
                self.shared.button_menus.borrow_mut().entry(id).or_default().entries = entries.clone();
            }
            (Prop::MenuOnOpen(build), WidgetKind::MenuButton) => {
                self.shared.button_menus.borrow_mut().entry(id).or_default().on_open = build.clone();
            }
            (Prop::TakesInput(on), WidgetKind::GpuSurface) => crate::surface::set_takes_input(&self.shared, id, *on),
            (Prop::PointerLock(on), WidgetKind::GpuSurface) => crate::surface::set_pointer_lock(&self.shared, id, *on),
            (Prop::KeyboardGrab(on), WidgetKind::GpuSurface) => {
                crate::surface::set_keyboard_grab(&self.shared, id, *on)
            }
            (Prop::TextInput(on), WidgetKind::GpuSurface) => crate::surface::set_text_input(&self.shared, id, *on),
            (Prop::InputMethod(on), WidgetKind::GpuSurface) => crate::surface::set_input_method(&self.shared, id, *on),
            (Prop::TextCursor(caret), WidgetKind::GpuSurface) => {
                crate::surface::set_text_cursor(&self.shared, id, *caret)
            }
            (Prop::Cursor(cursor), WidgetKind::GpuSurface) => crate::surface::set_cursor(&self.shared, id, cursor),
            (Prop::Rows(rows), WidgetKind::List | WidgetKind::Table) => crate::list::set_rows(&self.shared, id, rows),
            (Prop::Selected(rows), WidgetKind::List | WidgetKind::Table) => {
                crate::list::set_selected(&self.shared, id, rows)
            }
            (Prop::SelectionMode(mode), WidgetKind::List | WidgetKind::Table) => {
                crate::list::set_mode(&self.shared, id, *mode)
            }
            (Prop::EstimatedRowHeight(height), WidgetKind::List | WidgetKind::Table) => {
                crate::list::set_estimate(&self.shared, id, *height)
            }
            (Prop::ListStyle(style), WidgetKind::List | WidgetKind::Table) => {
                crate::list::set_framed(&self.shared, id, *style == mitsuami_core::ListStyle::Framed)
            }
            (Prop::Columns(columns), WidgetKind::Table) => crate::list::set_columns(&self.shared, id, columns),
            (Prop::Sort(sort), WidgetKind::Table) => crate::list::set_sort(&self.shared, id, *sort),
            (Prop::Sections(sections), WidgetKind::Sidebar) => crate::chrome::set_sections(&self.shared, id, sections),
            (Prop::SelectedIndex(index), WidgetKind::Sidebar) => crate::chrome::set_selected(&self.shared, id, *index),
            (Prop::SidebarShown(on), WidgetKind::Sidebar) => crate::chrome::set_shown(&self.shared, id, *on),
            (Prop::FileDrop(drop), _) => crate::pointer::set_file_drop(&self.shared, id, hwnd, drop.clone()),
            (Prop::Hover(on), _) => {
                if *on {
                    self.shared.hovers.borrow_mut().entry(id).or_insert(false);
                } else {
                    self.shared.hovers.borrow_mut().remove(&id);
                }
            }
            (Prop::Click(on), _) => self.shared.clicks.borrow_mut().entry(id).or_default().0 = *on,
            (Prop::DoubleClick(on), _) => self.shared.clicks.borrow_mut().entry(id).or_default().1 = *on,
            (Prop::Tooltip(text), _) => {
                let inner = self.nodes[&id].inner;
                let had = if text.is_empty() {
                    self.shared.tooltips.borrow_mut().remove(&(inner as isize))
                } else {
                    !self.shared.tooltips.borrow_mut().insert(inner as isize)
                };
                crate::pointer::set_tooltip(inner, text, had);
            }
            (Prop::Keys(keys), _) => {
                self.shared.keys.borrow_mut().insert(id, keys.clone());
            }
            (Prop::ScrollAxes(axes), WidgetKind::ScrollView) => {
                if let Some(scroll) = self.shared.scrolls.borrow_mut().get_mut(&id) {
                    scroll.axes = *axes;
                }
                scroll::update(&self.shared, id);
            }
            // Without bars it still scrolls by the wheel.
            (Prop::ScrollBars(on), WidgetKind::ScrollView) => {
                if let Some(scroll) = self.shared.scrolls.borrow_mut().get_mut(&id) {
                    scroll.bars = *on;
                }
                scroll::update(&self.shared, id);
            }
            (Prop::TextColor(color), WidgetKind::Text | WidgetKind::Icon) => {
                self.shared.colors.borrow_mut().insert(id, *color);
                unsafe { _ = w::InvalidateRect(hwnd, std::ptr::null(), true.into()) };
            }
            (Prop::Icon(name), WidgetKind::Icon) => set_window_text(hwnd, name),
            // A button's glyph, in its colour, alone if it's icon only.
            (Prop::Icon(_) | Prop::IconOnly(_) | Prop::TextColor(_), WidgetKind::Button | WidgetKind::MenuButton) => {
                let props = &self.nodes[&id].props;
                let glyph = find_prop!(props, Icon).unwrap_or_default();
                let alone = find_prop!(props, IconOnly).unwrap_or(false);
                visual::set_button_icon(hwnd, &glyph, find_prop!(props, TextColor), alone);
            }
            (Prop::IconSize(_), WidgetKind::Icon) => self.set_font(id),
            (Prop::Image(source), WidgetKind::Image) => visual::set_image(hwnd, source),
            (Prop::ImageFit(fit), WidgetKind::Image) => visual::set_fit(hwnd, *fit),
            (Prop::Orientation(orientation), WidgetKind::Separator) => {
                let bits = if orientation.vertical() { visual::SS_ETCHEDVERT } else { visual::SS_ETCHEDHORZ };
                set_style(hwnd, w::SS_TYPEMASK as u32, bits);
            }
            // Stopped, it shows nothing but keeps its place.
            (Prop::Running(on), WidgetKind::Spinner) => unsafe {
                w::SendMessageW(hwnd, PBM_SETMARQUEE, *on as usize, 0);
                _ = w::ShowWindow(hwnd, if *on { w::SW_SHOWNOACTIVATE } else { w::SW_HIDE });
            },
            (Prop::Title(title), WidgetKind::Group) => {
                let inner = self.nodes[&id].inner;
                set_window_text(inner, &caption(title));
            }
            (Prop::TextStyle(_) | Prop::FontWeight(_) | Prop::Italic(_), WidgetKind::Text) => self.set_font(id),
            (Prop::TextAlign(align), WidgetKind::Text) => {
                let bits = match align {
                    HorizontalAlign::Center => w::SS_CENTER,
                    HorizontalAlign::Right => w::SS_RIGHT,
                    _ => w::SS_LEFT,
                } as u32;
                set_style(hwnd, w::SS_TYPEMASK as u32, bits);
            }
            (
                Prop::Label(label),
                WidgetKind::Button | WidgetKind::MenuButton | WidgetKind::Checkbox | WidgetKind::Switch,
            ) => set_window_text(hwnd, &caption(label)),
            (Prop::Enabled(on), kind) if is_control(kind) => unsafe {
                _ = w::EnableWindow(hwnd, (*on).into());
            },
            (Prop::ButtonRole(role), WidgetKind::Button) => {
                self.shared.roles.borrow_mut().insert(id, *role);
                // The default button shows as one: Return presses it.
                let bits = if *role == ButtonRole::Default { BS_DEFPUSHBUTTON } else { BS_PUSHBUTTON };
                set_style(hwnd, BS_TYPEMASK, bits);
            }
            (Prop::Checked(checked), WidgetKind::Checkbox | WidgetKind::Switch) => {
                let node = self.nodes.get_mut(&id).unwrap();
                node.checked = *checked;
                if !shows_mixed(hwnd) {
                    let state = if *checked { BST_CHECKED } else { BST_UNCHECKED };
                    unsafe { w::SendMessageW(hwnd, BM_SETCHECK, state, 0) };
                }
            }
            // Three states while mixed, two otherwise: Windows' own
            // three-state box would come back to mixed on later clicks.
            (Prop::Mixed(mixed), WidgetKind::Checkbox) => {
                let shown = shows_mixed(hwnd);
                if *mixed && !shown {
                    let node = self.nodes.get_mut(&id).unwrap();
                    node.checked = unsafe { w::SendMessageW(hwnd, BM_GETCHECK, 0, 0) } == BST_CHECKED as isize;
                    set_style(hwnd, BS_TYPEMASK, BS_AUTO3STATE);
                    unsafe { w::SendMessageW(hwnd, BM_SETCHECK, BST_INDETERMINATE, 0) };
                } else if !*mixed && shown {
                    let checked = self.nodes[&id].checked;
                    set_style(hwnd, BS_TYPEMASK, BS_AUTOCHECKBOX);
                    let state = if checked { BST_CHECKED } else { BST_UNCHECKED };
                    unsafe { w::SendMessageW(hwnd, BM_SETCHECK, state, 0) };
                }
            }
            (Prop::Range { .. } | Prop::Step(_) | Prop::Orientation(_), WidgetKind::Slider) => self.set_scale(id),
            (Prop::Number(number), WidgetKind::Slider) => {
                let pos = self.shared.sliders.borrow().get(&id).map(|s| s.pos(*number));
                if let Some(pos) = pos {
                    registry::set_slider(&self.shared, id, hwnd, pos);
                }
            }
            // The chosen option stays if it's still one, else the first.
            (Prop::Options(options), WidgetKind::Select) => unsafe {
                let chosen = w::SendMessageW(hwnd, CB_GETCURSEL, 0, 0);
                w::SendMessageW(hwnd, CB_RESETCONTENT, 0, 0);
                for option in options {
                    let text = wide(option);
                    w::SendMessageW(hwnd, CB_ADDSTRING, 0, text.as_ptr() as isize);
                }
                let chosen = if chosen >= 0 && (chosen as usize) < options.len() {
                    chosen
                } else if options.is_empty() {
                    -1
                } else {
                    0
                };
                w::SendMessageW(hwnd, CB_SETCURSEL, chosen as usize, 0);
            },
            (Prop::SelectedIndex(index), WidgetKind::Select) => unsafe {
                w::SendMessageW(hwnd, CB_SETCURSEL, index.unwrap_or(usize::MAX), 0);
            },
            // Marquee while there's nothing to show, a bar in thousandths
            // otherwise.
            (Prop::Progress(progress), WidgetKind::Progress) => unsafe {
                match progress {
                    Some(value) => {
                        w::SendMessageW(hwnd, PBM_SETMARQUEE, 0, 0);
                        set_style(hwnd, PBS_MARQUEE, 0);
                        w::SendMessageW(hwnd, PBM_SETRANGE32, 0, 1000);
                        w::SendMessageW(hwnd, PBM_SETPOS, (value.clamp(0.0, 1.0) * 1000.0).round() as usize, 0);
                    }
                    None => {
                        set_style(hwnd, PBS_MARQUEE, PBS_MARQUEE);
                        w::SendMessageW(hwnd, PBM_SETMARQUEE, 1, 0);
                    }
                }
            },
            _ => {}
        }
    }

    /// A slider's positions for its range, step and orientation, with a
    /// tick mark at each step where it has one, as Windows' stepped
    /// sliders show them.
    fn set_scale(&mut self, id: NodeId) {
        let node = &self.nodes[&id];
        let hwnd = node.hwnd;
        let (min, max) = node
            .props
            .iter()
            .find_map(|p| match p {
                Prop::Range { min, max } => Some((*min, *max)),
                _ => None,
            })
            .unwrap_or((0.0, 1.0));
        let step = find_prop!(node.props, Step).flatten();
        let vertical = find_prop!(node.props, Orientation) == Some(Orientation::Vertical);
        let old = self.shared.sliders.borrow().get(&id).copied();
        let value = old.map(|s| s.value(unsafe { w::SendMessageW(hwnd, TBM_GETPOS, 0, 0) }));
        let scale = Scale::new(min, max, step, vertical);
        self.shared.sliders.borrow_mut().insert(id, scale);
        let ticks = if step.is_some() { TBS_AUTOTICKS } else { TBS_NOTICKS };
        let vert = if vertical { TBS_VERT } else { 0 };
        set_style(hwnd, TBS_VERT | TBS_AUTOTICKS | TBS_NOTICKS, vert | ticks);
        unsafe {
            w::SendMessageW(hwnd, TBM_SETRANGEMIN, 0, 0);
            w::SendMessageW(hwnd, TBM_SETRANGEMAX, 1, scale.count as isize);
            w::SendMessageW(hwnd, TBM_SETTICFREQ, 1, 0);
        }
        // Where it was, in the new positions; the core sends `Number` next.
        if let Some(value) = value {
            registry::set_slider(&self.shared, id, hwnd, scale.pos(value));
        }
    }

    fn run_tweak(&self, id: NodeId) {
        let node = &self.nodes[&id];
        if let Some(Prop::Tweak(tweak)) = node.props.iter().find(|p| matches!(p, Prop::Tweak(_)))
            && let Some(run) = tweak.downcast_ref::<TweakFn>()
        {
            run(node.inner);
        }
    }

    /// Places a node's window at its frame, in pixels at its DPI.
    pub(crate) fn place(&mut self, id: NodeId) {
        let node = &self.nodes[&id];
        if node.kind == WidgetKind::Window {
            return;
        }
        // A log at its end stays there as it gets its size.
        let follow = node.kind == WidgetKind::TextArea
            && find_prop!(node.props, FollowsEnd) == Some(true)
            && fields::at_end(node.hwnd);
        // A window's toolbar item (only its size is the core's) and content
        // (past the chrome); its sidebar the window places.
        if let Some(parent) = node.parent
            && self.nodes.get(&parent).is_some_and(|p| p.kind == WidgetKind::Window)
        {
            let (kind, hwnd, frame) = (node.kind, node.hwnd, node.frame);
            if node.dpi != unsafe { w::GetDpiForWindow(hwnd) } {
                self.set_font(id);
            }
            match kind {
                WidgetKind::ToolbarItem => {
                    crate::chrome::size_item(&self.shared, parent, id, frame.width(), frame.height())
                }
                WidgetKind::Sidebar => {}
                _ => {
                    crate::chrome::place_content(&self.shared, parent, id, crate::list::outer(hwnd), frame);
                    self.placed(id, follow);
                }
            }
            return;
        }
        // A row's or cell's host: only its size is the core's.
        if let Some(parent) = node.parent
            && self.nodes.get(&parent).is_some_and(|p| matches!(p.kind, WidgetKind::List | WidgetKind::Table))
        {
            let size = node.frame.size;
            crate::list::size_host(&self.shared, parent, id, size.width, size.height);
            return;
        }
        // A scroll view's content: where it is less the offset.
        if let Some(parent) = node.parent
            && self.nodes.get(&parent).is_some_and(|p| p.kind == WidgetKind::ScrollView)
        {
            let frame = node.frame;
            if let Some(scroll) = self.shared.scrolls.borrow_mut().get_mut(&parent) {
                scroll.frame = frame;
            }
            scroll::update(&self.shared, parent);
            return;
        }
        if unsafe { w::GetDpiForWindow(node.hwnd) } != node.dpi {
            self.set_font(id);
        }
        let node = &self.nodes[&id];
        let r = pixel_rect(node.frame, scale(node.hwnd));
        // A label resized paints only what the new size uncovered, and its
        // text wraps anew: it's painted whole, or old lines stay under the
        // new ones. A group's box likewise, its frame where its edges were.
        let whole = if matches!(node.kind, WidgetKind::Text | WidgetKind::Group) { SWP_NOCOPYBITS } else { 0 };
        unsafe {
            _ = w::SetWindowPos(
                crate::list::outer(node.hwnd),
                std::ptr::null_mut(),
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                (w::SWP_NOZORDER | w::SWP_NOACTIVATE) as u32 | whole,
            )
        };
        self.placed(id, follow);
    }

    /// What follows a node's window getting its size, wherever it is: a
    /// window's content too.
    fn placed(&self, id: NodeId, follow: bool) {
        let node = &self.nodes[&id];
        let r = pixel_rect(node.frame, scale(node.hwnd));
        if node.kind == WidgetKind::NumberInput {
            self.place_number(id, r.right - r.left, r.bottom - r.top);
        }
        if node.kind == WidgetKind::Group {
            unsafe {
                _ = w::SetWindowPos(
                    node.inner,
                    w::HWND_BOTTOM,
                    0,
                    0,
                    r.right - r.left,
                    r.bottom - r.top,
                    w::SWP_NOACTIVATE as u32 | SWP_NOCOPYBITS,
                )
            };
        }
        if follow {
            fields::scroll_to_end(node.hwnd);
        }
        if node.kind == WidgetKind::GpuSurface {
            crate::surface::placed(&self.shared, id, r.right - r.left, r.bottom - r.top);
        }
        if node.kind == WidgetKind::ScrollView {
            scroll::update(&self.shared, id);
        }
        // A drop-down list's height is its field's, which its item height
        // sets; the layout may make it taller than the font does.
        if node.kind == WidgetKind::Select {
            let (field, item) = node.field;
            let want = r.bottom - r.top;
            if want > 0 && item > 0 {
                let item = (item + want - field).max(1);
                unsafe { w::SendMessageW(node.hwnd, CB_SETITEMHEIGHT, usize::MAX, item as isize) };
            }
        }
    }

    /// Gives a window this content size, no smaller than its minimum.
    pub(crate) fn resize(&self, window: NodeId, size: Size) {
        resize_window(&self.shared, window, size);
    }

    /// A window going: the windows it blocked take input again, unless
    /// another modal window still blocks them.
    fn unblock(&self, info: &WindowInfo) {
        if !info.modal.get() {
            return;
        }
        let modals: Vec<(isize, w::HWND)> = self
            .shared
            .windows
            .borrow()
            .values()
            .filter(|w| w.modal.get() && w.hwnd != info.hwnd)
            .map(|w| (w.hwnd, owner(w.hwnd as w::HWND)))
            .collect();
        for other in self.shared.windows.borrow().values() {
            let hwnd = other.hwnd as w::HWND;
            if other.hwnd == info.hwnd || unsafe { w::IsWindowEnabled(hwnd) }.as_bool() {
                continue;
            }
            // Still the owner of another modal one.
            if modals.iter().any(|(_, owner)| *owner == hwnd) {
                continue;
            }
            unsafe { _ = w::EnableWindow(hwnd, true.into()) };
        }
    }

    pub(crate) fn apply(&mut self, command: &Command) {
        match command {
            Command::Create { id, kind, props } => self.create(*id, *kind, props, command),
            Command::SpliceRows { id, at, remove, insert } => {
                if !matches!(self.node(*id, command).kind, WidgetKind::List | WidgetKind::Table) {
                    violation(command, "not a List or Table");
                }
                crate::list::splice_rows(&self.shared, *id, *at, *remove, insert);
            }
            Command::SetProp { id, prop } => {
                self.node(*id, command);
                self.set_prop(*id, prop);
                self.run_tweak(*id);
            }
            Command::Insert { parent, child, index } => {
                if let Some(p) = self.node(*child, command).parent {
                    violation(command, &format!("child is still attached to {p}"));
                }
                let parent_node = self.node(*parent, command);
                if *index > parent_node.children.len() {
                    violation(command, &format!("index out of bounds (len {})", parent_node.children.len()));
                }
                let parent_hwnd = parent_node.hwnd;
                // A list's hosts go under its header, which rows scrolled
                // up pass beneath.
                let after = if matches!(parent_node.kind, WidgetKind::List | WidgetKind::Table) {
                    w::HWND_BOTTOM
                } else if *index == 0 {
                    w::HWND_TOP
                } else {
                    crate::list::outer(self.nodes[&parent_node.children[index - 1]].hwnd)
                };
                let hwnd = crate::list::outer(self.nodes[child].hwnd);
                unsafe {
                    w::SetParent(hwnd, parent_hwnd);
                    // Child windows are in z-order: the core's order.
                    _ = w::SetWindowPos(
                        hwnd,
                        after,
                        0,
                        0,
                        0,
                        0,
                        (w::SWP_NOMOVE | w::SWP_NOSIZE | w::SWP_NOACTIVATE) as u32,
                    );
                }
                let parent_node = &self.nodes[parent];
                if parent_node.kind == WidgetKind::Group {
                    unsafe {
                        _ = w::SetWindowPos(
                            parent_node.inner,
                            w::HWND_BOTTOM,
                            0,
                            0,
                            0,
                            0,
                            (w::SWP_NOMOVE | w::SWP_NOSIZE | w::SWP_NOACTIVATE) as u32,
                        )
                    };
                }
                if parent_node.kind == WidgetKind::ScrollView {
                    if !parent_node.children.is_empty() {
                        violation(command, "a scroll view holds one child");
                    }
                    if let Some(scroll) = self.shared.scrolls.borrow_mut().get_mut(parent) {
                        scroll.content = hwnd as isize;
                    }
                }
                let is_list = matches!(self.nodes[parent].kind, WidgetKind::List | WidgetKind::Table);
                let chrome = self.nodes[parent].kind == WidgetKind::Window
                    && matches!(self.nodes[child].kind, WidgetKind::ToolbarItem | WidgetKind::Sidebar);
                self.nodes.get_mut(parent).unwrap().children.insert(*index, *child);
                self.nodes.get_mut(child).unwrap().parent = Some(*parent);
                if is_list {
                    let host = &self.nodes[child];
                    let (row, column) = match (find_prop!(host.props, Row), find_prop!(host.props, Cell)) {
                        (Some(row), _) => (row, None),
                        (None, Some(cell)) => (cell.row, Some(cell.column)),
                        (None, None) => violation(command, "a list's child is a row's or a cell's host"),
                    };
                    let size = host.frame.size;
                    let host = crate::list::Host {
                        id: *child,
                        hwnd: hwnd as isize,
                        column,
                        width: size.width,
                        height: size.height,
                    };
                    crate::list::add_host(&self.shared, *parent, host, row);
                    return;
                }
                if chrome {
                    let kind = self.nodes[child].kind;
                    crate::chrome::add(&self.shared, *parent, *child, kind, hwnd);
                    return;
                }
                self.place(*child);
            }
            Command::Remove { parent, child } => {
                let siblings =
                    &mut self.nodes.get_mut(parent).unwrap_or_else(|| violation(command, "no parent")).children;
                let Some(pos) = siblings.iter().position(|c| c == child) else {
                    violation(command, "not a child of this parent");
                };
                siblings.remove(pos);
                if let Some(scroll) = self.shared.scrolls.borrow_mut().get_mut(parent) {
                    scroll.content = 0;
                }
                crate::list::remove_host(&self.shared, *parent, *child);
                if self.nodes.get(parent).is_some_and(|p| p.kind == WidgetKind::Window) {
                    crate::chrome::remove(&self.shared, *parent, *child);
                }
                let node = self.nodes.get_mut(child).unwrap_or_else(|| violation(command, "no child"));
                node.parent = None;
                unsafe { w::SetParent(crate::list::outer(node.hwnd), runtime::parking()) };
            }
            Command::Destroy { id } => {
                let node = self.nodes.remove(id).unwrap_or_else(|| violation(command, "node does not exist"));
                // Before it's unregistered: a list view's frame.
                let outer = crate::list::outer(node.hwnd);
                if let Some(parent) = node.parent.and_then(|p| self.nodes.get_mut(&p)) {
                    parent.children.retain(|c| c != id);
                }
                // Children still in it go on living.
                for child in &node.children {
                    if let Some(child) = self.nodes.get_mut(child) {
                        child.parent = None;
                        unsafe { w::SetParent(crate::list::outer(child.hwnd), runtime::parking()) };
                    }
                }
                registry::unregister(node.hwnd);
                if self.shared.focus.get() == Some(*id) {
                    self.shared.focus.set(None);
                }
                self.shared.sliders.borrow_mut().remove(id);
                self.shared.numbers.borrow_mut().remove(id);
                self.shared.colors.borrow_mut().remove(id);
                self.shared.scrolls.borrow_mut().remove(id);
                self.shared.keys.borrow_mut().remove(id);
                crate::list::forget(&self.shared, *id);
                self.shared.sidebars.borrow_mut().remove(id);
                if self.shared.drops.borrow_mut().remove(id).is_some() {
                    unsafe { _ = w::RevokeDragDrop(node.hwnd) };
                }
                if self.shared.drop_hover.get() == Some(*id) {
                    self.shared.drop_hover.set(None);
                }
                self.shared.hovers.borrow_mut().remove(id);
                self.shared.clicks.borrow_mut().remove(id);
                if self.shared.tooltips.borrow_mut().remove(&(node.inner as isize)) {
                    crate::pointer::set_tooltip(node.inner, "", true);
                }
                if node.kind == WidgetKind::Image {
                    visual::forget_image(node.hwnd);
                }
                if matches!(node.kind, WidgetKind::Button | WidgetKind::MenuButton) {
                    visual::forget_button_icon(node.hwnd);
                }
                self.shared.roles.borrow_mut().remove(id);
                crate::menus::forget(&self.shared, *id);
                self.shared.context_menus.borrow_mut().remove(id);
                self.shared.button_menus.borrow_mut().remove(id);
                let info = self.shared.windows.borrow_mut().remove(id);
                if let Some(info) = info {
                    self.unblock(&info);
                    // Windows destroys an owner's windows with it: a dialog
                    // the app hasn't destroyed yet stays, owned by none.
                    for other in self.shared.windows.borrow().values() {
                        let hwnd = other.hwnd as w::HWND;
                        if owner(hwnd) == outer {
                            unsafe { w::SetWindowLongPtrW(hwnd, w::GWLP_HWNDPARENT, 0) };
                        }
                    }
                }
                self.pending_show.retain(|w| w != id);
                // The app's handles own a surface's window.
                if node.kind == WidgetKind::GpuSurface {
                    crate::surface::detach(&self.shared, *id);
                } else {
                    unsafe { _ = w::DestroyWindow(outer) };
                }
            }
            Command::SetFrame { id, frame } => {
                let node = self.nodes.get_mut(id).unwrap_or_else(|| violation(command, "node does not exist"));
                if node.kind == WidgetKind::Window {
                    violation(command, "window frames belong to the platform");
                }
                node.frame = *frame;
                self.place(*id);
            }
            Command::SetA11y { id, .. } => {
                self.node(*id, command);
            }
            Command::SetWindowSize { id, size } => {
                self.node(*id, command);
                self.resize(*id, *size);
            }
            Command::SetFocusOrder { window, order } => {
                if self.node(*window, command).kind != WidgetKind::Window {
                    violation(command, "not a window");
                }
                if let Some(info) = self.shared.window(*window) {
                    *info.order.borrow_mut() = order.clone();
                }
            }
            Command::ScrollTo { id, offset } => match self.node(*id, command).kind {
                WidgetKind::ScrollView => scroll::scroll_to(&self.shared, *id, *offset, true),
                WidgetKind::List | WidgetKind::Table => crate::list::scroll_to(&self.shared, *id, *offset, true),
                _ => self.shared.emit(*id, UiEvent::Scrolled(*offset)),
            },
            Command::ScrollToRow { id, row } => {
                self.node(*id, command);
                crate::list::reveal(&self.shared, *id, *row);
            }
            Command::Focus { id } => {
                let hwnd = self.node(*id, command).inner;
                unsafe { w::SetFocus(hwnd) };
            }
            Command::Present { window } => {
                let hwnd = self.node(*window, command).hwnd;
                if self.options.show_windows && !self.pending_show.contains(window) {
                    unsafe {
                        if w::IsIconic(hwnd).as_bool() {
                            _ = w::ShowWindow(hwnd, w::SW_RESTORE);
                        }
                        _ = w::SetForegroundWindow(hwnd);
                    }
                }
            }
            Command::CentreWindow { window } => {
                let hwnd = self.node(*window, command).hwnd;
                centre(hwnd);
            }
            Command::SelectText { id, range } => {
                let node = self.node(*id, command);
                if fields::is_text(node.kind) {
                    fields::select(node.inner, node.kind, range.clone());
                }
            }
        }
    }
}

/// Gives a window this content size, no smaller than its minimum (none in
/// full screen, which keeps the screen's), and reports what it got.
pub(crate) fn resize_window(shared: &crate::registry::Shared, window: NodeId, size: Size) {
    let (Some(info), Some(hwnd)) = (shared.window(window), shared.hwnd(window)) else { return };
    if info.full_screen.get() {
        return;
    }
    let min = registry::screen_bound(hwnd, info.min.get().unwrap_or(Size::ZERO));
    let size = Size::new(size.width.max(min.width), size.height.max(min.height));
    info.requested.set(Some(size));
    let s = scale(hwnd);
    let (left, top) = (info.chrome_left.get(), info.chrome_top.get());
    let (width, height) = outer_size(hwnd, pixels(size.width, s) + left, pixels(size.height, s) + top);
    // The height lock would keep the old height.
    let locked = info.lock_height.replace(false);
    unsafe {
        _ = w::SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            0,
            0,
            width,
            height,
            (w::SWP_NOMOVE | w::SWP_NOZORDER | w::SWP_NOACTIVATE) as u32,
        )
    };
    info.lock_height.set(locked);
    shared.report_size(window, &info);
}

/// A drop-down button's arrow: no split, and an arrow of its proportions
/// in a square at the button's DPI. Left to itself, Common Controls
/// stretches it across a split part it doesn't scale.
pub(crate) fn split_arrow(hwnd: w::HWND) {
    let side = pixels(12.0, scale(hwnd));
    let info = w::BUTTON_SPLITINFO {
        mask: BCSIF_STYLE | BCSIF_SIZE,
        uSplitStyle: BCSS_NOSPLIT | BCSS_STRETCH,
        size: w::SIZE { cx: side, cy: side },
        ..Default::default()
    };
    unsafe { w::SendMessageW(hwnd, BCM_SETSPLITINFO, 0, &info as *const w::BUTTON_SPLITINFO as isize) };
}

/// Centres a window on its screen's work area.
pub(crate) fn centre(hwnd: w::HWND) {
    unsafe {
        let mut info = w::MONITORINFO { cbSize: size_of::<w::MONITORINFO>() as u32, ..Default::default() };
        _ = w::GetMonitorInfoW(w::MonitorFromWindow(hwnd, w::MONITOR_DEFAULTTONEAREST as u32), &mut info);
        let mut r = w::RECT::default();
        _ = w::GetWindowRect(hwnd, &mut r);
        let work = info.rcWork;
        let x = work.left + (work.right - work.left - (r.right - r.left)) / 2;
        let y = work.top + (work.bottom - work.top - (r.bottom - r.top)) / 2;
        _ = w::SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            x.max(work.left),
            y.max(work.top),
            0,
            0,
            (w::SWP_NOSIZE | w::SWP_NOZORDER | w::SWP_NOACTIVATE) as u32,
        );
    }
}

/// A checkbox that shows the mixed state.
pub(crate) fn shows_mixed(hwnd: w::HWND) -> bool {
    unsafe { w::SendMessageW(hwnd, BM_GETCHECK, 0, 0) == BST_INDETERMINATE as isize }
}

/// A system control (or a host of ours), out of any tree for now. A
/// `Switch` is a checkbox: Win32 has no switch, and its own settings
/// dialogs use checkboxes for on and off.
pub(crate) fn create_control(kind: WidgetKind) -> w::HWND {
    let tab = w::WS_TABSTOP as u32;
    let (class, control_style): (&str, u32) = match kind {
        WidgetKind::Text => ("STATIC", (w::SS_LEFT | w::SS_NOPREFIX) as u32),
        WidgetKind::Button => ("BUTTON", tab | BS_PUSHBUTTON),
        WidgetKind::MenuButton => ("BUTTON", tab | BS_SPLITBUTTON),
        WidgetKind::Checkbox | WidgetKind::Switch => ("BUTTON", tab | BS_AUTOCHECKBOX),
        WidgetKind::Slider => ("msctls_trackbar32", tab | TBS_NOTICKS),
        WidgetKind::Select => ("COMBOBOX", tab | w::WS_VSCROLL as u32 | CBS_DROPDOWNLIST),
        WidgetKind::Progress => ("msctls_progress32", 0),
        WidgetKind::Spinner => ("msctls_progress32", PBS_MARQUEE),
        WidgetKind::Icon => ("STATIC", visual::ICON_STYLE),
        WidgetKind::Separator => ("STATIC", visual::SS_ETCHEDHORZ),
        WidgetKind::Image => return visual::create_child(visual::IMAGE_CLASS, 0),
        _ => (HOST_CLASS, w::WS_CLIPCHILDREN as u32),
    };
    let class = wide(class);
    unsafe {
        w::CreateWindowExW(
            if class_is_host(kind) { w::WS_EX_CONTROLPARENT as u32 } else { 0 },
            pcwstr(&class),
            PCWSTR::null(),
            (w::WS_CHILD | w::WS_VISIBLE | w::WS_CLIPSIBLINGS) as u32 | control_style,
            0,
            0,
            0,
            0,
            runtime::parking(),
            std::ptr::null_mut(),
            runtime::module(),
            std::ptr::null(),
        )
    }
}

fn class_is_host(kind: WidgetKind) -> bool {
    !is_control(kind)
}
