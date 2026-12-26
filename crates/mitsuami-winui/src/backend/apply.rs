//! Applying commands, and what the backend does after a batch.

use std::collections::HashSet;

use mitsuami_core::a11y::A11yProps;
use mitsuami_core::{Command, DocumentTabsStyle, EventValue, NodeId, UiEvent, WidgetKind};
use windows_core::{IInspectable, Interface};

use super::fields::{box_text, search_text, shows};
use super::scroll::{scroll_now, shift_wheel};
use super::styles::commanding_layer_style;
use super::windows::{
    CONTENT_ROW, apply_min_size, client_insets, in_full_screen, insert_toolbar_item, lay_out_new_items,
    put_tabs_in_title_bar, remove_sidebar, remove_toolbar_item, resize_client, resize_client_with, scale_of,
    take_tabs_from_title_bar, takes_title_tabs, update_toolbar,
};
use super::{R, State, Widget, WindowParts, set_accessibility_view, set_help_text, set_hit_testable, violation};
use crate::bindings as w;

impl State {
    fn element(&self, id: NodeId, command: &Command) -> w::UIElement {
        match self.nodes.get(&id) {
            Some(node) => node.element.clone(),
            None => violation(command, &format!("node {id} does not exist")),
        }
    }

    /// Runs the node's raw settings, if the app gave any, after its props:
    /// what they set wins.
    fn run_tweak(&self, id: NodeId) -> R<()> {
        let node = &self.nodes[&id];
        match node.tweak.as_ref().and_then(|tweak| tweak.downcast_ref::<crate::tweak::TweakFn>()) {
            // A group's is its card's.
            Some(run) if let Widget::Group(group) = &node.widget => run(&group.card.cast()?),
            // A table's is its list view, not the grid around it.
            Some(run) => run(node.inner.as_ref().unwrap_or(&node.element)),
            None => Ok(()),
        }
    }

