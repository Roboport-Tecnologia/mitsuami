//! Clipboard, dialogs, the trash, launching, notifications and menus on
//! GTK 4.
//!
//! GNOME apps have no menu bar: the app's menus go in a menu button at the
//! end of each window's header bar (the "primary menu", F10), one section
//! per menu, plus Quit. A window's own menus join the app's in its button.
//! Shortcuts work in every window. GTK's text widgets
//! bring their own Cut/Copy/Paste context menus and keybindings, so there is
//! no Edit menu to add.
//!
//! Widgets' context menus are built as the app's menus are, and shown in a
//! popover at the pointer, or added to a text widget's own menu.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::{Rc, Weak};

use gtk::prelude::*;
use gtk::{gdk, gio, glib};
use mitsuami_core::services::{
    Alert, DialogId, Launch, MenuBarData, MenuCheck, MenuData, MenuEntry, MenuItemData, MenuOnOpen, MenuRole,
    Notification, OpenFile, Reply, SaveFile, ServiceError, Services, Shortcut, TrayData, existing_folder,
    menu_item_by_id,
};
use mitsuami_core::{ActionError, Key, NodeId};

use crate::backend::{GtkHandle, State, WindowParts, dialog_parent, file_filters};

/// A window's primary menu as GTK objects, and the data it was built from.
pub(crate) struct MenuParts {
    data: MenuBarData,
    model: gio::Menu,
    actions: gio::SimpleActionGroup,
    /// `(trigger, action, target)`, e.g. `("<Control>n", "mitsuami.item-1", None)`.
    shortcuts: Vec<(String, String, Option<glib::Variant>)>,
    has_menus: bool,
}

const GROUP: &str = "mitsuami";

impl MenuParts {
    /// Puts the menu in a window: the header bar's menu button, the actions
    /// and the keyboard shortcuts.
    fn install(&self, window: &WindowParts) {
        window.window.insert_action_group(GROUP, Some(&self.actions));
        window.menu_button.set_menu_model(Some(&self.model));
        window.menu_button.set_visible(self.has_menus);
        let controller = &window.shortcuts;
        while let Some(old) = controller.item(0).and_downcast::<gtk::Shortcut>() {
            controller.remove_shortcut(&old);
        }
        for (trigger, action, target) in &self.shortcuts {
            if let Some(trigger) = gtk::ShortcutTrigger::parse_string(trigger) {
                let shortcut = gtk::Shortcut::new(Some(trigger), Some(gtk::NamedAction::new(action)));
                // A radio item's action takes the item's id.
                shortcut.set_arguments(target.as_ref());
                controller.add_shortcut(shortcut);
            }
        }
    }

    /// Enabled and checked states, in place: rebuilding would close the
    /// menu if it's open.
    fn update(&mut self, data: MenuBarData) {
        update_actions(&self.actions, &data.items());
        self.data = data;
    }
}

/// Items' enabled and checked states, on their actions.
fn update_actions(actions: &gio::SimpleActionGroup, items: &[&MenuItemData]) {
    for item in items {
        let Some(action) = actions.lookup_action(&action_name(item.id)).and_downcast::<gio::SimpleAction>() else {
            continue;
        };
        action.set_enabled(item.enabled);
        if let Some(state) = check_state(item) {
            action.set_state(&state);
        }
    }
}

/// The menus windows show: the app's, and each window's own with them.
#[derive(Default)]
pub(crate) struct Menus {
    app: MenuBarData,
    /// Windows' own menus, which may come before the window does.
    windows: HashMap<NodeId, MenuBarData>,
    /// Dialogs, which show only their own menus.
    modal: HashSet<NodeId>,
    activate: Option<Rc<dyn Fn(u32)>>,
    /// Each window's primary menu.
    installed: HashMap<NodeId, MenuParts>,
    /// For Quit, which asks every window to close.
    pub(crate) backend: Weak<RefCell<State>>,
}

impl Menus {
    /// Takes the app's menus (`None`) or a window's; an empty bar removes a
    /// window's.
    pub(crate) fn set(&mut self, window: Option<NodeId>, menu: &MenuBarData, activate: Rc<dyn Fn(u32)>) {
        self.activate = Some(activate);
        match window {
            None => self.app = menu.clone(),
            Some(window) if menu.menus.is_empty() => _ = self.windows.remove(&window),
            Some(window) => _ = self.windows.insert(window, menu.clone()),
        }
    }

    /// Brings a window's primary menu up to date: in place when only
    /// states changed, otherwise built again.
    pub(crate) fn show_in(&mut self, id: NodeId, window: &WindowParts) {
        let modal = self.modal.contains(&id);
        let data = self.app.for_window(self.windows.get(&id), modal);
        if let Some(parts) = self.installed.get_mut(&id)
            && parts.data.same_structure(&data)
        {
            parts.update(data);
            return;
        }
        let parts = self.build(data, modal);
        parts.install(window);
        self.installed.insert(id, parts);
    }

    pub(crate) fn actions(&self, id: NodeId) -> Option<gio::ActionGroup> {
        self.installed.get(&id).map(|parts| parts.actions.clone().upcast())
    }

    /// The window is gone. Its own menus stay until the app removes them.
    pub(crate) fn forget(&mut self, id: NodeId) {
        self.installed.remove(&id);
        self.modal.remove(&id);
    }

    /// Marks a window as a dialog; returns whether it wasn't one already.
    pub(crate) fn set_modal(&mut self, id: NodeId) -> bool {
        self.modal.insert(id)
    }

