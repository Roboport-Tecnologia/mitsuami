//! Windows brought forward and centred, focus and tab order, scrolling a
//! node into view, and what the tree holds.

use super::*;

/// The node's error when it doesn't exist: other calls would do nothing.
fn existing(ui: &Ui, id: u32) -> Result<NodeId, String> {
    let id = node(id);
    if ui.exists(id) { Ok(id) } else { Err(format!("no node {}", id.raw32())) }
}

/// Brings the window `id` is in (or the window `id` is) forward, at the
/// next commit.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_present(id: u32) -> bool {
    guard(|| {
        let ui = ui()?;
        ui.present(existing(&ui, id)?);
        Ok(())
    })
    .is_some()
}

/// Centres a window on its screen's work area, as `Placement` centred does
/// when it opens. Where the platform places windows itself (Wayland, GTK),
/// it stays where it is.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_centre_window(window: u32) -> bool {
    guard(|| {
        let ui = ui()?;
        ui.centre_window(existing(&ui, window)?);
        Ok(())
    })
    .is_some()
}

/// The size, in points, of the work area (the screen less its bars and
/// docks) of the screen `window` is on, or with 0 the one a new window
/// opens on, into `size` (width, height). False if the platform can't
/// tell.
///
/// # Safety
/// `size` points to two floats.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_work_area(window: u32, size: *mut f32) -> bool {
    guard(|| {
        let ui = ui()?;
        let window = (window != 0).then(|| node(window));
        let area = ui.work_area(window).ok_or("the platform can't tell the work area")?;
        unsafe {
            *size = area.width;
            *size.add(1) = area.height;
        }
        Ok(())
    })
    .is_some()
}

/// The control with keyboard focus in `window`; 0 if none.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_focused(window: u32) -> u32 {
    guard(|| {
        let ui = ui()?;
        Ok(ui.focused(existing(&ui, window)?).map_or(0, |id| id.raw32()))
    })
    .unwrap_or(0)
}

/// Moves a control ahead in the Tab order: controls with a tab index come
/// first, lowest first, then the rest in tree order. A negative `index`
/// takes it out again.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_tab_index(id: u32, index: i32) -> bool {
    guard(|| {
        let ui = ui()?;
        ui.set_tab_index(existing(&ui, id)?, u32::try_from(index).ok());
        Ok(())
    })
    .is_some()
}

/// Scrolls every enclosing scroll view, list and table just enough to
/// show the node.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_scroll_into_view(id: u32) -> bool {
    guard(|| {
        let ui = ui()?;
        ui.scroll_into_view(existing(&ui, id)?);
        Ok(())
    })
    .is_some()
}

/// A scroll view's, list's or table's scroll offset, into `offset` (x, y).
/// False for other nodes.
///
/// # Safety
/// `offset` points to two floats.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_scroll_offset(id: u32, offset: *mut f32) -> bool {
    guard(|| {
        let ui = ui()?;
        let at = ui
            .scroll_offset(existing(&ui, id)?)
            .ok_or_else(|| format!("node {id} isn't a scroll view, list or table"))?;
        unsafe {
            *offset = at.x;
            *offset.add(1) = at.y;
        }
        Ok(())
    })
    .is_some()
}

/// The part of the node that shows, in window coordinates, into `rect`
/// (x, y, width, height): its frame clipped by every enclosing scroll
/// view and by the window. False if none of it shows.
///
/// # Safety
/// `rect` points to four floats.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_visible_rect(id: u32, rect: *mut f32) -> bool {
    guard(|| {
        let ui = ui()?;
        let shown = ui.visible_rect(existing(&ui, id)?).ok_or_else(|| format!("none of node {id} shows"))?;
        unsafe {
            *rect = shown.origin.x;
            *rect.add(1) = shown.origin.y;
            *rect.add(2) = shown.size.width;
            *rect.add(3) = shown.size.height;
        }
        Ok(())
    })
    .is_some()
}

/// Whether node `id` exists: made, and not destroyed.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_exists(id: u32) -> bool {
    guard(|| Ok(ui()?.exists(node(id)))).unwrap_or(false)
}

/// The node's parent; 0 for a window, a node in no tree, or no node.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_parent(id: u32) -> u32 {
    guard(|| Ok(ui()?.parent(node(id)).map_or(0, |p| p.raw32()))).unwrap_or(0)
}

/// The node's children, in order: up to `capacity` of them into
/// `children`. Returns how many it has, which may be more: call again with
/// room for them all.
///
/// # Safety
/// `children` points to room for `capacity` ids, or is null with 0.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_children(id: u32, children: *mut u32, capacity: usize) -> usize {
    guard(|| {
        let ui = ui()?;
        let all = ui.children(existing(&ui, id)?);
        for (i, child) in all.iter().take(capacity).enumerate() {
            unsafe { *children.add(i) = child.raw32() };
        }
        Ok(all.len())
    })
    .unwrap_or(0)
}
