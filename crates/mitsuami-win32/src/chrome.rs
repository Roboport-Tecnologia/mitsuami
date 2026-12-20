//! Window chrome the core doesn't lay out: toolbar items, in a strip
//! across the top of the window, at its trailing end; and a sidebar, a
//! list down its left side, as Control Panel's and Settings' have one
//! (a list view in report view, the Explorer theme, an icon per item from
//! the icon font). The content goes in what's left, which the window
//! reports as its size.

use mitsuami_core::services::MenuEntry;
use mitsuami_core::{EventValue, NodeId, Rect, SidebarSectionData, UiEvent, WidgetKind};
use windows_core::PCWSTR;

use crate::bindings as w;
use crate::registry::{Shared, WindowInfo, pixels, scale};
use crate::runtime::{self, comctl, wide};

/// How far toolbar items are from the strip's edges and each other, in
/// points.
const BAR_PADDING: f32 = 6.0;
const BAR_GAP: f32 = 4.0;
/// A sidebar's width, in points.
const SIDEBAR_WIDTH: f32 = 180.0;

const LVS_REPORT: u32 = 0x1;
const LVS_SINGLESEL: u32 = 0x4;
const LVS_SHOWSELALWAYS: u32 = 0x8;
const LVS_NOCOLUMNHEADER: u32 = 0x4000;
const LVS_EX_FULLROWSELECT: usize = 0x20;
const LVS_EX_DOUBLEBUFFER: usize = 0x10000;
const LVM_SETIMAGELIST: u32 = 0x1003;
const LVM_DELETEALLITEMS: u32 = 0x1009;
const LVM_GETNEXTITEM: u32 = 0x100C;
const LVM_SETCOLUMNWIDTH: u32 = 0x101E;
const LVM_SETITEMSTATE: u32 = 0x102B;
const LVM_SETEXTENDEDLISTVIEWSTYLE: u32 = 0x1036;
const LVM_HITTEST: u32 = 0x1012;
const LVM_INSERTCOLUMNW: u32 = 0x1061;
const LVM_INSERTITEMW: u32 = 0x104D;
const LVM_ENABLEGROUPVIEW: u32 = 0x109D;
const LVM_INSERTGROUP: u32 = 0x1091;
const LVM_REMOVEALLGROUPS: u32 = 0x10A0;
const LVIF_TEXT: u32 = 0x1;
const LVIF_IMAGE: u32 = 0x2;
const LVIF_GROUPID: u32 = 0x100;
const LVIS_SELECTED: u32 = 0x2;
const LVIS_FOCUSED: u32 = 0x1;
const LVNI_SELECTED: isize = 0x2;
const LVGF_HEADER: u32 = 0x1;
const LVGF_GROUPID: u32 = 0x10;
const LVCF_WIDTH: u32 = 0x2;

/// A sidebar's state: its items, flattened, and the one last reported.
pub(crate) struct Sidebar {
    pub hwnd: isize,
    pub window: Option<NodeId>,
    pub sections: Vec<SidebarSectionData>,
    pub shown: bool,
    pub selected: Option<usize>,
    pub muted: bool,
    pub images: isize,
}

