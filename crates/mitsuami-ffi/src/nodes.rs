//! Nodes: made by kind, put in the tree, destroyed.

use mitsuami::core::UiCore;
use std::collections::HashSet;

use mitsuami::core::style::Display;
use mitsuami::core::{Align, FlexDirection, Prop, ScrollAxes, WidgetKind};

use super::*;

/// What a node is.
pub type MimiNodeKind = i32;
/// A box that lays out its children: a column unless its layout says
/// otherwise.
pub const MIMI_NODE_KIND_CONTAINER: MimiNodeKind = 1;
pub const MIMI_NODE_KIND_TEXT: MimiNodeKind = 2;
pub const MIMI_NODE_KIND_BUTTON: MimiNodeKind = 3;
pub const MIMI_NODE_KIND_TOGGLE_BUTTON: MimiNodeKind = 4;
pub const MIMI_NODE_KIND_MENU_BUTTON: MimiNodeKind = 5;
pub const MIMI_NODE_KIND_SPLIT_BUTTON: MimiNodeKind = 6;
pub const MIMI_NODE_KIND_TEXT_INPUT: MimiNodeKind = 7;
pub const MIMI_NODE_KIND_PASSWORD_INPUT: MimiNodeKind = 8;
pub const MIMI_NODE_KIND_SEARCH_INPUT: MimiNodeKind = 9;
pub const MIMI_NODE_KIND_TEXT_AREA: MimiNodeKind = 10;
pub const MIMI_NODE_KIND_CHECKBOX: MimiNodeKind = 11;
pub const MIMI_NODE_KIND_SWITCH: MimiNodeKind = 12;
/// A drop-down: one of its options is always chosen.
pub const MIMI_NODE_KIND_SELECT: MimiNodeKind = 13;
pub const MIMI_NODE_KIND_RADIO_GROUP: MimiNodeKind = 14;
pub const MIMI_NODE_KIND_SLIDER: MimiNodeKind = 15;
pub const MIMI_NODE_KIND_NUMBER_INPUT: MimiNodeKind = 16;
pub const MIMI_NODE_KIND_COLOR_WELL: MimiNodeKind = 17;
pub const MIMI_NODE_KIND_PROGRESS: MimiNodeKind = 18;
pub const MIMI_NODE_KIND_SPINNER: MimiNodeKind = 19;
pub const MIMI_NODE_KIND_SEPARATOR: MimiNodeKind = 20;
pub const MIMI_NODE_KIND_IMAGE: MimiNodeKind = 21;
/// An icon from the platform's own set, by name, or a vector icon.
pub const MIMI_NODE_KIND_ICON: MimiNodeKind = 22;
/// A file's or folder's icon, as the platform's file manager shows it.
pub const MIMI_NODE_KIND_FILE_ICON: MimiNodeKind = 23;
/// A titled box around related controls: a column.
pub const MIMI_NODE_KIND_GROUP: MimiNodeKind = 24;
/// Two panes the user resizes: its two children, side by side, or one over
/// the other with `MIMI_ENUM_PROPERTY_ORIENTATION`. The first is as long as
/// `MIMI_NUMBER_PROPERTY_VALUE` (its content's, until it's set), and the
/// second takes the rest. A pane's least width (or height) in its layout
/// is as far as the divider goes. A pane left less room than its content
/// is cut off at the divider, on every platform; for it to scroll instead,
/// make it a list or put it in a scroll view.
pub const MIMI_NODE_KIND_SPLIT: MimiNodeKind = 25;
/// A tab view: each child container is a page.
pub const MIMI_NODE_KIND_TABS: MimiNodeKind = 26;
/// A document tab strip: its titles are its tabs.
pub const MIMI_NODE_KIND_DOCUMENT_TABS: MimiNodeKind = 27;
/// A container shown over the content, anchored to its parent.
pub const MIMI_NODE_KIND_POPOVER: MimiNodeKind = 28;
/// A container in a window's toolbar.
pub const MIMI_NODE_KIND_TOOLBAR_ITEM: MimiNodeKind = 29;
/// A window's sidebar.
pub const MIMI_NODE_KIND_SIDEBAR: MimiNodeKind = 30;
/// A surface the app draws on with its own GPU API.
pub const MIMI_NODE_KIND_GPU_SURFACE: MimiNodeKind = 31;
/// Made by `mimiCreateWindow`.
pub const MIMI_NODE_KIND_WINDOW: MimiNodeKind = 32;
/// Made by `mimiCreateScrollView`.
pub const MIMI_NODE_KIND_SCROLL_VIEW: MimiNodeKind = 33;
pub const MIMI_NODE_KIND_LIST: MimiNodeKind = 34;
pub const MIMI_NODE_KIND_TABLE: MimiNodeKind = 35;
pub const MIMI_NODE_KIND_TREE: MimiNodeKind = 36;
/// A widget the app draws.
pub const MIMI_NODE_KIND_DRAWN: MimiNodeKind = 37;
/// A view the app made with the platform's own toolkit.
pub const MIMI_NODE_KIND_NATIVE_VIEW: MimiNodeKind = 38;
/// A group of nodes laid out as its parent's own children, never shown
/// itself: what a binding's control flow (a part shown or not, a list of
/// views) keeps its nodes in, so changing them changes the parent's in
/// place. `mimiCreateNode` makes it; it takes no properties.
pub const MIMI_NODE_KIND_FRAGMENT: MimiNodeKind = 39;

