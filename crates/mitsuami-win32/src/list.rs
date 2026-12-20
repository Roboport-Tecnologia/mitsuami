//! Lists and tables: a list view (`SysListView32`) in report view, with
//! the Explorer theme, an item per row and no text of its own
//! (`LVS_OWNERDATA`: it knows only how many). The core builds each row's
//! content in a host it mounts as the row shows (a cell's, in a table);
//! the hosts are child windows of the list view, placed over their rows'
//! rectangles, and the pointer goes through them to the list view, which
//! selects, activates and scrolls its rows as its own. A list view's rows
//! are all one height, which a small image list sets: the highest host's.

use std::collections::{BTreeSet, HashMap};

use mitsuami_core::{
    ColumnData, ColumnSort, EventValue, NodeId, Point, Rect, RowKey, SelectionMode, SortOrder, UiEvent, WidgetKind,
};
use windows_core::PCWSTR;

use crate::bindings as w;
use crate::registry::{Shared, pixels, scale};
use crate::runtime::{self, comctl, wide};

const LVS_REPORT: u32 = 0x1;
const LVS_SINGLESEL: u32 = 0x4;
const LVS_SHOWSELALWAYS: u32 = 0x8;
const LVS_OWNERDATA: u32 = 0x1000;
const LVS_NOCOLUMNHEADER: u32 = 0x4000;
const LVS_EX_FULLROWSELECT: usize = 0x20;
const LVM_SETIMAGELIST: u32 = 0x1003;
const LVM_GETNEXTITEM: u32 = 0x100C;
const LVM_GETITEMRECT: u32 = 0x100E;
const LVM_ENSUREVISIBLE: u32 = 0x1013;
const LVM_SCROLL: u32 = 0x1014;
const LVM_SETCOLUMNWIDTH: u32 = 0x101E;
const LVM_GETCOLUMNWIDTH: u32 = 0x101D;
const LVM_GETHEADER: u32 = 0x101F;
const LVM_GETTOPINDEX: u32 = 0x1027;
const LVM_GETCOUNTPERPAGE: u32 = 0x1028;
const LVM_SETITEMSTATE: u32 = 0x102B;
const LVM_SETITEMCOUNT: u32 = 0x102F;
const LVM_SETEXTENDEDLISTVIEWSTYLE: u32 = 0x1036;
const LVM_GETSUBITEMRECT: u32 = 0x1038;
const LVM_INSERTCOLUMNW: u32 = 0x1061;
const LVM_DELETECOLUMN: u32 = 0x101C;
const LVNI_SELECTED: usize = 0x2;
const LVIS_SELECTED: u32 = 0x2;
const LVIS_FOCUSED: u32 = 0x1;
const LVIR_BOUNDS: i32 = 0;
const LVIR_LABEL: i32 = 2;
const LVSICF_NOSCROLL: isize = 2;
const LVCF_FMT: u32 = 0x1;
const LVCF_WIDTH: u32 = 0x2;
const LVCF_TEXT: u32 = 0x4;
const HDM_GETITEMW: u32 = 0x120B;
const HDM_SETITEMW: u32 = 0x120C;
const HDI_FORMAT: u32 = 0x4;
const HDF_SORTUP: i32 = 0x400;
const HDF_SORTDOWN: i32 = 0x200;
const WS_EX_CLIENTEDGE: u32 = 0x200;
/// The list view and its rows' windows painted together, off screen, and
/// shown at once: a scroll moves rows and their windows in one frame.
const WS_EX_COMPOSITED: u32 = 0x0200_0000;

pub(crate) const LVN_ITEMCHANGED: u32 = (-101i32) as u32;
pub(crate) const LVN_ODSTATECHANGED: u32 = (-115i32) as u32;
pub(crate) const LVN_ITEMACTIVATE: u32 = (-114i32) as u32;
pub(crate) const LVN_COLUMNCLICK: u32 = (-108i32) as u32;
pub(crate) const LVN_ENDSCROLL: u32 = (-181i32) as u32;
pub(crate) const HDN_ENDTRACKW: u32 = (-327i32) as u32;
pub(crate) const HDN_ITEMCHANGEDW: u32 = (-321i32) as u32;

/// The room a cell's content keeps from its column's edges, in points.
const CELL_INSET: f32 = 6.0;

/// The window that holds a node's in its parent: a list view's frame, or
/// the node's own window.
pub(crate) fn outer(hwnd: w::HWND) -> w::HWND {
    match crate::registry::lookup(hwnd) {
        Some((_, _, WidgetKind::List | WidgetKind::Table)) => unsafe { w::GetParent(hwnd) },
        _ => hwnd,
    }
}

/// The node's window a window in a parent is: a frame's list view, or
/// the window itself.
pub(crate) fn inner(hwnd: w::HWND) -> w::HWND {
    if crate::registry::lookup(hwnd).is_some() {
        return hwnd;
    }
    let child = unsafe { w::GetWindow(hwnd, w::GW_CHILD as u32) };
    match crate::registry::lookup(child) {
        Some((_, _, WidgetKind::List | WidgetKind::Table)) => child,
        _ => hwnd,
    }
}

/// The window under a point, as far down as it goes when it's a list
/// view: the pointer goes through its rows' windows to it
/// (`HTTRANSPARENT`), and hovers and tooltips are theirs.
pub(crate) fn under_pointer(hwnd: w::HWND, at: w::POINT) -> w::HWND {
    if !matches!(crate::registry::lookup(hwnd), Some((_, _, WidgetKind::List | WidgetKind::Table))) {
        return hwnd;
    }
    let mut under = hwnd;
    loop {
        let mut point = at;
        unsafe { _ = w::ScreenToClient(under, &mut point) };
        let child = unsafe { w::ChildWindowFromPointEx(under, point, w::CWP_SKIPINVISIBLE as u32) };
        if child.is_null() || child == under {
            return under;
        }
        under = child;
    }
}

/// A list view's frame took a size: the list view fills it.
pub(crate) fn frame_sized(frame: w::HWND) {
    let list = unsafe { w::GetWindow(frame, w::GW_CHILD as u32) };
    if list.is_null() || !matches!(crate::registry::lookup(list), Some((_, _, WidgetKind::List | WidgetKind::Table))) {
        return;
    }
    let mut r = w::RECT::default();
    unsafe {
        _ = w::GetClientRect(frame, &mut r);
        _ = w::SetWindowPos(
            list,
            std::ptr::null_mut(),
            0,
            0,
            r.right,
            r.bottom,
            (w::SWP_NOZORDER | w::SWP_NOACTIVATE) as u32,
        );
    }
}

/// A list view's frame paints: the list view's border and scroll bars,
/// which painting off screen leaves out (it paints windows' insides), go
/// in under its inside.
pub(crate) fn paint_frame(frame: w::HWND) -> bool {
    const WM_PRINT: u32 = 0x317;
    const PRF_NONCLIENT: isize = 0x2;
    let list = unsafe { w::GetWindow(frame, w::GW_CHILD as u32) };
    if list.is_null() || !matches!(crate::registry::lookup(list), Some((_, _, WidgetKind::List | WidgetKind::Table))) {
        return false;
    }
    let mut paint = w::PAINTSTRUCT::default();
    unsafe {
        let dc = w::BeginPaint(frame, &mut paint);
        w::SendMessageW(list, WM_PRINT, dc as usize, PRF_NONCLIENT);
        let ex = w::GetWindowLongPtrW(list, w::GWL_EXSTYLE) as u32;
        if ex & WS_EX_CLIENTEDGE != 0 {
            themed_edge(list, dc);
        }
        _ = w::EndPaint(frame, &paint);
    }
    true
}

