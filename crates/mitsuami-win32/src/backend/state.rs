//! `native_state`: what each control shows, read back from it.

use mitsuami_core::{NativeState, NodeId, Orientation, Point, Prop, Rect, WidgetKind, find_prop};

use super::apply::{PBS_MARQUEE, pixel_rect, shows_mixed};
use super::measure::combo_options;
use super::{State, fields, style, uncaption, window_text};
use crate::bindings as w;
use crate::registry::{self, BM_GETCHECK, BST_CHECKED, CB_GETCURSEL, TBM_GETPOS, scale};

const PBM_GETPOS: u32 = 0x408;
const TBS_VERT: u32 = 2;

impl State {
    pub(crate) fn native_state(&self, id: NodeId) -> Option<NativeState> {
        let node = self.nodes.get(&id)?;
        let hwnd = node.hwnd;
        let mut props = node.props.clone();
        let mut show = |prop: Prop| {
            props.retain(|p| p.key() != prop.key());
            props.push(prop);
        };
        match node.kind {
            WidgetKind::Window => {
                show(Prop::Title(window_text(hwnd)));
                if let Some(info) = self.shared.window(id) {
                    if find_prop!(node.props, Maximized).is_some() {
                        show(Prop::Maximized(info.maximized.get() && !info.full_screen.get()));
                    }
                    if find_prop!(node.props, FullScreen).is_some() {
                        show(Prop::FullScreen(info.full_screen.get()));
                    }
                    // The one last reported or set: the core keeps the
                    // reported one too.
                    if let Some(frame) = info.frame.get() {
                        show(Prop::Frame(frame));
                    }
                }
            }
            WidgetKind::Text => show(Prop::Text(window_text(hwnd))),
            WidgetKind::Button | WidgetKind::MenuButton => show(Prop::Label(uncaption(&window_text(hwnd)))),
            WidgetKind::Checkbox | WidgetKind::Switch => {
                if find_prop!(node.props, Label).is_some() {
                    show(Prop::Label(uncaption(&window_text(hwnd))));
                }
                let mixed = shows_mixed(hwnd);
                let checked = unsafe { w::SendMessageW(hwnd, BM_GETCHECK, 0, 0) } == BST_CHECKED as isize;
                show(Prop::Checked(if mixed { node.checked } else { checked }));
                if find_prop!(node.props, Mixed).is_some() {
                    show(Prop::Mixed(mixed));
                }
            }
            // Its range and step are the core's; its position is its own,
            // which the app's value is kept for while it maps there.
            WidgetKind::Slider => {
                let pos = unsafe { w::SendMessageW(hwnd, TBM_GETPOS, 0, 0) };
                if let Some(scale) = self.shared.sliders.borrow().get(&id) {
                    let number = find_prop!(node.props, Number).filter(|n| scale.pos(*n) == pos);
                    show(Prop::Number(number.unwrap_or_else(|| scale.value(pos))));
                }
                if find_prop!(node.props, Orientation).is_some() {
                    let vertical = style(hwnd) & TBS_VERT != 0;
                    show(Prop::Orientation(if vertical { Orientation::Vertical } else { Orientation::Horizontal }));
                }
            }
            WidgetKind::Icon => show(Prop::Icon(window_text(hwnd))),
            WidgetKind::Sidebar => {
                if let Some(selected) = crate::chrome::selected(&self.shared, id) {
                    show(Prop::SelectedIndex(selected));
                }
            }
            WidgetKind::List | WidgetKind::Table => {
                if let Some((rows, selected, mode, _)) = crate::list::state(&self.shared, id) {
                    show(Prop::Rows(rows));
                    show(Prop::Selected(selected));
                    show(Prop::SelectionMode(mode));
                }
                if let Some(sort) = crate::list::sort_of(&self.shared, id) {
                    show(Prop::Sort(sort));
                }
            }
            // What's in effect: `false` once the platform ended it.
            WidgetKind::GpuSurface => {
                if let Some((locked, grabbed)) = crate::surface::in_effect(&self.shared, id) {
                    show(Prop::PointerLock(locked));
                    show(Prop::KeyboardGrab(grabbed));
                }
            }
            WidgetKind::Spinner => show(Prop::Running(style(hwnd) & w::WS_VISIBLE as u32 != 0)),
            WidgetKind::Separator => {
                let vertical = style(hwnd) & w::SS_TYPEMASK as u32 == super::visual::SS_ETCHEDVERT;
                show(Prop::Orientation(if vertical { Orientation::Vertical } else { Orientation::Horizontal }));
            }
            WidgetKind::Group => show(Prop::Title(uncaption(&window_text(node.inner)))),
            WidgetKind::Select => {
                show(Prop::Options(combo_options(hwnd)));
                let chosen = unsafe { w::SendMessageW(hwnd, CB_GETCURSEL, 0, 0) };
                show(Prop::SelectedIndex(usize::try_from(chosen).ok()));
            }
            WidgetKind::Progress => {
                if style(hwnd) & PBS_MARQUEE != 0 {
                    show(Prop::Progress(None));
                } else {
                    let pos = unsafe { w::SendMessageW(hwnd, PBM_GETPOS, 0, 0) };
                    let kept = find_prop!(node.props, Progress)
                        .flatten()
                        .filter(|v| (v.clamp(0.0, 1.0) * 1000.0).round() as isize == pos);
                    show(Prop::Progress(Some(kept.unwrap_or(pos as f64 / 1000.0))));
                }
            }
            _ => {}
        }
        self.field_props(id, &mut show);
        if node.is_control() && node.kind != WidgetKind::NumberInput && find_prop!(node.props, Enabled).is_some() {
            show(Prop::Enabled(unsafe { w::IsWindowEnabled(hwnd) }.as_bool()));
        }

        // Where the window is in its parent: the core's frame, while
        // that's what it is in pixels.
        let in_scroll = node.parent.and_then(|p| self.shared.scrolls.borrow().get(&p).copied());
        let in_list = node.parent.and_then(|p| crate::list::host_frame(&self.shared, p, id));
        let in_window = node.parent.filter(|p| self.nodes.get(p).is_some_and(|p| p.kind == WidgetKind::Window));
        let frame = if node.kind == WidgetKind::Window {
            Rect::ZERO
        } else if let Some(frame) = in_list {
            frame
        } else if let Some(window) = in_window {
            // In the content's coordinates: chrome above and beside it.
            let chrome = matches!(node.kind, WidgetKind::ToolbarItem | WidgetKind::Sidebar);
            let shown = crate::chrome::frame_of(&self.shared, window, hwnd, chrome);
            let close = |a: f32, b: f32| (a - b).abs() < 0.5;
            let same = close(shown.x(), node.frame.x())
                && close(shown.origin.y, node.frame.origin.y)
                && close(shown.width(), node.frame.width())
                && close(shown.size.height, node.frame.size.height);
            if same { node.frame } else { shown }
        } else if let Some(scroll) = in_scroll {
            // Placed at its frame less the offset.
            let mut r = w::RECT::default();
            unsafe {
                _ = w::GetWindowRect(hwnd, &mut r);
                w::MapWindowPoints(
                    std::ptr::null_mut(),
                    w::GetParent(crate::list::outer(hwnd)),
                    (&mut r as *mut w::RECT).cast(),
                    2,
                );
            }
            let s = scale(hwnd);
            let at = Point::new(r.left as f32 / s + scroll.offset.x, r.top as f32 / s + scroll.offset.y);
            if (at.x - node.frame.x()).abs() < 1.0 && (at.y - node.frame.y()).abs() < 1.0 {
                node.frame
            } else {
                Rect::new(at.x, at.y, (r.right - r.left) as f32 / s, (r.bottom - r.top) as f32 / s)
            }
        } else {
            let mut r = w::RECT::default();
            unsafe {
                _ = w::GetWindowRect(hwnd, &mut r);
                w::MapWindowPoints(
                    std::ptr::null_mut(),
                    w::GetParent(crate::list::outer(hwnd)),
                    (&mut r as *mut w::RECT).cast(),
                    2,
                );
            }
            let s = scale(hwnd);
            let want = pixel_rect(node.frame, s);
            if (r.left, r.top, r.right, r.bottom) == (want.left, want.top, want.right, want.bottom) {
                node.frame
            } else {
                Rect::new(
                    r.left as f32 / s,
                    r.top as f32 / s,
                    (r.right - r.left) as f32 / s,
                    (r.bottom - r.top) as f32 / s,
                )
            }
        };
        // Its child windows, in z-order, that are nodes.
        let mut children = Vec::new();
        if matches!(node.kind, WidgetKind::List | WidgetKind::Table) {
            // Its hosts, in row (then column) order.
            let lists = self.shared.lists.borrow();
            if let Some(list) = lists.get(&id) {
                let mut hosts: Vec<(usize, usize, NodeId)> = list
                    .hosts
                    .iter()
                    .flat_map(|(key, hosts)| {
                        let row = list.index.get(key).copied().unwrap_or(usize::MAX);
                        hosts.iter().map(move |h| (row, h.column.unwrap_or(0), h.id))
                    })
                    .collect();
                hosts.sort();
                children = hosts.into_iter().map(|(_, _, id)| id).collect();
            }
        } else if node.kind == WidgetKind::Window {
            // Its content, then its toolbar items, then its sidebar.
            let mut content = Vec::new();
            let mut child = unsafe { w::GetWindow(hwnd, w::GW_CHILD as u32) };
            while !child.is_null() {
                if let Some((_, child_id, _)) = registry::lookup(crate::list::inner(child)) {
                    content.push(child_id);
                }
                child = unsafe { w::GetWindow(child, w::GW_HWNDNEXT as u32) };
            }
            let rank = |id: &NodeId| match self.nodes.get(id).map(|n| n.kind) {
                Some(WidgetKind::ToolbarItem) => 1,
                Some(WidgetKind::Sidebar) => 2,
                _ => 0,
            };
            content.sort_by_key(rank);
            children = content;
        } else if !node.is_control() {
            let mut child = unsafe { w::GetWindow(hwnd, w::GW_CHILD as u32) };
            while !child.is_null() {
                if let Some((_, child_id, _)) = registry::lookup(crate::list::inner(child)) {
                    children.push(child_id);
                }
                child = unsafe { w::GetWindow(child, w::GW_HWNDNEXT as u32) };
            }
        }
        // Only what takes focus has it: a host Windows gave the focus to (as
        // a control that had it went) has none in the core's eyes.
        let focused = node.takes_focus() && unsafe { w::GetFocus() } == node.inner;
        let selection = (focused && fields::is_text(node.kind)).then(|| fields::selection(node.inner, node.kind));
        Some(NativeState {
            kind: node.kind,
            props,
            frame,
            parent: node.parent,
            children,
            focused,
            scroll_offset: if node.kind == WidgetKind::TextArea {
                Some(fields::scroll_offset(node.inner))
            } else if let Some(scroll) = self.shared.scrolls.borrow().get(&id) {
                Some(scroll.offset)
            } else if let Some((_, _, _, offset)) = crate::list::state(&self.shared, id) {
                Some(offset)
            } else {
                node.kind.scrolls().then_some(Point::ZERO)
            },
            viewport_insets: self.shared.scrolls.borrow().get(&id).map(|s| s.insets),
            selection,
        })
    }
}