/// Every kind but drawn widgets', whose kind carries their name.
pub(crate) use mitsuami_calls::table::KINDS;

pub(crate) fn kind_of(kind: WidgetKind) -> MimiNodeKind {
    match kind {
        WidgetKind::Custom(name) if name == <drawn::FfiDrawn as mitsuami::core::CustomWidget>::NAME => {
            MIMI_NODE_KIND_DRAWN
        }
        // An extension's control: the kind it registered.
        WidgetKind::Custom(name) => extend::all()
            .iter()
            .flat_map(|e| e.kinds)
            .find(|k| k.widget == name)
            .map_or(MIMI_NODE_KIND_DRAWN, |k| k.kind),
        kind => KINDS.iter().find(|(_, k)| *k == kind).map_or(0, |(n, _)| *n),
    }
}

/// `MimiNodeCreateInfo`'s flags: none yet.
pub type MimiNodeCreateFlags = MimiFlags64;

/// What `mimiCreateNode` makes. Chain a `MimiLayoutInfo` on `next` to lay it
/// out from the start, and give it a `parent` to put it in its place: a
/// tree built top-down takes one call per node.
#[repr(C)]
pub struct MimiNodeCreateInfo {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// Reserved: 0.
    pub flags: MimiNodeCreateFlags,
    pub kind: MimiNodeKind,
    /// The node it's appended to as it's made, as `mimiAppendChildren`
    /// would; `MIMI_NULL_HANDLE`: in no tree yet.
    ///
    /// @optional
    pub parent: MimiNode,
    /// Given back in its events.
    pub userData: *mut c_void,
    /// Its text, for kinds that have one: a text's text; a button's, a
    /// checkbox's or a switch's label; a text field's
    /// value; a group's title; an icon's name in the platform's set; a file
    /// icon's file. NULL for other kinds.
    pub text: *const c_char,
}

/// Lays a scroll view out along `axes`, as mitsuami-widgets' `ScrollView`
/// does: it scrolls along them, and its content stretches across the one
/// that doesn't scroll, flowing in a row for a horizontal one.
pub(crate) fn scroll_axes(ui: &Ui, outer: NodeId, axes: ScrollAxes) {
    let direction = if axes == ScrollAxes::Horizontal { FlexDirection::Row } else { FlexDirection::Column };
    ui.update_style(outer, |s| {
        s.scroll_x = axes.horizontal();
        s.scroll_y = axes.vertical();
        s.flex_direction = direction;
    });
    if let Some(content) = ui.children(outer).first().copied() {
        ui.update_style(content, |s| {
            s.flex_direction = direction;
            s.align_self = (axes == ScrollAxes::Both).then_some(Align::Start);
        });
    }
}

/// Which way a scroll view scrolls.
pub type MimiScrollAxes = i32;
pub const MIMI_SCROLL_AXES_VERTICAL: MimiScrollAxes = 0;
pub const MIMI_SCROLL_AXES_HORIZONTAL: MimiScrollAxes = 1;
pub const MIMI_SCROLL_AXES_BOTH: MimiScrollAxes = 2;

/// `MimiScrollViewCreateInfo`'s flags: none yet.
pub type MimiScrollViewCreateFlags = MimiFlags64;

/// What `mimiCreateScrollView` makes: the scroll view and its content.
#[repr(C)]
pub struct MimiScrollViewCreateInfo {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// Reserved: 0.
    pub flags: MimiScrollViewCreateFlags,
    pub axes: MimiScrollAxes,
    /// The node the scroll view is appended to as it's made;
    /// `MIMI_NULL_HANDLE`: in no tree yet.
    ///
    /// @optional
    pub parent: MimiNode,
    /// Given back in the scroll view's events.
    pub userData: *mut c_void,
    /// Given back in its content's events.
    pub contentUserData: *mut c_void,
}

in_structure!(
    MimiNodeCreateInfo = MIMI_TYPE_NODE_CREATE_INFO,
    MimiScrollViewCreateInfo = MIMI_TYPE_SCROLL_VIEW_CREATE_INFO,
);

/// The call that makes a node of `kind`: `mimiCreateNode`, or its own;
/// `"extension"` for a native view, which a platform's extension makes.
pub(crate) fn create_call(kind: WidgetKind) -> &'static str {
    match kind {
        WidgetKind::Window => "mimiCreateWindow",
        WidgetKind::ScrollView => "mimiCreateScrollView",
        WidgetKind::List => "mimiCreateList",
        WidgetKind::Table => "mimiCreateTable",
        WidgetKind::Tree => "mimiCreateTree",
        WidgetKind::Custom(_) => "mimiCreateDrawn",
        WidgetKind::Native => "extension",
        _ => "mimiCreateNode",
    }
}