    /// One section per menu, split at its separators and labelled with its
    /// title; submenus in their section. Items with a role go last, in
    /// GNOME's order: Preferences, About, Quit. Dialogs have no Quit of
    /// their own, as GNOME's don't.
    fn build(&self, data: MenuBarData, modal: bool) -> MenuParts {
        let mut builder = Builder {
            group: GROUP,
            exact: false,
            actions: gio::SimpleActionGroup::new(),
            shortcuts: Vec::new(),
            activate: self.activate.clone().unwrap_or_else(|| Rc::new(|_| {})),
        };
        let model = gio::Menu::new();
        let mut rest = data.clone();
        let settings = rest.take_role(MenuRole::Settings);
        let about = rest.take_role(MenuRole::About);
        let quit = rest.take_role(MenuRole::Quit);
        for menu in &rest.menus {
            for (i, section) in builder.sections(&menu.entries).into_iter().enumerate() {
                // The menu's title labels its first section.
                let label = (i == 0).then_some(menu.title.as_str());
                model.append_section(label, &section);
            }
        }
        let last = gio::Menu::new();
        if let Some(settings) = &settings {
            // GNOME's shortcut for Preferences.
            let shortcut = settings.shortcut.or(Some(Shortcut::primary(',')));
            last.append_item(&builder.item(settings, &settings.title, shortcut));
        }
        if let Some(about) = &about {
            last.append_item(&builder.item(about, &about.title, about.shortcut));
        }
        let quit_title = mitsuami_core::l10n::tr("mitsuami-menu-quit", &[]);
        match &quit {
            // The app's own Quit, in place of ours.
            Some(quit) => last.append_item(&builder.item(quit, &quit_title, Some(Shortcut::primary('q')))),
            None if modal => {}
            None => {
                let action = gio::SimpleAction::new("quit", None);
                let backend = self.backend.clone();
                action.connect_activate(move |_, _| {
                    if let Some(backend) = GtkHandle::from_weak(&backend) {
                        backend.request_quit();
                    }
                });
                builder.actions.add_action(&action);
                let item = gio::MenuItem::new(Some(&quit_title), Some(&format!("{GROUP}.quit")));
                item.set_attribute_value("accel", Some(&"<Control>q".to_variant()));
                last.append_item(&item);
                builder.shortcuts.push(("<Control>q".into(), format!("{GROUP}.quit"), None));
            }
        }
        if last.n_items() > 0 {
            model.append_section(None, &last);
        }
        let has_menus = !data.menus.is_empty();
        MenuParts { data, model, actions: builder.actions, shortcuts: builder.shortcuts, has_menus }
    }
}

struct Builder {
    /// The action group's name on the widget: `mitsuami.item-1`.
    group: &'static str,
    /// Keeps empty sections (from leading, trailing or doubled separators),
    /// so the entries read back as they came; GTK shows none of them.
    exact: bool,
    actions: gio::SimpleActionGroup,
    shortcuts: Vec<(String, String, Option<glib::Variant>)>,
    activate: Rc<dyn Fn(u32)>,
}

impl Builder {
    /// Separators split entries into sections.
    fn sections(&mut self, entries: &[MenuEntry]) -> Vec<gio::Menu> {
        let exact = self.exact;
        entries
            .split(|e| matches!(e, MenuEntry::Separator))
            .filter(|group| exact || !group.is_empty())
            .map(|group| {
                let section = gio::Menu::new();
                for entry in group {
                    match entry {
                        MenuEntry::Item(item) => section.append_item(&self.item(item, &item.title, item.shortcut)),
                        MenuEntry::Submenu(menu) => {
                            let submenu = gio::Menu::new();
                            for part in self.sections(&menu.entries) {
                                submenu.append_section(None, &part);
                            }
                            section.append_submenu(Some(&menu.title), &submenu);
                        }
                        MenuEntry::Separator => {}
                    }
                }
                section
            })
            .collect()
    }

    /// An item and its action. A check item's action holds a boolean; a
    /// radio item's holds its own id while chosen and "" otherwise, with
    /// its id as the item's target, which is how GTK tells radio items.
    /// Neither changes its own state: the app's comes back from the core.
    fn item(&mut self, data: &MenuItemData, title: &str, shortcut: Option<Shortcut>) -> gio::MenuItem {
        let name = action_name(data.id);
        let target = matches!(data.check, MenuCheck::Radio(_)).then(|| data.id.to_string().to_variant());
        let action = match check_state(data) {
            Some(state) => gio::SimpleAction::new_stateful(&name, target.as_ref().map(|t| t.type_()), &state),
            None => gio::SimpleAction::new(&name, None),
        };
        action.set_enabled(data.enabled);
        let (activate, id) = (self.activate.clone(), data.id);
        action.connect_activate(move |_, _| activate(id));
        self.actions.add_action(&action);
        let detailed = format!("{}.{name}", self.group);
        let item = gio::MenuItem::new(Some(title), None);
        item.set_action_and_target_value(Some(&detailed), target.as_ref());
        if let Some(shortcut) = shortcut {
            let trigger = trigger(&shortcut);
            item.set_attribute_value("accel", Some(&trigger.to_variant()));
            self.shortcuts.push((trigger, detailed, target));
        }
        item
    }
}

fn action_name(id: u32) -> String {
    format!("item-{id}")
}

/// The state of a check or radio item's action.
fn check_state(item: &MenuItemData) -> Option<glib::Variant> {
    match item.check {
        MenuCheck::None => None,
        MenuCheck::Check(on) => Some(on.to_variant()),
        MenuCheck::Radio(on) => Some(if on { item.id.to_string() } else { String::new() }.to_variant()),
    }
}

/// `<Control><Shift>n`, the notation of `gtk_shortcut_trigger_parse_string`,
/// which names keys like `,` (`comma`).
pub(crate) fn trigger(shortcut: &Shortcut) -> String {
    let mut trigger = String::new();
    if shortcut.primary {
        trigger.push_str("<Control>");
    }
    if shortcut.shift {
        trigger.push_str("<Shift>");
    }
    if shortcut.alt {
        trigger.push_str("<Alt>");
    }
    let named = |name: &str| name.to_owned();
    let key = match shortcut.key {
        Key::Char(c) => {
            // SAFETY: any keyval is a valid `Key`; unknown ones have no name.
            let key: gdk::Key = unsafe { glib::translate::from_glib(gdk::unicode_to_keyval(c as u32)) };
            key.name().map(|n| n.to_string()).unwrap_or_else(|| c.to_string())
        }
        Key::Enter => named("Return"),
        Key::Escape => named("Escape"),
        Key::Tab => named("Tab"),
        Key::Backspace => named("BackSpace"),
        Key::Delete => named("Delete"),
        Key::Up => named("Up"),
        Key::Down => named("Down"),
        Key::Left => named("Left"),
        Key::Right => named("Right"),
        Key::Home => named("Home"),
        Key::End => named("End"),
        Key::PageUp => named("Page_Up"),
        Key::PageDown => named("Page_Down"),
        Key::F(n) => format!("F{n}"),
    };
    trigger.push_str(&key);
    trigger
}

