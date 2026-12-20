//! Applying commands, checking each against the protocol.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use mitsuami_core::a11y::A11yProps;
use mitsuami_core::{
    Command, Insets, NodeId, Point, Prop, Rect, RowKey, SelectionMode, Size, SurfaceHandle, UiEvent, WidgetKind,
    find_prop,
};

use super::state::violation;
use super::{HeadlessBackend, HeadlessNode, HeadlessSurface, State};

impl HeadlessBackend {
    pub(super) fn apply_batch(&mut self, batch: &[Command]) {
        let mut state = self.state.borrow_mut();
        // The nodes the batch named, and their parents: the lists to place
        // again and the nodes to check after it are among them.
        let mut touched = BTreeSet::new();
        // Children removed or destroyed, taken out of their parents'
        // lists together once a run of them ends: one at a time scanned
        // the siblings for each (`unlink`).
        let mut unlinked: BTreeMap<NodeId, HashSet<NodeId>> = BTreeMap::new();
        for command in batch {
            if state.recording {
                state.log.push(command.clone());
            }
            if !matches!(command, Command::Remove { .. } | Command::Destroy { .. }) {
                state.unlink(&mut unlinked);
            }
            state.touch(command, &mut touched);
            match command {
                Command::Create { id, kind, props } => {
                    if state.nodes.contains_key(id) {
                        violation(command, "node already exists");
                    }
                    if *kind == WidgetKind::Fragment {
                        violation(command, "fragments are core-only");
                    }
                    if matches!(kind, WidgetKind::Custom(_)) && find_prop!(props, Custom).is_none() {
                        violation(command, "custom widgets are created with their Prop::Custom");
                    }
                    if *kind == WidgetKind::Native && find_prop!(props, Native).is_none() {
                        violation(command, "native views are created with their Prop::Native");
                    }
                    if let Some(prop) = props.iter().find(|p| !p.applies_to(*kind)) {
                        violation(command, &format!("a {kind:?} doesn't take {prop:?}"));
                    }
                    state.nodes.insert(
                        *id,
                        HeadlessNode {
                            kind: *kind,
                            props: props.clone(),
                            a11y: A11yProps::default(),
                            frame: Rect::ZERO,
                            parent: None,
                            children: Vec::new(),
                            scroll_offset: Point::ZERO,
                            viewport_insets: Insets::ZERO,
                            classic_bars: None,
                            shown: BTreeSet::new(),
                            placed: Vec::new(),
                            placed_index: Default::default(),
                            heights: BTreeMap::new(),
                            column_widths: Vec::new(),
                            natural_height: 0.0,
                            bare_heights: BTreeMap::new(),
                            surface: None,
                            windowed: None,
                            restored: None,
                            position: None,
                            centre_on_place: false,
                            row_set: None,
                        },
                    );
                    if find_prop!(props, Maximized) == Some(true) {
                        state.maximize(*id, true);
                    }
                    // A tree says how it indents its rows, as platforms do
                    // once they've made it.
                    if *kind == WidgetKind::Tree {
                        state.emit(*id, UiEvent::TreeIndent(super::metrics::TREE_INDENT));
                    }
                    // A log given its text and `FollowsEnd` starts at its end.
                    if *kind == WidgetKind::TextArea && find_prop!(props, FollowsEnd) == Some(true) {
                        state.follow_to_end(*id);
                    }
                    if *kind == WidgetKind::GpuSurface {
                        let surface = SurfaceHandle::new(HeadlessSurface);
                        state.nodes.get_mut(id).unwrap().surface = Some(surface.clone());
                        state.emit(*id, UiEvent::SurfaceReady(surface));
                        // A grab focuses its surface, once it's in a window.
                        if find_prop!(props, KeyboardGrab) == Some(true) && state.window_of(*id).is_some() {
                            state.focus(*id);
                        }
                    }
                }
                Command::SetProp { id, prop } => {
                    let kind = state.node(*id, command).kind;
                    if !prop.applies_to(kind) {
                        violation(command, &format!("a {kind:?} doesn't take {prop:?}"));
                    }
                    // New text puts the caret at its end.
                    if let Prop::Value(text) = prop
                        && state.focused == Some(*id)
                        && find_prop!(state.nodes[id].props, Value).as_ref() != Some(text)
                    {
                        state.selection = None;
                    }
                    let text_area = state.nodes[id].kind == WidgetKind::TextArea;
                    let following = find_prop!(state.nodes[id].props, FollowsEnd) == Some(true);
                    if matches!(prop, Prop::Value(_)) && text_area {
                        state.set_text_area_value(*id, prop.clone());
                    } else if *prop == Prop::FollowsEnd(true) && text_area && !following {
                        // Turned on, it starts at its end.
                        state.set_prop(*id, prop.clone());
                        state.follow_to_end(*id);
                    } else {
                        state.set_prop(*id, prop.clone());
                    }
                    // A grab focuses its surface, if it's in a window: a
                    // platform can't focus a control no window shows.
                    if *prop == Prop::KeyboardGrab(true) && state.window_of(*id).is_some() {
                        state.focus(*id);
                    }
                    match prop {
                        Prop::FullScreen(on) => state.fill_screen(*id, *on),
                        Prop::Maximized(on) => state.maximize(*id, *on),
                        Prop::Frame(frame) if state.nodes[id].position.is_some() => state.place(*id, *frame),
                        Prop::MinSize(_) => {
                            let size = state.nodes[id].frame.size;
                            state.resize(*id, size);
                        }
                        _ => {}
                    }
                    if let Prop::TreeRows(rows) = prop {
                        super::lists::check_tree_rows(command, rows);
                    }
                    // The rows that load are rows that show, sent after them.
                    if let Prop::TreeLoading(loading) = prop {
                        let rows = super::lists::tree_rows(&state.nodes[id]);
                        if let Some(row) = loading.iter().find(|r| !rows.iter().any(|t| t.row == **r)) {
                            violation(command, &format!("loading tree row {row:?} doesn't show"));
                        }
                    }
                    // Like native lists, removing rows deselects them.
                    let rows: Option<Box<dyn Iterator<Item = RowKey>>> = match prop {
                        Prop::Rows(rows) => Some(Box::new(rows.iter().copied())),
                        Prop::TreeRows(rows) => Some(Box::new(rows.iter().map(|r| r.row))),
                        _ => None,
                    };
                    if let Some(rows) = rows {
                        let selected = find_prop!(state.nodes[id].props, Selected).unwrap_or_default();
                        let rows: BTreeSet<RowKey> = if selected.is_empty() { BTreeSet::new() } else { rows.collect() };
                        let kept: Vec<RowKey> = selected.iter().copied().filter(|k| rows.contains(k)).collect();
                        if kept != selected {
                            state.select(*id, kept);
                        }
                    }
                    // A mode that holds fewer rows lets go of the others:
                    // none, or all but the first.
                    if let Prop::SelectionMode(mode) = prop {
                        let selected = find_prop!(state.nodes[id].props, Selected).unwrap_or_default();
                        let kept = match mode {
                            SelectionMode::None => Vec::new(),
                            SelectionMode::Single => selected.iter().take(1).copied().collect(),
                            SelectionMode::Multiple => selected.clone(),
                        };
                        if kept != selected {
                            state.select(*id, kept);
                        }
                    }
                }
                Command::Insert { parent, child, index } => {
                    if let Some(p) = state.node(*child, command).parent {
                        violation(command, &format!("child is still attached to {p}"));
                    }
                    let parent_node = state.node(*parent, command);
                    if parent_node.kind == WidgetKind::ScrollView && !parent_node.children.is_empty() {
                        violation(command, "a ScrollView has a single native child (its content)");
                    }
                    let siblings = &mut state.node(*parent, command).children;
                    if *index > siblings.len() {
                        violation(command, &format!("index out of bounds (len {})", siblings.len()));
                    }
                    siblings.insert(*index, *child);
                    state.node(*child, command).parent = Some(*parent);
                }
                Command::Remove { parent, child } => {
                    state.node(*parent, command);
                    // Both sides of a link are kept together, so the child
                    // says whether it's in the parent's list.
                    if state.node(*child, command).parent != Some(*parent) {
                        violation(command, "not a child of this parent");
                    }
                    state.node(*child, command).parent = None;
                    unlinked.entry(*parent).or_default().insert(*child);
                }
                Command::Destroy { id } => {
                    let node = state.nodes.remove(id).unwrap_or_else(|| violation(command, "node does not exist"));
                    if let Some(parent) = node.parent.filter(|p| state.nodes.contains_key(p)) {
                        unlinked.entry(parent).or_default().insert(*id);
                    }
                    for child in node.children {
                        if let Some(child) = state.nodes.get_mut(&child) {
                            child.parent = None;
                        }
                    }
                    if state.focused == Some(*id) {
                        state.focused = None;
                    }
                    if state.active_window == Some(*id) {
                        state.active_window = None;
                    }
                    state.focus_orders.remove(id);
                }
                Command::SetFrame { id, frame } => {
                    let node = state.node(*id, command);
                    if node.kind == WidgetKind::Window {
                        violation(command, "window frames belong to the platform");
                    }
                    if node.kind == WidgetKind::Sidebar {
                        violation(command, "a sidebar's frame belongs to the platform");
                    }
                    // A text area's text scrolls no further than its end, and
                    // one following its end keeps to it as it's resized.
                    if node.kind == WidgetKind::TextArea {
                        let follows = find_prop!(node.props, FollowsEnd) == Some(true);
                        let was_at_end = node.scroll_offset.y >= state.text_area_end(*id) - 0.5;
                        state.nodes.get_mut(id).unwrap().frame = *frame;
                        let end = state.text_area_end(*id);
                        let offset = &mut state.nodes.get_mut(id).unwrap().scroll_offset;
                        offset.y = if follows && was_at_end { end } else { offset.y.min(end) };
                    } else {
                        node.frame = *frame;
                    }
                    state.size_surface(*id);
                }
                Command::SetA11y { id, a11y } => state.node(*id, command).a11y = a11y.clone(),
                Command::SetWindowSize { id, size } => {
                    state.node(*id, command);
                    state.resize(*id, *size);
                }
                Command::SetFocusOrder { window, order } => {
                    if state.node(*window, command).kind != WidgetKind::Window {
                        violation(command, "not a window");
                    }
                    for id in order {
                        state.node(*id, command);
                    }
                    state.focus_orders.insert(*window, order.clone());
                }
                Command::ScrollTo { id, offset } => {
                    if !state.node(*id, command).kind.scrolls() {
                        violation(command, "not a ScrollView, List or Table");
                    }
                    state.scroll(*id, *offset);
                }
                Command::Focus { id } => {
                    state.node(*id, command);
                    state.focus(*id);
                }
                Command::Present { window } => {
                    if state.node(*window, command).kind != WidgetKind::Window {
                        violation(command, "not a window");
                    }
                    state.activate_window(*window);
                }
                Command::CentreWindow { window } => {
                    if state.node(*window, command).kind != WidgetKind::Window {
                        violation(command, "not a window");
                    }
                    if state.nodes[window].position.is_some() {
                        state.centre(*window);
                    } else {
                        // Not placed yet: centred as it is.
                        state.nodes.get_mut(window).unwrap().centre_on_place = true;
                    }
                }
                Command::SelectText { id, range } => {
                    let node = state.node(*id, command);
                    if !matches!(
                        node.kind,
                        WidgetKind::TextInput
                            | WidgetKind::PasswordInput
                            | WidgetKind::SearchInput
                            | WidgetKind::TextArea
                    ) {
                        violation(command, "not a text field or text area");
                    }
                    let len = find_prop!(node.props, Value).map_or(0, |v| v.chars().count());
                    if range.start > range.end || range.end > len {
                        violation(command, "a selection past the text");
                    }
                    if state.focused != Some(*id) {
                        violation(command, "a selection of a field without focus");
                    }
                    state.selection = Some(range.clone());
                }
                Command::ScrollToRow { id, row } => {
                    if !state.node(*id, command).kind.has_rows() {
                        violation(command, "not a List or Table");
                    }
                    state.place_rows(*id);
                    state.reveal(*id, *row);
                }
                Command::SpliceRows { id, at, remove, insert } => {
                    if !matches!(state.node(*id, command).kind, WidgetKind::List | WidgetKind::Table) {
                        violation(command, "not a List or Table");
                    }
                    super::lists::splice_rows(state.nodes.get_mut(id).expect("checked"), command, *at, *remove, insert);
                    // Like native lists, removing rows deselects them.
                    let selected = find_prop!(state.nodes[id].props, Selected).unwrap_or_default();
                    if !selected.is_empty() {
                        let rows = state.nodes[id].row_set.as_ref().expect("made by the splice");
                        let kept: Vec<RowKey> = selected.iter().copied().filter(|k| rows.contains(k)).collect();
                        if kept != selected {
                            state.select(*id, kept);
                        }
                    }
                }
            }
        }
        state.unlink(&mut unlinked);
        touched.retain(|id| state.nodes.contains_key(id));
        // Windows show once the batch that made them is in: placed then,
        // and every window's frame reported if it moved.
        state.place_new_windows();
        state.report_frames();
        if let Some(last) = batch.last() {
            // New data, sizes or rows: what's in view may have changed. Only
            // in the lists the batch touched: the others are as they were.
            let lists: Vec<NodeId> = touched.iter().copied().filter(|id| state.nodes[id].kind.has_rows()).collect();
            for list in &lists {
                if state.nodes[list].kind == WidgetKind::Table {
                    state.size_columns(*list);
                }
                state.place_rows(*list);
            }
            state.check_lists(last, &touched);
            state.check_toolbars(last, &touched);
            state.check_tabs(last, &touched);
            let scrolls: Vec<NodeId> =
                touched.iter().copied().filter(|id| state.nodes[id].classic_bars.is_some()).collect();
            for scroll in scrolls {
                state.show_classic_bars(scroll);
            }
            for list in lists {
                let offset = state.nodes[&list].scroll_offset;
                let y = state.clamp_list(list, offset.y);
                if y != offset.y {
                    state.scroll(list, Point::new(offset.x, y));
                }
                state.show_rows(list);
            }
        }
    }
}

