//! Reading back what a node's widget shows.

use mitsuami_core::backend::NativeState;
use mitsuami_core::{
    Color, HorizontalAlign, InputPurpose, Modality, NodeId, Orientation, Point, Prop, Rect, TabsStyle, Truncation,
    WidgetKind,
};

use crate::events::{node_from_key, node_key};
use crate::qml;

use super::props::{ELIDE_LEFT, ELIDE_MIDDLE};

use super::{
    ALIGN_H_CENTER, ALIGN_RIGHT, KirigamiBackend, PARTIALLY_CHECKED, QT_VERTICAL, TEXT_EDIT_NO_WRAP, Widget,
    document_tab_titles, frame_of, option_texts, purpose_hint, radio_options, scroll_offset, strip, tab_titles,
    viewport_insets,
};

impl KirigamiBackend {
    pub(super) fn read_native_state(&self, id: NodeId) -> Option<NativeState> {
        let state = self.state.borrow();
        let node = state.nodes.get(&id)?;
        let mut props = Vec::new();
        let item = node.widget.item();
        props.push(Prop::LayoutDirection(match node.direction {
            Some(kept) => kept,
            None if item.mirrored() => mitsuami_core::LayoutDirection::RightToLeft,
            None => mitsuami_core::LayoutDirection::LeftToRight,
        }));
        match &node.widget {
            Widget::Window { root } => {
                props.push(Prop::Title(root.window.str("title")));
                props.push(Prop::FullScreen(root.in_full_screen()));
                props.push(Prop::MinSize(root.min_size()));
                props.push(Prop::HeightFollowsContent(root.height_locked()));
                props.push(Prop::Maximized(root.is_maximized()));
                props.extend(root.frame().map(Prop::Frame));
                props.extend(root.placement().map(Prop::Placement));
                props.push(Prop::Resizable(!root.width_fixed()));
                // The modality as Qt has it; the owner as the node has it.
                if let Some((owner, modality)) = node.modal {
                    let modality = match root.window.int("modality") {
                        1 => Modality::Window,
                        2 => Modality::Application,
                        _ => modality,
                    };
                    props.push(Prop::Modal { owner, modality });
                }
            }
            Widget::Label(l) => {
                props.push(Prop::Text(l.str("text")));
                props.push(Prop::Selectable(l.bool("mitsuamiSelectable")));
                let lines = l.int("maximumLineCount");
                props.push(Prop::MaxLines((lines != i32::MAX).then_some(lines as u32)));
                if let Some(given) = node.truncation {
                    props.push(Prop::Truncation(match l.int("elide") {
                        ELIDE_LEFT => Truncation::Start,
                        ELIDE_MIDDLE => Truncation::Middle,
                        _ => given,
                    }));
                }
                props
                    .extend(qml::color_from(l.int("mitsuamiColor"), l.int("mitsuamiRgba") as u32).map(Prop::TextColor));
                props.push(Prop::FontWeight(qml::font_weight_from(l.int("mitsuamiShownWeight"))));
                props.push(Prop::Italic(l.bool("mitsuamiShownItalic")));
                let align = l.int("effectiveHorizontalAlignment");
                props.push(Prop::TextAlign(match align {
                    ALIGN_RIGHT => HorizontalAlign::Right,
                    ALIGN_H_CENTER => HorizontalAlign::Center,
                    _ => HorizontalAlign::Left,
                }));
            }
            Widget::Field(f) | Widget::TextArea { root: f, .. } => {
                // The core's own text while the area shows it: Qt's text
                // document gives its lines back ending in `\n`, whatever they
                // were set with (`\r\n`, a file read on Windows), as Win32's.
                let shown = f.str("text");
                let given = node.crlf_text.clone().filter(|t| t.replace("\r\n", "\n") == shown);
                props.push(Prop::Value(given.unwrap_or(shown)));
                props.push(Prop::Placeholder(f.str("placeholderText")));
                props.push(Prop::ReadOnly(f.bool("readOnly")));
                // Kept: the list shows only their texts.
                props.extend(node.suggestions.clone().map(Prop::Suggestions));
                // Kept: Qt Quick's fields have no error state.
                props.extend(node.error.clone().map(Prop::Error));
                if node.kind == WidgetKind::SearchInput && f.int("mitsuamiOnReturn") >= 0 {
                    props.push(Prop::SearchOnReturn(!f.bool("autoAccept")));
                }
                if let Widget::TextArea { root, area } = &node.widget {
                    props.push(Prop::Lines(root.int("mitsuamiLines") as u32));
                    props.push(Prop::LineWrap(area.int("wrapMode") != TEXT_EDIT_NO_WRAP));
                    props.push(Prop::FollowsEnd(root.bool("mitsuamiFollowsEnd")));
                } else if node.kind == WidgetKind::TextInput {
                    let hints = f.int("inputMethodHints");
                    let shown = [InputPurpose::Phone, InputPurpose::Email, InputPurpose::Url]
                        .into_iter()
                        .find(|p| hints & purpose_hint(*p) != 0);
                    props.push(Prop::InputPurpose(shown.unwrap_or_default()));
                }
            }
            Widget::Button(b) | Widget::MenuButton(b) | Widget::SplitButton(b) => {
                props.push(Prop::Label(b.str("text")));
                if node.kind == WidgetKind::ToggleButton {
                    props.push(Prop::Checked(b.bool("checked")));
                }
                props.extend(node.button_menu.as_ref().map(|menu| Prop::Menu(menu.shown())));
                // Kept: Qt can't give back the app's function.
                props.extend(
                    node.button_menu.as_ref().and_then(|menu| menu.on_open()).map(|f| Prop::MenuOnOpen(Some(f))),
                );
                props.push(Prop::Icon(b.str("mitsuamiShownIcon")));
                // Shown if the button has its file: the file stands for it.
                if !b.str("mitsuamiShownIconFile").is_empty() || node.vector_icon == Some(None) {
                    props.extend(node.vector_icon.clone().map(Prop::VectorIcon));
                }
                if node.icon_only {
                    // Only with an icon: without, it shows its text.
                    let icon = !b.str("mitsuamiShownIcon").is_empty() || !b.str("mitsuamiShownIconFile").is_empty();
                    props
                        .push(Prop::IconOnly(b.bool("mitsuamiShownIconOnly") || (!icon && b.bool("mitsuamiIconOnly"))));
                }
                props
                    .extend(qml::color_from(b.int("mitsuamiColor"), b.int("mitsuamiRgba") as u32).map(Prop::TextColor));
            }
            Widget::Checkbox(c) => {
                props.push(Prop::Label(c.str("text")));
                let mixed = c.int("checkState") == PARTIALLY_CHECKED;
                props.push(Prop::Checked(if mixed { node.checked } else { c.bool("checked") }));
                if node.mixed.is_some() {
                    props.push(Prop::Mixed(mixed));
                }
            }
            Widget::Switch(s) => {
                props.extend(node.a11y_label.clone().map(Prop::Label));
                props.push(Prop::Checked(s.bool("checked")));
            }
            Widget::Slider(s) => {
                props.extend(node.a11y_label.clone().map(Prop::Label));
                props.push(Prop::Range { min: s.real("from"), max: s.real("to") });
                let step = s.real("stepSize");
                props.push(Prop::Step((step > 0.0).then_some(step)));
                props.push(Prop::Number(s.real("value")));
                if node.orientation.is_some() {
                    props.push(Prop::Orientation(if s.int("orientation") == QT_VERTICAL {
                        Orientation::Vertical
                    } else {
                        Orientation::Horizontal
                    }));
                }
            }
            Widget::NumberInput(s) => {
                props.extend(node.a11y_label.clone().map(Prop::Label));
                props.push(Prop::Range { min: s.int("from").into(), max: s.int("to").into() });
                props.push(Prop::Step((!node.step_unset).then(|| s.int("stepSize").into())));
                props.push(Prop::WrapAround(s.bool("wrap")));
                props.push(Prop::Number(s.int("value").into()));
            }
            Widget::ColorWell(w) => {
                props.extend(node.a11y_label.clone().map(Prop::Label));
                let [_, r, g, b] = (w.int("mitsuamiRgb") as u32).to_be_bytes();
                props.push(Prop::ColorValue(Color::rgb(r, g, b)));
            }
            Widget::Progress(p) => {
                props.extend(node.a11y_label.clone().map(Prop::Label));
                props.push(Prop::Progress((!p.bool("indeterminate")).then(|| p.real("value"))));
            }
            Widget::Spinner(s) => {
                props.extend(node.a11y_label.clone().map(Prop::Label));
                props.push(Prop::Running(s.bool("running")));
            }
            Widget::Separator(_) => props.extend(node.orientation.map(Prop::Orientation)),
            Widget::FileIcon(i) => {
                props.extend(node.a11y_label.clone().map(Prop::Label));
                let file = i.str("mitsuamiFile");
                if !file.is_empty() {
                    props.push(Prop::File(file.into()));
                }
                props.push(Prop::Thumbnail(i.bool("mitsuamiThumbnail")));
                props.push(Prop::FileLookup(super::props::lookup_of(i.int("mitsuamiLookup"))));
                if node.icon_size {
                    props.push(Prop::IconSize(i.real("implicitWidth") as f32));
                }
            }
            Widget::Icon(i) => {
                props.extend(node.a11y_label.clone().map(Prop::Label));
                props.push(Prop::Icon(i.str("mitsuamiShownName")));
                // Shown as a mask from its file: the file stands for it.
                if !i.str("mitsuamiShownFile").is_empty() || node.vector_icon == Some(None) {
                    props.extend(node.vector_icon.clone().map(Prop::VectorIcon));
                }
                props
                    .extend(qml::color_from(i.int("mitsuamiColor"), i.int("mitsuamiRgba") as u32).map(Prop::TextColor));
                // Its size, which it takes no room at without a name.
                if node.icon_size {
                    let shown = if i.bool("mitsuamiShowsIcon") { "implicitWidth" } else { "mitsuamiSize" };
                    props.push(Prop::IconSize(i.real(shown) as f32));
                }
            }
            Widget::Image { source, fit, .. } => {
                props.extend(node.a11y_label.clone().map(Prop::Label));
                props.extend(source.clone().map(Prop::Image));
                props.extend(fit.map(Prop::ImageFit));
            }
            Widget::GpuSurface(surface) => {
                props.extend(node.a11y_label.clone().map(Prop::Label));
                props.extend(surface.props());
            }
            Widget::RadioGroup(g) => {
                props.extend(node.a11y_label.clone().map(Prop::Label));
                props.push(Prop::Options(radio_options(*g)));
                g.invoke("mitsuamiReadShown");
                props.push(Prop::SelectedIndex(usize::try_from(g.int("mitsuamiShown")).ok()));
            }
            Widget::Select(s) => {
                props.extend(node.a11y_label.clone().map(Prop::Label));
                props.push(Prop::Options(option_texts(*s)));
                props.push(Prop::SelectedIndex(usize::try_from(s.int("currentIndex")).ok()));
            }
            Widget::Scroll { view, .. } => {
                props.extend(node.scroll_axes.map(Prop::ScrollAxes));
                props.push(Prop::ScrollBars(view.bool("mitsuamiBars")));
            }
            Widget::Custom { item, render, props: last } => {
                props.push(Prop::Custom(last.with_props(render.read(*item, last.props()))))
            }
            Widget::Drawn { props: last, drawing, .. } => {
                props.push(Prop::Custom(last.clone()));
                props.push(Prop::Drawing(drawing.clone()));
            }
            Widget::Native { last, .. } => props.push(Prop::Native(last.clone())),
            Widget::List(list) => {
                if node.kind == WidgetKind::Table {
                    props.push(Prop::Columns(list.columns()));
                    props.push(Prop::Sort(list.sort()));
                }
                match node.kind {
                    WidgetKind::Tree => {
                        props.push(Prop::TreeRows(list.tree_rows()));
                        props.extend(list.tree_loading().map(Prop::TreeLoading));
                    }
                    _ => props.push(Prop::Rows(list.rows())),
                }
                props.extend(list.estimate().map(Prop::EstimatedRowHeight));
                props.push(Prop::SelectionMode(list.mode()));
                props.extend(list.style().map(Prop::ListStyle));
                props.push(Prop::Selected(list.selected()));
                props.extend(list.row_files().map(Prop::RowFiles));
                props.extend(list.moves().map(Prop::RowMoves));
            }
            Widget::Host(_) => props.extend(node.row.map(|row| match node.column {
                Some(column) => Prop::Cell(mitsuami_core::CellKey { row, column }),
                None => Prop::Row(row),
            })),
            Widget::ToolbarItem { .. } => {}
            // Shown as the popup is, while the core wants it.
            Widget::Popover { popup, wanted, .. } => {
                props.push(Prop::PopoverShown(wanted.get() && popup.bool("visible")))
            }
            Widget::Sidebar { page, sections, .. } => {
                props.push(Prop::Sections(sections.clone()));
                props.push(Prop::SelectedIndex(usize::try_from(page.int("mitsuamiSelected")).ok()));
                // As its window's row has it, or the app wants it before.
                let root = node.parent.and_then(|p| state.nodes.get(&p)).and_then(|p| match &p.widget {
                    Widget::Window { root } => Some(root.window),
                    _ => None,
                });
                props.push(Prop::SidebarShown(match root {
                    Some(window) => window.bool("mitsuamiSidebarIn"),
                    None => page.bool("mitsuamiShown"),
                }));
            }
            Widget::Group { group, .. } => props.push(Prop::Title(group.str("title"))),
            // Where the handle is shows in the panes' frames; the position
            // is kept as given or as the user moved it.
            Widget::Split { root, position } => {
                let split = root.child("mitsuamiSplitView").unwrap_or(*root);
                props.push(Prop::Orientation(if split.int("orientation") == QT_VERTICAL {
                    Orientation::Vertical
                } else {
                    Orientation::Horizontal
                }));
                props.extend(position.get().map(Prop::Number));
                props.push(Prop::PaneMinimums([
                    root.real("mitsuamiMinimumFirst") as f32,
                    root.real("mitsuamiMinimumSecond") as f32,
                ]));
                // From the panes once they're in and the split shows, else
                // as given.
                let shown = |pane: &str, given: &str| match root.object(pane) {
                    Some(item) if root.bool("visible") => item.bool("visible"),
                    _ => root.bool(given),
                };
                props.push(Prop::PanesShown([
                    shown("mitsuamiFirst", "mitsuamiShownFirst"),
                    shown("mitsuamiSecond", "mitsuamiShownSecond"),
                ]));
            }
            // The flags are the strip's own properties, which its buttons
            // and handlers follow; there's nothing else to read them from.
            Widget::DocumentTabs { root } => {
                props.push(Prop::TabTitles(document_tab_titles(*root)));
                let bar = root.child("mitsuamiDocumentTabBar").unwrap_or(*root);
                let shown = (root.int("mitsuamiCount") > 0).then(|| bar.int("currentIndex"));
                props.push(Prop::SelectedIndex(shown.and_then(|i| usize::try_from(i).ok())));
                props.push(Prop::TabsClosable(root.bool("mitsuamiClosable")));
                props.push(Prop::TabsReorderable(root.bool("mitsuamiReorderable")));
                props.push(Prop::NewTabButton(root.bool("mitsuamiNewButton")));
                props.extend(node.document_tabs_style.map(Prop::DocumentTabsStyle));
            }
            Widget::Tabs { root, .. } => {
                props.push(Prop::TabTitles(tab_titles(*root)));
                props.push(Prop::TabIcons(root.str("mitsuamiShownIcons").split('\u{1f}').map(str::to_owned).collect()));
                props.push(Prop::SelectedIndex(usize::try_from(strip(*root).int("currentIndex")).ok()));
                // Which strip it shows; `Automatic` is the navigation bar.
                let navigation = root.bool("mitsuamiNavigation");
                props.extend(
                    node.tabs_style
                        .map(|chosen| match (chosen, navigation) {
                            (TabsStyle::TabBar, false) | (TabsStyle::Automatic | TabsStyle::Navigation, true) => chosen,
                            (_, true) => TabsStyle::Navigation,
                            (_, false) => TabsStyle::TabBar,
                        })
                        .map(Prop::TabsStyle),
                );
            }
        }
        if node.widget.is_control() {
            props.push(Prop::Enabled(item.bool("enabled")));
        }
        props.extend(node.text_style.map(Prop::TextStyle));
        props.extend(node.role.map(Prop::ButtonRole));
        props.extend(node.button_style.map(Prop::ButtonStyle));
        props.extend(node.tweak.clone().map(Prop::Tweak));
        if node.file_drop_given {
            props.push(Prop::FileDrop(node.file_drop.as_ref().map(|area| area.drop_value())));
        }
        props.extend(node.keys.as_ref().map(|keys| Prop::Keys(keys.keys())));
        props.extend(node.hover.as_ref().map(|hover| Prop::Hover(hover.is_on(node.widget.item()))));
        props.extend(node.header.map(Prop::Header));
        props.extend(node.header_edge.map(Prop::HeaderEdge));
        props.extend(node.sidebar_pane.map(Prop::SidebarPane));
        if node.click_through {
            props.push(Prop::ClickThrough(!node.widget.item().bool("enabled")));
        }
        props.extend(node.double_click.as_ref().map(|d| Prop::DoubleClick(d.is_on(node.widget.item()))));
        props.extend(node.click.as_ref().map(|c| Prop::Click(c.is_on(node.widget.item()))));
        props.push(Prop::Tooltip(if node.widget.has_tooltip() {
            node.widget.item().str("mitsuamiTooltip")
        } else {
            node.tooltip.clone()
        }));
        props
            .extend(node.context_menu.as_ref().filter(|menu| menu.given()).map(|menu| Prop::ContextMenu(menu.shown())));
        // Kept: Qt can't give back the app's function.
        props.extend(
            node.context_menu.as_ref().and_then(|menu| menu.on_open()).map(|f| Prop::ContextMenuOnOpen(Some(f))),
        );
        let frame = match &node.widget {
            Widget::Window { root } => {
                let size = root.size.get();
                Rect::new(0.0, 0.0, size.width, size.height)
            }
            _ => frame_of(item),
        };
        // A row is where the list view put it (a cell where the table view
        // did), a toolbar item where the toolbar did: above the content,
        // in its coordinates.
        let frame = match (node.parent.and_then(|p| state.nodes.get(&p)).map(|p| &p.widget), &node.widget) {
            (Some(Widget::List(list)), _) => list.row_rect(item, frame),
            (Some(Widget::Window { root }), Widget::ToolbarItem { host, action }) => {
                if !action.bool("visible") || host.object("parent").is_none() {
                    Rect::ZERO
                } else {
                    let (at, origin) = (host.map_to_scene(Point::ZERO), root.host.map_to_scene(Point::ZERO));
                    Rect::new(at.x - origin.x, at.y - origin.y, frame.width(), frame.height())
                }
            }
            // A sidebar's page is beside the content (at negative x), where
            // the page row shows it.
            (Some(Widget::Window { root }), Widget::Sidebar { page, .. }) => {
                if !root.window.bool("mitsuamiSidebarIn") || !page.bool("visible") || page.real("width") <= 0.0 {
                    Rect::ZERO
                } else {
                    let (at, origin) = (page.map_to_scene(Point::ZERO), root.host.map_to_scene(Point::ZERO));
                    Rect::new(at.x - origin.x, at.y - origin.y, frame.width(), frame.height())
                }
            }
            // A popover is where the popup shows it, by its parent; closed,
            // it isn't shown.
            (Some(parent), Widget::Popover { popup, wanted, .. }) => {
                if !wanted.get() || !popup.bool("visible") {
                    Rect::ZERO
                } else {
                    let (at, origin) = (item.map_to_scene(Point::ZERO), parent.item().map_to_scene(Point::ZERO));
                    Rect::new(at.x - origin.x, at.y - origin.y, frame.width(), frame.height())
                }
            }
            // A tab view's page is in its page area, below the bar, while
            // it's the one shown.
            (Some(Widget::Tabs { root, .. }), _) => {
                if !item.bool("visible") {
                    Rect::ZERO
                } else {
                    let (at, origin) = (item.map_to_scene(Point::ZERO), root.map_to_scene(Point::ZERO));
                    Rect::new(at.x - origin.x, at.y - origin.y, frame.width(), frame.height())
                }
            }
            // A split's pane is where the split view put it while it's
            // shown; hidden (or on a hidden page), the core has no frame
            // for it.
            (Some(Widget::Split { .. }), _) if !item.bool("visible") => Rect::ZERO,
            _ => frame,
        };
        let (children, scroll_offset) = match &node.widget {
            Widget::List(list) => (Vec::new(), Some(list.scroll_offset())),
            Widget::Scroll { flickable, .. } => (node.widget.content().child_items(), Some(scroll_offset(*flickable))),
            Widget::Window { .. } | Widget::Host(_) | Widget::ToolbarItem { .. } | Widget::Popover { .. } => {
                (item.child_items(), None)
            }
            // Its text scrolls in the scroll view's flickable.
            Widget::TextArea { root, .. } => (Vec::new(), root.object("contentItem").map(scroll_offset)),
            Widget::Tabs { pages, .. } => (pages.child_items(), None),
            Widget::Group { content, .. } => (content.child_items(), None),
            Widget::Split { root, .. } => {
                (["mitsuamiFirst", "mitsuamiSecond"].iter().filter_map(|p| root.object(p)).collect(), None)
            }
            _ => (Vec::new(), None),
        };
        // Items that stand for nodes themselves: `node()` walks up the tree.
        let own = node_key(id);
        let mut children: Vec<NodeId> = match &node.widget {
            Widget::List(list) => list.children(),
            _ => children.iter().filter_map(|c| c.node()).filter(|key| *key != own).map(node_from_key).collect(),
        };
        // A container's popovers point at it, after its content, in the
        // order they came.
        let mut popovers: Vec<NodeId> = state
            .nodes
            .iter()
            .filter(|(_, n)| n.parent == Some(id) && matches!(n.widget, Widget::Popover { .. }))
            .map(|(c, _)| *c)
            .collect();
        popovers.sort_by_key(|c| c.raw());
        children.extend(popovers);
        // A window's toolbar items come after its content, and its sidebar
        // after them.
        if let Widget::Window { root } = &node.widget {
            children.extend(root.toolbar.borrow().iter().copied());
            children.extend(root.sidebar.get().map(|(id, _)| id));
        }
        let window = {
            let mut top = id;
            while let Some(parent) = state.nodes.get(&top).and_then(|n| n.parent) {
                top = parent;
            }
            match state.nodes.get(&top).map(|n| &n.widget) {
                Some(Widget::Window { root }) => Some(root.window),
                _ => None,
            }
        };
        let focused = !matches!(node.widget, Widget::Window { .. })
            && window.and_then(|w| w.focus_item()).and_then(|f| f.node()) == Some(node_key(id));
        let selection = super::selection::selection(&node.widget).filter(|_| focused);
        Some(NativeState {
            kind: node.kind,
            props,
            frame,
            parent: node.parent,
            children,
            focused,
            scroll_offset,
            viewport_insets: match &node.widget {
                Widget::Scroll { view, .. } => Some(viewport_insets(*view)),
                _ => None,
            },
            selection,
        })
    }
}