    pub(super) fn apply(&mut self, command: &Command) -> R<()> {
        match command {
            Command::Create { id, kind, props } => {
                if self.nodes.contains_key(id) {
                    violation(command, "node already exists");
                }
                self.create(*id, *kind, command)?;
                match &self.nodes[id].widget {
                    Widget::Window(_) => self.windows.push(*id),
                    Widget::GpuSurface(_) => self.unattached_surfaces.push(*id),
                    Widget::List(_) | Widget::Tree(_) => _ = self.lists.insert(*id),
                    _ => {}
                }
                for prop in props {
                    self.set_prop(*id, prop, command)?;
                }
                self.run_tweak(*id)?;
            }
            Command::SetProp { id, prop } => {
                self.set_prop(*id, prop, command)?;
                self.run_tweak(*id)?;
            }
            Command::Insert { parent, child, index } => {
                let child_element = self.element(*child, command);
                if self.nodes[child].parent.is_some() {
                    violation(command, "child is still attached");
                }
                if let Widget::Sidebar(sidebar) = &self.nodes[child].widget {
                    let view = sidebar.view.clone();
                    let Some(Widget::Window(parts)) = self.nodes.get(parent).map(|n| &n.widget) else {
                        violation(command, "a sidebar goes in a window")
                    };
                    if parts.sidebar.is_some() {
                        violation(command, "a window has one sidebar");
                    }
                    let (revokers, place) = sidebar.follow_title_bar(&parts.title_bar)?;
                    let Some(Widget::Window(parts)) = self.nodes.get_mut(parent).map(|n| &mut n.widget) else {
                        unreachable!()
                    };
                    // The view takes the host's place, with the host as
                    // its content, and fills it (not our zero frame).
                    let children = parts.root.cast::<w::IPanel>()?.Children()?;
                    let host: w::UIElement = parts.host.cast()?;
                    let mut at = 0;
                    if children.IndexOf(&host, &mut at)? {
                        children.RemoveAt(at)?;
                    }
                    let fe: w::IFrameworkElement = view.cast()?;
                    fe.SetWidth(f64::NAN)?;
                    fe.SetHeight(f64::NAN)?;
                    w::Grid::SetRow(&view.cast::<w::FrameworkElement>()?, CONTENT_ROW)?;
                    view.cast::<w::IContentControl>()?.SetContent(&host)?;
                    children.Append(&view.cast::<w::UIElement>()?)?;
                    parts.sidebar_revokers = revokers;
                    parts.sidebar_place = Some(place);
                    parts.sidebar = Some((*child, view.clone()));
                    // In a window too narrow for icons, laid out first at the
                    // width the window will have: at its old width, `Auto`
                    // closed the pane (minimal), and one shown again in a
                    // shown window could stay closed once the window was
                    // wide. Only then: forced wider than a window that shows
                    // icons only, the pane opened with its items left as icons.
                    let size = parts.requested.or(parts.size.get());
                    if let Some(size) = size
                        && f64::from(size.width) < view.CompactModeThresholdWidth()?
                    {
                        fe.SetWidth((size.width + crate::sidebar::Sidebar::extra_width(&view, size.width)) as f64)?;
                    }
                    parts.root.cast::<w::IUIElement>()?.UpdateLayout()?;
                    // The content keeps its size: the window grows by the
                    // pane, and the view fills it.
                    if let Some(size) = size {
                        resize_client(parts, size);
                    }
                    fe.SetWidth(f64::NAN)?;
                    self.nodes.get_mut(child).unwrap().parent = Some(*parent);
                    return Ok(());
                }
                // A popover isn't in its parent's canvas: it shows at it.
                if let Widget::Popover(popover) = &self.nodes[child].widget {
                    if !matches!(self.nodes.get(parent).map(|n| &n.widget), Some(Widget::Host(_) | Widget::Group(_))) {
                        violation(command, "a popover goes in a container");
                    }
                    popover.set_anchor(Some(self.element(*parent, command).cast()?))?;
                    self.nodes.get_mut(child).unwrap().parent = Some(*parent);
                    return Ok(());
                }
                if self.nodes[child].kind == WidgetKind::ToolbarItem {
                    // Items come after the window's content, and before its sidebar.
                    let content = self
                        .nodes
                        .values()
                        .filter(|n| {
                            n.parent == Some(*parent)
                                && !matches!(n.kind, WidgetKind::ToolbarItem | WidgetKind::Sidebar)
                        })
                        .count();
                    let Some(index) = index.checked_sub(content) else {
                        violation(command, "toolbar items go after the window's content")
                    };
                    let Some(Widget::Window(parts)) = self.nodes.get_mut(parent).map(|n| &mut n.widget) else {
                        violation(command, "toolbar items go in windows")
                    };
                    insert_toolbar_item(parts, *child, &child_element, index)?;
                    self.nodes.get_mut(child).unwrap().parent = Some(*parent);
                    self.toolbar_changed(*parent);
                    return Ok(());
                }
                match &self.nodes.get(parent).map(|n| &n.widget) {
                    Some(Widget::Tabs(tabs)) => {
                        if self.nodes[child].kind != WidgetKind::Container {
                            violation(command, "a Tabs' children are page hosts (Containers)");
                        }
                        tabs.insert(*index, &child_element)?;
                    }
                    // After its heading and card, which are behind it.
                    Some(Widget::Group(group)) => {
                        let children = group.canvas.cast::<w::IPanel>()?.Children()?;
                        let index = (*index as u32 + crate::group::PARTS).min(children.Size()?);
                        children.InsertAt(index, &child_element)?;
                    }
                    // After its line and grip, which is over it.
                    Some(Widget::Split(split)) => {
                        let children = split.canvas.cast::<w::IPanel>()?.Children()?;
                        let index = (*index as u32 + crate::split::PARTS).min(children.Size()?);
                        children.InsertAt(index, &child_element)?;
                        split.show()?;
                    }
                    Some(Widget::List(list)) => {
                        let Some(row) = self.nodes[child].row else {
                            violation(command, "a List's children are row hosts, a Table's cell hosts")
                        };
                        list.insert(row, self.nodes[child].column.unwrap_or(0), *child, child_element.clone());
                    }
                    Some(Widget::Tree(tree)) => {
                        let Some(row) = self.nodes[child].row else {
                            violation(command, "a Tree's children are row hosts")
                        };
                        tree.insert(row, *child, child_element.clone());
                    }
                    Some(Widget::Scroll(scroll)) => {
                        let content = scroll.cast::<w::IContentControl>()?;
                        if content.Content().is_ok_and(|c| !c.as_raw().is_null()) {
                            violation(command, "a ScrollView has a single native child (its content)");
                        }
                        // The content has a fixed size: at the default Stretch,
                        // XAML centers it when it's smaller than the viewport.
                        let fe: w::IFrameworkElement = child_element.cast()?;
                        fe.SetHorizontalAlignment(w::HorizontalAlignment::Left)?;
                        fe.SetVerticalAlignment(w::VerticalAlignment::Top)?;
                        content.SetContent(&child_element)?;
                        if !self.unconnected_scrolls.contains(parent) {
                            self.unconnected_scrolls.push(*parent);
                        }
                        let wheel = shift_wheel(scroll, &child_element)?;
                        self.nodes.get_mut(parent).unwrap().shift_wheel = Some(wheel);
                        let child_node = self.nodes.get_mut(child).unwrap();
                        child_node.scroll_content = true;
                        set_hit_testable(child_node)?;
                    }
                    Some(_) => {
                        let children = self.children(*parent, command)?;
                        let index = (*index as u32).min(children.Size()?);
                        children.InsertAt(index, &child_element)?;
                    }
                    None => violation(command, "parent does not exist"),
                }
                self.nodes.get_mut(child).unwrap().parent = Some(*parent);
            }
            Command::Remove { parent, child } => {
                if self.nodes.get(child).and_then(|n| n.parent) != Some(*parent) {
                    violation(command, "not a child of this parent");
                }
                let child_element = self.element(*child, command);
                if let Widget::Popover(popover) = &self.nodes[child].widget {
                    popover.set_anchor(None)?;
                    self.nodes.get_mut(child).unwrap().parent = None;
                    return Ok(());
                }
                if self.nodes[child].kind == WidgetKind::ToolbarItem
                    && let Some(Widget::Window(parts)) = self.nodes.get_mut(parent).map(|n| &mut n.widget)
                {
                    remove_toolbar_item(parts, *child)?;
                    self.toolbar_changed(*parent);
                    self.nodes.get_mut(child).unwrap().parent = None;
                    return Ok(());
                }
                if self.nodes[child].kind == WidgetKind::Sidebar
                    && let Some(Widget::Window(parts)) = self.nodes.get_mut(parent).map(|n| &mut n.widget)
                {
                    remove_sidebar(parts)?;
                    self.nodes.get_mut(child).unwrap().parent = None;
                    return Ok(());
                }
                match &self.nodes[parent].widget {
                    Widget::Tabs(tabs) => tabs.remove(&child_element)?,
                    Widget::List(list) => list.remove(
                        self.nodes[child].row.expect("inserted with a row"),
                        self.nodes[child].column.unwrap_or(0),
                    ),
                    Widget::Tree(tree) => tree.remove(self.nodes[child].row.expect("inserted with a row")),
                    Widget::Scroll(scroll) => {
                        scroll.cast::<w::IContentControl>()?.SetContent(None::<&IInspectable>)?;
                        self.nodes.get_mut(parent).unwrap().shift_wheel = None;
                        let child_node = self.nodes.get_mut(child).unwrap();
                        child_node.scroll_content = false;
                        set_hit_testable(child_node)?;
                    }
                    _ => {
                        let children = self.children(*parent, command)?;
                        let mut index = 0;
                        if children.IndexOf(&child_element, &mut index)? {
                            super::focus::keep_focus_near(&children, index, &child_element);
                            children.RemoveAt(index)?;
                        }
                        // A split's pane goes without its cut (see SetFrame).
                        if let Widget::Split(_) = &self.nodes[parent].widget {
                            child_element.SetClip(None::<&w::RectangleGeometry>)?;
                        }
                    }
                }
                self.nodes.get_mut(child).unwrap().parent = None;
            }
            Command::Destroy { id } => {
                // Through every window: a subtree's nodes are destroyed
                // after its root left the window, and `window_of` finds none.
                for window in &self.windows {
                    if let Some(Widget::Window(parts)) = self.nodes.get(window).map(|n| &n.widget)
                        && parts.focus.get() == Some(*id)
                    {
                        parts.focus.set(None);
                    }
                }
                let Some(node) = self.nodes.remove(id) else { violation(command, "node does not exist") };
                self.by_element.borrow_mut().remove(*id, &node.element);
                if let (Widget::DocumentTabs(_), Some(view)) = (&node.widget, &node.inner) {
                    self.by_element.borrow_mut().forget_also(view);
                }
                self.pending_show.retain(|w| w != id);
                self.forget(*id);
                self.menus.windows.remove(id);
                drop(node.revokers);
                // The app's handle may keep its child window: it just stops
                // showing.
                if let Widget::GpuSurface(surface) = &node.widget {
                    surface.detach();
                }
                self.commanding_layer.retain(|h| h != id);
                // Tabs in their window's title bar leave it.
                if let Widget::DocumentTabs(tabs) = &node.widget {
                    self.document_tabs.retain(|t| t != id);
                    if let Some(window) = tabs.window.take()
                        && let Some(Widget::Window(parts)) = self.nodes.get_mut(&window).map(|n| &mut n.widget)
                    {
                        take_tabs_from_title_bar(parts)?;
                    }
                }
                if let Widget::Window(parts) = node.widget {
                    let WindowParts { window, app_window, menu_revokers, modal, disabled, hwnd, .. } = *parts;
                    // A modal open over it won't enable it again: its handle
                    // may be another window's by then.
                    for other in &self.windows {
                        if let Some(Widget::Window(other)) = self.nodes.get_mut(other).map(|n| &mut n.widget) {
                            other.disabled.retain(|h| *h != hwnd);
                        }
                    }
                    drop(menu_revokers);
                    // What it disabled comes back before it closes, so its
                    // owner is the window that becomes active: `IsModal`
                    // enables the owner as it's cleared.
                    if modal.is_some()
                        && let Some(presenter) = super::windows::overlapped(&app_window)
                    {
                        _ = presenter.SetIsModal(false);
                    }
                    for other in disabled {
                        unsafe { _ = w::EnableWindow(other, true.into()) };
                    }
                    // Windows destroys an owner's windows with it, and XAML
                    // crashes closing one that's gone: a dialog the app hasn't
                    // destroyed yet stays, owned by none.
                    for dialog in &self.windows {
                        if let Some(Widget::Window(dialog)) = self.nodes.get(dialog).map(|n| &n.widget)
                            && dialog.modal.is_some_and(|(owner, _)| owner == Some(*id))
                        {
                            unsafe { w::SetWindowLongPtrW(dialog.hwnd, w::GWLP_HWNDPARENT, 0) };
                        }
                    }
                    window.cast::<w::IWindow>()?.Close()?;
                    if let Some(Some(Widget::Window(owner))) =
                        modal.and_then(|(owner, _)| owner).map(|o| self.nodes.get(&o).map(|n| &n.widget))
                    {
                        unsafe { _ = w::SetForegroundWindow(owner.hwnd) };
                    }
                }
            }
            Command::SetFrame { id, frame } => {
                let element = self.element(*id, command);
                // A popover is where its flyout shows, at this size.
                if let Widget::Popover(popover) = &self.nodes[id].widget {
                    return popover.set_size(frame.width() as f64, frame.height() as f64);
                }
                // A toolbar item is where the toolbar puts it, at this size;
                // an empty one is collapsed.
                if self.nodes[id].kind == WidgetKind::ToolbarItem
                    && let Some(window) = self.nodes[id].parent
                    && let Some(Widget::Window(parts)) = self.nodes.get_mut(&window).map(|n| &mut n.widget)
                {
                    let fe: w::IFrameworkElement = element.cast()?;
                    fe.SetWidth(frame.width() as f64)?;
                    fe.SetHeight(frame.height() as f64)?;
                    if let Some((_, container)) = parts.toolbar_items.iter().find(|(item, _)| item == id) {
                        let empty = frame.size.is_empty();
                        let visibility = if empty { w::Visibility::Collapsed } else { w::Visibility::Visible };
                        container.cast::<w::IUIElement>()?.SetVisibility(visibility)?;
                    }
                    self.toolbar_changed(window);
                    return Ok(());
                }
                // A page goes where its tab view shows pages, at this size.
                let (x, y) = match self.nodes[id].parent.and_then(|p| self.nodes.get(&p)).map(|p| &p.widget) {
                    Some(Widget::Tabs(tabs)) => tabs.page_origin(),
                    _ => (frame.x() as f64, frame.y() as f64),
                };
                w::Canvas::SetLeft(&element, x)?;
                w::Canvas::SetTop(&element, y)?;
                let fe: w::IFrameworkElement = element.cast()?;
                fe.SetWidth(frame.width() as f64)?;
                fe.SetHeight(frame.height() as f64)?;
                // A frame with no room (a hidden node, or one squeezed out)
                // shows nothing: a control's template minimums (a check
                // box's `MinWidth`, a button's padding) and a label's text
                // draw past a zero `Width`, and a canvas doesn't clip. Made
                // clear rather than collapsed: XAML never loads a collapsed
                // element, and some measure only once loaded (a progress
                // ring). Assistive technology doesn't find it either, as
                // the core's tree has no hidden node. A host shows nothing
                // of its own, and keeps its hit testing for `ClickThrough`.
                let empty = frame.width() <= 0.0 || frame.height() <= 0.0;
                let node = self.nodes.get_mut(id).unwrap();
                if node.no_room != empty && !matches!(node.widget, Widget::Host(_)) {
                    node.no_room = empty;
                    element.SetOpacity(if empty { 0.0 } else { 1.0 })?;
                    element.SetIsHitTestVisible(!empty)?;
                    set_accessibility_view(node)?;
                }
                if let Widget::Button(_) | Widget::Toggle(_) | Widget::MenuButton(_) = &self.nodes[id].widget {
                    super::controls::fit_icon_padding(&self.nodes[id])?;
                }
                if let Widget::List(list) = &self.nodes[id].widget {
                    list.set_width(frame.width());
                }
                if let Widget::Tree(tree) = &self.nodes[id].widget {
                    tree.set_width(frame.width());
                }
                let node = self.nodes.get_mut(id).unwrap();
                if matches!(node.widget, Widget::Label(_)) && node.label.width != Some(frame.width()) {
                    node.label.width = Some(frame.width());
                    super::truncate::show(node)?;
                }
                if let Widget::Group(group) = &self.nodes[id].widget {
                    group.place(frame.width() as f64, frame.height() as f64)?;
                }
                if let Widget::Split(split) = &self.nodes[id].widget {
                    split.set_size(frame.width() as f64, frame.height() as f64)?;
                }
                // A split's line follows its first pane.
                if let Some(Widget::Split(split)) =
                    self.nodes[id].parent.and_then(|p| self.nodes.get(&p)).map(|p| &p.widget)
                {
                    split.pane_placed(x, y, frame.width() as f64, frame.height() as f64)?;
                    // Cut at the divider: a pane left less room than its
                    // content (the app's least length lets it be) doesn't
                    // draw over the other, which a canvas would. The pane's
                    // clip is made once and moved after: a divider dragged
                    // places the panes every frame.
                    let rect = w::Rect { x: 0.0, y: 0.0, width: frame.width(), height: frame.height() };
                    match element.Clip() {
                        Ok(clip) => clip.cast::<w::IRectangleGeometry>()?.SetRect(rect)?,
                        Err(_) => {
                            let clip = w::RectangleGeometry::new()?;
                            clip.cast::<w::IRectangleGeometry>()?.SetRect(rect)?;
                            element.SetClip(&clip)?;
                        }
                    }
                }
                // The app draws its next frame at the new size: no waiting for
                // XAML's.
                if let Widget::GpuSurface(surface) = &self.nodes[id].widget {
                    surface.follow_frame();
                }
                if let (Some(row), Some(Widget::List(list))) =
                    (self.nodes[id].row, self.nodes[id].parent.and_then(|p| self.nodes.get(&p)).map(|p| &p.widget))
                {
                    list.set_row_height(row, self.nodes[id].column.unwrap_or(0), frame.height());
                }
                if let (Some(row), Some(Widget::Tree(tree))) =
                    (self.nodes[id].row, self.nodes[id].parent.and_then(|p| self.nodes.get(&p)).map(|p| &p.widget))
                {
                    tree.set_row_height(row, frame.height());
                }
            }
            Command::SetA11y { id, a11y } => {
                self.element(*id, command);
                // On the control itself, not the Border a native render sits in.
                let element = self.nodes[id].control().clone();
                let A11yProps { label, description, hidden, .. } = a11y;
                // An empty name means "derive it from the content".
                let named_by_label = matches!(
                    self.nodes[id].widget,
                    Widget::Switch(_)
                        | Widget::Select(_)
                        | Widget::RadioGroup(_)
                        | Widget::Slider { .. }
                        | Widget::Number { .. }
                        | Widget::ColorWell { .. }
                        | Widget::Progress(_)
                        | Widget::Spinner(_)
                );
                let node = self.nodes.get_mut(id).unwrap();
                // A label cut off at its start or middle is named by its
                // whole text, unless the app named it.
                if let Widget::Label(_) = node.widget {
                    node.label.name = label.clone();
                    super::truncate::show(node)?;
                } else if !named_by_label || label.is_some() {
                    w::AutomationProperties::SetName(&element, label.as_deref().unwrap_or(""))?;
                }
                node.description = description.clone();
                set_help_text(node)?;
                node.a11y_hidden = *hidden;
                set_accessibility_view(node)?;
            }
            Command::SetWindowSize { id, size } => match self.nodes.get_mut(id).map(|n| &mut n.widget) {
                Some(Widget::Window(parts)) => {
                    if !in_full_screen(&parts.app_window) {
                        parts.requested = Some(*size);
                        // A locked height moves first, which Windows may
                        // apply itself: the resize uses the insets from
                        // before (see `apply_min_size`).
                        let insets = client_insets(parts, scale_of(parts));
                        if parts.height_locked {
                            apply_min_size(parts);
                        }
                        resize_client_with(parts, *size, insets);
                        parts.frames.sized();
                    }
                }
                _ => violation(command, "not a window"),
            },
            Command::SetFocusOrder { window, order } => match self.nodes.get(window).map(|n| &n.widget) {
                // XAML scopes TabIndex to each container, so it can't express
                // a window-wide order across nested hosts: Tab is handled on
                // the window's root instead (see `tab`).
                Some(Widget::Window(parts)) => *parts.tab_order.borrow_mut() = order.clone(),
                _ => violation(command, "not a window"),
            },
            Command::ScrollTo { id, offset } => match self.nodes.get(id).map(|n| &n.widget) {
                Some(Widget::Scroll(scroll)) => {
                    let node = &self.nodes[id];
                    scroll_now(&self.emitter, *id, &node.offset, &scroll.cast()?, *offset)?;
                }
                Some(Widget::List(list)) => list.scroll_to(*offset)?,
                Some(Widget::Tree(tree)) => tree.scroll_to(*offset)?,
                _ => violation(command, "not a ScrollView, List, Table or Tree"),
            },
            Command::Focus { id } => {
                self.element(*id, command);
                let focused = self.focus(*id, w::FocusState::Programmatic);
                if let Some(parts) = self.window_of(*id) {
                    *parts.wanted_focus.borrow_mut() = (!focused).then_some((*id, None));
                }
            }
            // Not shown yet, it takes the foreground when it is.
            Command::Present { window } => match self.nodes.get(window).map(|n| &n.widget) {
                Some(Widget::Window(parts)) => {
                    if parts.shown.get() {
                        crate::instance::raise(parts.hwnd);
                    }
                }
                _ => violation(command, "not a window"),
            },
            Command::CentreWindow { window } => match self.nodes.get_mut(window).map(|n| &mut n.widget) {
                Some(Widget::Window(parts)) => super::windows::centre_window(parts),
                _ => violation(command, "not a window"),
            },
            Command::SelectText { id, range } => {
                let Some(node) = self.nodes.get(id) else { violation(command, "node does not exist") };
                if !matches!(
                    node.widget,
                    Widget::Field(_) | Widget::TextArea { .. } | Widget::Password(_) | Widget::Search(_)
                ) {
                    violation(command, "not a text field or text area");
                }
                // Selected once it has focus, if it's still waiting for it.
                match self.window_of(*id).map(|p| p.wanted_focus.borrow_mut()) {
                    Some(mut wanted) if wanted.as_ref().is_some_and(|(w, _)| w == id) => {
                        *wanted = Some((*id, Some(range.clone())));
                    }
                    _ => super::selection::select(node, range.clone())?,
                }
            }
            Command::ScrollToRow { id, row } => match self.nodes.get(id).map(|n| &n.widget) {
                Some(Widget::List(list)) => list.scroll_to_row(*row)?,
                Some(Widget::Tree(tree)) => tree.scroll_to_row(*row)?,
                _ => violation(command, "not a List"),
            },
            Command::SpliceRows { id, at, remove, insert } => match self.nodes.get(id).map(|n| &n.widget) {
                Some(Widget::List(list)) => list.splice_rows(*at, *remove, insert)?,
                _ => violation(command, "not a List"),
            },
        }
        Ok(())
    }