impl State {
    /// Adds the nodes a command names, and their parents (a list, for its
    /// hosts' frames and props), to `touched`.
    fn touch(&self, command: &Command, touched: &mut BTreeSet<NodeId>) {
        let ids = match command {
            Command::Create { id, .. }
            | Command::SetProp { id, .. }
            | Command::Destroy { id }
            | Command::SetFrame { id, .. }
            | Command::ScrollToRow { id, .. }
            | Command::SpliceRows { id, .. } => [Some(*id), None],
            Command::Insert { parent, child, .. } | Command::Remove { parent, child } => [Some(*parent), Some(*child)],
            _ => [None, None],
        };
        for id in ids.into_iter().flatten() {
            touched.insert(id);
            touched.extend(self.nodes.get(&id).and_then(|n| n.parent));
        }
    }

    /// Takes children removed or destroyed out of their parents' lists,
    /// each parent's once.
    fn unlink(&mut self, unlinked: &mut BTreeMap<NodeId, HashSet<NodeId>>) {
        for (parent, gone) in std::mem::take(unlinked) {
            if let Some(node) = self.nodes.get_mut(&parent) {
                node.children.retain(|c| !gone.contains(c));
            }
        }
    }

    /// Checks that toolbar items are in windows, after their content, and
    /// that a window has at most one sidebar, after them, whose selection
    /// is one of its items. Only `touched` nodes can have changed.
    pub(super) fn check_toolbars(&self, command: &Command, touched: &BTreeSet<NodeId>) {
        for (id, node) in touched.iter().map(|id| (id, &self.nodes[id])) {
            let kind = |c: &NodeId| self.nodes[c].kind;
            let sidebars = node.children.iter().filter(|c| kind(c) == WidgetKind::Sidebar).count();
            if sidebars > 0 && node.kind != WidgetKind::Window {
                violation(command, &format!("{id} has a sidebar but isn't a window"));
            }
            if sidebars > 1 {
                violation(command, &format!("window {id} has {sidebars} sidebars"));
            }
            if sidebars == 1 && node.children.last().map(kind) != Some(WidgetKind::Sidebar) {
                violation(command, &format!("window {id}'s sidebar isn't after its content and toolbar items"));
            }
            // A container's popovers come after its content.
            let popovers = node.children.iter().filter(|c| kind(c) == WidgetKind::Popover).count();
            if popovers > 0 && (!node.kind.is_container() || node.kind == WidgetKind::Window) {
                violation(command, &format!("{id} has a popover but isn't a container"));
            }
            if node.children[node.children.len() - popovers..].iter().any(|c| kind(c) != WidgetKind::Popover) {
                violation(command, &format!("{id}'s popovers aren't after its content"));
            }
            let children = &node.children[..node.children.len() - sidebars];
            let items = children.iter().filter(|c| kind(c) == WidgetKind::ToolbarItem).count();
            if items > 0 && node.kind != WidgetKind::Window {
                violation(command, &format!("{id} has toolbar items but isn't a window"));
            }
            let content = children.len() - items;
            if children[content..].iter().any(|c| kind(c) != WidgetKind::ToolbarItem) {
                violation(command, &format!("window {id}'s toolbar items aren't after its content"));
            }
            if node.kind == WidgetKind::Sidebar {
                let count: usize =
                    find_prop!(node.props, Sections).unwrap_or_default().iter().map(|s| s.items.len()).sum();
                if find_prop!(node.props, SelectedIndex).flatten().is_some_and(|i| i >= count) {
                    violation(command, &format!("sidebar {id}'s selection isn't one of its {count} items"));
                }
            }
        }
    }

