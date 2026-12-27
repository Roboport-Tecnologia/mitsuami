//! `perform` and `synthesize`: what assistive technology and the keyboard
//! do to a control, through the control's own paths.

use std::cell::RefCell;

use mitsuami_core::a11y::{A11yAction, ActionError};
use mitsuami_core::{EventValue, Key, NodeId, Point, SyntheticInput, UiEvent, WidgetKind, find_prop};

use super::measure::combo_options;
use super::{State, fields, style};
use crate::bindings as w;
use crate::keys::Modifiers;
use crate::registry::{
    BM_GETCHECK, BM_SETCHECK, BS_AUTO3STATE, BS_AUTOCHECKBOX, BS_TYPEMASK, BST_CHECKED, BST_INDETERMINATE,
    BST_UNCHECKED,
};

const TBM_SETPOSNOTIFY: u32 = 0x422;
const TBS_VERT: u32 = 2;
const CB_SETCURSEL: u32 = 0x14E;
const BN_CLICKED: usize = 0;

pub(crate) fn perform(state: &RefCell<State>, id: NodeId, action: &A11yAction) -> Result<(), ActionError> {
    // A row's or cell's host: what a screen reader does to the row.
    let host_of = {
        let state = state.borrow();
        let node = state.nodes.get(&id).ok_or(ActionError::UnknownNode)?;
        let row = find_prop!(node.props, Row).or_else(|| find_prop!(node.props, Cell).map(|c| c.row));
        row.zip(
            node.parent
                .filter(|p| state.nodes.get(p).is_some_and(|p| matches!(p.kind, WidgetKind::List | WidgetKind::Table))),
        )
    };
    if let Some((row, list)) = host_of {
        let shared = state.borrow().shared.clone();
        return match action {
            A11yAction::Select if crate::list::select_row(&shared, list, row, false) => Ok(()),
            A11yAction::AddToSelection if crate::list::select_row(&shared, list, row, true) => Ok(()),
            A11yAction::Select | A11yAction::AddToSelection => Err(ActionError::Unsupported),
            A11yAction::Activate => {
                shared.emit(list, UiEvent::RowActivated(row));
                Ok(())
            }
            A11yAction::ScrollIntoView => Ok(()),
            A11yAction::ContextMenuItem(_) => perform_menu(&shared, id, action),
            _ => Err(ActionError::Unsupported),
        };
    }
    let (hwnd, kind, shared) = {
        let state = state.borrow();
        let node = state.nodes.get(&id).ok_or(ActionError::UnknownNode)?;
        let disabled = if node.is_control() {
            !unsafe { w::IsWindowEnabled(node.inner) }.as_bool()
        } else {
            find_prop!(node.props, Enabled) == Some(false)
        };
        if disabled && *action != A11yAction::ScrollIntoView {
            return Err(ActionError::Disabled);
        }
        (node.inner, node.kind, state.shared.clone())
    };
    match (action, kind) {
        // An assistive technology's edit is the user's: set, then reported.
        (A11yAction::SetValue(text), kind) if fields::is_text(kind) => {
            if style(hwnd) & fields::ES_READONLY != 0 {
                return Err(ActionError::ReadOnly);
            }
            fields::set_text(&shared, hwnd, kind, text);
            fields::caret_to_end(hwnd);
            shared.emit(id, UiEvent::Changed(EventValue::Text(text.clone())));
        }
        (A11yAction::Focus, kind) if fields::is_text(kind) || kind == WidgetKind::NumberInput => unsafe {
            w::SetFocus(hwnd);
        },
        // Only one that takes input takes focus: without, the pointer goes
        // through it, and so does the keyboard, as on the other platforms.
        (A11yAction::Focus, WidgetKind::GpuSurface) => {
            let takes = shared.surfaces.borrow().get(&id).is_some_and(|s| s.takes_input);
            if !takes {
                return Err(ActionError::Unsupported);
            }
            unsafe { w::SetFocus(hwnd) };
        }
        // What its arrows do, by its step.
        (A11yAction::Increment | A11yAction::Decrement, WidgetKind::NumberInput) => {
            let step = state.borrow().nodes.get(&id).and_then(|n| find_prop!(n.props, Step).flatten()).unwrap_or(1.0);
            let step = step.round().max(1.0) as i32;
            fields::step_number(&shared, id, if *action == A11yAction::Increment { step } else { -step });
        }
        // As if typed and committed.
        (A11yAction::SetValue(text), WidgetKind::NumberInput) => {
            let value: f64 = text.trim().parse().map_err(|_| ActionError::Unsupported)?;
            fields::set_number(&shared, id, value.round());
        }
        (A11yAction::Activate, WidgetKind::Button | WidgetKind::Checkbox | WidgetKind::Switch) => click(hwnd),
        (
            A11yAction::Focus,
            WidgetKind::Button | WidgetKind::Checkbox | WidgetKind::Switch | WidgetKind::Slider | WidgetKind::Select,
        ) => unsafe {
            w::SetFocus(hwnd);
        },
        // Its arrow keys, which step it by a position; up is larger, on a
        // vertical one too.
        (A11yAction::Increment | A11yAction::Decrement, WidgetKind::Slider) => {
            let vertical = style(hwnd) & TBS_VERT != 0;
            let key = match (action, vertical) {
                (A11yAction::Increment, false) => w::VK_RIGHT,
                (A11yAction::Increment, true) => w::VK_UP,
                (_, false) => w::VK_LEFT,
                (_, true) => w::VK_DOWN,
            };
            press(hwnd, key);
        }
        // As a drag would leave it, stopping on a position.
        (A11yAction::SetValue(text), WidgetKind::Slider) => {
            let value: f64 = text.trim().parse().map_err(|_| ActionError::Unsupported)?;
            let pos = shared.sliders.borrow().get(&id).map(|s| s.pos(value)).ok_or(ActionError::Unsupported)?;
            unsafe { w::SendMessageW(hwnd, TBM_SETPOSNOTIFY, 0, pos) };
        }
        // The first option with that text, as choosing it from the list
        // does, without opening it.
        (A11yAction::SetValue(text), WidgetKind::Select) => {
            let index = combo_options(hwnd).iter().position(|o| o == text).ok_or(ActionError::Unsupported)?;
            unsafe { w::SendMessageW(hwnd, CB_SETCURSEL, index, 0) };
            shared.emit(id, UiEvent::Changed(EventValue::Index(index)));
        }
        // What a screen reader does once it has shown the menu: the item's
        // own path, without opening it.
        (A11yAction::MenuItem(item), WidgetKind::MenuButton) => {
            let entries = shared.button_menus.borrow().get(&id).map(|p| p.entries.clone()).unwrap_or_default();
            match crate::menus::has_enabled(&entries, *item) {
                Some(true) => shared.emit(id, UiEvent::MenuItem(*item)),
                Some(false) => return Err(ActionError::Disabled),
                None => return Err(ActionError::Unsupported),
            }
        }
        // A sidebar's items: as a click, a double-click, and their menus.
        (A11yAction::SetValue(title), WidgetKind::Sidebar) => {
            if !crate::chrome::choose(&shared, id, title) {
                return Err(ActionError::Unsupported);
            }
        }
        (A11yAction::Activate, WidgetKind::Sidebar) => {
            if !crate::chrome::activate(&shared, id) {
                return Err(ActionError::Unsupported);
            }
        }
        (A11yAction::Focus, WidgetKind::Sidebar) => unsafe {
            w::SetFocus(hwnd);
        },
        (A11yAction::ContextMenuItem(item), WidgetKind::Sidebar) => {
            let menu = crate::chrome::item_menu(&shared, id, *item).ok_or(ActionError::Unsupported)?;
            match crate::menus::has_enabled(&menu, *item) {
                Some(true) => shared.emit(id, UiEvent::ContextMenuItem(*item)),
                Some(false) => return Err(ActionError::Disabled),
                None => return Err(ActionError::Unsupported),
            }
        }
        (A11yAction::ContextMenuItem(_), _) => return perform_menu(&shared, id, action),
        (A11yAction::PressHeader(column), WidgetKind::Table) => {
            if !crate::list::press_header(&shared, id, *column) {
                return Err(ActionError::Unsupported);
            }
        }
        (A11yAction::Focus, WidgetKind::List | WidgetKind::Table) => unsafe {
            w::SetFocus(hwnd);
        },
        // Pressing it opens its menu, which is modal.
        (A11yAction::Activate, WidgetKind::MenuButton) => return Err(ActionError::Unsupported),
        (A11yAction::Focus, WidgetKind::MenuButton) => unsafe {
            w::SetFocus(hwnd);
        },
        (A11yAction::ScrollIntoView, _) => {}
        _ => return Err(ActionError::Unsupported),
    }
    Ok(())
}