/// The key a GTK keyval stands for.
pub(crate) fn key_of(key: gdk::Key) -> Option<Key> {
    Some(match key {
        gdk::Key::Return | gdk::Key::KP_Enter => Key::Enter,
        gdk::Key::Escape => Key::Escape,
        gdk::Key::Tab => Key::Tab,
        gdk::Key::BackSpace => Key::Backspace,
        gdk::Key::Delete => Key::Delete,
        gdk::Key::Up => Key::Up,
        gdk::Key::Down => Key::Down,
        gdk::Key::Left => Key::Left,
        gdk::Key::Right => Key::Right,
        gdk::Key::Home => Key::Home,
        gdk::Key::End => Key::End,
        gdk::Key::Page_Up => Key::PageUp,
        gdk::Key::Page_Down => Key::PageDown,
        key => match key.name().as_deref().and_then(|n| n.strip_prefix('F')).and_then(|n| n.parse().ok()) {
            Some(n) => Key::F(n),
            None => Key::Char(key.to_unicode()?),
        },
    })
}

/// The group of a widget's context menu actions: `context.item-1`.
const CONTEXT_GROUP: &str = "context";
/// The group of a menu button's own menu actions, apart from its context
/// menu's: `button.item-1`.
const BUTTON_GROUP: &str = "button";

/// A widget's context menu, or a menu button's own menu, as GTK objects:
/// the model a popover (a text widget's own menu, the menu button's
/// popover) shows, and the items' actions, which the widget carries. Both
/// are kept across changes, so a shown menu follows them. Clones share
/// them: the gestures that open it hold one.
#[derive(Clone)]
pub(crate) struct ContextMenu {
    data: Rc<RefCell<Vec<MenuEntry>>>,
    model: Rc<RefCell<gio::Menu>>,
    actions: gio::SimpleActionGroup,
    /// The actions' group name on the widget.
    group: &'static str,
    activate: Rc<dyn Fn(u32)>,
    /// The popover while it's shown, parented to the widget.
    popover: Rc<RefCell<Option<gtk::PopoverMenu>>>,
    /// A menu or split button's menu: the button shows it in its own
    /// popover.
    button: Option<MenuOwner>,
    /// Builds the menu as it opens, before what was set last.
    on_open: Rc<RefCell<Option<MenuOnOpen>>>,
    /// A menu button's `create-popup-func` is given.
    popup_func: Rc<std::cell::Cell<bool>>,
}

/// The button that shows a button's own menu.
#[derive(Clone)]
enum MenuOwner {
    Menu(gtk::MenuButton),
    Split(adw::SplitButton),
}

impl ContextMenu {
    fn empty(group: &'static str, activate: Rc<dyn Fn(u32)>, button: Option<MenuOwner>) -> ContextMenu {
        ContextMenu {
            data: Rc::default(),
            model: Rc::new(RefCell::new(gio::Menu::new())),
            actions: gio::SimpleActionGroup::new(),
            group,
            activate,
            popover: Rc::default(),
            button,
            on_open: Rc::default(),
            popup_func: Rc::default(),
        }
    }

    /// A menu button's own menu, whose items call `activate` with their
    /// id. The button opens it as GTK's menu buttons do: a click, Enter or
    /// Space.
    pub(crate) fn for_menu_button(button: &gtk::MenuButton, activate: Rc<dyn Fn(u32)>) -> ContextMenu {
        let menu = ContextMenu::empty(BUTTON_GROUP, activate, Some(MenuOwner::Menu(button.clone())));
        button.insert_action_group(BUTTON_GROUP, Some(&menu.actions));
        button.set_menu_model(Some(&*menu.model.borrow()));
        menu
    }

    /// A split button's menu, shown by its arrow as libadwaita does, as a
    /// menu button's is.
    pub(crate) fn for_split_button(button: &adw::SplitButton, activate: Rc<dyn Fn(u32)>) -> ContextMenu {
        let menu = ContextMenu::empty(BUTTON_GROUP, activate, Some(MenuOwner::Split(button.clone())));
        button.insert_action_group(BUTTON_GROUP, Some(&menu.actions));
        button.set_menu_model(Some(&*menu.model.borrow()));
        menu
    }

    /// A menu for `widget`, whose items call `activate` with their id.
    /// Text widgets add it to their own Cut/Copy/Paste menu, as their
    /// `extra-menu`; other widgets show it in a popover of their own.
    pub(crate) fn new(widget: &gtk::Widget, activate: Rc<dyn Fn(u32)>) -> ContextMenu {
        let menu = ContextMenu::empty(CONTEXT_GROUP, activate, None);
        widget.insert_action_group(CONTEXT_GROUP, Some(&menu.actions));
        match text_widget(widget) {
            Some(TextWidget::Entry(entry)) => entry.set_extra_menu(Some(&*menu.model.borrow())),
            Some(TextWidget::Password(entry)) => entry.set_extra_menu(Some(&*menu.model.borrow())),
            Some(TextWidget::Text(text)) => text.set_extra_menu(Some(&*menu.model.borrow())),
            None => menu.attach(widget),
        }
        menu
    }