    /// Checks that a tab view's children are page hosts, one per title,
    /// and that it shows one of them (none only without pages); and that
    /// document tabs have no children and choose one of their tabs.
    pub(super) fn check_tabs(&self, command: &Command, touched: &BTreeSet<NodeId>) {
        for (id, node) in touched.iter().map(|id| (id, &self.nodes[id])) {
            // Document tabs have no pages: one tab chosen, none only without.
            if node.kind == WidgetKind::DocumentTabs {
                if !node.children.is_empty() {
                    violation(command, &format!("document tabs {id} have children"));
                }
                let titles = find_prop!(node.props, TabTitles).unwrap_or_default().len();
                let chosen = find_prop!(node.props, SelectedIndex).flatten();
                if chosen.is_none_or(|i| i >= titles) != (titles == 0) {
                    violation(command, &format!("document tabs {id} choose {chosen:?} of their {titles} tabs"));
                }
            }
            if node.kind != WidgetKind::Tabs {
                continue;
            }
            if node.children.iter().any(|c| self.nodes[c].kind != WidgetKind::Container) {
                violation(command, &format!("tabs {id} has a child that isn't a page host (a Container)"));
            }
            let pages = node.children.len();
            let titles = find_prop!(node.props, TabTitles).unwrap_or_default().len();
            if titles != pages {
                violation(command, &format!("tabs {id} has {pages} pages but {titles} titles"));
            }
            let shown = find_prop!(node.props, SelectedIndex).flatten();
            if shown.is_none_or(|i| i >= pages) != (pages == 0) {
                violation(command, &format!("tabs {id} shows {shown:?} of its {pages} pages"));
            }
        }
    }
}