    /// Notes what a command names, for the work after the batch.
    pub(super) fn touch(&mut self, command: &Command) {
        let (first, second) = match command {
            Command::Create { id, .. }
            | Command::SetProp { id, .. }
            | Command::SetFrame { id, .. }
            | Command::SetWindowSize { id, .. }
            | Command::ScrollTo { id, .. }
            | Command::ScrollToRow { id, .. }
            | Command::SpliceRows { id, .. } => (Some(*id), None),
            Command::Insert { parent, child, .. } | Command::Remove { parent, child } => (Some(*parent), Some(*child)),
            _ => (None, None),
        };
        self.touched.extend(first.into_iter().chain(second));
    }

    /// Drops a destroyed node from what the work after a batch looks at.
    fn forget(&mut self, id: NodeId) {
        self.windows.retain(|w| *w != id);
        self.unattached_surfaces.retain(|s| *s != id);
        self.unconnected_scrolls.retain(|s| *s != id);
        self.lists.remove(&id);
        if self.pending_icon_set.remove(&id) {
            self.pending_icons.retain(|i| *i != id);
        }
    }

    /// A window's toolbar items changed: its toolbar is updated once,
    /// after the batch, since each update lays out the whole window.
    fn toolbar_changed(&mut self, window: NodeId) {
        if !self.pending_toolbars.contains(&window) {
            self.pending_toolbars.push(window);
        }
    }