/// What `MimiNodeCreateInfo.text` sets on a node of `kind`, if it has
/// text.
pub(crate) fn text_property(kind: WidgetKind) -> Option<MimiTextProperty> {
    Some(match kind {
        WidgetKind::Text => MIMI_TEXT_PROPERTY_TEXT,
        WidgetKind::Button
        | WidgetKind::ToggleButton
        | WidgetKind::MenuButton
        | WidgetKind::SplitButton
        | WidgetKind::Checkbox
        | WidgetKind::Switch => MIMI_TEXT_PROPERTY_LABEL,
        WidgetKind::TextInput | WidgetKind::PasswordInput | WidgetKind::SearchInput | WidgetKind::TextArea => {
            MIMI_TEXT_PROPERTY_VALUE
        }
        WidgetKind::Group => MIMI_TEXT_PROPERTY_TITLE,
        WidgetKind::Icon => MIMI_TEXT_PROPERTY_ICON,
        WidgetKind::FileIcon => MIMI_TEXT_PROPERTY_FILE,
        _ => return None,
    })
}

/// The `Ui` of `instance`, checked to be the running instance.
pub(crate) fn instance_ui(instance: MimiInstance) -> Result<Ui> {
    instance::check(instance)?;
    ui()
}

/// Makes a node, last in `createInfo->parent` or in no tree yet. If it
/// can't go in that parent, nothing is made. Windows, scroll views, lists,
/// tables, trees, drawn widgets and native views have their own
/// `mimiCreate*`.
///
/// # Safety
/// `createInfo` points to a valid `MimiNodeCreateInfo` and its chain;
/// `node` is valid for a write.
///
/// @errors node
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiCreateNode(
    instance: MimiInstance,
    createInfo: *const MimiNodeCreateInfo,
    node: *mut MimiNode,
) -> MimiResult {
    api("mimiCreateNode", &[("instance", instance.0)], || {
        crate::not_ending()?;
        let out = unsafe { out_ref(node, "node")? };
        let (info, chain) = unsafe { input(createInfo, "createInfo", &[MIMI_TYPE_LAYOUT_INFO])? };
        crate::reserved_flags(info.flags, "createInfo.flags")?;
        let ui = instance_ui(instance)?;
        crate::reserved_flags(info.flags, "createInfo.flags")?;
        if info.kind == MIMI_NODE_KIND_DRAWN {
            return Err(Error::of("createInfo.kind", "own-call", "a drawn widget is made by mimiCreateDrawn"));
        }
        let kind = KINDS.iter().find(|(n, _)| *n == info.kind).map(|(_, k)| *k).ok_or_else(|| {
            Error::of(
                "createInfo.kind",
                "enum",
                format!("createInfo.kind is {}, which isn't a MimiNodeKind", info.kind),
            )
        })?;
        let own = create_call(kind);
        if own != "mimiCreateNode" {
            let own = if own == "extension" { "a platform's extension" } else { own };
            return Err(Error::of("createInfo.kind", "own-call", format!("a {kind:?} is made by {own}")));
        }
        let text = unsafe { bytes(info.text) };
        let prop = match text_property(kind) {
            _ if text.is_empty() => None,
            Some(property) => text_prop(property, text, "createInfo.text")?,
            None => {
                return Err(Error::of(
                    "createInfo.text",
                    "kind",
                    format!("createInfo.text is set, and a {kind:?} has no text"),
                ));
            }
        };
        // The layout and the place are checked before anything is made.
        let layout = match chain.first() {
            Some((_, ptr)) => Some(unsafe { layout::read(ptr.cast(), "the chained MimiLayoutInfo")? }),
            None => None,
        };
        let parent = new_parent(&ui, info.parent, kind)?;
        let id = ui.create(kind, prop.into_iter().chain(starting_props(kind)).collect());
        if kind == WidgetKind::Group {
            // A column, as the builder's Group is.
            ui.update_style(id, |s| {
                s.display = Display::Flex;
                s.flex_direction = FlexDirection::Column;
            });
        }
        if let Some(layout) = layout {
            layout.apply(&ui, id);
        }
        events::watch(&ui, id, info.userData);
        if let Some(parent) = parent {
            place(&ui, parent, id, None);
        }
        *out = id.into();
        Ok(())
    })
}