/// Chooses an item of the node's context menu, as a screen reader does
/// once it has shown the menu: without opening it.
fn perform_menu(shared: &crate::registry::Shared, id: NodeId, action: &A11yAction) -> Result<(), ActionError> {
    let A11yAction::ContextMenuItem(item) = action else { return Err(ActionError::Unsupported) };
    // The last entries sent: one built as it opens can't be built here,
    // inside the core (the test kit builds it before acting).
    let entries = shared.context_menus.borrow().get(&id).map(|p| p.entries.clone()).unwrap_or_default();
    match crate::menus::has_enabled(&entries, *item) {
        Some(true) => {
            shared.emit(id, UiEvent::ContextMenuItem(*item));
            Ok(())
        }
        Some(false) => Err(ActionError::Disabled),
        None => Err(ActionError::Unsupported),
    }
}

pub(crate) fn synthesize(state: &RefCell<State>, id: NodeId, input: &SyntheticInput) -> Result<(), ActionError> {
    let (hwnd, kind) = {
        let state = state.borrow();
        let node = state.nodes.get(&id).ok_or(ActionError::UnknownNode)?;
        if node.is_control() && !unsafe { w::IsWindowEnabled(node.inner) }.as_bool() {
            return Err(ActionError::Disabled);
        }
        (node.inner, node.kind)
    };
    if kind == WidgetKind::GpuSurface {
        let shared = state.borrow().shared.clone();
        return crate::surface::synthesize(&shared, id, input);
    }
    // The pointer over a host: what its handlers do with a real one's.
    {
        use SyntheticInput as S;
        let shared = state.borrow().shared.clone();
        match input {
            S::DragFiles(_) | S::DragLeave | S::DropFiles(_) => {
                return crate::pointer::synthesize_drag(&shared, id, input).ok_or(ActionError::Unsupported);
            }
            S::PointerEnter | S::PointerLeave => {
                if !shared.hovers.borrow().contains_key(&id) {
                    return Err(ActionError::Unsupported);
                }
                crate::pointer::set_hover(&shared, id, *input == S::PointerEnter);
                return Ok(());
            }
            S::DoubleClick | S::SingleClick => {
                let (click, double) = shared.clicks.borrow().get(&id).copied().unwrap_or_default();
                let event = match input {
                    S::DoubleClick if double => UiEvent::DoubleClick,
                    S::SingleClick if click => UiEvent::Click,
                    _ => return Err(ActionError::Unsupported),
                };
                shared.emit(id, event);
                return Ok(());
            }
            _ => {}
        }
    }
    if let (SyntheticInput::Scroll { dy, .. }, WidgetKind::TextArea) = (input, kind) {
        fields::scroll_by(hwnd, *dy);
        return Ok(());
    }
    if let (SyntheticInput::Scroll { dx, dy }, WidgetKind::List | WidgetKind::Table) = (input, kind) {
        let shared = state.borrow().shared.clone();
        let now = crate::list::state(&shared, id).map(|s| s.3).unwrap_or_default();
        crate::list::scroll_to(&shared, id, Point::new(now.x + dx, now.y + dy), false);
        return Ok(());
    }
    if let (SyntheticInput::Scroll { dx, dy }, WidgetKind::ScrollView) = (input, kind) {
        let shared = state.borrow().shared.clone();
        super::scroll::scroll_by(&shared, id, *dx, *dy);
        return Ok(());
    }
    // A window takes no focus of its own: its keys go to its focus.
    let focus = unsafe { w::GetFocus() };
    let hwnd = if kind == WidgetKind::Window && unsafe { w::IsChild(hwnd, focus) }.as_bool() { focus } else { hwnd };
    // A key with modifiers goes to the menus, and the nodes that take it;
    // editing commands aren't simulated.
    if let SyntheticInput::Shortcut(shortcut) = input {
        let vk = crate::keys::virtual_key(shortcut.key).ok_or(ActionError::Unsupported)?;
        let modifiers = Modifiers { control: shortcut.primary, shift: shortcut.shift, alt: shortcut.alt };
        unsafe {
            if w::GetFocus() != hwnd {
                w::SetFocus(hwnd);
            }
        }
        return if crate::keys::press_key(hwnd, vk, modifiers) { Ok(()) } else { Err(ActionError::Unsupported) };
    }
    let SyntheticInput::Key(key) = input else { return Err(ActionError::Unsupported) };
    if fields::is_text(kind) {
        return type_key(hwnd, kind, key);
    }
    use WidgetKind as K;
    // The control's own keys go to it; others go up to the nodes that
    // take them, and nowhere if none does, as the platform beeps.
    let own = match (kind, key) {
        (K::Button, Key::Enter) => Some(w::VK_RETURN),
        (K::Button | K::Checkbox | K::Switch, Key::Char(' ')) => Some(w::VK_SPACE),
        (_, Key::Tab) => Some(w::VK_TAB),
        (K::Slider, Key::Up) => Some(w::VK_UP),
        (K::Slider, Key::Down) => Some(w::VK_DOWN),
        (K::Slider, Key::Home) => Some(w::VK_HOME),
        (K::Slider, Key::End) => Some(w::VK_END),
        // A list's, which move its selection and activate rows.
        (K::List | K::Table, Key::Up) => Some(w::VK_UP),
        (K::List | K::Table, Key::Down) => Some(w::VK_DOWN),
        (K::List | K::Table, Key::Home) => Some(w::VK_HOME),
        (K::List | K::Table, Key::End) => Some(w::VK_END),
        (K::List | K::Table, Key::PageUp) => Some(0x21),
        (K::List | K::Table, Key::PageDown) => Some(0x22),
        (K::List | K::Table, Key::Enter) => Some(w::VK_RETURN),
        (K::List | K::Table, Key::Char(' ')) => Some(w::VK_SPACE),
        (_, Key::Escape) => Some(w::VK_ESCAPE),
        _ => None,
    };
    // Keys go to the control with focus.
    unsafe {
        if w::GetFocus() != hwnd {
            w::SetFocus(hwnd);
        }
    }
    let vk = own.or_else(|| crate::keys::virtual_key(*key)).ok_or(ActionError::Unsupported)?;
    if crate::keys::press_key(hwnd, vk, Modifiers::default()) {
        return Ok(());
    }
    if own.is_none() {
        return Err(ActionError::Unsupported);
    }
    press(hwnd, vk);
    Ok(())
}