    /// How GTK's widgets open their menu ("menu.popup"): a secondary click
    /// or a long press at the pointer, Shift+F10 or the Menu key at the
    /// widget. Bubbling, so children that claim these (a text field's own
    /// menu, a child's menu) keep them, and children without one show
    /// this. Without items, the event goes on to the container.
    fn attach(&self, widget: &gtk::Widget) {
        let click = gtk::GestureClick::new();
        click.set_button(gdk::BUTTON_SECONDARY);
        let menu = self.clone();
        click.connect_pressed(move |gesture, _, x, y| {
            let widget = gesture.widget().expect("attached");
            match menu.opened(&widget) {
                Some(model) => {
                    gesture.set_state(gtk::EventSequenceState::Claimed);
                    popup(&widget, &model, &menu.popover, Some((x, y)));
                }
                None => {
                    gesture.set_state(gtk::EventSequenceState::Denied);
                }
            }
        });
        widget.add_controller(click);

        let press = gtk::GestureLongPress::new();
        press.set_touch_only(true);
        let menu = self.clone();
        press.connect_pressed(move |gesture, x, y| {
            let widget = gesture.widget().expect("attached");
            match menu.opened(&widget) {
                Some(model) => {
                    gesture.set_state(gtk::EventSequenceState::Claimed);
                    popup(&widget, &model, &menu.popover, Some((x, y)));
                }
                None => {
                    gesture.set_state(gtk::EventSequenceState::Denied);
                }
            }
        });
        widget.add_controller(press);

        let keys = gtk::ShortcutController::new();
        let menu = self.clone();
        let action = gtk::CallbackAction::new(move |widget, _| {
            let Some(model) = menu.opened(widget) else { return glib::Propagation::Proceed };
            popup(widget, &model, &menu.popover, None);
            glib::Propagation::Stop
        });
        keys.add_shortcut(gtk::Shortcut::new(gtk::ShortcutTrigger::parse_string("<Shift>F10|Menu"), Some(action)));
        widget.add_controller(keys);
    }

    /// The model to show as the menu opens, built first if the app builds
    /// it then; `None` without items. Called from GTK's own events,
    /// outside any core call.
    fn opened(&self, widget: &gtk::Widget) -> Option<gio::Menu> {
        let on_open = self.on_open.borrow().clone();
        if let Some(on_open) = on_open {
            self.set(widget, &on_open.build());
        }
        let model = self.model.borrow().clone();
        has_items(&model).then_some(model)
    }

    /// Builds the menu as it opens (`None`: shows what was set). A text
    /// widget's own menu has no moment before it opens, so it shows what
    /// was built last.
    pub(crate) fn set_on_open(&self, on_open: Option<MenuOnOpen>) {
        *self.on_open.borrow_mut() = on_open;
    }

    pub(crate) fn on_open(&self) -> Option<MenuOnOpen> {
        self.on_open.borrow().clone()
    }

    /// Builds a menu button's menu as it opens (`None`: shows what was
    /// set), from GTK's own moment for it: the button's `create-popup-func`,
    /// called each time before the popover shows, outside any core call.
    /// GTK can't take the function back, so it's given once and does
    /// nothing without one.
    pub(crate) fn set_button_on_open(&self, on_open: Option<MenuOnOpen>) {
        let given = on_open.is_some();
        *self.on_open.borrow_mut() = on_open;
        let Some(MenuOwner::Menu(button)) = &self.button else { return };
        if !given || self.popup_func.get() {
            return;
        }
        self.popup_func.set(true);
        // Without the button: it holds the function, which would hold it.
        let menu = ContextMenu { button: None, ..self.clone() };
        button.set_create_popup_func(move |button| {
            let Some(on_open) = menu.on_open.borrow().clone() else { return };
            let menu = ContextMenu { button: Some(MenuOwner::Menu(button.clone())), ..menu.clone() };
            menu.set(button.upcast_ref(), &on_open.build());
        });
    }

    /// Takes the app's entries: states in place when only they changed,
    /// otherwise the model and actions filled again.
    pub(crate) fn set(&self, widget: &gtk::Widget, entries: &[MenuEntry]) {
        let bar = |entries: &[MenuEntry]| MenuBarData {
            menus: vec![MenuData { title: String::new(), entries: entries.to_vec() }],
        };
        let new = bar(entries);
        let same = bar(&self.data.borrow()).same_structure(&new);
        if same {
            update_actions(&self.actions, &new.items());
        } else {
            for name in self.actions.list_actions() {
                self.actions.remove_action(&name);
            }
            let mut builder = Builder {
                group: self.group,
                exact: true,
                actions: self.actions.clone(),
                shortcuts: Vec::new(),
                activate: self.activate.clone(),
            };
            let sections = builder.sections(entries);
            // Refilled in place, a shown popover adds the new submenus'
            // pages before the old ones go, and GTK warns about their
            // names. Given the model again, it starts over.
            self.show_model(widget, None);
            if self.button.is_some() {
                // A menu button makes a new popover for the model. The old
                // one lives on while the item that made this change is
                // activated, and would still follow a refilled model.
                *self.model.borrow_mut() = gio::Menu::new();
            } else {
                self.model.borrow().remove_all();
            }
            let model = self.model.borrow().clone();
            for section in &sections {
                model.append_section(None, section);
            }
            self.show_model(widget, Some(&model));
        }
        *self.data.borrow_mut() = entries.to_vec();
    }

    /// Gives the model to what shows it: the popover, if it's there, or
    /// the text widget's own menu.
    fn show_model(&self, widget: &gtk::Widget, model: Option<&gio::Menu>) {
        match &self.button {
            Some(MenuOwner::Menu(button)) => return button.set_menu_model(model),
            Some(MenuOwner::Split(button)) => return button.set_menu_model(model),
            None => {}
        }
        match text_widget(widget) {
            Some(TextWidget::Entry(entry)) => entry.set_extra_menu(model),
            Some(TextWidget::Password(entry)) => entry.set_extra_menu(model),
            Some(TextWidget::Text(text)) => text.set_extra_menu(model),
            None => {
                if let Some(popover) = &*self.popover.borrow() {
                    popover.set_menu_model(model);
                }
            }
        }
    }

    /// The popover goes before the widget: GTK wants a widget's children
    /// gone before it's finalized.
    pub(crate) fn close(&self) {
        if let Some(popover) = self.popover.borrow_mut().take() {
            popover.unparent();
        }
    }

    /// What the menu shows, read from the model the widget has (its own
    /// popover's, or a text widget's `extra-menu`) and the actions' states.
    /// Roles mean nothing here and come from the app's entries.
    pub(crate) fn entries(&self, widget: &gtk::Widget) -> Vec<MenuEntry> {
        if let Some(button) = &self.button {
            let model = match button {
                MenuOwner::Menu(button) => button.menu_model(),
                MenuOwner::Split(button) => button.menu_model(),
            };
            return model.map(|model| self.read_sections(&model)).unwrap_or_default();
        }
        let model = match text_widget(widget) {
            Some(TextWidget::Entry(entry)) => entry.extra_menu(),
            Some(TextWidget::Password(entry)) => entry.extra_menu(),
            Some(TextWidget::Text(text)) => text.extra_menu(),
            None => Some(self.model.borrow().clone().upcast()),
        };
        model.map(|model| self.read_sections(&model)).unwrap_or_default()
    }