/// The props a kind starts with, as Rust's builder starts it: without
/// them, the platforms would start it each their own way (a spinner spins
/// on WinUI, not on GTK).
pub(crate) fn starting_props(kind: WidgetKind) -> Vec<Prop> {
    use mitsuami::core::Orientation;
    match kind {
        WidgetKind::Spinner => vec![Prop::Running(true)],
        WidgetKind::TextArea => vec![Prop::Lines(3)],
        WidgetKind::Separator => vec![Prop::Orientation(Orientation::Horizontal)],
        WidgetKind::Slider | WidgetKind::NumberInput => vec![Prop::Range { min: 0.0, max: 100.0 }, Prop::Number(0.0)],
        // Given no value, a progress bar's is not known.
        WidgetKind::Progress => vec![Prop::Progress(None)],
        _ => Vec::new(),
    }
}

/// Makes a scroll view along `axes`, last in `createInfo->parent` or in no
/// tree yet, and the container it scrolls: append to `*content`. The content keeps its natural length along the scrolling
/// axes and stretches across the other; it's a column unless it scrolls
/// only sideways.
///
/// # Safety
/// `createInfo` points to a valid `MimiScrollViewCreateInfo`; `scrollView`
/// and `content` are valid for writes.
///
/// @errors node
/// @param scrollView kind=MIMI_NODE_KIND_SCROLL_VIEW
/// @param content kind=MIMI_NODE_KIND_CONTAINER
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiCreateScrollView(
    instance: MimiInstance,
    createInfo: *const MimiScrollViewCreateInfo,
    scrollView: *mut MimiNode,
    content: *mut MimiNode,
) -> MimiResult {
    api("mimiCreateScrollView", &[("instance", instance.0)], || {
        crate::not_ending()?;
        let scroll_out = unsafe { out_ref(scrollView, "scrollView")? };
        let content_out = unsafe { out_ref(content, "content")? };
        let (info, _) = unsafe { input(createInfo, "createInfo", &[])? };
        crate::reserved_flags(info.flags, "createInfo.flags")?;
        let ui = instance_ui(instance)?;
        let axes = match info.axes {
            MIMI_SCROLL_AXES_VERTICAL => ScrollAxes::Vertical,
            MIMI_SCROLL_AXES_HORIZONTAL => ScrollAxes::Horizontal,
            MIMI_SCROLL_AXES_BOTH => ScrollAxes::Both,
            other => {
                return Err(Error::of(
                    "createInfo.axes",
                    "enum",
                    format!("createInfo.axes is {other}, which isn't a MimiScrollAxes"),
                ));
            }
        };
        let parent = new_parent(&ui, info.parent, WidgetKind::ScrollView)?;
        let outer = ui.create(WidgetKind::ScrollView, vec![Prop::ScrollAxes(axes)]);
        let inner = ui.create(WidgetKind::Container, Vec::new());
        ui.update_style(inner, |s| s.flex_shrink = 0.0);
        ui.append_child(outer, inner);
        scroll_axes(&ui, outer, axes);
        events::watch(&ui, outer, info.userData);
        events::watch(&ui, inner, info.contentUserData);
        if let Some(parent) = parent {
            place(&ui, parent, outer, None);
        }
        kinds::made("mimiCreateScrollView", "scrollView", &ui, outer, MIMI_NODE_KIND_SCROLL_VIEW);
        *scroll_out = outer.into();
        kinds::made("mimiCreateScrollView", "content", &ui, inner, MIMI_NODE_KIND_CONTAINER);
        *content_out = inner.into();
        Ok(())
    })
}

/// Gives a node the `userData` its events carry (`nodeUserData`), in
/// place of what it was made with: for a node made by code that had none
/// to give, such as a plug-in's views built in Rust. NULL takes it away.
/// The app frees what it pointed to, at `NODE_DESTROYED` as ever.
///
/// @errors node
/// @param userData optional
#[unsafe(no_mangle)]
pub extern "C" fn mimiSetNodeUserData(node: MimiNode, userData: *mut c_void) -> MimiResult {
    api("mimiSetNodeUserData", &[("node", node.0)], || {
        kinds::node("mimiSetNodeUserData", "node", node)?;
        let (ui, id) = crate::node(node)?;
        // The map is also which nodes are watched: NULL is 0 in it, never
        // an entry taken out, which would leave its listeners without its
        // NODE_DESTROYED and have it watched again, twice over.
        let watched = STATE.with(|s| {
            let mut s = s.borrow_mut();
            let nodes = &mut s.as_mut().expect("checked").nodes;
            match nodes.get_mut(&node.0) {
                Some(user) => {
                    *user = userData as usize;
                    true
                }
                None => false,
            }
        });
        if !watched {
            events::watch(&ui, id, userData);
        }
        Ok(())
    })
}

/// Names a node for the debug messenger's messages only: a message about it
/// carries the name in `nodeName`, and stderr's say it. NULL or empty takes
/// the name away. It goes with the node.
///
/// # Safety
/// `name` is null or a NUL-terminated string.
///
/// @errors node
/// @param name optional
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiSetNodeDebugName(node: MimiNode, name: *const c_char) -> MimiResult {
    api("mimiSetNodeDebugName", &[("node", node.0)], || {
        kinds::node("mimiSetNodeDebugName", "node", node)?;
        let (ui, _) = crate::node(node)?;
        let name = unsafe { text(name, "name")? };
        STATE.with(|s| {
            let mut s = s.borrow_mut();
            let s = s.as_mut().expect("checked");
            if name.is_empty() {
                s.names.remove(&node.0);
            } else {
                s.names.insert(node.0, c_string(&name));
                s.prune(&ui);
            }
        });
        Ok(())
    })
}

