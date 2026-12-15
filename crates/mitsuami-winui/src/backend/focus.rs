//! Focus: reporting it, the Tab order, and focus going back to a window.

use std::cell::Cell;

use mitsuami_core::{NodeId, UiEvent};
use windows_core::{IInspectable, Interface};

use super::{ElementMap, Events, State, Widget, WinUiBackend, key};
use crate::bindings as w;

/// Reports a focus move, once: moves we make are reported right away (XAML
/// raises `GotFocus` asynchronously), and the later `GotFocus` finds them
/// already reported.
pub(super) fn report_focus(emitter: &Events, focus: &Cell<Option<NodeId>>, now: Option<NodeId>) {
    let before = focus.get();
    if now == before {
        return;
    }
    if let Some(before) = before {
        emitter.emit(before, UiEvent::FocusOut);
    }
    if let Some(now) = now {
        emitter.emit(now, UiEvent::FocusIn);
    }
    focus.set(now);
}

/// Nearest node for a focused element: XAML focuses parts of composite
/// controls (a TextBox's inner editor), so walk up the visual tree.
pub(super) fn resolve(by_element: &ElementMap, element: Option<IInspectable>) -> Option<NodeId> {
    let mut current: Option<w::DependencyObject> = element?.cast().ok();
    let map = by_element.borrow();
    while let Some(object) = current {
        if let Some(id) = map.id(key(&object)) {
            return Some(id);
        }
        current = w::VisualTreeHelper::GetParent(&object).ok();
    }
    None
}

impl State {
    /// Focuses a control and reports it right away.
    pub(super) fn focus(&self, id: NodeId, how: w::FocusState) -> bool {
        let Some(node) = self.nodes.get(&id) else { return false };
        let focused = node.focus_target().is_some_and(|e| e.Focus(how).unwrap_or(false));
        if focused && let Some(parts) = self.window_of(id) {
            report_focus(&self.emitter, &parts.focus, Some(id));
        }
        focused
    }
}

impl State {
    /// Focus (and a selection) asked for before the control could take
    /// it: a new window's content is in XAML's live tree only once it's
    /// laid out. Tried again each turn until the control has loaded, and
    /// before a window first shown focuses the first in the Tab order.
    pub(super) fn focus_wanted(&self) {
        for window in &self.windows {
            let Some(Widget::Window(parts)) = self.nodes.get(window).map(|n| &n.widget) else { continue };
            let Some((id, range)) = parts.wanted_focus.borrow().clone() else { continue };
            if let Some(target) = self.nodes.get(&id) {
                if self.focus(id, w::FocusState::Programmatic) {
                    if let Some(range) = range {
                        _ = super::selection::select(target, range);
                    }
                } else if !target.control().cast::<w::IFrameworkElement>().and_then(|f| f.IsLoaded()).unwrap_or(true) {
                    continue;
                }
            }
            *parts.wanted_focus.borrow_mut() = None;
        }
    }
}

/// Moves the focus out of an element that's going, if it's in it, to the
/// next of its siblings that takes it, else the one before: left to XAML,
/// it went to the window's first focusable control, a sidebar's list
/// (`focus.rs`' `focus_in_a_row_that_goes_stays_near`). WinUI's guidance
/// has apps move it before they remove the element, as GTK's backend does.
/// With none to take it, it's XAML's choice. Best effort: the removal
/// goes ahead whatever fails here, and a sibling whose first focusable
/// element isn't a `UIElement` (a `Hyperlink` in a text block) is passed
/// over.
pub(super) fn keep_focus_near(siblings: &w::UIElementCollection, index: u32, going: &w::UIElement) {
    let Ok(root) = going.cast::<w::IUIElement>().and_then(|g| g.XamlRoot()) else { return };
    let Ok(focused) = w::FocusManager::GetFocusedElementWithRoot(&root) else { return };
    if focused.as_raw().is_null() {
        return;
    }
    let going_key = key(going);
    let mut current: Option<w::DependencyObject> = focused.cast().ok();
    while let Some(object) = &current {
        if key(object) == going_key {
            break;
        }
        current = w::VisualTreeHelper::GetParent(object).ok();
    }
    if current.is_none() {
        return;
    }
    let Ok(count) = siblings.Size() else { return };
    for i in (index + 1..count).chain((0..index).rev()) {
        let Ok(sibling) = siblings.GetAt(i) else { continue };
        let target = match w::FocusManager::FindFirstFocusableElement(&sibling) {
            Ok(found) if !found.as_raw().is_null() => found.cast::<w::IUIElement>(),
            _ => sibling.cast::<w::IUIElement>(),
        };
        if target.and_then(|t| t.Focus(w::FocusState::Programmatic)).unwrap_or(false) {
            break;
        }
    }
}