    fn read_sections(&self, model: &gio::MenuModel) -> Vec<MenuEntry> {
        let mut entries = Vec::new();
        for i in 0..model.n_items() {
            if i > 0 {
                entries.push(MenuEntry::Separator);
            }
            if let Some(section) = model.item_link(i, "section") {
                entries.extend(self.read_items(&section));
            }
        }
        entries
    }

    fn read_items(&self, section: &gio::MenuModel) -> Vec<MenuEntry> {
        let string = |i, name| {
            section.item_attribute_value(i, name, Some(glib::VariantTy::STRING)).and_then(|v| v.get::<String>())
        };
        (0..section.n_items())
            .filter_map(|i| {
                let title = string(i, "label").unwrap_or_default();
                if let Some(submenu) = section.item_link(i, "submenu") {
                    let entries = self.read_sections(&submenu);
                    return Some(MenuEntry::Submenu(MenuData { title, entries }));
                }
                let action = string(i, "action")?;
                let name = action.strip_prefix(&format!("{}.", self.group))?;
                let id: u32 = name.strip_prefix("item-")?.parse().ok()?;
                let action = self.actions.lookup_action(name)?;
                let data = self.data.borrow();
                let sent = menu_item_by_id(&data, id);
                let target = string(i, "target");
                let state = action.state();
                let check = match (state.as_ref().and_then(|s| s.get::<bool>()), state.and_then(|s| s.get::<String>()))
                {
                    (Some(on), _) => MenuCheck::Check(on),
                    (None, Some(chosen)) => MenuCheck::Radio(target.as_ref() == Some(&chosen)),
                    (None, None) => MenuCheck::None,
                };
                // The accel label GTK shows; parsed only if it isn't the
                // app's shortcut as written.
                let shortcut = string(i, "accel").and_then(|accel| match sent.and_then(|s| s.shortcut) {
                    Some(shortcut) if trigger(&shortcut) == accel => Some(shortcut),
                    _ => parse_trigger(&accel),
                });
                Some(MenuEntry::Item(MenuItemData {
                    id,
                    title,
                    shortcut,
                    enabled: action.is_enabled(),
                    check,
                    role: sent.map(|s| s.role).unwrap_or_default(),
                }))
            })
            .collect()
    }

    /// The items' actions, for [`choose_context_item`] once no backend
    /// state is borrowed.
    pub(crate) fn chooser(&self) -> gio::SimpleActionGroup {
        self.actions.clone()
    }
}

/// What assistive technology does once it has shown the menu: activate the
/// item's action, whose handler reports the choice. A radio item's action
/// takes its id.
pub(crate) fn choose_context_item(actions: &gio::SimpleActionGroup, id: u32) -> Result<(), ActionError> {
    let name = action_name(id);
    let action = actions.lookup_action(&name).ok_or(ActionError::Unsupported)?;
    if !action.is_enabled() {
        return Err(ActionError::Disabled);
    }
    let target = action.parameter_type().map(|_| id.to_string().to_variant());
    actions.activate_action(&name, target.as_ref());
    Ok(())
}

/// Text widgets, which have their own context menu.
enum TextWidget {
    Entry(gtk::Entry),
    Password(gtk::PasswordEntry),
    /// A spin button's or search entry's text.
    Text(gtk::Text),
}

fn text_widget(widget: &gtk::Widget) -> Option<TextWidget> {
    if let Some(entry) = widget.downcast_ref::<gtk::Entry>() {
        return Some(TextWidget::Entry(entry.clone()));
    }
    if let Some(entry) = widget.downcast_ref::<gtk::PasswordEntry>() {
        return Some(TextWidget::Password(entry.clone()));
    }
    // A search entry has no menu of its own to add to: its text's is it.
    if let Some(entry) = widget.downcast_ref::<gtk::SearchEntry>() {
        return entry.delegate().and_downcast::<gtk::Text>().map(TextWidget::Text);
    }
    // The spin buttons' own secondary clicks go to their minimum and
    // maximum, so a spin button's menu is its text's.
    let spin = widget.downcast_ref::<gtk::SpinButton>()?;
    spin.delegate().and_downcast::<gtk::Text>().map(TextWidget::Text)
}

/// Whether the menu has an item to show: empty sections show nothing.
fn has_items(model: &gio::Menu) -> bool {
    (0..model.n_items()).any(|i| model.item_link(i, "section").is_some_and(|s| s.n_items() > 0))
}

/// Shows the menu as GTK's labels and text fields show theirs: without an
/// arrow, below and after the pointer, or at the whole widget from the
/// keyboard. The popover is made on demand and unparented once closed,
/// after the chosen item's action runs (GTK closes the menu first).
fn popup(
    widget: &gtk::Widget,
    model: &gio::Menu,
    slot: &Rc<RefCell<Option<gtk::PopoverMenu>>>,
    at: Option<(f64, f64)>,
) {
    let existing = slot.borrow().clone();
    let popover = existing.unwrap_or_else(|| {
        let popover = gtk::PopoverMenu::from_model(Some(model));
        popover.set_has_arrow(false);
        popover.set_halign(gtk::Align::Start);
        popover.set_parent(widget);
        let weak = Rc::downgrade(slot);
        popover.connect_closed(move |popover| {
            let (popover, slot) = (popover.clone(), weak.clone());
            glib::idle_add_local_once(move || {
                // Shown again meanwhile, or already gone with its widget.
                if popover.is_visible() || popover.parent().is_none() {
                    return;
                }
                popover.unparent();
                if let Some(slot) = slot.upgrade() {
                    slot.borrow_mut().take_if(|p| *p == popover);
                }
            });
        });
        *slot.borrow_mut() = Some(popover.clone());
        popover
    });
    let rect = at.map(|(x, y)| gdk::Rectangle::new(x as i32, y as i32, 1, 1));
    popover.set_pointing_to(rect.as_ref());
    popover.popup();
}