/// Destroys a node and everything in it. Each sends
/// `MIMI_TYPE_EVENT_DATA_NODE_DESTROYED` once the call returns.
/// `MIMI_NULL_HANDLE` does nothing.
///
/// @errors HANDLE_INVALID WRONG_THREAD CALL_ORDER_INVALID RUNTIME_FAILURE
/// @param node optional
#[unsafe(no_mangle)]
pub extern "C" fn mimiDestroyNode(node: MimiNode) -> MimiResult {
    if node.0 == 0 {
        return MIMI_SUCCESS;
    }
    api("mimiDestroyNode", &[("node", node.0)], || {
        if node.0 != 0 {
            kinds::node("mimiDestroyNode", "node", node)?;
        }
        rows::not_building()?;
        let (ui, id) = crate::node(node)?;
        if rows::library_owned(&ui, id) {
            return Err(Error::new(
                MIMI_ERROR_CALL_ORDER_INVALID,
                "row-container",
                "the node is a row's or cell's own container: it goes with its row",
            ));
        }
        let parent = ui.parent(id);
        // A scroll view's content given back before it showed is chosen, not
        // forgotten: one that brings its own content (as the calls' side
        // does, for a view built on them) lets the library's go.
        let scroll_content = parent.is_some_and(|p| ui.kind(p) == Some(WidgetKind::ScrollView));
        if heard(MIMI_DEBUG_MESSAGE_SEVERITY_WARNING_BIT) && ui.kind(id) != Some(WidgetKind::Window) && !scroll_content
        {
            let shown = STATE.with(|s| s.borrow().as_ref().is_some_and(|s| s.shown.contains(&node.0)));
            if !shown {
                warn(
                    "mimiDestroyNode",
                    "never-in-window",
                    Some(node.0),
                    "the node is destroyed without ever having been in a window: was it meant to be shown?",
                );
            }
        }
        ui.destroy(id);
        // A page gone from a tab view takes its title with it.
        if let Some(parent) = parent {
            props::sync_tabs(&ui, parent);
        }
        Ok(())
    })
}

/// Where a child goes among its siblings: a window's content, then its
/// toolbar items, then its sidebar; a container's content, then its
/// popovers. The backends lay them out in that order.
fn rank(kind: WidgetKind) -> u8 {
    match kind {
        WidgetKind::ToolbarItem | WidgetKind::Popover => 1,
        WidgetKind::Sidebar => 2,
        _ => 0,
    }
}

/// What a node going in a parent would be beside: what [`check_kinds`]
/// needs of its siblings, so a check doesn't copy them.
#[derive(Clone, Copy, Default)]
struct Beside {
    /// Any node.
    any: bool,
    /// A sidebar.
    sidebar: bool,
}

impl Beside {
    /// The children of `parent` but `except`.
    fn children(ui: &Ui, parent: NodeId, except: Option<NodeId>) -> Beside {
        let is_sidebar = |c: &NodeId| ui.kind(*c) == Some(WidgetKind::Sidebar);
        ui.core().with_children(parent, |children| {
            // A sidebar may be anywhere among a window's children (a
            // mounted window lists it first): it's looked for in them all.
            let mut others = children.iter().filter(|c| Some(**c) != except);
            let any = others.clone().next().is_some();
            Beside { any, sidebar: others.any(is_sidebar) }
        })
    }

    /// These and `kind`.
    fn and(self, kind: WidgetKind) -> Beside {
        Beside { any: true, sidebar: self.sidebar || kind == WidgetKind::Sidebar }
    }
}

/// An error unless `child` can go in `parent` beside its other children
/// and those going in with it: only containers hold nodes, a scroll view
/// one, a tab view page containers, a window its content, toolbar items
/// and one sidebar; no node goes inside itself, and windows go in nothing.
fn check_place(ui: &Ui, parent: NodeId, child: NodeId, beside: Beside) -> Result<()> {
    rows::check_move(ui, child)?;
    let mut up = Some(parent);
    while let Some(at) = up {
        if at == child {
            return Err(Error::invalid("inside-itself", format!("node {} would go inside itself", child.raw())));
        }
        up = ui.parent(at);
    }
    let child_kind = ui.kind(child).expect("checked to exist");
    check_kinds(ui, parent, child_kind, beside).map_err(|(check, fault)| {
        Error::invalid(check, format!("{fault} (node {} in node {})", child.raw(), parent.raw()))
    })
}

