//! Performing what assistive technology does.

use mitsuami_core::a11y::{A11yAction, ActionError};
use mitsuami_core::{Color, EventValue, NodeId, SelectionMode, UiEvent, WidgetKind};

use crate::custom::Emitter;

use super::{KirigamiBackend, Widget, document_tab_titles, option_texts, radio_options, set_area_text, tab_titles};

impl KirigamiBackend {
    pub(super) fn perform_action(&mut self, id: NodeId, action: &A11yAction) -> Result<(), ActionError> {
        match action {
            A11yAction::ContextMenuItem(item) => return self.choose_menu_item(id, *item, MenuOf::Context),
            A11yAction::SidebarItemMenuItem(item) => return self.choose_menu_item(id, *item, MenuOf::SidebarItem),
            A11yAction::MenuItem(item) => return self.choose_menu_item(id, *item, MenuOf::Button),
            _ => {}
        }
        // A table's header: pressed as a click on it does, which sorts.
        if let A11yAction::PressHeader(column) = action {
            let state = self.state.borrow();
            return match state.nodes.get(&id).map(|n| (n.kind, &n.widget)) {
                Some((WidgetKind::Table, Widget::List(list))) if list.press_header(*column) => Ok(()),
                Some(_) => Err(ActionError::Unsupported),
                None => Err(ActionError::UnknownNode),
            };
        }
        // A list's rows (a table's, through their cells): select or
        // activate them, as a click or a double click on their delegate
        // does.
        {
            let state = self.state.borrow();
            let node = state.nodes.get(&id).ok_or(ActionError::UnknownNode)?;
            if let (Some(row), Some(parent)) = (node.row, node.parent.and_then(|p| state.nodes.get(&p)))
                && let Widget::List(list) = &parent.widget
            {
                // Qt's views take these while disabled, as its controls do.
                if !parent.widget.item().bool("enabled") {
                    return Err(ActionError::Disabled);
                }
                match action {
                    A11yAction::Select if list.mode() != SelectionMode::None => list.select(row),
                    A11yAction::AddToSelection if list.mode() == SelectionMode::Multiple => list.add_to_selection(row),
                    A11yAction::Activate => list.activate(row),
                    // A tree's row, as its indicator opens and closes it:
                    // the view reports it.
                    A11yAction::Expand | A11yAction::Collapse => {
                        if !list.expand(row, *action == A11yAction::Expand) {
                            return Err(ActionError::Unsupported);
                        }
                    }
                    A11yAction::ScrollIntoView => {}
                    _ => return Err(ActionError::Unsupported),
                }
                return Ok(());
            }
        }
        let (item, input, kind, focusable, events, custom) = {
            let state = self.state.borrow();
            let node = state.nodes.get(&id).ok_or(ActionError::UnknownNode)?;
            let item = node.widget.item();
            // Qt's controls accept actions while disabled and do nothing.
            if node.widget.is_control() && !item.bool("enabled") {
                return Err(ActionError::Disabled);
            }
            let custom = match &node.widget {
                Widget::Custom { render, props, .. } => Some((render.clone(), props.props().clone())),
                _ => None,
            };
            (item, node.widget.input_item(), node.kind, node.widget.is_focusable(), state.events.clone(), custom)
        };
        if let Some((render, props)) = custom {
            return render.perform(item, &props, action, &Emitter::new(events, id));
        }
        // No state borrow below: Qt calls back into our signal handlers.
        match (action, kind) {
            // A suggestion of the list under the field, as a click on it.
            (A11yAction::ChooseSuggestion(index), WidgetKind::SearchInput) => {
                let count =
                    self.state.borrow().nodes.get(&id).and_then(|n| n.suggestions.as_ref()).map_or(0, |s| s.len());
                if *index >= count {
                    return Err(ActionError::Unsupported);
                }
                // Hidden, as a click on it hides the list.
                item.set_bool("mitsuamiDismissed", true);
                events.emit(id, UiEvent::SuggestionChosen(*index));
            }
            // What a screen reader does, through the items' accessible
            // actions. Like a click, they focus the control.
            (A11yAction::Activate, WidgetKind::Button | WidgetKind::SplitButton) => {
                if !item.accessible_action("Press") {
                    return Err(ActionError::Unsupported);
                }
            }
            // A checkable button's action is Toggle, or Press where Qt
            // gives it only that.
            (A11yAction::Activate, WidgetKind::ToggleButton) => {
                if !item.accessible_action("Toggle") && !item.accessible_action("Press") {
                    return Err(ActionError::Unsupported);
                }
            }
            (A11yAction::Activate, WidgetKind::Checkbox | WidgetKind::Switch) => {
                if !item.accessible_action("Toggle") {
                    return Err(ActionError::Unsupported);
                }
            }
            // What the arrow keys do.
            (A11yAction::Increment | A11yAction::Decrement, WidgetKind::Slider | WidgetKind::NumberInput) => {
                item.set_int("mitsuamiStepBy", if *action == A11yAction::Increment { 1 } else { -1 });
            }
            // As a pick in the dialog, which never opens.
            (A11yAction::SetValue(text), WidgetKind::ColorWell) => {
                let Some(Color::Rgba(r, g, b, _)) = Color::from_hex(text) else {
                    return Err(ActionError::Unsupported);
                };
                item.set_int("mitsuamiPick", u32::from_be_bytes([0, r, g, b]) as i32);
            }
            (A11yAction::SetValue(text), WidgetKind::Slider | WidgetKind::NumberInput) => {
                item.set_real("mitsuamiMoveTo", finite(text)?);
            }
            // As if the item were clicked.
            (A11yAction::SetValue(title), WidgetKind::Sidebar) => {
                let index = {
                    let state = self.state.borrow();
                    match state.nodes.get(&id).map(|n| &n.widget) {
                        Some(Widget::Sidebar { sections, .. }) => {
                            sections.iter().flat_map(|s| &s.items).position(|i| i.title == *title)
                        }
                        _ => None,
                    }
                };
                item.set_int("mitsuamiChoice", index.ok_or(ActionError::Unsupported)? as i32);
            }
            // As a double-click on the chosen item.
            (A11yAction::Activate, WidgetKind::Sidebar) => {
                let index = item.int("mitsuamiSelected");
                if index < 0 {
                    return Err(ActionError::Unsupported);
                }
                item.set_int("mitsuamiActivation", index);
            }
            // As if its tab were clicked.
            (A11yAction::SetValue(title), WidgetKind::Tabs) => {
                let index = tab_titles(item).iter().position(|t| t == title).ok_or(ActionError::Unsupported)?;
                item.set_int("mitsuamiChoice", index as i32);
            }
            // As if the tab were clicked.
            (A11yAction::SetValue(title), WidgetKind::DocumentTabs) => {
                let index =
                    document_tab_titles(item).iter().position(|t| t == title).ok_or(ActionError::Unsupported)?;
                item.set_int("mitsuamiChoice", index as i32);
            }
            // As if its close button were pressed: the app is asked.
            (A11yAction::CloseTab(index), WidgetKind::DocumentTabs) => {
                if !item.bool("mitsuamiClosable") || *index >= document_tab_titles(item).len() {
                    return Err(ActionError::Unsupported);
                }
                item.set_int("mitsuamiCloseChoice", *index as i32);
            }
            // As if the tab were dragged there and let go.
            (A11yAction::MoveTab { from, to }, WidgetKind::DocumentTabs) => {
                let count = document_tab_titles(item).len();
                if !item.bool("mitsuamiReorderable") || *from >= count || *to >= count {
                    return Err(ActionError::Unsupported);
                }
                item.set_int("mitsuamiMoveTo", *to as i32);
                item.set_int("mitsuamiMoveChoice", *from as i32);
            }
            // Its new-tab button's own Press.
            (A11yAction::Activate, WidgetKind::DocumentTabs) => {
                let button = item.child("mitsuamiNewTab").filter(|_| item.bool("mitsuamiNewButton"));
                if !button.is_some_and(|b| b.accessible_action("Press")) {
                    return Err(ActionError::Unsupported);
                }
            }
            // As if the handle were dragged there: reported.
            (A11yAction::SetValue(text), WidgetKind::Split) => {
                // No handle while a pane is hidden.
                if !item.bool("mitsuamiShownFirst") || !item.bool("mitsuamiShownSecond") {
                    return Err(ActionError::Unsupported);
                }
                item.set_real("mitsuamiMoveTo", finite(text)?.max(0.0));
            }
            // As if its button were clicked.
            (A11yAction::SetValue(text), WidgetKind::RadioGroup) => {
                let index = radio_options(item).iter().position(|o| o == text).ok_or(ActionError::Unsupported)?;
                item.set_int("mitsuamiChoice", index as i32);
            }
            // As if the option were picked from the pop-up.
            (A11yAction::SetValue(text), WidgetKind::Select) => {
                let index = option_texts(item).iter().position(|o| o == text).ok_or(ActionError::Unsupported)?;
                item.set_int("mitsuamiChoice", index as i32);
            }
            (A11yAction::SetValue(text), WidgetKind::TextInput | WidgetKind::PasswordInput) => {
                if item.bool("readOnly") {
                    return Err(ActionError::ReadOnly);
                }
                item.set_str("text", text);
                // The caret ends up after the new text, as if it was typed.
                item.set_int("cursorPosition", text.chars().count() as i32);
                events.emit(id, UiEvent::Changed(EventValue::Text(text.clone())));
            }
            // Searched for at once, as a user's edit that's done; Kirigami's
            // own search for it isn't reported.
            (A11yAction::SetValue(text), WidgetKind::SearchInput) => {
                item.set_str("mitsuamiShown", text);
                item.set_str("text", text);
                item.set_int("cursorPosition", text.chars().count() as i32);
                events.emit(id, UiEvent::Changed(EventValue::Text(text.clone())));
                // Only on Return, an edit doesn't search, but emptying it does.
                if item.bool("autoAccept") || text.is_empty() {
                    events.emit(id, UiEvent::Search(text.clone()));
                }
            }
            (A11yAction::SetValue(text), WidgetKind::TextArea) => {
                if item.bool("readOnly") {
                    return Err(ActionError::ReadOnly);
                }
                // One edit, reported once, the caret after it.
                set_area_text(item, text);
                input.set_int("cursorPosition", text.chars().count() as i32);
                events.emit(id, UiEvent::Changed(EventValue::Text(text.clone())));
            }
            // Native views: the item's own accessible actions.
            (A11yAction::Activate, WidgetKind::Native) => {
                if !item.accessible_action("Press") && !item.accessible_action("Toggle") {
                    return Err(ActionError::Unsupported);
                }
            }
            (A11yAction::Increment | A11yAction::Decrement, WidgetKind::Native) => {
                let up = *action == A11yAction::Increment;
                if !item.accessible_action(if up { "Increase" } else { "Decrease" }) {
                    return Err(ActionError::Unsupported);
                }
            }
            (A11yAction::Focus, _) => {
                if !focusable {
                    return Err(ActionError::Unsupported);
                }
                // The window's focus observer reports the change.
                input.force_focus();
            }
            (A11yAction::ScrollIntoView, _) => {}
            _ => return Err(ActionError::Unsupported),
        }
        Ok(())
    }

