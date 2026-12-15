//! Sidebars: their items, in sections.

use mitsuami::core::{Prop, SidebarItemData, SidebarSectionData, WidgetKind};

use super::*;

/// One item of a sidebar.
#[repr(C)]
pub struct MimiSidebarItem {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub title: *const c_char,
    /// Its icon in the platform's own set (an SF Symbol, a symbolic theme
    /// icon, a Segoe Fluent Icons glyph); NULL or empty: none.
    pub icon: *const c_char,
    /// A second line under the title, in the platform's secondary style;
    /// NULL or empty: none.
    pub subtitle: *const c_char,
    /// Its context menu (none: no menu), shown the platform's way on the
    /// item. Choosing an item sends `MIMI_TYPE_EVENT_DATA_MENU_ITEM_CHOSEN`
    /// from the sidebar, with `MIMI_MENU_TARGET_SIDEBAR_ITEM`: ids are
    /// unique across its items, and apart from the sidebar's own context
    /// menu's.
    pub menuItemCount: u32,
    /// @len menuItemCount
    /// @target MIMI_MENU_TARGET_SIDEBAR_ITEM
    pub menuItems: *const MimiMenuItem,
}

/// A group of a sidebar's items, under a heading unless its title is NULL
/// or empty.
#[repr(C)]
pub struct MimiSidebarSection {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub title: *const c_char,
    pub itemCount: u32,
    /// @len itemCount
    pub items: *const MimiSidebarItem,
}

in_structure!(MimiSidebarItem = MIMI_TYPE_SIDEBAR_ITEM, MimiSidebarSection = MIMI_TYPE_SIDEBAR_SECTION);

/// Sets a sidebar's items, in sections, in order; set them again when they
/// change. `MIMI_INDEX_PROPERTY_SELECTED` counts items across sections,
/// and stays as it was unless the new items don't reach it (then none is
/// chosen), so set it too if the chosen item moved.
///
/// # Safety
/// `sections` points to `sectionCount` sections, each to its items, and
/// each item to its menu.
///
/// @errors node
/// @param sections len=sectionCount
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiSetSidebarSections(
    sidebar: MimiNode,
    sectionCount: u32,
    sections: *const MimiSidebarSection,
) -> MimiResult {
    api("mimiSetSidebarSections", &[("sidebar", sidebar.0)], || {
        kinds::node("mimiSetSidebarSections", "sidebar", sidebar)?;
        let (ui, id) = crate::node(sidebar)?;
        if ui.kind(id) != Some(WidgetKind::Sidebar) {
            return Err(Error::of("sidebar", "kind", format!("node {} isn't a sidebar", sidebar.0)));
        }
        let optional = |text: String| (!text.is_empty()).then_some(text);
        let mut data = Vec::new();
        for (i, section) in unsafe { array(sections, sectionCount, "sections")? }.iter().enumerate() {
            let what = format!("sections[{i}]");
            unsafe { input(section, &what, &[])? };
            let mut items = Vec::new();
            let list = unsafe { array(section.items, section.itemCount, &format!("{what}.items"))? };
            for (j, item) in list.iter().enumerate() {
                let what = format!("{what}.items[{j}]");
                unsafe { input(item, &what, &[])? };
                items.push(SidebarItemData {
                    title: unsafe { text(item.title, &format!("{what}.title"))? },
                    icon: optional(unsafe { text(item.icon, &format!("{what}.icon"))? }),
                    subtitle: optional(unsafe { text(item.subtitle, &format!("{what}.subtitle"))? }),
                    menu: unsafe { menus::entries(item.menuItems, item.menuItemCount, &format!("{what}.menuItems"))? },
                });
            }
            data.push(SidebarSectionData {
                title: optional(unsafe { text(section.title, &format!("{what}.title"))? }),
                items,
            });
        }
        let count: usize = data.iter().map(|s| s.items.len()).sum();
        crate::set_prop(&ui, id, Prop::Sections(data))?;
        // A choice the new items don't reach is none.
        let chosen = mitsuami::core::find_prop!(ui.props(id), SelectedIndex).flatten();
        if chosen.is_some_and(|i| i >= count) {
            crate::set_prop(&ui, id, Prop::SelectedIndex(None))?;
        }
        Ok(())
    })
}