    pub(super) fn update_toolbars(&mut self) {
        for window in std::mem::take(&mut self.pending_toolbars) {
            if let Some(Widget::Window(parts)) = self.nodes.get_mut(&window).map(|n| &mut n.widget)
                && let Err(error) = lay_out_new_items(parts).and_then(|()| update_toolbar(parts))
            {
                panic!("winui backend: updating window {window}'s toolbar failed: {error}");
            }
        }
    }

    /// Brings scroll views' content into XAML's live tree. A new
    /// `ScrollViewer` shows its content only once a layout pass has applied
    /// its template, and XAML measures only elements in the live tree: until
    /// then, controls in it measured as if untemplated (buttons 0 wide).
    /// Scroll views inside scroll views connect one level per pass. Only
    /// those given content that isn't live yet are looked at: a templated
    /// one keeps its content live wherever it goes.
    pub(super) fn connect_scroll_content(&mut self) {
        let live = |element: &w::UIElement| {
            element.cast::<w::IUIElement>().and_then(|e| e.XamlRoot()).is_ok_and(|r| !r.as_raw().is_null())
        };
        let content_of = |scroll: &w::UIElement| -> Option<w::UIElement> {
            let content = scroll.cast::<w::IContentControl>().ok()?.Content().ok()?;
            if content.as_raw().is_null() { None } else { content.cast().ok() }
        };
        loop {
            let waiting = self.unconnected_scrolls.iter().find_map(|id| {
                let node = self.nodes.get(id)?;
                let content = content_of(&node.element)?;
                (live(&node.element) && !live(&content)).then(|| node.element.clone())
            });
            let Some(scroll) = waiting else { break };
            _ = scroll.cast::<w::IUIElement>().and_then(|e| e.UpdateLayout());
            if !content_of(&scroll).is_some_and(|c| live(&c)) {
                // Nothing more to do this batch; don't spin.
                break;
            }
        }
        let nodes = &self.nodes;
        self.unconnected_scrolls.retain(|id| {
            nodes.get(id).and_then(|node| content_of(&node.element)).is_some_and(|content| !live(&content))
        });
    }