pub(super) fn is_control(widget: &Widget) -> bool {
    matches!(
        widget,
        Widget::Field(_)
            | Widget::TextArea { .. }
            | Widget::Password(_)
            | Widget::Search(_)
            | Widget::Button(_)
            | Widget::Toggle(_)
            | Widget::MenuButton(_)
            | Widget::SplitButton(_)
            | Widget::Checkbox(_)
            | Widget::Switch(_)
            | Widget::Select(_)
            | Widget::RadioGroup(_)
            | Widget::Slider { .. }
            | Widget::Number { .. }
            | Widget::ColorWell { .. }
            | Widget::Scroll(_)
            | Widget::List(_)
            | Widget::Tree(_)
    )
}

/// A window became the active one: focus goes back to the control that had
/// it, or to the first in the Tab order, when XAML's focus isn't on one.
/// XAML focuses the first focusable element when a Page loads with nothing
/// focused, but the content isn't a Page; and it restores focus on
/// activation itself, but can leave it on its root `ScrollViewer`, as after
/// another app's window (NVIDIA's overlay) took activation for a moment.
pub(super) fn restore_focus(
    root: &w::Grid,
    by_element: &ElementMap,
    focus: &Cell<Option<NodeId>>,
    order: &[NodeId],
    emitter: &Events,
) {
    let focused = root
        .cast::<w::IUIElement>()
        .and_then(|r| r.XamlRoot())
        .and_then(|r| w::FocusManager::GetFocusedElementWithRoot(&r))
        .ok()
        .filter(|e| !e.as_raw().is_null());
    if resolve(by_element, focused).is_some() {
        return;
    }
    let how = w::FocusState::Programmatic;
    let last = focus.get().filter(|id| order.contains(id));
    let now = last
        .and_then(|id| tab(by_element, None, &[id], false, how))
        .or_else(|| tab(by_element, None, order, false, how));
    report_focus(emitter, focus, now);
}

/// Moves focus along the core's Tab order, skipping controls that can't
/// take focus now, focusing it `how`. Returns the node that took it.
pub(super) fn tab(
    by_element: &ElementMap,
    from: Option<NodeId>,
    order: &[NodeId],
    backwards: bool,
    how: w::FocusState,
) -> Option<NodeId> {
    if order.is_empty() {
        return None;
    }
    let start = from.and_then(|f| order.iter().position(|id| *id == f));
    let n = order.len();
    for step in 1..=n {
        let i = match (start, backwards) {
            (Some(s), false) => (s + step) % n,
            (Some(s), true) => (s + n - step) % n,
            (None, false) => step - 1,
            (None, true) => n - step,
        };
        // The order is the window's own; one out of XAML's tree doesn't
        // take focus.
        let Some(element) = by_element.borrow().element(order[i]).and_then(|e| e.cast::<w::IUIElement>().ok()) else {
            continue;
        };
        // A navigation view and a selector bar take focus on their
        // selected item.
        let element = match (element.cast::<w::NavigationView>(), crate::tabs::Tabs::bar_in(&element)) {
            (Ok(view), _) => match crate::sidebar::Sidebar::focus_target(&view) {
                Some(item) => item,
                None => continue,
            },
            (_, Some(bar)) => match crate::tabs::Tabs::focus_target(&bar) {
                Some(item) => item,
                None => continue,
            },
            _ => element,
        };
        if element.Focus(how).unwrap_or(false) {
            return Some(order[i]);
        }
    }
    None
}

impl WinUiBackend {
    /// Tab pressed in `id`: move along its window's order.
    pub(super) fn tab_from(&self, id: NodeId) {
        let state = self.state.borrow();
        let mut window = Some(id);
        while let Some(current) = window {
            let node = &state.nodes[&current];
            if let Widget::Window(parts) = &node.widget {
                let order = parts.tab_order.borrow().clone();
                if let Some(next) = tab(&state.by_element, Some(id), &order, false, w::FocusState::Keyboard) {
                    report_focus(&state.emitter, &parts.focus, Some(next));
                }
                return;
            }
            window = node.parent;
        }
    }
}