/// The parent a node being made goes in, checked before it's made: none
/// for `MIMI_NULL_HANDLE`.
pub(crate) fn new_parent(ui: &Ui, parent: MimiNode, kind: WidgetKind) -> Result<Option<NodeId>> {
    if parent.0 == 0 {
        return Ok(None);
    }
    let (_, parent) = crate::node(parent)?;
    check_kinds(ui, parent, kind, Beside::children(ui, parent, None)).map_err(|(check, fault)| {
        Error::of("createInfo.parent", check, format!("createInfo.parent: {fault} (node {})", parent.raw()))
    })?;
    Ok(Some(parent))
}

/// Why a node of `child_kind` can't go in `parent` beside others, if it
/// can't (see [`check_place`]).
fn check_kinds(
    ui: &Ui,
    parent: NodeId,
    child_kind: WidgetKind,
    beside: Beside,
) -> std::result::Result<(), (&'static str, String)> {
    let parent_kind = ui.kind(parent).expect("checked to exist");
    if !kinds::holds_nodes(parent_kind) {
        return Err(("parent-kind", format!("a {parent_kind:?} holds no nodes")));
    }
    let fault = match (parent_kind, child_kind) {
        (_, WidgetKind::Window) => Some(("window", "a window goes in no node")),
        (WidgetKind::ScrollView, _) if beside.any => {
            Some(("scroll-view-one", "a scroll view holds one node: append to the content mimiCreateScrollView gave"))
        }
        (WidgetKind::Tabs, kind) if kind != WidgetKind::Container => {
            Some(("tabs-page", "a tab view holds page containers"))
        }
        (kind, WidgetKind::Sidebar | WidgetKind::ToolbarItem) if kind != WidgetKind::Window => {
            Some(("window-only", "sidebars and toolbar items go in windows"))
        }
        (WidgetKind::Window, WidgetKind::Popover) => {
            Some(("popover-in-window", "a popover goes in a container, not a window"))
        }
        (WidgetKind::Window, WidgetKind::Sidebar) if beside.sidebar => {
            Some(("one-sidebar", "a window has one sidebar"))
        }
        _ => None,
    };
    fault.map_or(Ok(()), |(check, fault)| Err((check, fault.to_string())))
}

/// Notes that `node` and everything in it are in a window now, if they
/// are, for the warnings: never shown, and no accessible name.
pub(crate) fn in_window(ui: &Ui, node: NodeId) {
    if !heard(MIMI_DEBUG_MESSAGE_SEVERITY_WARNING_BIT) || ui.window_of(node).is_none() {
        return;
    }
    let mut stack = vec![node];
    let mut new = Vec::new();
    while let Some(id) = stack.pop() {
        new.push(id.raw());
        stack.extend(ui.children(id));
    }
    let first = STATE.with(|s| {
        let mut s = s.borrow_mut();
        let Some(s) = s.as_mut() else { return false };
        let first = s.unnamed_check.is_empty();
        for id in new {
            if s.shown.insert(id) {
                s.unnamed_check.push(id);
            }
        }
        s.prune(ui);
        first && !s.unnamed_check.is_empty()
    });
    // Once the turn is over, so labels set after the append count.
    if first {
        ui.spawn_local(async { events::check_names() });
    }
}

/// Puts `child` in `parent` at `index` among the nodes of its sort (see
/// [`rank`]), clamped; `None` last.
pub(crate) fn place(ui: &Ui, parent: NodeId, child: NodeId, index: Option<usize>) {
    let child_rank = ui.kind(child).map_or(0, rank);
    // Children are in rank order, and the higher ranks are few and last:
    // counting from the ends costs little for the common case, content
    // appended to a container of content.
    let before = ui.parent(child);
    let (first, last) = ui.core().with_children(parent, |children| {
        let rank_of = |c: &NodeId| ui.kind(*c).map_or(0, rank);
        let siblings = || children.iter().filter(|c| **c != child);
        // Its parent says whether it's among them, without a walk through
        // them all for each node appended.
        let count = children.len() - usize::from(before == Some(parent));
        let first = siblings().take_while(|c| rank_of(c) < child_rank).count();
        let after = siblings().rev().take_while(|c| rank_of(c) > child_rank).count();
        (first, count - after)
    });
    let index = index.map_or(last, |i| i.clamp(first, last));
    ui.insert_child(parent, child, Some(index));
    in_window(ui, child);
    // Tab views keep a title per page.
    props::sync_tabs(ui, parent);
    if let Some(before) = before.filter(|b| *b != parent) {
        props::sync_tabs(ui, before);
    }
}