    /// The lists and tables the batch touched: a command named them, one
    /// of their rows or cells (or what's in them), or a node they're in.
    pub(super) fn touched_lists(&mut self) -> Vec<NodeId> {
        let touched = std::mem::take(&mut self.touched);
        let parent = |id: NodeId| self.nodes.get(&id).and_then(|n| n.parent);
        let mut lists = HashSet::new();
        // The lists a touched node is in (or is).
        for id in &touched {
            let mut current = Some(*id);
            while let Some(id) = current {
                if self.lists.contains(&id) {
                    lists.insert(id);
                }
                current = parent(id);
            }
        }
        // The lists in a touched node.
        for list in &self.lists {
            let mut current = parent(*list);
            while let Some(id) = current {
                if touched.contains(&id) {
                    lists.insert(*list);
                    break;
                }
                current = parent(id);
            }
        }
        lists.into_iter().collect()
    }

    /// Lets list views lay out now rather than at XAML's next layout pass:
    /// they realise the containers of the rows in view, and the rows they
    /// report are built in the same run-loop turn. Their handlers only
    /// touch their own data and emit. Rows XAML realises later, the lists
    /// report themselves.
    pub(super) fn layout_lists(&self, lists: &[NodeId]) {
        for id in lists {
            match self.nodes.get(id).map(|n| &n.widget) {
                Some(Widget::List(list)) => list.layout(),
                Some(Widget::Tree(tree)) => tree.layout(),
                _ => {}
            }
        }
    }

