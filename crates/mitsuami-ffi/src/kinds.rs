//! Which kinds of node each command's node parameters take: one table,
//! which the library refuses a call by ([`node`]) and the registry says
//! (`kinds=` on the parameter, through `facts`), so the two can't
//! disagree. The generator checks each command with a node parameter has
//! a line here, and that its body asks [`node`] with it. A node output
//! that's always one kind says so with `@param <name> kind=…`, which
//! [`made`] asserts.

use mitsuami::core::{Cursor, ImageSource, Prop, Ui, WidgetKind};

use super::*;

/// What a node parameter takes.
#[derive(Clone, Copy)]
pub(crate) enum Takes {
    /// Any node.
    Any,
    /// These kinds.
    Of(&'static [WidgetKind]),
    /// The kinds this says yes to.
    If(fn(WidgetKind) -> bool),
    /// The kinds that take this property, which the call sets.
    Prop(fn() -> Prop),
}

impl Takes {
    pub(crate) fn takes(self, kind: WidgetKind) -> bool {
        match self {
            Takes::Any => true,
            Takes::Of(kinds) => kinds.contains(&kind),
            Takes::If(yes) => yes(kind),
            Takes::Prop(prop) => prop().applies_to(kind),
        }
    }
}

const DRAWN: WidgetKind = WidgetKind::Custom(<drawn::FfiDrawn as mitsuami::core::CustomWidget>::NAME);
const WINDOW: Takes = Takes::Of(&[WidgetKind::Window]);
const ROWS: Takes = Takes::Of(&[WidgetKind::List, WidgetKind::Table, WidgetKind::Tree]);
const TABLE: Takes = Takes::Of(&[WidgetKind::Table]);
const TREE: Takes = Takes::Of(&[WidgetKind::Tree]);
/// What holds nodes: a container's kinds, and a fragment, whose nodes are
/// laid out as its parent's own.
const PARENTS: Takes = Takes::Of(&[
    WidgetKind::Container,
    WidgetKind::Group,
    WidgetKind::Split,
    WidgetKind::Tabs,
    WidgetKind::Popover,
    WidgetKind::ToolbarItem,
    WidgetKind::Window,
    WidgetKind::ScrollView,
    WidgetKind::Fragment,
]);

/// Each command's node parameters, and what they take.
pub(crate) const COMMANDS: &[(&str, &str, Takes)] = &[
    ("mimiSetDrawnSize", "node", Takes::Of(&[DRAWN])),
    ("mimiRedraw", "node", Takes::Of(&[DRAWN])),
    ("mimiSetImagePixels", "image", Takes::Prop(|| Prop::Image(ImageSource::File(Default::default())))),
    ("mimiSetVectorIcon", "node", Takes::Prop(|| Prop::VectorIcon(None))),
    ("mimiSetLayout", "node", Takes::Any),
    ("mimiGetNodeFrame", "node", Takes::Any),
    ("mimiSetRows", "node", Takes::Of(&[WidgetKind::List, WidgetKind::Table])),
    ("mimiIsNodeValid", "node", Takes::Any),
    ("mimiInsertRows", "node", Takes::Of(&[WidgetKind::List, WidgetKind::Table])),
    ("mimiRemoveRows", "node", Takes::Of(&[WidgetKind::List, WidgetKind::Table])),
    // What a menu goes on depends on its target, which the call checks.
    ("mimiSetMenu", "node", Takes::Any),
    ("mimiSetMenuBar", "window", WINDOW),
    ("mimiSetFileDrop", "node", Takes::Prop(|| Prop::FileDrop(None))),
    ("mimiSetNodeDebugName", "node", Takes::Any),
    ("mimiSetNodeUserData", "node", Takes::Any),
    ("mimiDestroyNode", "node", Takes::Any),
    ("mimiAppendChildren", "parent", PARENTS),
    ("mimiSetChildren", "parent", PARENTS),
    ("mimiInsertChild", "parent", PARENTS),
    ("mimiInsertChild", "child", Takes::If(|kind| kind != WidgetKind::Window)),
    ("mimiDetachNode", "node", Takes::If(|kind| kind != WidgetKind::Window)),
    ("mimiGetParent", "node", Takes::Any),
    ("mimiAddNodeListener", "node", Takes::Any),
    ("mimiGetNodeListenerData", "node", Takes::Any),
    ("mimiEnumerateChildren", "node", Takes::Any),
    ("mimiGetNodeInstance", "node", Takes::Any),
    ("mimiGetNodeKind", "node", Takes::Any),
    // A property's kinds are its own (`kinds=` on each property).
    ("mimiSetTextProperty", "node", Takes::Any),
    ("mimiGetTextProperty", "node", Takes::Any),
    ("mimiGetBoolProperty", "node", Takes::Any),
    ("mimiGetNumberProperty", "node", Takes::Any),
    ("mimiGetNumberRange", "node", Takes::Prop(|| Prop::Range { min: 0.0, max: 0.0 })),
    ("mimiGetEnumProperty", "node", Takes::Any),
    ("mimiGetColorProperty", "node", Takes::Any),
    ("mimiGetStringsProperty", "node", Takes::Any),
    ("mimiGetIndexProperty", "node", Takes::Any),
    ("mimiGetLayout", "node", Takes::Any),
    ("mimiGetGridTracks", "node", Takes::Any),
    ("mimiGetSuggestionCount", "node", Takes::Prop(|| Prop::Suggestions(Vec::new()))),
    ("mimiGetSuggestionTitle", "node", Takes::Prop(|| Prop::Suggestions(Vec::new()))),
    ("mimiGetSuggestionDetail", "node", Takes::Prop(|| Prop::Suggestions(Vec::new()))),
    ("mimiGetKeys", "node", Takes::Prop(|| Prop::Keys(Vec::new()))),
    ("mimiGetA11yRole", "node", Takes::Any),
    ("mimiGetA11yLabelledBy", "node", Takes::Any),
    ("mimiSetBoolProperty", "node", Takes::Any),
    ("mimiSetNumberProperty", "node", Takes::Any),
    ("mimiSetNumberRange", "node", Takes::Prop(|| Prop::Range { min: 0.0, max: 0.0 })),
    ("mimiSetEnumProperty", "node", Takes::Any),
    ("mimiSetColorProperty", "node", Takes::Any),
    ("mimiSetStringsProperty", "node", Takes::Any),
    ("mimiSetIndexProperty", "node", Takes::Any),
    ("mimiSetSuggestions", "node", Takes::Prop(|| Prop::Suggestions(Vec::new()))),
    ("mimiSetKeys", "node", Takes::Prop(|| Prop::Keys(Vec::new()))),
    ("mimiSetA11yRole", "node", Takes::Any),
    ("mimiSetA11yLabelledBy", "node", Takes::Any),
    ("mimiSetA11yLabelledBy", "label", Takes::Any),
    ("mimiFocusNode", "node", Takes::Any),
    ("mimiGetFocusedNode", "window", WINDOW),
    ("mimiSelectText", "node", Takes::Any),
    ("mimiSetTabIndex", "node", Takes::Any),
    ("mimiScrollIntoView", "node", Takes::Any),
    ("mimiScrollTo", "scrollView", Takes::Of(&[WidgetKind::ScrollView])),
    ("mimiGetScrollOffset", "node", Takes::Of(&[WidgetKind::ScrollView, WidgetKind::List, WidgetKind::Table])),
    ("mimiGetVisibleRect", "node", Takes::Any),
    ("mimiCaptureWindow", "window", WINDOW),
    ("mimiSetRowSelection", "node", ROWS),
    ("mimiScrollToRow", "node", ROWS),
    ("mimiGetRowSelection", "node", ROWS),
    ("mimiSetRowFiles", "node", ROWS),
    ("mimiSetSidebarSections", "sidebar", Takes::Of(&[WidgetKind::Sidebar])),
    ("mimiAcquireSurface", "node", Takes::Of(&[WidgetKind::GpuSurface])),
    ("mimiSetCursorImage", "node", Takes::Prop(|| Prop::Cursor(Cursor::Default))),
    ("mimiSetTextCursor", "node", Takes::Prop(|| Prop::TextCursor(None))),
    ("mimiSetTableSort", "table", TABLE),
    ("mimiGetTableSort", "table", TABLE),
    ("mimiSetTableColumnTitle", "table", TABLE),
    ("mimiSetTreeRoots", "tree", TREE),
    ("mimiSetTreeChildren", "tree", TREE),
    ("mimiSetTreeRowLoading", "tree", TREE),
    ("mimiSetTreeExpanded", "tree", TREE),
    ("mimiGetTreeExpanded", "tree", TREE),
    ("mimiSetWindowSize", "window", WINDOW),
    ("mimiGetWindowSize", "window", WINDOW),
    ("mimiSetWindowMinSize", "window", WINDOW),
    ("mimiSetWindowFrame", "window", WINDOW),
    ("mimiGetWindowFrame", "window", WINDOW),
    ("mimiPresentWindow", "window", WINDOW),
    ("mimiCenterWindow", "window", WINDOW),
    ("mimiGetWorkArea", "window", WINDOW),
    ("mimiSetWindowModal", "window", WINDOW),
    ("mimiSetWindowModal", "owner", WINDOW),
];

/// What `command`'s `param` takes.
pub(crate) fn takes(command: &str, param: &str) -> Option<Takes> {
    // Looked up on every call that takes a node: hashed, not scanned.
    static BY_NAME: std::sync::LazyLock<HashMap<(&str, &str), Takes>> =
        std::sync::LazyLock::new(|| COMMANDS.iter().map(|(c, p, t)| ((*c, *p), *t)).collect());
    BY_NAME.get(&(command, param)).copied()
}

/// `handle`, as `command`'s `param`: a node that exists, of a kind it
/// takes.
pub(crate) fn node(command: &'static str, param: &'static str, handle: MimiNode) -> Result<(Ui, NodeId)> {
    let (ui, id) = crate::node(handle)?;
    check(command, param, &ui, id)?;
    Ok((ui, id))
}

/// Refuses node `id` as `command`'s `param` unless it's of a kind it takes.
pub(crate) fn check(command: &'static str, param: &'static str, ui: &Ui, id: NodeId) -> Result<()> {
    let takes = takes(command, param).unwrap_or_else(|| panic!("{command}'s {param} has no line in kinds::COMMANDS"));
    let kind = ui.kind(id).expect("checked to exist");
    if takes.takes(kind) {
        return Ok(());
    }
    let names: Vec<String> =
        facts::kinds().into_iter().filter(|(_, k)| takes.takes(*k)).map(|(_, k)| format!("{k:?}")).collect();
    let fault = match names.as_slice() {
        [one] => format!("{param} is a {kind:?}, not a {one}"),
        [some @ .., last] if names.len() <= 9 => {
            format!("{param} is a {kind:?}: {command} takes a {} or {last}", some.join(", "))
        }
        _ => format!("{param} is a {kind:?}, which {command} doesn't take"),
    };
    Err(Error::of(param, "kind", fault))
}

/// Asserts what `command` made as `param` is the kind its `@param … kind=`
/// says.
pub(crate) fn made(command: &str, param: &str, ui: &Ui, id: NodeId, kind: MimiNodeKind) {
    debug_assert_eq!(ui.kind(id).map(nodes::kind_of), Some(kind), "{command}'s {param} isn't the kind its @param says");
}

/// Whether `kind` holds nodes (`PARENTS`).
pub(crate) fn holds_nodes(kind: WidgetKind) -> bool {
    PARENTS.takes(kind)
}