/// A framed list view's edge as its theme draws it on screen, over the
/// sunken one `WM_PRINT` draws: a line in the theme's border colour, the
/// list's colour inside it.
fn themed_edge(list: w::HWND, dc: w::HDC) {
    const TMT_BORDERCOLOR: i32 = 3801;
    let class = wide("ListView");
    let mut r = w::RECT::default();
    unsafe {
        let theme = w::OpenThemeData(list, PCWSTR(class.as_ptr()));
        if theme.is_null() {
            return;
        }
        let mut color = Default::default();
        let got = w::GetThemeColor(theme, 0, 0, TMT_BORDERCOLOR, &mut color);
        _ = w::CloseThemeData(theme);
        if got.is_err() {
            return;
        }
        _ = w::GetWindowRect(list, &mut r);
        let (width, height) = (r.right - r.left, r.bottom - r.top);
        let edge = w::GetSystemMetricsForDpi(w::SM_CXEDGE, w::GetDpiForWindow(list).max(96));
        let fill = |rect: w::RECT, brush: w::HBRUSH| {
            for side in [
                w::RECT { bottom: rect.top + 1, ..rect },
                w::RECT { top: rect.bottom - 1, ..rect },
                w::RECT { right: rect.left + 1, ..rect },
                w::RECT { left: rect.right - 1, ..rect },
            ] {
                w::FillRect(dc, &side, brush);
            }
        };
        let border = w::CreateSolidBrush(color);
        fill(w::RECT { left: 0, top: 0, right: width, bottom: height }, border);
        _ = w::DeleteObject(border);
        let window = w::GetSysColorBrush(w::COLOR_WINDOW);
        for i in 1..edge {
            fill(w::RECT { left: i, top: i, right: width - i, bottom: height - i }, window);
        }
    }
}

/// A list view's frame erases to the list view's colour, which shows
/// between its rows' windows while it paints.
pub(crate) fn erase_frame(frame: w::HWND, dc: w::HDC) -> bool {
    let list = unsafe { w::GetWindow(frame, w::GW_CHILD as u32) };
    if list.is_null() || !matches!(crate::registry::lookup(list), Some((_, _, WidgetKind::List | WidgetKind::Table))) {
        return false;
    }
    let mut r = w::RECT::default();
    unsafe {
        _ = w::GetClientRect(frame, &mut r);
        w::FillRect(dc, &r, w::GetSysColorBrush(w::COLOR_WINDOW));
    }
    // And the rows' highlights, which the list view draws over: painted
    // off screen with its moved rows, the list view sometimes left them
    // out for a frame (the selection between cells flashed white).
    let Some((shared, id, _)) = crate::registry::lookup(list) else { return true };
    let Ok(mut lists) = shared.lists.try_borrow_mut() else { return true };
    let Some(list) = lists.get_mut(&id) else { return true };
    let top = unsafe { w::SendMessageW(list.hwnd as w::HWND, LVM_GETTOPINDEX, 0, 0) }.max(0) as usize;
    let page = unsafe { w::SendMessageW(list.hwnd as w::HWND, LVM_GETCOUNTPERPAGE, 0, 0) }.max(0) as usize;
    for index in top..(top + page + 1).min(list.rows.len()) {
        paint_row(list, index, frame, dc, &r);
    }
    true
}

/// A list's or table's state, which its parent's procedure needs.
pub(crate) struct List {
    pub hwnd: isize,
    pub kind: WidgetKind,
    pub rows: Vec<RowKey>,
    pub index: HashMap<RowKey, usize>,
    pub shown: BTreeSet<RowKey>,
    pub selected: Vec<RowKey>,
    pub mode: SelectionMode,
    /// The rows' height as the list view shows them, in pixels, and the
    /// one asked of it.
    pub row_height: i32,
    pub wanted: i32,
    pub estimate: Option<f32>,
    /// Each row's hosts: the row's, or its cells', with their sizes in
    /// points.
    pub hosts: HashMap<RowKey, Vec<Host>>,
    /// Where each host was last put (`None`: hidden), so only moves move.
    pub placed: HashMap<isize, Option<Placed>>,
    pub columns: Vec<ColumnData>,
    pub widths: Vec<f32>,
    pub sort: Option<ColumnSort>,
    pub natural: f32,
    pub row_width: f32,
    /// The table's width the columns were last shared out for, in pixels.
    pub table_width: i32,
    /// Each row's height without the cells that fill it, as reported.
    pub bare: HashMap<RowKey, f32>,
    pub offset: Point,
    /// While the core changes it: its notifications aren't the user's.
    pub muted: bool,
    /// The user's change is to be reported from the message loop: a click
    /// is several notifications (the old row cleared, then the new one
    /// set), and the core hears only where they end.
    pub report_posted: bool,
    pub images: isize,
    /// A scroll jumped past the rows built: the rows in view are built,
    /// the rest wait for the list view's timer.
    pub jumped: bool,
    /// The row under the pointer, as its hosts last drew it (-1: none).
    pub hot: isize,
    /// The list view's theme (`Explorer::ListView`), which the hosts draw
    /// their rows' highlight from.
    pub theme: isize,
}

/// A host's place in the list view: x, y, width and height, in pixels.
pub(crate) type Placed = (i32, i32, i32, i32);

#[derive(Clone, Copy, Debug)]
pub(crate) struct Host {
    pub id: NodeId,
    pub hwnd: isize,
    pub column: Option<usize>,
    pub width: f32,
    pub height: f32,
}