    /// Gives GPU surfaces that are now in a window their child windows.
    pub(super) fn attach_surfaces(&mut self) {
        let mut waiting = std::mem::take(&mut self.unattached_surfaces);
        waiting.retain(|id| {
            let Some(Widget::GpuSurface(surface)) = self.nodes.get(id).map(|n| &n.widget) else { return false };
            if surface.is_attached() {
                return false;
            }
            let Some(parts) = self.window_of(*id) else { return true };
            if let Err(error) = surface.attach(parts.hwnd) {
                panic!("winui backend: a GpuSurface's child window: {error}");
            }
            false
        });
        self.unattached_surfaces = waiting;
    }

    /// Puts document tabs that are the window's in their window's title
    /// bar, and back in their place in the content when they stop being
    /// the window's (their style, or another window), or can't be (a
    /// toolbar or menu bar the app put in the title bar).
    pub(super) fn place_document_tabs(&mut self) {
        for id in self.document_tabs.clone() {
            let Some(Widget::DocumentTabs(tabs)) = self.nodes.get(&id).map(|n| &n.widget) else { continue };
            let style = tabs.style.get().unwrap_or_default();
            let window = self.window_of(id).map(|parts| parts.node);
            let window = window.filter(|_| style != DocumentTabsStyle::Strip).filter(|w| {
                matches!(self.nodes.get(w).map(|n| &n.widget), Some(Widget::Window(parts)) if takes_title_tabs(parts, id))
            });
            let was = tabs.window.get();
            if was == window {
                continue;
            }
            let view = tabs.view.clone();
            if let Err(error) = (|| -> R<()> {
                if let Some(was) = was
                    && let Some(Widget::Window(parts)) = self.nodes.get_mut(&was).map(|n| &mut n.widget)
                {
                    take_tabs_from_title_bar(parts)?;
                }
                let Some(Widget::DocumentTabs(tabs)) = self.nodes.get(&id).map(|n| &n.widget) else { return Ok(()) };
                match window {
                    Some(_) => tabs.leave_grid()?,
                    None => tabs.back_to_grid()?,
                }
                tabs.window.set(window);
                if let Some(window) = window
                    && let Some(Widget::Window(parts)) = self.nodes.get_mut(&window).map(|n| &mut n.widget)
                {
                    put_tabs_in_title_bar(parts, id, &view)?;
                }
                Ok(())
            })() {
                panic!("winui backend: placing document tabs {id}: {error}");
            }
            // In the title bar, they take no room in the content.
            self.emitter().emit(id, UiEvent::Remeasure);
        }
    }