/// A key typed into a text field, through the edit control's own
/// handling: characters and Backspace as `WM_CHAR`s, which it edits with
/// and reports as `EN_CHANGE`; Return, Tab and Escape through our keys,
/// as a dialog's manager takes them. Typing into a field that didn't have
/// focus starts at the end of its text.
fn type_key(hwnd: w::HWND, kind: WidgetKind, key: &Key) -> Result<(), ActionError> {
    if style(hwnd) & fields::ES_READONLY != 0 {
        return Err(ActionError::ReadOnly);
    }
    unsafe {
        if w::GetFocus() != hwnd {
            w::SetFocus(hwnd);
            fields::caret_to_end(hwnd);
        }
    }
    let typed = match key {
        Key::Char(c) => Some(*c),
        Key::Backspace => Some('\u{8}'),
        // A text area takes Return as a new line.
        Key::Enter if kind == WidgetKind::TextArea => Some('\r'),
        _ => None,
    };
    if let Some(c) = typed {
        let mut units = [0u16; 2];
        for unit in c.encode_utf16(&mut units) {
            unsafe { w::SendMessageW(hwnd, w::WM_CHAR as u32, *unit as usize, 1) };
        }
        return Ok(());
    }
    // Other keys go up to the nodes that take them first, then to the
    // field (its arrows, Delete).
    let vk = crate::keys::virtual_key(*key).ok_or(ActionError::Unsupported)?;
    if !crate::keys::press_key(hwnd, vk, Modifiers::default()) {
        press(hwnd, vk);
    }
    Ok(())
}