/// Puts `children` last in `parent`, in order, each among the nodes of its
/// sort: a window's content first, then its toolbar items and its sidebar;
/// a container's content, then its popovers. A child already in a tree
/// moves. If any can't go there, none moves.
///
/// # Safety
/// `children` points to `childCount` nodes.
///
/// @errors node
/// @param children len=childCount
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiAppendChildren(
    parent: MimiNode,
    childCount: u32,
    children: *const MimiNode,
) -> MimiResult {
    api("mimiAppendChildren", &[("parent", parent.0)], || {
        kinds::node("mimiAppendChildren", "parent", parent)?;
        let (ui, parent) = crate::node(parent)?;
        let handles = unsafe { array(children, childCount, "children")? };
        let mut going: Vec<NodeId> = Vec::with_capacity(handles.len());
        let mut seen: HashSet<NodeId> = HashSet::with_capacity(handles.len());
        // Those going in so far, beside the parent's children: each check
        // is about the same, however many there are.
        let mut with_going = Beside::default();
        for &handle in handles {
            let (_, child) = crate::node(handle)?;
            if !seen.insert(child) {
                return Err(Error::of("children", "twice", format!("node {} is in children twice", child.raw())));
            }
            let mut beside = Beside::children(&ui, parent, Some(child));
            beside.any |= with_going.any;
            beside.sidebar |= with_going.sidebar;
            check_place(&ui, parent, child, beside)?;
            with_going = with_going.and(ui.kind(child).expect("checked to exist"));
            going.push(child);
        }
        for child in going {
            place(&ui, parent, child, None);
        }
        Ok(())
    })
}

/// Gives `parent` exactly `children`, in order, each among the nodes of
/// its sort, as `mimiAppendChildren` places them. Those it had that aren't
/// among them are taken out and kept, in no tree, as `mimiDetachNode`
/// keeps them, until they're put somewhere again or destroyed; a child in
/// another tree moves. If any can't go there, or one leaving is a row's
/// or cell's own container, nothing changes. One call for what would take
/// a move or a detach per child, as Rust's `Ui::set_children`: a parent is
/// emptied with no children (`childCount` 0), and its children reordered
/// in place.
///
/// # Safety
/// `children` points to `childCount` nodes.
///
/// @errors node
/// @param children len=childCount
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiSetChildren(parent: MimiNode, childCount: u32, children: *const MimiNode) -> MimiResult {
    api("mimiSetChildren", &[("parent", parent.0)], || {
        kinds::node("mimiSetChildren", "parent", parent)?;
        let (ui, parent) = crate::node(parent)?;
        let handles = unsafe { array(children, childCount, "children")? };
        let mut going: Vec<NodeId> = Vec::with_capacity(handles.len());
        let mut seen: HashSet<NodeId> = HashSet::with_capacity(handles.len());
        // Beside only each other: the children it had leave.
        let mut with_going = Beside::default();
        for &handle in handles {
            let (_, child) = crate::node(handle)?;
            if !seen.insert(child) {
                return Err(Error::of("children", "twice", format!("node {} is in children twice", child.raw())));
            }
            check_place(&ui, parent, child, with_going)?;
            with_going = with_going.and(ui.kind(child).expect("checked to exist"));
            going.push(child);
        }
        let leaving: Vec<NodeId> = ui.children(parent).into_iter().filter(|c| !seen.contains(c)).collect();
        // Detached, a row's container would be the app's to destroy, which
        // it can't: it would stay for good.
        if let Some(row) = leaving.iter().find(|c| rows::library_owned(&ui, **c)) {
            return Err(Error::of(
                "children",
                "row",
                format!(
                    "node {} is a row's or cell's own container, which the library takes out as it lets it go",
                    row.raw()
                ),
            ));
        }
        // In rank order, each sort's in the order given.
        going.sort_by_key(|c| ui.kind(*c).map_or(0, rank));
        let before: Vec<NodeId> = going.iter().filter_map(|c| ui.parent(*c)).filter(|p| *p != parent).collect();
        ui.set_children(parent, going.clone());
        for child in going {
            in_window(&ui, child);
        }
        // Tab views keep a title per page.
        props::sync_tabs(&ui, parent);
        let mut synced = HashSet::new();
        for before in before {
            if synced.insert(before) {
                props::sync_tabs(&ui, before);
            }
        }
        Ok(())
    })
}

/// Puts `child` in `parent` at `index`, clamped to where nodes of its sort
/// go (see `mimiAppendChildren`), moving it from where it was.
///
/// @errors node
#[unsafe(no_mangle)]
pub extern "C" fn mimiInsertChild(parent: MimiNode, child: MimiNode, index: u32) -> MimiResult {
    api("mimiInsertChild", &[("parent", parent.0), ("child", child.0)], || {
        kinds::node("mimiInsertChild", "parent", parent)?;
        kinds::node("mimiInsertChild", "child", child)?;
        let (ui, parent) = crate::node(parent)?;
        let (_, child) = crate::node(child)?;
        check_place(&ui, parent, child, Beside::children(&ui, parent, Some(child)))?;
        place(&ui, parent, child, Some(index as usize));
        Ok(())
    })
}