/// A shortcut from GTK's notation, e.g. `<Control><Shift>n`.
fn parse_trigger(accel: &str) -> Option<Shortcut> {
    let (key, modifiers) = gtk::accelerator_parse(accel)?;
    Some(Shortcut {
        key: key_of(key)?,
        primary: modifiers.contains(gdk::ModifierType::CONTROL_MASK),
        shift: modifiers.contains(gdk::ModifierType::SHIFT_MASK),
        alt: modifiers.contains(gdk::ModifierType::ALT_MASK),
    })
}

pub struct GtkServices {
    backend: GtkHandle,
    dialogs: Rc<RefCell<OpenDialogs>>,
    /// GTK 4 has no tray: a StatusNotifierItem of mitsuami's.
    tray: mitsuami_linux::tray::Tray,
}

/// Alerts and file dialogs waiting for an answer, with the window they're
/// on and what cancels them, when it goes or the app dismisses them.
#[derive(Default)]
struct OpenDialogs {
    open: Vec<(DialogId, Option<NodeId>, Cancel)>,
}

/// What closes an open dialog.
#[derive(Clone)]
struct Cancel {
    cancellable: gio::Cancellable,
    /// A file dialog's window, which GTK's portal chooser exports first.
    exported: Option<gtk::Window>,
}

impl Cancel {
    /// Cancels the dialog, a file dialog once it's safe to. GTK's portal
    /// chooser asks for its window's handle as it shows, and the answer,
    /// coming later, reads what cancelling frees: GTK 4.24 crashed when a
    /// dialog was cancelled at once (pymitsuami, on Broadway). So a file
    /// dialog is cancelled after that answer: from an idle below GTK's
    /// own, where the answer comes from one (X11, Broadway), or on
    /// Wayland once the compositor answers a handle asked for after it.
    fn cancel(&self) {
        let Some(window) = &self.exported else { return self.cancellable.cancel() };
        let cancellable = self.cancellable.clone();
        let later = move || cancellable.cancel();
        // A window already gone has no surface, and no export to wait for
        // but GTK's, already answered or answering from an idle.
        let later = match window.surface() {
            Some(surface) => after_wayland_export(&surface, later),
            None => Some(Box::new(later) as Box<dyn FnOnce()>),
        };
        if let Some(later) = later {
            on_low_idle(later);
        }
    }
}

/// Runs `then` from an idle below GTK's own.
fn on_low_idle(then: Box<dyn FnOnce()>) {
    let then = Cell::new(Some(then));
    glib::idle_add_local_full(glib::Priority::LOW, move || {
        if let Some(then) = then.take() {
            then();
        }
        glib::ControlFlow::Break
    });
}

/// Runs `then` once the compositor has answered a handle of the surface's
/// asked for now, so once it has answered every one asked for before
/// (they're answered in order), and drops the handle. Gives `then` back
/// where it can't: a surface that isn't Wayland's, a compositor without
/// xdg-foreign, or GTK before 4.12, where a surface's handles can't be
/// asked for twice. Looked up at run time, so the backend needn't link
/// GDK's Wayland side.
fn after_wayland_export<F: FnOnce() + 'static>(surface: &gdk::Surface, then: F) -> Option<Box<dyn FnOnce()>> {
    type Exported = unsafe extern "C" fn(*mut gdk::ffi::GdkToplevel, *const std::ffi::c_char, glib::ffi::gpointer);
    type Export = unsafe extern "C" fn(
        *mut gdk::ffi::GdkToplevel,
        Exported,
        glib::ffi::gpointer,
        glib::ffi::GDestroyNotify,
    ) -> glib::ffi::gboolean;
    type Drop = unsafe extern "C" fn(*mut gdk::ffi::GdkToplevel, *const std::ffi::c_char);
    struct Calls {
        export: Export,
        drop: Drop,
    }
    static CALLS: std::sync::OnceLock<Option<Calls>> = std::sync::OnceLock::new();
    // SAFETY: the symbols, if GDK has them, are these functions (GTK 4.12's
    // `gdk_wayland_toplevel_export_handle` and `drop_exported_handle`).
    let calls = CALLS.get_or_init(|| unsafe {
        let export = libc::dlsym(libc::RTLD_DEFAULT, c"gdk_wayland_toplevel_export_handle".as_ptr());
        let drop = libc::dlsym(libc::RTLD_DEFAULT, c"gdk_wayland_toplevel_drop_exported_handle".as_ptr());
        (!export.is_null() && !drop.is_null()).then(|| Calls {
            export: std::mem::transmute::<*mut libc::c_void, Export>(export),
            drop: std::mem::transmute::<*mut libc::c_void, Drop>(drop),
        })
    });
    let wayland = glib::Type::from_name("GdkWaylandToplevel").is_some_and(|t| surface.type_().is_a(t));
    let (Some(calls), true) = (calls, wayland) else { return Some(Box::new(then)) };

    struct Pending {
        then: Option<Box<dyn FnOnce()>>,
        drop: Drop,
    }
    unsafe extern "C" fn exported(
        toplevel: *mut gdk::ffi::GdkToplevel,
        handle: *const std::ffi::c_char,
        data: glib::ffi::gpointer,
    ) {
        // SAFETY: `data` is the `Pending` below, until `forget` frees it.
        let pending = unsafe { &mut *(data as *mut Pending) };
        if !handle.is_null() {
            unsafe { (pending.drop)(toplevel, handle) };
        }
        if let Some(then) = pending.then.take() {
            then();
        }
    }
    unsafe extern "C" fn forget(data: glib::ffi::gpointer) {
        // SAFETY: made by `Box::into_raw` below; GDK frees it once.
        let pending = unsafe { Box::from_raw(data as *mut Pending) };
        // A toplevel that went before the compositor answered frees it
        // unanswered. Its handle is gone with it, so `then` can run, but
        // not from inside the toplevel's teardown.
        if let Some(then) = pending.then {
            on_low_idle(then);
        }
    }
    let pending = Box::into_raw(Box::new(Pending { then: Some(Box::new(then)), drop: calls.drop }));
    let toplevel = surface.as_ptr() as *mut gdk::ffi::GdkToplevel;
    // SAFETY: a Wayland toplevel, and callbacks of the types GDK calls.
    let asked = unsafe { (calls.export)(toplevel, exported, pending as glib::ffi::gpointer, Some(forget)) };
    if asked == glib::ffi::GFALSE {
        // Without xdg-foreign GDK keeps neither the callback nor the data.
        // SAFETY: made by `Box::into_raw` above, and GDK didn't keep it.
        return unsafe { Box::from_raw(pending) }.then;
    }
    None
}