    /// Puts headers and sidebar panes on Mica Alt's commanding layer, as
    /// the chosen tab is, while their window's tabs are in its title bar:
    /// File Explorer's command bar sits on its chosen tab's colour, and
    /// WinUI's guidance puts navigation there too. Elsewhere they're left
    /// as they are, unfilled.
    pub(super) fn place_commanding_layer(&mut self) {
        for id in self.commanding_layer.clone() {
            let tabs = self.window_of(id).is_some_and(|parts| parts.title_tabs.is_some());
            let Some(node) = self.nodes.get_mut(&id) else { continue };
            let filled = tabs && (node.header == Some(true) || node.sidebar_pane == Some(true));
            if node.on_commanding_layer == filled {
                continue;
            }
            node.on_commanding_layer = filled;
            if let Err(error) = (|| -> R<()> {
                let element = node.element.cast::<w::IFrameworkElement>()?;
                match filled {
                    true => element.SetStyle(&commanding_layer_style()?)?,
                    false => element.SetStyle(None::<&w::Style>)?,
                }
                set_hit_testable(node)
            })() {
                panic!("winui backend: filling {id} as the commanding layer: {error}");
            }
        }
    }

    /// The window `id` is in (or is).
    pub(super) fn window_of(&self, id: NodeId) -> Option<&WindowParts> {
        let mut current = Some(id);
        while let Some(id) = current {
            let node = self.nodes.get(&id)?;
            if let Widget::Window(parts) = &node.widget {
                return Some(parts);
            }
            current = node.parent;
        }
        None
    }