impl State {
    /// The room a scroll view's classic scroll bars take when they all
    /// show: on the axes it scrolls, unless its bars are off.
    pub(super) fn scroll_bar_room(&self, id: NodeId) -> Insets {
        let Some(node) = self.nodes.get(&id) else { return Insets::ZERO };
        let Some(bars) = node.classic_bars.filter(|_| find_prop!(node.props, ScrollBars).unwrap_or(true)) else {
            return Insets::ZERO;
        };
        let axes = find_prop!(node.props, ScrollAxes).unwrap_or_default();
        Insets::new(
            0.0,
            if axes.vertical() { bars.width } else { 0.0 },
            if axes.horizontal() { bars.height } else { 0.0 },
            0.0,
        )
    }

    /// Shows a scroll view's classic scroll bars where its content is
    /// bigger than the viewport they leave, as Win32's are, and reports
    /// the viewport when that changes.
    pub(super) fn show_classic_bars(&mut self, id: NodeId) {
        let node = &self.nodes[&id];
        let room = self.scroll_bar_room(id);
        let content = node.children.first().map_or(Size::ZERO, |c| {
            let f = self.nodes[c].frame;
            Size::new(f.max_x(), f.max_y())
        });
        let frame = node.frame.size;
        // A bar takes room from the other axis: twice settles it.
        let mut insets = Insets::ZERO;
        for _ in 0..2 {
            let view = Size::new(frame.width - insets.right, frame.height - insets.bottom);
            insets.right = if content.height > view.height { room.right } else { 0.0 };
            insets.bottom = if content.width > view.width { room.bottom } else { 0.0 };
        }
        if insets != node.viewport_insets {
            self.nodes.get_mut(&id).unwrap().viewport_insets = insets;
            self.emit(id, UiEvent::ViewportInsets(insets));
        }
    }
}