impl GtkServices {
    pub(crate) fn new(backend: GtkHandle) -> GtkServices {
        // A tray click's token waits for the window the item presents or
        // opens, as a launch's does.
        let weak = backend.downgrade();
        let tray = mitsuami_linux::tray::Tray::new(move |token| {
            if let Some(backend) = weak.upgrade() {
                backend.set_activation_token(Some(token));
            }
        });
        GtkServices { backend, dialogs: Rc::default(), tray }
    }

    /// The window a dialog goes on, and the cancellable that closes it,
    /// with that window or when dismissed (a file dialog's safely: see
    /// [`Cancel`]). `done` forgets the dialog once it has answered.
    fn open_dialog(
        &self,
        dialog: DialogId,
        parent: Option<NodeId>,
        file: bool,
    ) -> (Option<gtk::Window>, gio::Cancellable, Box<dyn Fn()>) {
        let cancellable = gio::Cancellable::new();
        let (node, window) = dialog_parent(&self.backend, parent).unzip();
        let exported = window.clone().filter(|_| file);
        self.dialogs.borrow_mut().open.push((dialog, node, Cancel { cancellable: cancellable.clone(), exported }));
        let dialogs = Rc::downgrade(&self.dialogs);
        let done = move || {
            if let Some(dialogs) = dialogs.upgrade() {
                dialogs.borrow_mut().open.retain(|(d, ..)| *d != dialog);
            }
        };
        (window, cancellable, Box::new(done))
    }
}

/// Wraps a one-shot reply for callbacks GTK types as reusable.
fn once<T>(reply: Reply<T>) -> impl Fn(T) {
    let reply = Cell::new(Some(reply));
    move |value| {
        if let Some(reply) = reply.take() {
            reply(value);
        }
    }
}

fn path(file: &gio::File) -> Option<PathBuf> {
    file.path()
}

/// GIO's file at `path`, or none for a path with a NUL, which no file has
/// and which glib's conversion panics on: the Rust API takes any path.
pub(crate) fn gio_file(path: &std::path::Path) -> Option<gio::File> {
    use std::os::unix::ffi::OsStrExt;
    (!path.as_os_str().as_bytes().contains(&0)).then(|| gio::File::for_path(path))
}

/// Trashes the items one after another with GIO, as Nautilus does, so its
/// Restore finds them. `paths` is in reverse, the next one last.
fn trash_each(mut paths: Vec<PathBuf>, reply: Reply<Result<(), ServiceError>>) {
    let Some(path) = paths.pop() else { return reply(Ok(())) };
    let Some(file) = gio_file(&path) else {
        return reply(Err(ServiceError::Failed(format!("{} names no file", path.display()))));
    };
    file.trash_async(glib::Priority::DEFAULT, None::<&gio::Cancellable>, move |result| {
        match result {
            Ok(()) => trash_each(paths, reply),
            // A disk without a trash (some network and removable ones).
            Err(error) if error.matches(gio::IOErrorEnum::NotSupported) => reply(Err(ServiceError::Unavailable)),
            Err(error) => reply(Err(ServiceError::Failed(error.message().to_owned()))),
        }
    });
}

impl Services for GtkServices {
    fn clipboard_text(&mut self, reply: Reply<Option<String>>) {
        let Some(display) = gdk::Display::default() else { return reply(None) };
        display.clipboard().read_text_async(None::<&gio::Cancellable>, move |result| {
            reply(result.ok().flatten().map(|text| text.to_string()))
        });
    }

    fn set_clipboard_text(&mut self, text: &str, reply: Reply<Result<(), ServiceError>>) {
        match gdk::Display::default() {
            Some(display) => {
                display.clipboard().set_text(text);
                reply(Ok(()));
            }
            None => reply(Err(ServiceError::Unavailable)),
        }
    }

    fn alert(&mut self, id: DialogId, parent: Option<NodeId>, alert: &Alert, reply: Reply<usize>) {
        let buttons = alert.effective_buttons();
        let dialog = gtk::AlertDialog::builder().message(&alert.title).modal(true).default_button(0).build();
        if let Some(message) = &alert.message {
            dialog.set_detail(message);
        }
        let labels: Vec<&str> = buttons.iter().map(String::as_str).collect();
        dialog.set_buttons(&labels);
        // Escape (or closing the dialog) chooses the last button, which by
        // convention is the least committal one (Cancel).
        let cancel = buttons.len() - 1;
        dialog.set_cancel_button(cancel as i32);
        let (window, cancellable, done) = self.open_dialog(id, parent, false);
        // Cancelled (its window went): an error, so the cancel button.
        dialog.choose(window.as_ref(), Some(&cancellable), move |result| {
            done();
            reply(result.map_or(cancel, |i| (i.max(0) as usize).min(cancel)))
        });
    }

    fn open_file(
        &mut self,
        id: DialogId,
        parent: Option<NodeId>,
        request: &OpenFile,
        reply: Reply<Option<Vec<PathBuf>>>,
    ) {
        let dialog = gtk::FileDialog::new();
        if let Some(title) = &request.title {
            dialog.set_title(title);
        }
        if let Some(filters) = file_filters(&request.filters) {
            dialog.set_filters(Some(&filters));
        }
        if let Some(folder) = existing_folder(&request.start_folder) {
            dialog.set_initial_folder(Some(&gio::File::for_path(folder)));
        }
        let (window, cancellable, done) = self.open_dialog(id, parent, true);
        let reply = Rc::new(once(Box::new(move |paths| {
            done();
            reply(paths)
        })));
        let many =
            {
                let reply = reply.clone();
                move |result: Result<gio::ListModel, glib::Error>| {
                    reply(result.ok().map(|files| {
                        files.iter::<gio::File>().filter_map(|f| f.ok()).filter_map(|f| path(&f)).collect()
                    }))
                }
            };
        let one =
            move |result: Result<gio::File, glib::Error>| reply(result.ok().and_then(|f| path(&f)).map(|p| vec![p]));
        let cancellable = Some(&cancellable);
        match (request.directories, request.multiple) {
            (false, false) => dialog.open(window.as_ref(), cancellable, one),
            (false, true) => dialog.open_multiple(window.as_ref(), cancellable, many),
            (true, false) => dialog.select_folder(window.as_ref(), cancellable, one),
            (true, true) => dialog.select_multiple_folders(window.as_ref(), cancellable, many),
        }
    }