/// A sidebar's list, out of any tree for now.
pub(crate) fn create_sidebar(shared: &Shared, id: NodeId) -> w::HWND {
    let class = wide("SysListView32");
    let hwnd = unsafe {
        w::CreateWindowExW(
            0,
            PCWSTR(class.as_ptr()),
            PCWSTR::null(),
            (w::WS_CHILD | w::WS_VISIBLE | w::WS_CLIPSIBLINGS | w::WS_TABSTOP) as u32
                | LVS_REPORT
                | LVS_NOCOLUMNHEADER
                | LVS_SINGLESEL
                | LVS_SHOWSELALWAYS,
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
    unsafe {
        let explorer = wide("Explorer");
        _ = w::SetWindowTheme(hwnd, PCWSTR(explorer.as_ptr()), PCWSTR::null());
        let ex = LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER;
        w::SendMessageW(hwnd, LVM_SETEXTENDEDLISTVIEWSTYLE, ex, ex as isize);
        let column = w::LVCOLUMNW { mask: LVCF_WIDTH, cx: 100, ..Default::default() };
        w::SendMessageW(hwnd, LVM_INSERTCOLUMNW, 0, &column as *const w::LVCOLUMNW as isize);
    }
    shared.sidebars.borrow_mut().insert(
        id,
        Sidebar {
            hwnd: hwnd as isize,
            window: None,
            sections: Vec::new(),
            shown: true,
            selected: None,
            muted: false,
            images: 0,
        },
    );
    hwnd
}

fn items(sections: &[SidebarSectionData]) -> impl Iterator<Item = (usize, &mitsuami_core::SidebarItemData)> {
    sections.iter().enumerate().flat_map(|(s, section)| section.items.iter().map(move |item| (s, item)))
}

/// Its items, in their sections (the list view's groups, where a section
/// has a title), each with its glyph.
pub(crate) fn set_sections(shared: &Shared, id: NodeId, sections: &[SidebarSectionData]) {
    let mut sidebars = shared.sidebars.borrow_mut();
    let Some(sidebar) = sidebars.get_mut(&id) else { return };
    let hwnd = sidebar.hwnd as w::HWND;
    sidebar.muted = true;
    unsafe {
        w::SendMessageW(hwnd, LVM_DELETEALLITEMS, 0, 0);
        w::SendMessageW(hwnd, LVM_REMOVEALLGROUPS, 0, 0);
    }
    let grouped = sections.iter().any(|s| s.title.is_some());
    unsafe { w::SendMessageW(hwnd, LVM_ENABLEGROUPVIEW, grouped as usize, 0) };
    if grouped {
        for (i, section) in sections.iter().enumerate() {
            let title = wide(section.title.as_deref().unwrap_or(""));
            let group = w::LVGROUP {
                cbSize: size_of::<w::LVGROUP>() as u32,
                mask: LVGF_HEADER | LVGF_GROUPID,
                pszHeader: windows_core::PWSTR(title.as_ptr() as *mut u16),
                iGroupId: i as i32,
                ..Default::default()
            };
            unsafe { w::SendMessageW(hwnd, LVM_INSERTGROUP, usize::MAX, &group as *const w::LVGROUP as isize) };
        }
    }
    let images = icon_list(hwnd, sections);
    if sidebar.images != 0
        && let Some(destroy) = comctl(c"ImageList_Destroy")
    {
        let destroy: unsafe extern "system" fn(isize) -> i32 = unsafe { std::mem::transmute(destroy) };
        unsafe { destroy(sidebar.images) };
    }
    sidebar.images = images;
    for (i, (section, item)) in items(sections).enumerate() {
        let text = wide(&item.title);
        let entry = w::LVITEMW {
            mask: LVIF_TEXT | LVIF_IMAGE | if grouped { LVIF_GROUPID } else { 0 },
            iItem: i as i32,
            pszText: windows_core::PWSTR(text.as_ptr() as *mut u16),
            iImage: i as i32,
            iGroupId: section as i32,
            ..Default::default()
        };
        unsafe { w::SendMessageW(hwnd, LVM_INSERTITEMW, 0, &entry as *const w::LVITEMW as isize) };
    }
    sidebar.sections = sections.to_vec();
    // The selected item stays if it's still there.
    let count = items(sections).count();
    if sidebar.selected.is_some_and(|i| i >= count) {
        sidebar.selected = None;
    }
    let selected = sidebar.selected;
    select(sidebar, selected);
    sidebar.muted = false;
}

/// An image list of the items' glyphs, in the window text's colour.
fn icon_list(hwnd: w::HWND, sections: &[SidebarSectionData]) -> isize {
    let (Some(create), Some(add)) = (comctl(c"ImageList_Create"), comctl(c"ImageList_ReplaceIcon")) else { return 0 };
    let create: unsafe extern "system" fn(i32, i32, u32, i32, i32) -> isize = unsafe { std::mem::transmute(create) };
    let add: unsafe extern "system" fn(isize, i32, w::HICON) -> i32 = unsafe { std::mem::transmute(add) };
    const ILC_COLOR32: u32 = 0x20;
    const LVSIL_SMALL: usize = 1;
    let side = pixels(16.0, scale(hwnd));
    let images = unsafe { create(side, side, ILC_COLOR32, 0, 4) };
    for (_, item) in items(sections) {
        let glyph = item.icon.as_deref().unwrap_or("");
        let icon = crate::backend::visual::glyph(glyph, side);
        unsafe { add(images, -1, icon) };
        if !icon.is_null() {
            unsafe { _ = w::DestroyIcon(icon) };
        }
    }
    unsafe { w::SendMessageW(hwnd, LVM_SETIMAGELIST, LVSIL_SMALL, images) };
    images
}

/// Shows this item selected (and focused), or none, without reporting it.
fn select(sidebar: &mut Sidebar, index: Option<usize>) {
    let hwnd = sidebar.hwnd as w::HWND;
    let muted = std::mem::replace(&mut sidebar.muted, true);
    let clear = w::LVITEMW { stateMask: LVIS_SELECTED, state: 0, ..Default::default() };
    unsafe { w::SendMessageW(hwnd, LVM_SETITEMSTATE, usize::MAX, &clear as *const w::LVITEMW as isize) };
    if let Some(index) = index {
        let on = w::LVITEMW {
            stateMask: LVIS_SELECTED | LVIS_FOCUSED,
            state: LVIS_SELECTED | LVIS_FOCUSED,
            ..Default::default()
        };
        unsafe { w::SendMessageW(hwnd, LVM_SETITEMSTATE, index, &on as *const w::LVITEMW as isize) };
    }
    sidebar.selected = index;
    sidebar.muted = muted;
}

pub(crate) fn set_selected(shared: &Shared, id: NodeId, index: Option<usize>) {
    if let Some(sidebar) = shared.sidebars.borrow_mut().get_mut(&id) {
        select(sidebar, index);
    }
}

pub(crate) fn set_shown(shared: &Shared, id: NodeId, shown: bool) {
    let window = {
        let mut sidebars = shared.sidebars.borrow_mut();
        let Some(sidebar) = sidebars.get_mut(&id) else { return };
        sidebar.shown = shown;
        sidebar.window
    };
    if let Some(window) = window {
        layout(shared, window);
    }
}

/// The item the user chose, or double-clicked.
pub(crate) fn notified(shared: &Shared, hwnd: w::HWND, code: u32) -> bool {
    let Some((_, id, WidgetKind::Sidebar)) = crate::registry::lookup(hwnd) else { return false };
    let mut events = Vec::new();
    {
        let Ok(mut sidebars) = shared.sidebars.try_borrow_mut() else { return true };
        let Some(sidebar) = sidebars.get_mut(&id) else { return true };
        let now = unsafe { w::SendMessageW(hwnd, LVM_GETNEXTITEM, usize::MAX, LVNI_SELECTED) };
        let now = usize::try_from(now).ok();
        match code {
            crate::list::LVN_ITEMCHANGED if !sidebar.muted && now.is_some() && now != sidebar.selected => {
                sidebar.selected = now;
                events.push(UiEvent::Changed(EventValue::Index(now.unwrap_or(0))));
            }
            crate::list::LVN_ITEMACTIVATE => {
                if let Some(index) = now {
                    events.push(UiEvent::SidebarItemActivated(index));
                }
            }
            _ => {}
        }
    }
    for event in events {
        shared.emit(id, event);
    }
    true
}

/// What a sidebar shows, for `native_state`: its selection.
pub(crate) fn selected(shared: &Shared, id: NodeId) -> Option<Option<usize>> {
    shared.sidebars.borrow().get(&id).map(|s| s.selected)
}

/// Chooses its first item with this title, as a click does, and reports
/// it.
pub(crate) fn choose(shared: &Shared, id: NodeId, title: &str) -> bool {
    let changed = {
        let mut sidebars = shared.sidebars.borrow_mut();
        let Some(sidebar) = sidebars.get_mut(&id) else { return false };
        let Some(index) = items(&sidebar.sections).position(|(_, item)| item.title == title) else { return false };
        let changed = sidebar.selected != Some(index);
        select(sidebar, Some(index));
        changed.then_some(index)
    };
    if let Some(index) = changed {
        shared.emit(id, UiEvent::Changed(EventValue::Index(index)));
    }
    true
}

/// Activates its chosen item, as a double-click does.
pub(crate) fn activate(shared: &Shared, id: NodeId) -> bool {
    let Some(Some(index)) = selected(shared, id) else { return false };
    shared.emit(id, UiEvent::SidebarItemActivated(index));
    true
}

/// The menu of an item, by an id in it.
pub(crate) fn item_menu(shared: &Shared, id: NodeId, item: u32) -> Option<Vec<MenuEntry>> {
    let sidebars = shared.sidebars.borrow();
    let sidebar = sidebars.get(&id)?;
    items(&sidebar.sections)
        .map(|(_, i)| &i.menu)
        .find(|menu| mitsuami_core::services::menu_item_by_id(menu, item).is_some())
        .cloned()
}

/// A right click or the menu key on an item: its menu.
pub(crate) fn context_menu(shared: &Shared, hwnd: w::HWND, at: w::POINT) -> bool {
    let Some((_, id, WidgetKind::Sidebar)) = crate::registry::lookup(hwnd) else { return false };
    let index = if at.x == -1 && at.y == -1 {
        usize::try_from(unsafe { w::SendMessageW(hwnd, LVM_GETNEXTITEM, usize::MAX, LVNI_SELECTED) }).ok()
    } else {
        let mut hit = w::LVHITTESTINFO { pt: at, ..Default::default() };
        unsafe {
            _ = w::ScreenToClient(hwnd, &mut hit.pt);
            usize::try_from(w::SendMessageW(hwnd, LVM_HITTEST, 0, &mut hit as *mut w::LVHITTESTINFO as isize)).ok()
        }
    };
    let menu = index.and_then(|index| {
        let sidebars = shared.sidebars.borrow();
        items(&sidebars.get(&id)?.sections).nth(index).map(|(_, item)| item.menu.clone())
    });
    let Some(menu) = menu.filter(|m| !m.is_empty()) else { return true };
    let at = if at.x == -1 && at.y == -1 {
        let mut r = w::RECT::default();
        unsafe { _ = w::GetWindowRect(hwnd, &mut r) };
        w::POINT { x: r.left, y: r.top }
    } else {
        at
    };
    let owner = unsafe { w::GetAncestor(hwnd, w::GA_ROOT as u32) };
    if let Some(item) = crate::menus::pop_up(owner, &menu, at) {
        shared.emit(id, UiEvent::ContextMenuItem(item));
    }
    true
}

/// A toolbar item or sidebar came into a window, or went.
pub(crate) fn add(shared: &Shared, window: NodeId, id: NodeId, kind: WidgetKind, hwnd: w::HWND) {
    let Some(info) = shared.window(window) else { return };
    match kind {
        WidgetKind::ToolbarItem => info.toolbar.borrow_mut().push((id, hwnd as isize, 0.0, 0.0)),
        WidgetKind::Sidebar => {
            info.sidebar.set(Some(id));
            if let Some(sidebar) = shared.sidebars.borrow_mut().get_mut(&id) {
                sidebar.window = Some(window);
            }
        }
        _ => return,
    }
    layout(shared, window);
}

pub(crate) fn remove(shared: &Shared, window: NodeId, id: NodeId) {
    let Some(info) = shared.window(window) else { return };
    info.toolbar.borrow_mut().retain(|(item, ..)| *item != id);
    if info.sidebar.get() == Some(id) {
        info.sidebar.set(None);
    }
    info.content.borrow_mut().retain(|(child, ..)| *child != id);
    layout(shared, window);
}

/// A toolbar item's size, from its frame.
pub(crate) fn size_item(shared: &Shared, window: NodeId, id: NodeId, width: f32, height: f32) {
    let Some(info) = shared.window(window) else { return };
    for item in info.toolbar.borrow_mut().iter_mut().filter(|(item, ..)| *item == id) {
        (item.2, item.3) = (width, height);
    }
    layout(shared, window);
}

/// A content window's frame: placed past the chrome.
pub(crate) fn place_content(shared: &Shared, window: NodeId, id: NodeId, hwnd: w::HWND, frame: Rect) {
    let Some(info) = shared.window(window) else { return };
    {
        let mut content = info.content.borrow_mut();
        content.retain(|(child, ..)| *child != id);
        content.push((id, hwnd as isize, frame));
    }
    place_one(&info, hwnd, frame);
}

fn place_one(info: &WindowInfo, hwnd: w::HWND, frame: Rect) {
    let s = scale(info.hwnd as w::HWND);
    let (left, top) = (info.chrome_left.get(), info.chrome_top.get());
    let x = left + pixels(frame.x(), s);
    let y = top + pixels(frame.origin.y, s);
    let right = left + pixels(frame.x() + frame.width(), s);
    let bottom = top + pixels(frame.origin.y + frame.size.height, s);
    unsafe {
        _ = w::SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            x,
            y,
            right - x,
            bottom - y,
            (w::SWP_NOZORDER | w::SWP_NOACTIVATE) as u32,
        );
    }
}

/// The strip's items at its trailing end, the sidebar down the left below
/// it, the content in what's left, and the size that is reported.
pub(crate) fn layout(shared: &Shared, window: NodeId) {
    let Some(info) = shared.window(window) else { return };
    let hwnd = info.hwnd as w::HWND;
    let s = scale(hwnd);
    let mut client = w::RECT::default();
    unsafe { _ = w::GetClientRect(hwnd, &mut client) };
    let items: Vec<(NodeId, isize, f32, f32)> = info.toolbar.borrow().clone();
    let shown: Vec<&(NodeId, isize, f32, f32)> = items.iter().filter(|(_, _, w, h)| *w > 0.0 && *h > 0.0).collect();
    let bar =
        if shown.is_empty() { 0 } else { pixels(shown.iter().map(|i| i.3).fold(0.0, f32::max) + BAR_PADDING * 2.0, s) };
    let mut x = client.right - pixels(BAR_PADDING, s);
    for (_, item, width, height) in items.iter().rev() {
        let item = *item as w::HWND;
        if *width <= 0.0 || *height <= 0.0 {
            unsafe { _ = w::ShowWindow(item, w::SW_HIDE) };
            continue;
        }
        let (w_px, h_px) = (pixels(*width, s), pixels(*height, s));
        x -= w_px;
        unsafe {
            _ = w::SetWindowPos(
                item,
                std::ptr::null_mut(),
                x,
                (bar - h_px) / 2,
                w_px,
                h_px,
                (w::SWP_NOZORDER | w::SWP_NOACTIVATE | w::SWP_SHOWWINDOW) as u32,
            );
        }
        x -= pixels(BAR_GAP, s);
    }
    let side = info.sidebar.get().and_then(|id| {
        let sidebars = shared.sidebars.borrow();
        let sidebar = sidebars.get(&id)?;
        Some((sidebar.hwnd as w::HWND, sidebar.shown))
    });
    let left = match side {
        Some((list, true)) => {
            let width = pixels(SIDEBAR_WIDTH, s);
            unsafe {
                _ = w::SetWindowPos(
                    list,
                    std::ptr::null_mut(),
                    0,
                    bar,
                    width,
                    (client.bottom - bar).max(0),
                    (w::SWP_NOZORDER | w::SWP_NOACTIVATE | w::SWP_SHOWWINDOW) as u32,
                );
                w::SendMessageW(list, LVM_SETCOLUMNWIDTH, 0, -2);
            }
            width
        }
        Some((list, false)) => {
            unsafe { _ = w::ShowWindow(list, w::SW_HIDE) };
            0
        }
        None => 0,
    };
    let top_moved = info.chrome_top.replace(bar) != bar;
    let left_moved = info.chrome_left.replace(left) != left;
    if top_moved || left_moved {
        let content: Vec<(NodeId, isize, Rect)> = info.content.borrow().clone();
        for (_, child, frame) in content {
            place_one(&info, child as w::HWND, frame);
        }
        // The content keeps its size: the window grows round the chrome,
        // as it does round a menu bar.
        if let Some(size) = info.reported.get().or(info.requested.get())
            && !info.full_screen.get()
        {
            crate::backend::resize_window(shared, window, size);
            return;
        }
    }
    shared.report_size(window, &info);
}

/// Where chrome is, for `native_state`, in the content's coordinates: a
/// toolbar item above it, a sidebar beside it; nothing while hidden.
pub(crate) fn frame_of(shared: &Shared, window: NodeId, hwnd: w::HWND, chrome: bool) -> Rect {
    let Some(info) = shared.window(window) else { return Rect::ZERO };
    if chrome && !unsafe { w::IsWindowVisible(hwnd) }.as_bool() {
        return Rect::ZERO;
    }
    let s = scale(info.hwnd as w::HWND);
    let mut r = w::RECT::default();
    unsafe {
        _ = w::GetWindowRect(hwnd, &mut r);
        w::MapWindowPoints(std::ptr::null_mut(), info.hwnd as w::HWND, (&mut r as *mut w::RECT).cast(), 2);
    }
    let (left, top) = (info.chrome_left.get(), info.chrome_top.get());
    Rect::new(
        (r.left - left) as f32 / s,
        (r.top - top) as f32 / s,
        (r.right - r.left) as f32 / s,
        (r.bottom - r.top) as f32 / s,
    )
}