/// Takes a node out of its parent and keeps it, in no tree, as it was
/// made: until it's put somewhere again (`mimiAppendChildren`,
/// `mimiInsertChild`) or destroyed. A node in no tree already is left as
/// it is. A list's, table's or tree's rows are the library's, which
/// takes them out as it lets them go: `VALIDATION_FAILURE`.
///
/// @errors node
#[unsafe(no_mangle)]
pub extern "C" fn mimiDetachNode(node: MimiNode) -> MimiResult {
    api("mimiDetachNode", &[("node", node.0)], || {
        kinds::node("mimiDetachNode", "node", node)?;
        let (ui, id) = crate::node(node)?;
        let Some(parent) = ui.parent(id) else { return Ok(()) };
        // Detached, a row's container would be the app's to destroy, which
        // it can't: it would stay for good.
        if rows::library_owned(&ui, id) {
            return Err(Error::of(
                "node",
                "row",
                "node is a row's or cell's own container, which the library takes out as it lets it go",
            ));
        }
        ui.core().remove_child(id);
        // A page gone from a tab view takes its title with it.
        props::sync_tabs(&ui, parent);
        Ok(())
    })
}

/// A node's parent: `MIMI_NULL_HANDLE` for a window, a node in no tree,
/// or a row's or cell's container while it's built (its list, table or
/// tree places it once the build callback returns).
///
/// # Safety
/// `parent` is valid for a write.
///
/// @errors node
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetParent(node: MimiNode, parent: *mut MimiNode) -> MimiResult {
    api("mimiGetParent", &[("node", node.0)], || {
        kinds::node("mimiGetParent", "node", node)?;
        let out = unsafe { out_ref(parent, "parent")? };
        let (ui, id) = crate::node(node)?;
        *out = ui.parent(id).map_or(MimiNode::NULL, MimiNode::from);
        Ok(())
    })
}

/// A node's children, in order, by the two-call idiom.
///
/// # Safety
/// `childCountOutput` is valid for a write; `children` holds
/// `childCapacityInput` nodes.
///
/// @errors node SIZE_INSUFFICIENT
/// @param children optional len=childCapacityInput
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiEnumerateChildren(
    node: MimiNode,
    childCapacityInput: u32,
    childCountOutput: *mut u32,
    children: *mut MimiNode,
) -> MimiResult {
    api("mimiEnumerateChildren", &[("node", node.0)], || {
        kinds::node("mimiEnumerateChildren", "node", node)?;
        let (ui, id) = crate::node(node)?;
        let all: Vec<MimiNode> = ui.children(id).into_iter().map(MimiNode::from).collect();
        unsafe { write_array(&all, childCapacityInput, childCountOutput, children) }
    })
}

/// Whether `node` exists: made and not destroyed, by the app or with its
/// window, its row or its parent. It asks quietly: the answer is the
/// result, and nothing goes to the messenger either way, so an app can
/// check that a node it kept (for a timer, a request's answer) is still
/// there. `MIMI_FALSE` on another thread than the instance's, once the
/// node is destroyed (before its `NODE_DESTROYED` too), and where no call
/// can ask about nodes: from a tweak, a native view's `pfnCreate`, or
/// `pfnDraw`.
///
/// @param node optional
#[unsafe(no_mangle)]
pub extern "C" fn mimiIsNodeValid(node: MimiNode) -> MimiBool32 {
    let valid = std::panic::catch_unwind(|| {
        // Errors here go nowhere: only `api` tells the messenger. Mid-turn
        // and while drawing, the core is busy: asking it would panic.
        on_instance_thread().is_ok()
            && crate::not_mid_turn().is_ok()
            && drawn::may_call("mimiIsNodeValid").is_ok()
            && kinds::node("mimiIsNodeValid", "node", node).is_ok()
    });
    events::flag(valid.unwrap_or(false))
}

/// The instance a node belongs to, so code handed only a node (a helper
/// that makes a child in a parent, a control made of others) needs no
/// instance passed beside it.
///
/// # Safety
/// `instance` is valid for a write.
///
/// @errors node
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetNodeInstance(node: MimiNode, instance: *mut MimiInstance) -> MimiResult {
    api("mimiGetNodeInstance", &[("node", node.0)], || {
        kinds::node("mimiGetNodeInstance", "node", node)?;
        let out = unsafe { out_ref(instance, "instance")? };
        crate::node(node)?;
        let shared = SHARED.lock().map_err(|_| Error::new(MIMI_ERROR_RUNTIME_FAILURE, "internal", "poisoned"))?;
        *out = MimiInstance(shared.as_ref().map_or(0, |s| s.instance));
        Ok(())
    })
}

/// What a node is.
///
/// # Safety
/// `kind` is valid for a write.
///
/// @errors node
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetNodeKind(node: MimiNode, kind: *mut MimiNodeKind) -> MimiResult {
    api("mimiGetNodeKind", &[("node", node.0)], || {
        kinds::node("mimiGetNodeKind", "node", node)?;
        let out = unsafe { out_ref(kind, "kind")? };
        let (ui, id) = crate::node(node)?;
        *out = kind_of(ui.kind(id).expect("checked to exist"));
        Ok(())
    })
}