/// A list view, out of any tree for now, in its frame: a window of its
/// own that paints it and its rows' windows together, off screen, and
/// shows them at once (`WS_EX_COMPOSITED`), so a scroll moves rows and
/// their windows in one frame. On the list view itself that style loses
/// parts of its header; the frame places, shows and holds it in its
/// parent, and the list view fills it.
pub(crate) fn create(shared: &Shared, id: NodeId, kind: WidgetKind) -> w::HWND {
    let frame_class = wide(runtime::HOST_CLASS);
    let frame = unsafe {
        w::CreateWindowExW(
            WS_EX_COMPOSITED,
            PCWSTR(frame_class.as_ptr()),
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
    let class = wide("SysListView32");
    let header = if kind == WidgetKind::Table { 0 } else { LVS_NOCOLUMNHEADER };
    let hwnd = unsafe {
        w::CreateWindowExW(
            0,
            PCWSTR(class.as_ptr()),
            PCWSTR::null(),
            (w::WS_CHILD | w::WS_VISIBLE | w::WS_CLIPSIBLINGS | w::WS_CLIPCHILDREN | w::WS_TABSTOP) as u32
                | LVS_REPORT
                | LVS_OWNERDATA
                | LVS_SHOWSELALWAYS
                | LVS_SINGLESEL
                | header,
            0,
            0,
            0,
            0,
            frame,
            std::ptr::null_mut(),
            runtime::module(),
            std::ptr::null(),
        )
    };
    unsafe {
        let explorer = wide("Explorer");
        _ = w::SetWindowTheme(hwnd, PCWSTR(explorer.as_ptr()), PCWSTR::null());
        let ex = LVS_EX_FULLROWSELECT;
        w::SendMessageW(hwnd, LVM_SETEXTENDEDLISTVIEWSTYLE, ex, ex as isize);
    }
    if kind == WidgetKind::List {
        insert_column(hwnd, 0, "", 100);
    }
    shared.lists.borrow_mut().insert(
        id,
        List {
            hwnd: hwnd as isize,
            kind,
            rows: Vec::new(),
            index: HashMap::new(),
            shown: BTreeSet::new(),
            selected: Vec::new(),
            mode: SelectionMode::None,
            row_height: 0,
            wanted: 0,
            estimate: None,
            hosts: HashMap::new(),
            placed: HashMap::new(),
            columns: Vec::new(),
            widths: Vec::new(),
            sort: None,
            natural: -1.0,
            row_width: -1.0,
            table_width: 0,
            bare: HashMap::new(),
            offset: Point::ZERO,
            muted: false,
            report_posted: false,
            images: 0,
            jumped: false,
            hot: -1,
            theme: 0,
        },
    );
    hwnd
}

fn insert_column(hwnd: w::HWND, at: usize, title: &str, width: i32) {
    let text = wide(title);
    let column = w::LVCOLUMNW {
        mask: LVCF_TEXT | LVCF_WIDTH | LVCF_FMT,
        cx: width,
        pszText: windows_core::PWSTR(text.as_ptr() as *mut u16),
        ..Default::default()
    };
    unsafe { w::SendMessageW(hwnd, LVM_INSERTCOLUMNW, at, &column as *const w::LVCOLUMNW as isize) };
}

pub(crate) fn forget(shared: &Shared, id: NodeId) {
    let Some(list) = shared.lists.borrow_mut().remove(&id) else { return };
    if list.theme != 0 {
        unsafe { _ = w::CloseThemeData(list.theme as w::HTHEME) };
    }
    if list.images != 0
        && let Some(destroy) = comctl(c"ImageList_Destroy")
    {
        let destroy: unsafe extern "system" fn(isize) -> i32 = unsafe { std::mem::transmute(destroy) };
        unsafe { destroy(list.images) };
    }
}

/// The rows' keys: the list view's count, the selection kept where it
/// still has rows, and the rows shown again.
pub(crate) fn set_rows(shared: &Shared, id: NodeId, rows: &[RowKey]) {
    let gone = {
        let mut lists = shared.lists.borrow_mut();
        let Some(list) = lists.get_mut(&id) else { return };
        list.rows = rows.to_vec();
        list.index = rows.iter().enumerate().map(|(i, k)| (*k, i)).collect();
        list.hosts.retain(|key, _| list.index.contains_key(key));
        let kept: std::collections::HashSet<isize> = list.hosts.values().flatten().map(|h| h.hwnd).collect();
        list.placed.retain(|hwnd, _| kept.contains(hwnd));
        unsafe { w::SendMessageW(list.hwnd as w::HWND, LVM_SETITEMCOUNT, rows.len(), LVSICF_NOSCROLL) };
        let kept: Vec<RowKey> = list.selected.iter().copied().filter(|k| list.index.contains_key(k)).collect();
        let gone = kept != list.selected;
        let keep = kept.clone();
        list.selected = kept;
        show_selection(list, &keep);
        gone.then_some(keep)
    };
    if let Some(selected) = gone {
        shared.emit(id, UiEvent::Changed(EventValue::Rows(selected)));
    }
    refresh_soon(shared, id);
}

/// A change in one place, `remove` rows from `at` replaced by `insert`.
/// An owner-data list view has no rows of its own to insert or delete,
/// only their count: the rows are set as they are after it, which keeps
/// the hosts of the rows that stay.
pub(crate) fn splice_rows(shared: &Shared, id: NodeId, at: usize, remove: usize, insert: &[RowKey]) {
    let Some(mut rows) = shared.lists.borrow().get(&id).map(|list| list.rows.clone()) else { return };
    let at = at.min(rows.len());
    let end = (at + remove).min(rows.len());
    rows.splice(at..end, insert.iter().copied());
    set_rows(shared, id, &rows);
}

pub(crate) fn set_selected(shared: &Shared, id: NodeId, selected: &[RowKey]) {
    let mut lists = shared.lists.borrow_mut();
    let Some(list) = lists.get_mut(&id) else { return };
    list.selected = selected.iter().copied().filter(|k| list.index.contains_key(k)).collect();
    let keep = list.selected.clone();
    show_selection(list, &keep);
}

/// Shows these rows selected, without reporting it.
fn show_selection(list: &mut List, selected: &[RowKey]) {
    let hwnd = list.hwnd as w::HWND;
    list.muted = true;
    let clear = w::LVITEMW { stateMask: LVIS_SELECTED, state: 0, ..Default::default() };
    unsafe { w::SendMessageW(hwnd, LVM_SETITEMSTATE, usize::MAX, &clear as *const w::LVITEMW as isize) };
    for (i, key) in selected.iter().enumerate() {
        if let Some(index) = list.index.get(key) {
            // The first is the focused item too, which the keys move from.
            let focused = if i == 0 { LVIS_FOCUSED } else { 0 };
            let item =
                w::LVITEMW { stateMask: LVIS_SELECTED | focused, state: LVIS_SELECTED | focused, ..Default::default() };
            unsafe { w::SendMessageW(hwnd, LVM_SETITEMSTATE, *index, &item as *const w::LVITEMW as isize) };
        }
    }
    list.muted = false;
}

pub(crate) fn set_mode(shared: &Shared, id: NodeId, mode: SelectionMode) {
    let dropped = {
        let mut lists = shared.lists.borrow_mut();
        let Some(list) = lists.get_mut(&id) else { return };
        list.mode = mode;
        let single = mode != SelectionMode::Multiple;
        crate::backend::set_style(list.hwnd as w::HWND, LVS_SINGLESEL, if single { LVS_SINGLESEL } else { 0 });
        // What the new mode can't hold goes.
        let keep: Vec<RowKey> = match mode {
            SelectionMode::None => Vec::new(),
            SelectionMode::Single => list.selected.iter().take(1).copied().collect(),
            SelectionMode::Multiple => list.selected.clone(),
        };
        let dropped = keep != list.selected;
        list.selected = keep.clone();
        show_selection(list, &keep);
        dropped.then_some(keep)
    };
    if let Some(keep) = dropped {
        shared.emit(id, UiEvent::Changed(EventValue::Rows(keep)));
    }
}

pub(crate) fn set_estimate(shared: &Shared, id: NodeId, estimate: f32) {
    if let Some(list) = shared.lists.borrow_mut().get_mut(&id) {
        list.estimate = Some(estimate);
    }
    refresh_soon(shared, id);
}

pub(crate) fn set_framed(shared: &Shared, id: NodeId, framed: bool) {
    let Some(hwnd) = shared.lists.borrow().get(&id).map(|l| l.hwnd as w::HWND) else { return };
    unsafe {
        let ex = w::GetWindowLongPtrW(hwnd, w::GWL_EXSTYLE) as u32;
        let ex = if framed { ex | WS_EX_CLIENTEDGE } else { ex & !WS_EX_CLIENTEDGE };
        w::SetWindowLongPtrW(hwnd, w::GWL_EXSTYLE, ex as isize);
        _ = w::SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            0,
            0,
            0,
            0,
            (w::SWP_NOMOVE | w::SWP_NOSIZE | w::SWP_NOZORDER | w::SWP_NOACTIVATE | w::SWP_FRAMECHANGED) as u32,
        );
    }
}

/// A table's columns: its header's, with their titles and widths.
pub(crate) fn set_columns(shared: &Shared, id: NodeId, columns: &[ColumnData]) {
    {
        let mut lists = shared.lists.borrow_mut();
        let Some(list) = lists.get_mut(&id) else { return };
        let hwnd = list.hwnd as w::HWND;
        for i in (0..list.columns.len()).rev() {
            unsafe { w::SendMessageW(hwnd, LVM_DELETECOLUMN, i, 0) };
        }
        let s = scale(hwnd);
        for (i, column) in columns.iter().enumerate() {
            insert_column(hwnd, i, &column.title, pixels(column.width.unwrap_or(100.0), s));
        }
        list.columns = columns.to_vec();
        list.widths.clear();
        let sort = list.sort;
        show_sort(list, sort);
    }
    refresh_soon(shared, id);
}

pub(crate) fn set_sort(shared: &Shared, id: NodeId, sort: Option<ColumnSort>) {
    if let Some(list) = shared.lists.borrow_mut().get_mut(&id) {
        list.sort = sort;
        show_sort(list, sort);
    }
}

/// The header's arrow on the column sorted by.
fn show_sort(list: &List, sort: Option<ColumnSort>) {
    let header = unsafe { w::SendMessageW(list.hwnd as w::HWND, LVM_GETHEADER, 0, 0) } as w::HWND;
    if header.is_null() {
        return;
    }
    for i in 0..list.columns.len() {
        let mut item = w::HDITEMW { mask: HDI_FORMAT, ..Default::default() };
        unsafe { w::SendMessageW(header, HDM_GETITEMW, i, &mut item as *mut w::HDITEMW as isize) };
        item.fmt &= !(HDF_SORTUP | HDF_SORTDOWN);
        match sort {
            Some(s) if s.column == i && s.order == SortOrder::Ascending => item.fmt |= HDF_SORTUP,
            Some(s) if s.column == i => item.fmt |= HDF_SORTDOWN,
            _ => {}
        }
        unsafe { w::SendMessageW(header, HDM_SETITEMW, i, &item as *const w::HDITEMW as isize) };
    }
}

/// A row's or cell's host came in, or went.
pub(crate) fn add_host(shared: &Shared, id: NodeId, host: Host, row: RowKey) {
    if let Some(list) = shared.lists.borrow_mut().get_mut(&id) {
        let hosts = list.hosts.entry(row).or_default();
        hosts.retain(|h| h.id != host.id);
        hosts.push(host);
    }
    refresh_soon(shared, id);
}

pub(crate) fn remove_host(shared: &Shared, id: NodeId, host: NodeId) {
    if let Some(list) = shared.lists.borrow_mut().get_mut(&id) {
        let mut gone = Vec::new();
        for hosts in list.hosts.values_mut() {
            hosts.retain(|h| {
                let keep = h.id != host;
                if !keep {
                    gone.push(h.hwnd);
                }
                keep
            });
        }
        for hwnd in gone {
            list.placed.remove(&hwnd);
        }
    }
}

/// A host's size, from its frame.
pub(crate) fn size_host(shared: &Shared, id: NodeId, host: NodeId, width: f32, height: f32) {
    if let Some(list) = shared.lists.borrow_mut().get_mut(&id) {
        for h in list.hosts.values_mut().flatten().filter(|h| h.id == host) {
            h.width = width;
            h.height = height;
        }
    }
    refresh_soon(shared, id);
}

/// A refresh at the end of the batch under way: hosts come and are sized
/// one by one, and a table's are many.
pub(crate) fn refresh_soon(shared: &Shared, id: NodeId) {
    shared.lists_pending.borrow_mut().insert(id);
}

/// How many commands a batch has before the lists' frames stop drawing
/// while it's applied.
pub(crate) const FREEZE_AT: usize = 32;

/// The shown lists' frames stop drawing (`WM_SETREDRAW`, which hides them
/// from painting): windows created, moved and destroyed in them then cost
/// a tenth (scrolling to new rows replaces hundreds of a table's cells).
pub(crate) fn freeze(shared: &Shared) -> Vec<isize> {
    const WM_SETREDRAW: u32 = 0xB;
    let frames: Vec<isize> = shared
        .lists
        .borrow()
        .values()
        .map(|l| unsafe { w::GetParent(l.hwnd as w::HWND) })
        .filter(|f| unsafe { w::IsWindowVisible(*f) }.as_bool())
        .map(|f| f as isize)
        .collect();
    for frame in &frames {
        unsafe { w::SendMessageW(*frame as w::HWND, WM_SETREDRAW, 0, 0) };
    }
    frames
}

/// The frames draw again, all of them once.
pub(crate) fn thaw(frames: &[isize]) {
    const WM_SETREDRAW: u32 = 0xB;
    const RDW_FRAME: u32 = 0x400;
    for frame in frames {
        let frame = *frame as w::HWND;
        if !unsafe { w::IsWindow(frame) }.as_bool() {
            continue;
        }
        unsafe {
            w::SendMessageW(frame, WM_SETREDRAW, 1, 0);
            _ = w::RedrawWindow(
                frame,
                std::ptr::null(),
                std::ptr::null_mut(),
                (w::RDW_INVALIDATE | w::RDW_ERASE | w::RDW_ALLCHILDREN) as u32 | RDW_FRAME,
            );
        }
    }
}

/// The lists the batch changed, refreshed.
pub(crate) fn flush(shared: &Shared) {
    let pending = std::mem::take(&mut *shared.lists_pending.borrow_mut());
    for id in pending {
        refresh(shared, id);
    }
}

/// The list view's timer for the rows a scroll brought into view.
const ROWS_TIMER: usize = 0x6D69;
/// How long a scroll rests before its rows are asked for, in
/// milliseconds: a flick asks for the rows where it stops, not for every
/// notch on the way, each of which the core builds.
const ROWS_DELAY: u32 = 50;

/// What a refresh does with the rows shown.
#[derive(Clone, Copy, PartialEq)]
enum Rows {
    /// Leaves them: a scroll under way.
    Keep,
    /// The rows around the view, but after a jump only those in view.
    Update,
    /// All the rows around the view: the list view's timer.
    Rested,
}

/// The user scrolled: the rows built go to their places now, the rows
/// shown change once the scroll rests.
pub(crate) fn scrolled(shared: &Shared, id: NodeId) {
    refresh_with(shared, id, Rows::Keep);
    if let Some(hwnd) = shared.lists.try_borrow().ok().and_then(|l| Some(l.get(&id)?.hwnd)) {
        unsafe { w::SetTimer(hwnd as w::HWND, ROWS_TIMER, ROWS_DELAY, None) };
    }
}

/// A list view's timer: the rows of a scroll that rested.
pub(crate) fn timer(shared: &Shared, id: NodeId, hwnd: w::HWND, timer: usize) -> bool {
    if timer != ROWS_TIMER {
        return false;
    }
    unsafe { _ = w::KillTimer(hwnd, ROWS_TIMER) };
    refresh_with(shared, id, Rows::Rested);
    // A timer isn't input, after which the loop ticks: the core gets the
    // rows' events on a tick of their own.
    runtime::schedule_tick();
    true
}

/// The rows' height, the columns' widths, the rows shown and the hosts'
/// places, reporting what changed: after rows, hosts or sizes change, and
/// after a scroll.
pub(crate) fn refresh(shared: &Shared, id: NodeId) {
    refresh_with(shared, id, Rows::Update);
}

fn refresh_with(shared: &Shared, id: NodeId, rows: Rows) {
    // The list view notifies as it's changed, from inside our own calls:
    // a refresh asked for then runs once the one under way is done.
    for _ in 0..4 {
        let Ok(mut lists) = shared.lists.try_borrow_mut() else {
            shared.lists_again.borrow_mut().insert(id);
            return;
        };
        let Some(list) = lists.get_mut(&id) else { return };
        let mut more = false;
        let events = refresh_list(list, rows, &mut more);
        if more {
            unsafe { w::SetTimer(list.hwnd as w::HWND, ROWS_TIMER, 1, None) };
        }
        drop(lists);
        for event in events {
            shared.emit(id, event);
        }
        if !shared.lists_again.borrow_mut().remove(&id) {
            return;
        }
    }
}

fn refresh_list(list: &mut List, rows: Rows, more: &mut bool) -> Vec<UiEvent> {
    let mut events = Vec::new();
    {
        let hwnd = list.hwnd as w::HWND;
        let s = scale(hwnd);
        size_rows(list, s);
        if list.kind == WidgetKind::Table {
            size_columns(list, s, &mut events);
        } else {
            // One column, as wide as the rows.
            let mut client = w::RECT::default();
            unsafe {
                _ = w::GetClientRect(hwnd, &mut client);
                w::SendMessageW(hwnd, LVM_SETCOLUMNWIDTH, 0, client.right as isize);
            }
            let width = client.right as f32 / s;
            if client.right > 0 && width != list.row_width {
                list.row_width = width;
                events.push(UiEvent::RowWidth(width));
            }
        }
        // The rows in view, and a page either side, so a little scrolling
        // doesn't mount and drop rows.
        let top = unsafe { w::SendMessageW(hwnd, LVM_GETTOPINDEX, 0, 0) }.max(0) as usize;
        let page = unsafe { w::SendMessageW(hwnd, LVM_GETCOUNTPERPAGE, 0, 0) }.max(0) as usize;
        if rows != Rows::Keep {
            let range = |start: usize, end: usize| -> BTreeSet<RowKey> {
                list.rows.get(start..end.min(list.rows.len())).unwrap_or_default().iter().copied().collect()
            };
            let shown: BTreeSet<RowKey> = if visible_size(hwnd) {
                let around = range(top.saturating_sub(page + 1), top + page * 2 + 2);
                let in_view = range(top, top + page + 1);
                let jump = !in_view.is_subset(&list.shown) && around.difference(&list.shown).count() > in_view.len();
                if rows == Rows::Rested && list.jumped && !jump {
                    list.jumped = false;
                    around
                } else if jump || list.jumped {
                    // A jump past the rows built: the rows in view first,
                    // which paint before the rows out of view are let go
                    // and the page either side is built, on the timer.
                    if !list.jumped {
                        list.jumped = true;
                        *more = true;
                    }
                    in_view.union(&list.shown).copied().collect()
                } else {
                    around
                }
            } else {
                BTreeSet::new()
            };
            for row in list.shown.difference(&shown) {
                events.push(UiEvent::RowHidden(*row));
            }
            for row in shown.difference(&list.shown) {
                events.push(UiEvent::RowShown(*row));
            }
            list.shown = shown;
        }
        // Rows with cells that fill them: their height without those.
        if list.columns.iter().any(|c| c.fills_row) {
            let height = list.row_height as f32 / s;
            list.bare.retain(|key, _| list.shown.contains(key));
            for key in &list.shown {
                if list.bare.insert(*key, height) != Some(height) {
                    events.push(UiEvent::RowHeight(*key, height));
                }
            }
        }
        place_hosts(list, s);
        let offset = Point::new(0.0, (top as i32 * list.row_height) as f32 / s);
        if offset != list.offset {
            list.offset = offset;
            events.push(UiEvent::Scrolled(offset));
        }
        let header = header_height(list) as f32 / s;
        let natural = header + list.rows.len() as f32 * list.row_height as f32 / s;
        if natural != list.natural {
            list.natural = natural;
            events.push(UiEvent::Remeasure);
        }
    }
    events
}

fn visible_size(hwnd: w::HWND) -> bool {
    let mut client = w::RECT::default();
    unsafe { _ = w::GetClientRect(hwnd, &mut client) };
    client.right > 0 && client.bottom > 0
}

/// The rows' one height: the highest host's, else the app's estimate,
/// else two lines of the font. An image list that high sets it; the list
/// view may pad it (the Explorer theme's report view does), so it's made
/// again for what the list view shows.
fn size_rows(list: &mut List, s: f32) {
    // Cells that fill their rows take the row's height: they don't make it.
    let fills = |h: &&Host| h.column.and_then(|c| list.columns.get(c)).is_some_and(|c| c.fills_row);
    let highest = list.hosts.values().flatten().filter(|h| !fills(h)).map(|h| h.height).fold(0.0f32, f32::max);
    let points = if highest > 0.0 {
        highest
    } else {
        list.estimate.unwrap_or_else(|| (crate::backend::body_font_size() * 2.0).round())
    };
    let target = pixels(points, s).max(1);
    if target == list.wanted {
        return;
    }
    list.wanted = target;
    set_images(list, target);
    if let Some(shown) = item_height(list.hwnd as w::HWND)
        && shown != target
        && target - (shown - target) > 0
    {
        set_images(list, target - (shown - target));
    }
    list.row_height = item_height(list.hwnd as w::HWND).unwrap_or(target);
}

/// The height the list view gives its items, with one to ask.
fn item_height(hwnd: w::HWND) -> Option<i32> {
    let mut r = w::RECT { left: LVIR_BOUNDS, ..Default::default() };
    let got = unsafe { w::SendMessageW(hwnd, LVM_GETITEMRECT, 0, &mut r as *mut w::RECT as isize) };
    (got != 0 && r.bottom > r.top).then_some(r.bottom - r.top)
}

fn set_images(list: &mut List, height: i32) {
    let (Some(create), Some(destroy)) = (comctl(c"ImageList_Create"), comctl(c"ImageList_Destroy")) else { return };
    let create: unsafe extern "system" fn(i32, i32, u32, i32, i32) -> isize = unsafe { std::mem::transmute(create) };
    let destroy: unsafe extern "system" fn(isize) -> i32 = unsafe { std::mem::transmute(destroy) };
    const ILC_COLOR32: u32 = 0x20;
    const LVSIL_SMALL: usize = 1;
    unsafe {
        let images = create(1, height, ILC_COLOR32, 0, 1);
        w::SendMessageW(list.hwnd as w::HWND, LVM_SETIMAGELIST, LVSIL_SMALL, images);
        if list.images != 0 {
            destroy(list.images);
        }
        list.images = images;
    }
}

/// A table's columns: their widths now (the user's, as the header has
/// them), the room left shared by those that expand, reported as the
/// widths their cells get.
fn size_columns(list: &mut List, s: f32, events: &mut Vec<UiEvent>) {
    let hwnd = list.hwnd as w::HWND;
    let mut client = w::RECT::default();
    unsafe { _ = w::GetClientRect(hwnd, &mut client) };
    if client.right > 0 && (list.widths.is_empty() || client.right != list.table_width) {
        // The columns that expand share the room the others leave: those
        // keep the width they have (the app's at first, then the user's).
        let first = list.widths.is_empty();
        let width_of = |i: usize, c: &ColumnData| {
            if first {
                pixels(c.width.unwrap_or(100.0), s)
            } else {
                unsafe { w::SendMessageW(hwnd, LVM_GETCOLUMNWIDTH, i, 0) as i32 }
            }
        };
        let fixed: i32 = list.columns.iter().enumerate().filter(|(_, c)| !c.expand).map(|(i, c)| width_of(i, c)).sum();
        let expanding = list.columns.iter().filter(|c| c.expand).count() as i32;
        let share = if expanding > 0 { ((client.right - fixed) / expanding).max(pixels(40.0, s)) } else { 0 };
        for (i, column) in list.columns.iter().enumerate() {
            let width = if column.expand { share } else { width_of(i, column) };
            unsafe { w::SendMessageW(hwnd, LVM_SETCOLUMNWIDTH, i, width as isize) };
        }
        list.table_width = client.right;
    }
    let widths: Vec<f32> = (0..list.columns.len())
        .map(|i| unsafe { w::SendMessageW(hwnd, LVM_GETCOLUMNWIDTH, i, 0) } as f32 / s)
        .collect();
    if widths != list.widths && client.right > 0 {
        list.widths = widths.clone();
        let cells = widths.iter().zip(&list.columns).map(|(w, c)| if c.fills_row { *w } else { w - CELL_INSET * 2.0 });
        events.push(UiEvent::ColumnWidths(cells.collect()));
    }
}

fn header_height(list: &List) -> i32 {
    if list.kind != WidgetKind::Table {
        return 0;
    }
    let header = unsafe { w::SendMessageW(list.hwnd as w::HWND, LVM_GETHEADER, 0, 0) } as w::HWND;
    let mut r = w::RECT::default();
    unsafe { _ = w::GetWindowRect(header, &mut r) };
    r.bottom - r.top
}

/// Each shown row's hosts over its rectangle, the others out of sight: in
/// one deferred move, of the hosts that moved.
fn place_hosts(list: &mut List, s: f32) {
    let hwnd = list.hwnd as w::HWND;
    let mut moves: Vec<(w::HWND, Option<Placed>)> = Vec::new();
    for (key, hosts) in &list.hosts {
        let index = list.index.get(key).copied();
        for host in hosts {
            let child = host.hwnd as w::HWND;
            let Some(index) = index.filter(|_| list.shown.contains(key)) else {
                moves.push((child, None));
                continue;
            };
            let mut r = w::RECT { left: LVIR_BOUNDS, ..Default::default() };
            match host.column {
                Some(column) if column > 0 => {
                    r.top = column as i32;
                    r.left = LVIR_LABEL;
                    unsafe { w::SendMessageW(hwnd, LVM_GETSUBITEMRECT, index, &mut r as *mut w::RECT as isize) };
                }
                Some(_) => {
                    // The first column's rectangle is its subitem 0's.
                    r.top = 0;
                    r.left = LVIR_BOUNDS;
                    unsafe { w::SendMessageW(hwnd, LVM_GETSUBITEMRECT, index, &mut r as *mut w::RECT as isize) };
                    let width = unsafe { w::SendMessageW(hwnd, LVM_GETCOLUMNWIDTH, 0, 0) } as i32;
                    r.right = r.left + width;
                }
                None => unsafe {
                    w::SendMessageW(hwnd, LVM_GETITEMRECT, index, &mut r as *mut w::RECT as isize);
                },
            }
            let fills = host.column.and_then(|c| list.columns.get(c)).is_some_and(|c| c.fills_row);
            let inset = if host.column.is_some() && !fills { pixels(CELL_INSET, s) } else { 0 };
            let (width, height) = (pixels(host.width, s), pixels(host.height, s));
            let y = r.top + ((r.bottom - r.top) - height) / 2;
            moves.push((child, Some((r.left + inset, if fills { r.top } else { y }, width, height))));
        }
    }
    let moves: Vec<_> =
        moves.into_iter().filter(|(child, to)| list.placed.insert(*child as isize, *to) != Some(*to)).collect();
    if moves.is_empty() {
        return;
    }
    unsafe {
        let mut defer = w::BeginDeferWindowPos(moves.len() as i32);
        for (child, to) in &moves {
            if defer.is_null() {
                break;
            }
            defer = match to {
                Some((x, y, width, height)) => w::DeferWindowPos(
                    defer,
                    *child,
                    std::ptr::null_mut(),
                    *x,
                    *y,
                    *width,
                    *height,
                    (w::SWP_NOZORDER | w::SWP_NOACTIVATE | w::SWP_SHOWWINDOW) as u32,
                ),
                None => w::DeferWindowPos(
                    defer,
                    *child,
                    std::ptr::null_mut(),
                    0,
                    0,
                    0,
                    0,
                    (w::SWP_NOMOVE | w::SWP_NOSIZE | w::SWP_NOZORDER | w::SWP_NOACTIVATE | w::SWP_HIDEWINDOW) as u32,
                ),
            };
        }
        if !defer.is_null() {
            _ = w::EndDeferWindowPos(defer);
        }
    }
}

/// Where a host is, for `native_state`: its row's rectangle in the list's
/// content, unscrolled, a table's below its header.
pub(crate) fn host_frame(shared: &Shared, id: NodeId, host: NodeId) -> Option<Rect> {
    let lists = shared.lists.borrow();
    let list = lists.get(&id)?;
    let (key, found) = list.hosts.iter().find_map(|(k, hs)| hs.iter().find(|h| h.id == host).map(|h| (*k, *h)))?;
    let index = *list.index.get(&key)?;
    let s = scale(list.hwnd as w::HWND);
    let row_height = list.row_height as f32 / s;
    let header = header_height(list) as f32 / s;
    let top = header + index as f32 * row_height;
    // Centred in the row, as it's placed: rows are all one height.
    let centred = top + ((row_height - found.height) / 2.0 * s).trunc() / s;
    Some(match found.column {
        None => Rect::new(0.0, centred, found.width, found.height),
        Some(column) => {
            let fills = list.columns.get(column).is_some_and(|c| c.fills_row);
            let x: f32 = list.widths.iter().take(column).sum::<f32>() + if fills { 0.0 } else { CELL_INSET };
            let y = if fills { top } else { centred };
            Rect::new(x, y, found.width, found.height)
        }
    })
}

/// The column a table is sorted by, as its header shows.
pub(crate) fn sort_of(shared: &Shared, id: NodeId) -> Option<Option<ColumnSort>> {
    shared.lists.borrow().get(&id).filter(|l| l.kind == WidgetKind::Table).map(|l| l.sort)
}

/// What a list shows, for `native_state`.
pub(crate) fn state(shared: &Shared, id: NodeId) -> Option<(Vec<RowKey>, Vec<RowKey>, SelectionMode, Point)> {
    let lists = shared.lists.borrow();
    let list = lists.get(&id)?;
    Some((list.rows.clone(), selection(list), list.mode, list.offset))
}

/// The rows the list view shows selected.
fn selection(list: &List) -> Vec<RowKey> {
    let hwnd = list.hwnd as w::HWND;
    let mut selected = Vec::new();
    let mut at = -1isize;
    loop {
        at = unsafe { w::SendMessageW(hwnd, LVM_GETNEXTITEM, at as usize, LVNI_SELECTED as isize) };
        if at < 0 {
            break;
        }
        if let Some(key) = list.rows.get(at as usize) {
            selected.push(*key);
        }
    }
    selected
}

/// The user's selection, where the notifications posting this left it.
fn report_selection(shared: &Shared, id: NodeId) {
    let selected = {
        let mut lists = shared.lists.borrow_mut();
        let Some(list) = lists.get_mut(&id) else { return };
        if !std::mem::replace(&mut list.report_posted, false) {
            return;
        }
        list.selected.clone()
    };
    shared.emit(id, UiEvent::Changed(EventValue::Rows(selected)));
}

/// The list's own notifications, to its parent.
pub(crate) fn notified(shared: &Shared, list_hwnd: w::HWND, code: u32, lparam: w::LPARAM) -> bool {
    let Some((rc, id, kind)) = crate::registry::lookup(list_hwnd) else { return false };
    if !matches!(kind, WidgetKind::List | WidgetKind::Table) {
        return false;
    }
    match code {
        LVN_ITEMCHANGED | LVN_ODSTATECHANGED => {
            // The rows whose highlight changed draw it, the core's changes
            // too.
            if let Ok(lists) = shared.lists.try_borrow()
                && let Some(list) = lists.get(&id)
            {
                if code == LVN_ITEMCHANGED {
                    let view = unsafe { &*(lparam as *const w::NMLISTVIEW) };
                    if view.iItem < 0 {
                        repaint_rows(list, 0..list.rows.len());
                    } else {
                        repaint_rows(list, view.iItem as usize..view.iItem as usize + 1);
                    }
                } else {
                    let range = unsafe { &*(lparam as *const NmOdStateChange) };
                    repaint_rows(list, range.from.max(0) as usize..(range.to.max(-1) + 1) as usize);
                }
            }
            let post = {
                // Busy: it's the backend's own change.
                let Ok(mut lists) = shared.lists.try_borrow_mut() else { return true };
                let Some(list) = lists.get_mut(&id) else { return true };
                if list.muted {
                    return true;
                }
                let now = selection(list);
                // A list that selects nothing keeps nothing.
                if list.mode == SelectionMode::None && !now.is_empty() {
                    let none: Vec<RowKey> = Vec::new();
                    show_selection(list, &none);
                    return true;
                }
                // Reported once the click's notifications are over: the
                // empty selection between them, reported, had the core
                // answer it (an app selecting its first row) and its
                // answer replace the row the user clicked.
                now != list.selected && {
                    list.selected = now;
                    !std::mem::replace(&mut list.report_posted, true)
                }
            };
            if post {
                crate::runtime::later(move || report_selection(&rc, id));
            }
            refresh(shared, id);
        }
        // A double-click or Return on a row.
        LVN_ITEMACTIVATE => {
            let activate = unsafe { &*(lparam as *const w::NMITEMACTIVATE) };
            let key =
                shared.lists.try_borrow().ok().and_then(|l| l.get(&id)?.rows.get(activate.iItem as usize).copied());
            if let Some(key) = key {
                shared.emit(id, UiEvent::RowActivated(key));
            }
        }
        LVN_ENDSCROLL => scrolled(shared, id),
        // A sortable column's header: that column the other way round, or
        // another ascending.
        LVN_COLUMNCLICK => {
            let view = unsafe { &*(lparam as *const w::NMLISTVIEW) };
            press_header(shared, id, view.iSubItem as usize);
        }
        _ => return false,
    }
    true
}

/// Sorts by a column as a click on its header does, and reports it.
pub(crate) fn press_header(shared: &Shared, id: NodeId, column: usize) -> bool {
    let sort = {
        let mut lists = shared.lists.borrow_mut();
        let Some(list) = lists.get_mut(&id) else { return false };
        if !list.columns.get(column).is_some_and(|c| c.sortable) {
            return false;
        }
        let order = match list.sort {
            Some(s) if s.column == column => s.order.reversed(),
            _ => SortOrder::Ascending,
        };
        let sort = ColumnSort { column, order };
        list.sort = Some(sort);
        show_sort(list, Some(sort));
        sort
    };
    shared.emit(id, UiEvent::Changed(EventValue::Sort(sort)));
    true
}

/// Selects one row as a screen reader does, and reports it.
pub(crate) fn select_row(shared: &Shared, id: NodeId, row: RowKey, add: bool) -> bool {
    let changed = {
        let mut lists = shared.lists.borrow_mut();
        let Some(list) = lists.get_mut(&id) else { return false };
        if list.mode == SelectionMode::None || (add && list.mode != SelectionMode::Multiple) {
            return false;
        }
        let Some(index) = list.index.get(&row).copied() else { return false };
        // Added, as a Ctrl click adds it: the rows selected stay.
        let selected = match add {
            true if list.selected.contains(&row) => list.selected.clone(),
            true => list.selected.iter().copied().chain([row]).collect(),
            false => vec![row],
        };
        show_selection(list, &selected);
        let focus = w::LVITEMW { stateMask: LVIS_FOCUSED, state: LVIS_FOCUSED, ..Default::default() };
        unsafe { w::SendMessageW(list.hwnd as w::HWND, LVM_SETITEMSTATE, index, &focus as *const w::LVITEMW as isize) };
        (list.selected != selected).then(|| {
            list.selected = selected.clone();
            selected
        })
    };
    if let Some(selected) = changed {
        shared.emit(id, UiEvent::Changed(EventValue::Rows(selected)));
    }
    true
}

/// Scrolls so the row shows, as the list view's own does.
pub(crate) fn reveal(shared: &Shared, id: NodeId, row: RowKey) {
    let target = shared.lists.borrow().get(&id).and_then(|l| Some((l.hwnd, *l.index.get(&row)?)));
    if let Some((hwnd, index)) = target {
        unsafe { w::SendMessageW(hwnd as w::HWND, LVM_ENSUREVISIBLE, index, 0) };
        refresh(shared, id);
    }
}

/// Scrolls to an offset, clamped as the list view clamps it, and reports
/// where it is.
pub(crate) fn scroll_to(shared: &Shared, id: NodeId, offset: Point, always: bool) {
    let target = shared.lists.borrow().get(&id).map(|l| (l.hwnd as w::HWND, l.offset, l.row_height));
    let Some((hwnd, now, row)) = target else { return };
    let s = scale(hwnd);
    // `LVM_SCROLL` in report view takes pixels, and moves by whole rows.
    let dy = pixels(offset.y - now.y, s);
    unsafe { w::SendMessageW(hwnd, LVM_SCROLL, 0, dy as isize) };
    let _ = row;
    refresh(shared, id);
    let after = shared.lists.borrow().get(&id).map(|l| l.offset);
    if always && after == Some(now) {
        shared.emit(id, UiEvent::Scrolled(now));
    }
}

/// Where a list's context menu starts looking: the window under the
/// pointer in a row (the pointer went through the row to the list view),
/// or from the keyboard the selected row's. Elsewhere the window itself.
pub(crate) fn menu_target(shared: &Shared, hwnd: w::HWND, at: w::POINT) -> w::HWND {
    let Some((_, id, WidgetKind::List | WidgetKind::Table)) = crate::registry::lookup(hwnd) else { return hwnd };
    if at.x != -1 || at.y != -1 {
        return under_pointer(hwnd, at);
    }
    let lists = shared.lists.borrow();
    let row = lists.get(&id).and_then(|list| {
        let key = list.selected.first()?;
        // A table's first cell, a list's row.
        list.hosts.get(key)?.iter().min_by_key(|h| h.column.unwrap_or(0)).map(|h| h.hwnd as w::HWND)
    });
    row.unwrap_or(hwnd)
}

/// `NMLVODSTATECHANGE`: a range of an owner-data list's rows changed state.
#[repr(C)]
struct NmOdStateChange {
    header: w::NMHDR,
    from: i32,
    to: i32,
    new: u32,
    old: u32,
}

/// The windows over these rows draw their background again.
fn repaint_rows(list: &List, rows: std::ops::Range<usize>) {
    if rows.len() > list.shown.len() {
        // Most rows: those shown, rather than every row's.
        for key in &list.shown {
            repaint_key(list, *key);
        }
        return;
    }
    for index in rows {
        if let Some(key) = list.rows.get(index) {
            repaint_key(list, *key);
        }
    }
}

fn repaint_key(list: &List, key: RowKey) {
    for host in list.hosts.get(&key).into_iter().flatten() {
        unsafe {
            _ = w::RedrawWindow(
                host.hwnd as w::HWND,
                std::ptr::null(),
                std::ptr::null_mut(),
                (w::RDW_INVALIDATE | w::RDW_ERASE | w::RDW_ALLCHILDREN) as u32,
            )
        };
    }
}

/// After the list view handled a message: the rows whose look changed
/// with it (the row under the pointer, or the list's focus, which dims a
/// selection) draw it in their windows, which the list view doesn't paint.
pub(crate) fn looked(shared: &Shared, id: NodeId, message: u32) {
    const WM_MOUSEMOVE: u32 = 0x200;
    const WM_MOUSELEAVE: u32 = 0x2A3;
    const WM_MOUSEWHEEL: u32 = 0x20A;
    const LVM_GETHOTITEM: u32 = 0x103D;
    let focus = message == w::WM_SETFOCUS as u32 || message == w::WM_KILLFOCUS as u32;
    let pointer = [WM_MOUSEMOVE, WM_MOUSELEAVE, WM_MOUSEWHEEL, w::WM_VSCROLL as u32].contains(&message);
    if !focus && !pointer {
        return;
    }
    let Ok(mut lists) = shared.lists.try_borrow_mut() else { return };
    let Some(list) = lists.get_mut(&id) else { return };
    if focus {
        for key in list.selected.clone() {
            repaint_key(list, key);
        }
    }
    let hot = unsafe { w::SendMessageW(list.hwnd as w::HWND, LVM_GETHOTITEM, 0, 0) };
    if hot != list.hot {
        let was = std::mem::replace(&mut list.hot, hot);
        for index in [was, hot] {
            if let Some(key) = usize::try_from(index).ok().and_then(|i| list.rows.get(i)) {
                repaint_key(list, *key);
            }
        }
    }
}

/// Draws the background of a window in a row as the list view draws the
/// row: its colour, and the row's highlight (selected, under the pointer,
/// the list focused or not) from the list view's theme. The list view
/// isn't asked to paint: hosts are many, and repainting the list view for
/// each made scrolling slow.
pub(crate) fn row_background(shared: &Shared, list_hwnd: w::HWND, window: w::HWND, dc: w::HDC) {
    let mut client = w::RECT::default();
    unsafe {
        _ = w::GetClientRect(window, &mut client);
        w::FillRect(dc, &client, w::GetSysColorBrush(w::COLOR_WINDOW));
    }
    // The row's host: the window's ancestor that's the list view's child.
    let mut host = window;
    loop {
        let parent = unsafe { w::GetParent(host) };
        if parent.is_null() {
            return;
        }
        if parent == list_hwnd {
            break;
        }
        host = parent;
    }
    let Some((_, id, _)) = crate::registry::lookup(list_hwnd) else { return };
    let Ok(mut lists) = shared.lists.try_borrow_mut() else { return };
    let Some(list) = lists.get_mut(&id) else { return };
    let Some(index) = list
        .hosts
        .iter()
        .find(|(_, hosts)| hosts.iter().any(|h| h.hwnd == host as isize))
        .and_then(|(key, _)| list.index.get(key).copied())
    else {
        return;
    };
    paint_row(list, index, window, dc, &client);
}

/// Draws a row's highlight, if it has one, in a window's coordinates.
fn paint_row(list: &mut List, index: usize, window: w::HWND, dc: w::HDC, clip: &w::RECT) {
    const LVM_GETITEMSTATE: u32 = 0x102C;
    const LVP_LISTITEM: i32 = 1;
    const LISS_HOT: i32 = 2;
    const LISS_SELECTED: i32 = 3;
    const LISS_SELECTEDNOTFOCUS: i32 = 5;
    const LISS_HOTSELECTED: i32 = 6;
    let list_hwnd = list.hwnd as w::HWND;
    let selected = unsafe { w::SendMessageW(list_hwnd, LVM_GETITEMSTATE, index, LVIS_SELECTED as isize) } != 0;
    let hot = list.hot == index as isize;
    let focused = unsafe { w::GetFocus() } == list_hwnd;
    let state = match (selected, hot) {
        (true, true) => LISS_HOTSELECTED,
        (true, false) if focused => LISS_SELECTED,
        (true, false) => LISS_SELECTEDNOTFOCUS,
        (false, true) => LISS_HOT,
        (false, false) => return,
    };
    if list.theme == 0 {
        let class = wide("ListView");
        list.theme = unsafe { w::OpenThemeData(list_hwnd, PCWSTR(class.as_ptr())) } as isize;
    }
    if list.theme == 0 {
        return;
    }
    let mut row = w::RECT { left: LVIR_BOUNDS, ..Default::default() };
    unsafe {
        w::SendMessageW(list_hwnd, LVM_GETITEMRECT, index, &mut row as *mut w::RECT as isize);
        let mut corners = [w::POINT { x: row.left, y: row.top }, w::POINT { x: row.right, y: row.bottom }];
        w::MapWindowPoints(list_hwnd, window, corners.as_mut_ptr(), 2);
        let row = w::RECT { left: corners[0].x, top: corners[0].y, right: corners[1].x, bottom: corners[1].y };
        _ = w::DrawThemeBackground(list.theme as w::HTHEME, dc, LVP_LISTITEM, state, &row, clip);
    }
}
