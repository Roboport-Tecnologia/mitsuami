//! Sidebars.

use super::*;

/// One item of a sidebar.
#[repr(C)]
pub struct MitsuamiSidebarItem {
    pub title: MitsuamiStr,
    /// The name of its icon in the platform's own set (an SF Symbol, a
    /// symbolic theme icon, a Segoe Fluent Icons glyph); empty: none.
    pub icon: MitsuamiStr,
    /// A second line under the title, in the platform's secondary style;
    /// empty: none.
    pub subtitle: MitsuamiStr,
    /// Its context menu, as `mitsuami_set_context_menu` takes one (no
    /// entries: none). Choosing an item reports `ContextMenuItem` on the
    /// sidebar, so ids are unique across its items.
    pub menu: *const MitsuamiMenuEntry,
    pub menu_count: usize,
}

/// A group of a sidebar's items, under a heading unless its title is
/// empty.
#[repr(C)]
pub struct MitsuamiSidebarSection {
    pub title: MitsuamiStr,
    pub items: *const MitsuamiSidebarItem,
    pub count: usize,
}

/// A sidebar's items, in sections, in order. Set again when they change:
/// the chosen index stays as it was, so set it too if the item moved.
///
/// # Safety
/// `sections` points to `count` sections, each to its `count` items, with
/// strings as [`string`] says and menus as `mitsuami_set_context_menu`'s.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_sidebar_set_sections(
    id: u32,
    sections: *const MitsuamiSidebarSection,
    count: usize,
) -> bool {
    guard(|| {
        let ui = ui()?;
        if ui.kind(node(id)) != Some(WidgetKind::Sidebar) {
            return Err(format!("node {id} isn't a sidebar"));
        }
        let optional = |s: MitsuamiStr| unsafe { string(s.ptr, s.len) }.map(|s| (!s.is_empty()).then_some(s));
        let sections = if count == 0 { &[][..] } else { unsafe { std::slice::from_raw_parts(sections, count) } };
        let mut data = Vec::with_capacity(sections.len());
        for section in sections {
            let items = if section.count == 0 {
                &[][..]
            } else {
                unsafe { std::slice::from_raw_parts(section.items, section.count) }
            };
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                out.push(SidebarItemData {
                    title: unsafe { string(item.title.ptr, item.title.len)? },
                    icon: optional(item.icon)?,
                    subtitle: optional(item.subtitle)?,
                    menu: unsafe { menu_entries(item.menu, item.menu_count)? },
                });
            }
            data.push(SidebarSectionData { title: optional(section.title)?, items: out });
        }
        ui.set_prop(node(id), Prop::Sections(data));
        // A selection the new sections don't reach is none.
        let count = sidebar_items(&ui, id);
        if selected(&ui, id).is_some_and(|i| i >= count) {
            ui.set_prop(node(id), Prop::SelectedIndex(None));
        }
        Ok(())
    })
    .is_some()
}

/// How many items a sidebar's sections hold.
pub(crate) fn sidebar_items(ui: &Ui, id: u32) -> usize {
    ui.props(node(id))
        .iter()
        .find_map(|p| match p {
            Prop::Sections(sections) => Some(sections.iter().map(|s| s.items.len()).sum()),
            _ => None,
        })
        .unwrap_or(0)
}

/// A node's `SelectedIndex`, if it has one set.
pub(crate) fn selected(ui: &Ui, id: u32) -> Option<usize> {
    ui.props(node(id)).iter().find_map(|p| match p {
        Prop::SelectedIndex(i) => *i,
        _ => None,
    })
}