    /// Reports a value the user changed through us (a toggle, typing) right
    /// away; XAML's change events arrive later and find it reported.
    pub(super) fn report_value(&self, id: NodeId) {
        let Some(node) = self.nodes.get(&id) else { return };
        let changed = match &node.widget {
            Widget::Field(f) | Widget::TextArea { field: f, .. } => {
                f.cast::<w::ITextBox>().and_then(|f| box_text(&f)).ok().and_then(|text| {
                    let mut shown = node.shown_text.borrow_mut();
                    (!shows(&text, &shown)).then(|| {
                        *shown = text.clone();
                        EventValue::Text(text)
                    })
                })
            }
            Widget::Password(f) => f.cast::<w::IPasswordBox>().and_then(|f| f.Password()).ok().and_then(|text| {
                let mut shown = node.shown_text.borrow_mut();
                (*shown != text).then(|| {
                    *shown = text.clone();
                    EventValue::Text(text)
                })
            }),
            Widget::Search(s) => search_text(s).and_then(|text| {
                let mut shown = node.shown_text.borrow_mut();
                (*shown != text).then(|| {
                    *shown = text.clone();
                    EventValue::Text(text)
                })
            }),
            Widget::Slider { slider, .. } => slider
                .cast::<w::IRangeBase>()
                .and_then(|r| r.Value())
                .ok()
                .and_then(|v| (node.shown_number.replace(v) != v).then_some(EventValue::Number(v))),
            Widget::Number { number, .. } => number
                .cast::<w::INumberBox>()
                .and_then(|n| n.Value())
                .ok()
                .filter(|v| !v.is_nan())
                .and_then(|v| (node.shown_number.replace(v) != v).then_some(EventValue::Number(v))),
            Widget::ColorWell { picker, shown, .. } => picker
                .Color()
                .ok()
                .map(super::controls::opaque)
                .and_then(|c| (shown.replace(Some(c)) != Some(c)).then_some(EventValue::Color(c))),
            Widget::Select(combo) => combo
                .cast::<w::ISelector>()
                .and_then(|s| s.SelectedIndex())
                .ok()
                .and_then(|i| (i >= 0 && node.shown_index.replace(i) != i).then_some(EventValue::Index(i as usize))),
            Widget::RadioGroup(group) => group
                .SelectedIndex()
                .ok()
                .and_then(|i| (i >= 0 && node.shown_index.replace(i) != i).then_some(EventValue::Index(i as usize))),
            Widget::Checkbox(_) | Widget::Switch(_) | Widget::Toggle(_) => {
                let value = match &node.widget {
                    Widget::Checkbox(b) => b.cast::<w::IToggleButton>().and_then(|b| b.IsChecked()).ok(),
                    Widget::Toggle(b) => b.cast::<w::IToggleButton>().and_then(|b| b.IsChecked()).ok(),
                    Widget::Switch(s) => s.cast::<w::IToggleSwitch>().and_then(|s| s.IsOn()).ok(),
                    _ => None,
                };
                value.and_then(|v| {
                    let was_mixed = node.shown_mixed.replace(false);
                    (node.shown_checked.replace(v) != v || was_mixed).then_some(EventValue::Bool(v))
                })
            }
            _ => None,
        };
        if let Some(value) = changed {
            // A search box's edit is a search too, as its TextChanged is,
            // unless only on Return (an emptied field still searches).
            let search = match (&node.widget, &value) {
                (Widget::Search(_), EventValue::Text(text))
                    if node.search_on_return.get() != Some(true) || text.is_empty() =>
                {
                    Some(text.clone())
                }
                _ => None,
            };
            self.emitter.emit(id, UiEvent::Changed(value));
            if let Some(text) = search {
                self.emitter.emit(id, UiEvent::Search(text));
            }
        }
    }

    fn children(&self, parent: NodeId, command: &Command) -> R<w::UIElementCollection> {
        match &self.nodes.get(&parent).map(|n| &n.widget) {
            Some(Widget::Window(parts)) => parts.host.cast::<w::IPanel>()?.Children(),
            Some(Widget::Host(canvas)) => canvas.cast::<w::IPanel>()?.Children(),
            Some(Widget::Group(group)) => group.canvas.cast::<w::IPanel>()?.Children(),
            Some(Widget::Split(split)) => split.canvas.cast::<w::IPanel>()?.Children(),
            Some(Widget::Popover(popover)) => popover.host.cast::<w::IPanel>()?.Children(),
            Some(_) => violation(command, "not a container"),
            None => violation(command, "node does not exist"),
        }
    }
}