    fn save_file(&mut self, id: DialogId, parent: Option<NodeId>, request: &SaveFile, reply: Reply<Option<PathBuf>>) {
        let dialog = gtk::FileDialog::new();
        if let Some(title) = &request.title {
            dialog.set_title(title);
        }
        if let Some(name) = &request.default_name {
            dialog.set_initial_name(Some(name));
        }
        if let Some(filters) = file_filters(&request.filters) {
            dialog.set_filters(Some(&filters));
        }
        if let Some(folder) = existing_folder(&request.start_folder) {
            dialog.set_initial_folder(Some(&gio::File::for_path(folder)));
        }
        let (window, cancellable, done) = self.open_dialog(id, parent, true);
        dialog.save(window.as_ref(), Some(&cancellable), move |result| {
            done();
            reply(result.ok().and_then(|f| path(&f)))
        });
    }

    fn trash(&mut self, _parent: Option<NodeId>, paths: &[PathBuf], reply: Reply<Result<(), ServiceError>>) {
        trash_each(paths.iter().rev().cloned().collect(), reply);
    }

    /// The default app for the type, as Nautilus opens files: GIO goes
    /// through the portal itself in a sandbox. GTK's launchers always use
    /// the portal, which asks which app until the same one was chosen a
    /// few times; they're kept for types with no default, where it asks.
    fn launch(&mut self, parent: Option<NodeId>, target: &Launch, reply: Reply<Result<(), ServiceError>>) {
        let window = dialog_parent(&self.backend, parent).map(|(_, window)| window);
        let uri = match target {
            Launch::Path(path) => match gio_file(path) {
                Some(file) => file.uri().to_string(),
                None => return reply(Err(ServiceError::Failed(format!("{} names no file", path.display())))),
            },
            Launch::Url(url) => url.clone(),
        };
        // For startup notification, as GTK's launchers do.
        let context = gdk::Display::default().map(|display| display.app_launch_context());
        let target = target.clone();
        gio::AppInfo::launch_default_for_uri_async(&uri, context.as_ref(), None::<&gio::Cancellable>, move |result| {
            match result {
                Err(error) if error.matches(gio::IOErrorEnum::NotSupported) => ask(window, &target, reply),
                result => reply(result.map_err(|error| ServiceError::Failed(error.message().to_owned()))),
            }
        });
    }

    /// A `GNotification` under the app's id, as GNOME apps send them; see
    /// the `notifications` module. GIO sends it on without an answer, so
    /// it's the platform's once sent.
    fn notify(
        &mut self,
        notification: &Notification,
        activated: Rc<dyn Fn(String)>,
        reply: Reply<Result<(), ServiceError>>,
    ) {
        reply(crate::notifications::notify(&self.backend, notification, activated));
    }

    fn withdraw_notification(&mut self, id: &str) {
        crate::notifications::withdraw(&self.backend, id);
    }

    /// GTK's dialogs take a cancellable for this: cancelled, they close and
    /// answer with an error, which is the cancel answer.
    fn window_destroyed(&mut self, window: NodeId) {
        let gone: Vec<Cancel> = {
            let dialogs = self.dialogs.borrow();
            dialogs.open.iter().filter(|(_, w, _)| *w == Some(window)).map(|(.., c)| c.clone()).collect()
        };
        if gone.is_empty() {
            return;
        }
        // An alert's window is transient for its parent and destroyed with
        // it, before the cancelled alert answers (from an idle) and destroys
        // that window again, through a pointer it doesn't hold a reference
        // on. Leave it to the answer.
        if let Some(parent) = self.backend.gtk_window(window) {
            let ours: Vec<gtk::Window> = self.backend.windows().into_iter().map(|(_, w)| w).collect();
            for dialog in gtk::Window::list_toplevels().into_iter().filter_map(|w| w.downcast::<gtk::Window>().ok()) {
                if dialog.transient_for().as_ref() == Some(&parent) && !ours.contains(&dialog) {
                    dialog.set_destroy_with_parent(false);
                }
            }
        }
        gone.iter().for_each(|c| c.cancel());
    }

    /// Cancelled, it closes and answers as its cancel would.
    fn dismiss(&mut self, dialog: DialogId) {
        let cancel = self.dialogs.borrow().open.iter().find(|(d, ..)| *d == dialog).map(|(.., c)| c.clone());
        if let Some(cancel) = cancel {
            cancel.cancel();
        }
    }

    fn set_menu(&mut self, window: Option<NodeId>, menu: &MenuBarData, activate: Rc<dyn Fn(u32)>) {
        self.backend.set_menu(window, menu, activate);
    }

    fn set_tray(&mut self, tray: Option<&TrayData>, activate: Rc<dyn Fn(u32)>, shown: Rc<dyn Fn(bool)>) {
        self.tray.set_app_id(self.backend.app_id().as_deref());
        self.tray.set(tray, activate, shown);
    }
}

/// Opens the target through GTK's launchers, which ask which app.
fn ask(window: Option<gtk::Window>, target: &Launch, reply: Reply<Result<(), ServiceError>>) {
    let done = move |result: Result<(), glib::Error>| {
        reply(result.map_err(|error| {
            if error.matches(gtk::DialogError::Dismissed) || error.matches(gtk::DialogError::Cancelled) {
                ServiceError::Cancelled
            } else if error.matches(gio::IOErrorEnum::NotSupported) {
                ServiceError::Unavailable
            } else {
                ServiceError::Failed(error.message().to_owned())
            }
        }))
    };
    let cancellable = None::<&gio::Cancellable>;
    match target {
        Launch::Path(path) => {
            gtk::FileLauncher::new(gio_file(path).as_ref()).launch(window.as_ref(), cancellable, done)
        }
        Launch::Url(url) => gtk::UriLauncher::new(url).launch(window.as_ref(), cancellable, done),
    }
}