    /// What assistive technology does once it has shown the menu (the
    /// node's context menu, a menu button's own or a sidebar's item's):
    /// trigger the item's
    /// action, as clicking it does. A disabled item (or one in a disabled
    /// container) gets no input, so it shows no menu.
    fn choose_menu_item(&self, id: NodeId, item: u32, of: MenuOf) -> Result<(), ActionError> {
        let action = {
            let state = self.state.borrow();
            let node = state.nodes.get(&id).ok_or(ActionError::UnknownNode)?;
            // A sidebar folded away in a narrow window reads as disabled,
            // though nothing disabled it: its items' menus still choose,
            // as GTK's do.
            let folded_sidebar = of == MenuOf::SidebarItem && matches!(node.widget, Widget::Sidebar { .. });
            if !folded_sidebar && !node.widget.item().bool("enabled") {
                return Err(ActionError::Disabled);
            }
            match (&node.widget, of) {
                // A sidebar's items each have a menu of their own.
                (Widget::Sidebar { page, menus, .. }, MenuOf::SidebarItem) => menus.action(*page, item),
                (_, MenuOf::SidebarItem) => None,
                (_, MenuOf::Button) => node.button_menu.as_ref().and_then(|menu| menu.action(item)),
                (_, MenuOf::Context) => node.context_menu.as_ref().and_then(|menu| menu.action(item)),
            }
            .ok_or(ActionError::Unsupported)?
        };
        if !action.bool("enabled") {
            return Err(ActionError::Disabled);
        }
        // No state borrow: the action's handler reports the choice.
        action.invoke("trigger");
        Ok(())
    }
}

/// Which of a node's menus an item is chosen in.
#[derive(Clone, Copy, PartialEq)]
enum MenuOf {
    /// The node's context menu.
    Context,
    /// A menu or split button's own.
    Button,
    /// One of a sidebar's items' own.
    SidebarItem,
}

/// A value set as a number: one that isn't (NaN, infinities) is refused,
/// as no control can show it.
fn finite(text: &str) -> Result<f64, ActionError> {
    text.trim().parse::<f64>().ok().filter(|n| n.is_finite()).ok_or(ActionError::Unsupported)
}