/// What a click on a button does, as the button does it: focus, an auto
/// checkbox's next state, and `BN_CLICKED` to its parent. `BM_CLICK` would
/// send it a real mouse press, which only clicks while it can capture the
/// mouse: in the foreground window, which a test window never is.
pub(crate) fn click(hwnd: w::HWND) {
    unsafe {
        w::SetFocus(hwnd);
        let kind = style(hwnd) & BS_TYPEMASK;
        let check = w::SendMessageW(hwnd, BM_GETCHECK, 0, 0) as usize;
        // Unchecked, checked, then mixed for a three-state box.
        let next = match (kind, check) {
            (BS_AUTOCHECKBOX, BST_CHECKED) | (BS_AUTO3STATE, BST_INDETERMINATE) => Some(BST_UNCHECKED),
            (BS_AUTOCHECKBOX, _) => Some(BST_CHECKED),
            (BS_AUTO3STATE, BST_CHECKED) => Some(BST_INDETERMINATE),
            (BS_AUTO3STATE, _) => Some(BST_CHECKED),
            _ => None,
        };
        if let Some(next) = next {
            w::SendMessageW(hwnd, BM_SETCHECK, next, 0);
        }
        let id = w::GetWindowLongPtrW(hwnd, w::GWLP_ID) as usize & 0xffff;
        w::SendMessageW(w::GetParent(hwnd), w::WM_COMMAND as u32, id | (BN_CLICKED << 16), hwnd as isize);
    }
}

/// A key pressed and let go on the control, as the keyboard sends it.
pub(crate) fn press(hwnd: w::HWND, key: i32) {
    unsafe {
        w::SendMessageW(hwnd, w::WM_KEYDOWN as u32, key as usize, 1);
        w::SendMessageW(hwnd, w::WM_KEYUP as u32, key as usize, 0xC000_0001u32 as isize);
    }
}
