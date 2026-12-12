//! Props.

use super::*;

#[repr(u32)]
pub enum MitsuamiTextProp {
    /// A `Text`'s text.
    Text = 0,
    /// A button's caption, a checkbox's or a switch's label.
    Label = 1,
    /// A window's title.
    Title = 2,
    /// A text field's text.
    Value = 3,
    Placeholder = 4,
    /// The name assistive technology reads.
    A11yLabel = 5,
    /// What the platform shows by the pointer when it rests on a control.
    Tooltip = 6,
    /// An icon's name in the platform's own set: an SF Symbol, a themed
    /// icon, a Segoe Fluent Icons glyph.
    Icon = 7,
    /// What tests find the node by (`by_test_id`).
    TestId = 8,
    /// What's wrong with a text field's text; empty: nothing.
    Error = 9,
    /// The file or folder a file icon shows the icon of.
    File = 10,
    /// More about the node, read after its name: what a field is for.
    A11yDescription = 11,
    /// Its value as read out ("3 of 5", "50%"), for a control composed of
    /// others; empty: the widget's own.
    A11yValue = 12,
}

/// Sets one of a node's `MitsuamiTextProp`s.
///
/// # Safety
/// The value is as [`string`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_set_text(id: u32, prop: u32, value: *const u8, len: usize) -> bool {
    guard(|| {
        let ui = ui()?;
        let value = unsafe { string(value, len)? };
        let prop = match prop {
            0 => Prop::Text(value),
            1 => Prop::Label(value),
            2 => Prop::Title(value),
            3 => Prop::Value(value),
            4 => Prop::Placeholder(value),
            6 => Prop::Tooltip(value),
            7 => Prop::Icon(value),
            9 => Prop::Error((!value.is_empty()).then_some(value)),
            10 => Prop::File(value.into()),
            8 => {
                ui.set_test_id(node(id), value);
                return Ok(());
            }
            5 => {
                ui.update_a11y(node(id), |a11y| a11y.label = Some(value));
                return Ok(());
            }
            11 => {
                ui.update_a11y(node(id), |a11y| a11y.description = (!value.is_empty()).then_some(value));
                return Ok(());
            }
            12 => {
                ui.update_a11y(node(id), |a11y| a11y.value = (!value.is_empty()).then_some(value));
                return Ok(());
            }
            _ => return Err(format!("unknown text prop {prop}")),
        };
        ui.set_prop(node(id), prop);
        Ok(())
    })
    .is_some()
}

#[repr(u32)]
pub enum MitsuamiBoolProp {
    Enabled = 0,
    Checked = 1,
    /// Document tabs' close buttons (and the platform's close keys).
    TabsClosable = 2,
    /// Document tabs the user can drag to another place.
    TabsReorderable = 3,
    /// Document tabs' new-tab button.
    NewTabButton = 4,
    /// A button shows only its icon; its caption stays its name.
    IconOnly = 5,
    /// A container that's its window's header: on macOS a strip in the
    /// title bar, under the title, spanning the window; elsewhere the
    /// content's top, as it is.
    Header = 6,
    /// A container reports `Click` when it, or a label or icon inside it,
    /// is clicked (a control inside keeps its clicks): a header opening its
    /// section. Pointers only.
    Clickable = 7,
    /// A container that's a pane down its window's side that navigates:
    /// on WinUI under tabs in the title bar, on the chosen tab's layer.
    SidebarPane = 8,
    /// A text the user can select and copy. Set before it's in a window:
    /// a platform may not change it afterwards (Qt's is another item).
    Selectable = 9,
    /// A popover is shown by its parent.
    PopoverShown = 10,
    /// A search field searches on Return (and when cleared), not as the
    /// user types.
    SearchOnReturn = 11,
    /// A container the pointer passes through, with everything in it, to
    /// what's under it.
    ClickThrough = 12,
    /// A text field or text area shows its text, which can be selected,
    /// but not edited.
    ReadOnly = 13,
    /// A text area's lines wrap to its width (they do unless set false).
    LineWrap = 14,
    /// A text area keeps its end in view as its text is set, while it's
    /// there: a log.
    FollowsEnd = 15,
    /// A container reports the pointer coming over it, or anything inside
    /// it, and leaving (`Hover`): a row's buttons that show on hover.
    Hover = 16,
    /// A sidebar is shown beside the window's content, or hidden, as the
    /// platform hides one. The user can change it too
    /// (`SidebarShownChanged`). Where the platform's sidebar can't be
    /// hidden in a wide window (GTK), it's the page shown in a narrow one.
    SidebarShown = 17,
    /// A checkbox shows the mixed state (some of what it stands for is on),
    /// over `Checked`. A click leaves it wherever the platform lands, and
    /// reports `Changed`; the app clears it then.
    Mixed = 18,
    /// A number field goes from its maximum to its minimum when stepped
    /// past it, and back.
    WrapAround = 19,
    /// A text in italics.
    Italic = 20,
    /// A spinner spins. Stopped, it shows nothing but keeps its place.
    Running = 21,
    /// A scroll view shows its scroll bars, as the platform shows them (it
    /// does unless set false). Without them it still scrolls.
    ScrollBars = 22,
    /// A container reports `DoubleClick` when it, or a label inside it, is
    /// double-clicked (a control inside keeps its clicks): a name renamed
    /// in place. Pointers only.
    DoubleClick = 23,
    /// A file icon shows a preview of what's in the file (a picture, a
    /// PDF), where the platform makes one, and its icon elsewhere.
    Thumbnail = 24,
    /// A window fills its screen, the platform's own way (a Space of its
    /// own on macOS). The user can change it too (`FullScreenChanged`).
    FullScreen = 25,
    /// A window fills its screen's working area, as the platform's maximize
    /// (on macOS, zoom) does. The user can change it too
    /// (`MaximizedChanged`).
    Maximized = 26,
    /// The user can resize a window (they can unless set false).
    Resizable = 27,
    /// A GPU surface takes keys and the pointer (`SurfaceInput`): it takes
    /// focus from a click and from Tab.
    TakesInput = 28,
    /// A GPU surface holds the pointer, hidden, its moves reported as
    /// `Motion`, while its window is the active one (`PointerLockEnded`).
    PointerLock = 29,
    /// A GPU surface takes every key while it has focus, the system's
    /// shortcuts too where the platform lets it (`KeyboardGrabEnded`).
    KeyboardGrab = 30,
    /// A GPU surface that takes input takes text too: its keys report what
    /// they type, and input methods are on while it has focus.
    TextInput = 31,
    /// The platform's input methods are on while a GPU surface takes text
    /// (they are unless set false).
    InputMethod = 32,
    /// A GPU surface lets the window's backdrop show where what the app
    /// presents isn't opaque.
    Transparent = 33,
    /// Leaves the node, and what's in it, out of what assistive technology
    /// reads: decoration, or the parts of a control composed of others.
    A11yHidden = 34,
}

/// Sets one of a node's `MitsuamiBoolProp`s.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_bool(id: u32, prop: u32, value: bool) -> bool {
    guard(|| {
        // A window's state, and a GPU surface's input: theirs alone.
        match prop {
            25..=27 => only(id, WidgetKind::Window, "window")?,
            28..=33 => only(id, WidgetKind::GpuSurface, "GPU surface")?,
            _ => {}
        }
        if prop == 34 {
            ui()?.update_a11y(node(id), |a11y| a11y.hidden = value);
            return Ok(());
        }
        let prop = match prop {
            0 => Prop::Enabled(value),
            1 => Prop::Checked(value),
            2 => Prop::TabsClosable(value),
            3 => Prop::TabsReorderable(value),
            4 => Prop::NewTabButton(value),
            5 => Prop::IconOnly(value),
            6 => Prop::Header(value),
            7 => Prop::Click(value),
            8 => Prop::SidebarPane(value),
            9 => Prop::Selectable(value),
            10 => Prop::PopoverShown(value),
            11 => Prop::SearchOnReturn(value),
            12 => Prop::ClickThrough(value),
            13 => Prop::ReadOnly(value),
            14 => Prop::LineWrap(value),
            15 => Prop::FollowsEnd(value),
            16 => Prop::Hover(value),
            17 => Prop::SidebarShown(value),
            18 => Prop::Mixed(value),
            19 => Prop::WrapAround(value),
            20 => Prop::Italic(value),
            21 => Prop::Running(value),
            22 => Prop::ScrollBars(value),
            23 => Prop::DoubleClick(value),
            24 => Prop::Thumbnail(value),
            25 => Prop::FullScreen(value),
            26 => Prop::Maximized(value),
            27 => Prop::Resizable(value),
            28 => Prop::TakesInput(value),
            29 => Prop::PointerLock(value),
            30 => Prop::KeyboardGrab(value),
            31 => Prop::TextInput(value),
            32 => Prop::InputMethod(value),
            33 => Prop::Transparent(value),
            _ => return Err(format!("unknown bool prop {prop}")),
        };
        ui()?.set_prop(node(id), prop);
        Ok(())
    })
    .is_some()
}

#[repr(u32)]
pub enum MitsuamiNumberProp {
    /// A progress bar's, a slider's or a number field's value; a split's
    /// first pane's length, in points.
    Number = 0,
    /// A list's guess at its rows' height, for rows not built yet.
    EstimatedRowHeight = 1,
    /// An icon's size, in points.
    IconSize = 2,
    /// A text's most lines, the last cut off with the platform's ellipsis;
    /// 0 shows them all.
    MaxLines = 3,
    /// How many lines tall a text area is at its natural size; it scrolls
    /// past them.
    Lines = 4,
    /// How far along a progress bar is, from 0 to 1 (clamped); NaN or a
    /// negative value: not known, an indeterminate bar the platform
    /// animates.
    Progress = 5,
}

/// Sets one of a node's `MitsuamiNumberProp`s.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_number(id: u32, prop: u32, value: f64) -> bool {
    guard(|| {
        // NaN means something only to a progress bar (indeterminate).
        if !value.is_finite() && prop != MitsuamiNumberProp::Progress as u32 {
            return Err(format!("number prop {prop} takes a finite number, not {value}"));
        }
        let prop = match prop {
            0 => Prop::Number(value),
            1 => Prop::EstimatedRowHeight(value as f32),
            2 => Prop::IconSize(value as f32),
            3 => Prop::MaxLines((value >= 1.0).then_some(value as u32)),
            4 if value >= 1.0 => Prop::Lines(value as u32),
            5 => Prop::Progress((value >= 0.0).then(|| value.min(1.0))),
            _ => return Err(format!("unknown number prop {prop}")),
        };
        ui()?.set_prop(node(id), prop);
        Ok(())
    })
    .is_some()
}

/// An entry of a context menu, in a flat list: submenus are a
/// `SubmenuStart` (its title) and the entries up to their `SubmenuEnd`.
#[repr(C)]
// Fields from widest to narrowest, so entries carry next to no padding.
pub struct MitsuamiMenuEntry {
    pub title: MitsuamiStr,
    /// `Item`, `Separator`, `SubmenuStart`, `SubmenuEnd`: 0 to 3.
    pub kind: u32,
    /// An item's, unique in the menu: what choosing it reports.
    pub id: u32,
    /// None, a check box's (off, on) or a radio item's (off, on): 0 to 4.
    pub check: u32,
    /// An item every app has, which a platform may move to a place of its
    /// own (macOS's app menu): `None`, `About`, `Settings`, `Quit`, 0 to 3.
    /// Menu bars only.
    pub role: u32,
    /// The item's shortcut, shown in the menu, if `has_shortcut`; in a
    /// menu bar it also chooses the item.
    pub shortcut: MitsuamiShortcut,
    pub enabled: bool,
    pub has_shortcut: bool,
}

/// The node's context menu, shown on the platform's own gestures; no
/// entries: none. Choosing an item reports `ContextMenuItem` on the node.
///
/// # Safety
/// `entries` points to `count` entries, their titles as [`string`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_set_context_menu(id: u32, entries: *const MitsuamiMenuEntry, count: usize) -> bool {
    guard(|| {
        let menu = unsafe { menu_entries(entries, count)? };
        ui()?.set_prop(node(id), Prop::ContextMenu(menu));
        Ok(())
    })
    .is_some()
}

/// Builds the node's context menu as the platform opens it, for a menu
/// that depends on what's selected or under the pointer then (a table's
/// rows): `build(user, node)` calls `mitsuami_set_context_menu` on the
/// node, and that's the menu shown. It's called from the platform's own
/// event (a right-click), outside any other call. Null: the menu is the
/// one set, as before.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_context_menu_on_open(
    id: u32,
    build: Option<extern "C" fn(*mut c_void, u32)>,
    user: *mut c_void,
) -> bool {
    set_menu_on_open(
        id,
        build,
        user,
        "context menu",
        |props| mitsuami::core::find_prop!(props, ContextMenu),
        Prop::ContextMenuOnOpen,
    )
}

/// Builds a menu button's menu as the platform opens it, as
/// [`mitsuami_set_context_menu_on_open`] does a context menu:
/// `build(user, node)` calls `mitsuami_set_menu` on the node.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_menu_on_open(
    id: u32,
    build: Option<extern "C" fn(*mut c_void, u32)>,
    user: *mut c_void,
) -> bool {
    set_menu_on_open(
        id,
        build,
        user,
        "menu button's menu",
        |props| mitsuami::core::find_prop!(props, Menu),
        Prop::MenuOnOpen,
    )
}

pub(crate) fn set_menu_on_open(
    id: u32,
    build: Option<extern "C" fn(*mut c_void, u32)>,
    user: *mut c_void,
    what: &'static str,
    menu: fn(Vec<Prop>) -> Option<Vec<MenuEntry>>,
    prop: fn(Option<MenuOnOpen>) -> Prop,
) -> bool {
    let user = user as usize;
    guard(|| {
        let ui = ui()?;
        let weak = ui.downgrade();
        let on_open = build.map(|build| {
            MenuOnOpen::new(move || {
                if guard(|| {
                    build(user as *mut c_void, id);
                    Ok(())
                })
                .is_none()
                {
                    eprintln!("mitsuami: a {what}'s build callback panicked");
                }
                let props = weak.upgrade().map(|ui| ui.props(node(id))).unwrap_or_default();
                menu(props).unwrap_or_default()
            })
        });
        ui.set_prop(node(id), prop(on_open));
        Ok(())
    })
    .is_some()
}

/// A menu button's or split button's menu, as a context menu's entries. Choosing an item
/// reports `MenuItem` on the node.
///
/// # Safety
/// As [`mitsuami_set_context_menu`]'s.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_set_menu(id: u32, entries: *const MitsuamiMenuEntry, count: usize) -> bool {
    guard(|| {
        let menu = unsafe { menu_entries(entries, count)? };
        ui()?.set_prop(node(id), Prop::Menu(menu));
        Ok(())
    })
    .is_some()
}

/// # Safety
/// As [`mitsuami_set_context_menu`]'s.
pub(crate) unsafe fn menu_entries(entries: *const MitsuamiMenuEntry, count: usize) -> Result<Vec<MenuEntry>, String> {
    let entries = if count == 0 { &[][..] } else { unsafe { std::slice::from_raw_parts(entries, count) } };
    // Each open submenu: its title and entries so far.
    let mut stack: Vec<(String, Vec<MenuEntry>)> = vec![(String::new(), Vec::new())];
    for entry in entries {
        let title = unsafe { string(entry.title.ptr, entry.title.len)? };
        match entry.kind {
            0 => {
                let check = match entry.check {
                    0 => MenuCheck::None,
                    1 | 2 => MenuCheck::Check(entry.check == 2),
                    3 | 4 => MenuCheck::Radio(entry.check == 4),
                    other => return Err(format!("bad menu check {other}")),
                };
                let role = match entry.role {
                    0 => MenuRole::None,
                    1 => MenuRole::About,
                    2 => MenuRole::Settings,
                    3 => MenuRole::Quit,
                    other => return Err(format!("bad menu role {other}")),
                };
                let item = MenuItemData {
                    id: entry.id,
                    title,
                    shortcut: if entry.has_shortcut { Some(shortcut(&entry.shortcut)?) } else { None },
                    enabled: entry.enabled,
                    check,
                    role,
                };
                stack.last_mut().unwrap().1.push(MenuEntry::Item(item));
            }
            1 => stack.last_mut().unwrap().1.push(MenuEntry::Separator),
            2 => stack.push((title, Vec::new())),
            3 if stack.len() > 1 => {
                let (title, entries) = stack.pop().unwrap();
                stack.last_mut().unwrap().1.push(MenuEntry::Submenu(MenuData { title, entries }));
            }
            other => return Err(format!("bad menu entry kind {other}")),
        }
    }
    if stack.len() != 1 {
        return Err("a submenu isn't ended".to_string());
    }
    Ok(stack.pop().unwrap().1)
}

/// The app's menu bar: its menus are the top-level submenus of `entries`
/// (each a `SubmenuStart`, its entries, a `SubmenuEnd`). The platform
/// shows it as its menu bar (macOS's, with the roles' items in the app
/// menu) or as it shows an app's menus; `chosen(user, id)` gets the item
/// chosen, by a click or its shortcut. Set again to change it.
///
/// # Safety
/// As [`mitsuami_set_menu`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_set_menu_bar(
    entries: *const MitsuamiMenuEntry,
    count: usize,
    chosen: extern "C" fn(*mut c_void, u32),
    user: *mut c_void,
) -> bool {
    let user = user as usize;
    guard(|| {
        let bar = unsafe { menu_bar_of(entries, count, chosen, user)? };
        ui()?.set_menu(bar);
        Ok(())
    })
    .is_some()
}

/// A window's own menus, as [`mitsuami_set_menu_bar`]'s: shown with the
/// app's, and only in that window where each window has its menus
/// (Windows, GNOME, KDE); on macOS in the bar while it's the main window.
/// Set again to change them.
///
/// # Safety
/// As [`mitsuami_set_menu`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_set_window_menu_bar(
    window: u32,
    entries: *const MitsuamiMenuEntry,
    count: usize,
    chosen: extern "C" fn(*mut c_void, u32),
    user: *mut c_void,
) -> bool {
    let user = user as usize;
    guard(|| {
        let bar = unsafe { menu_bar_of(entries, count, chosen, user)? };
        ui()?.set_window_menu(node(window), bar);
        Ok(())
    })
    .is_some()
}

/// A menu bar of `entries`' top-level submenus.
///
/// # Safety
/// As [`mitsuami_set_menu`] says.
pub(crate) unsafe fn menu_bar_of(
    entries: *const MitsuamiMenuEntry,
    count: usize,
    chosen: extern "C" fn(*mut c_void, u32),
    user: usize,
) -> Result<MenuBar, String> {
    let mut bar = MenuBar::new();
    for entry in unsafe { menu_entries(entries, count)? } {
        let MenuEntry::Submenu(menu) = entry else {
            return Err("a menu bar holds menus".to_string());
        };
        bar = bar.menu(menu_of(menu, chosen, user));
    }
    Ok(bar)
}

/// A menu's data as the menu builder takes it, each item reporting its id.
pub(crate) fn menu_of(data: MenuData, chosen: extern "C" fn(*mut c_void, u32), user: usize) -> Menu {
    let mut menu = Menu::new(data.title);
    for entry in data.entries {
        menu = match entry {
            MenuEntry::Item(item) => {
                let id = item.id;
                let mut built = MenuItem::new(item.title)
                    .shortcut(item.shortcut)
                    .enabled(item.enabled)
                    .role(item.role)
                    .on_select(move || chosen(user as *mut c_void, id));
                if let MenuCheck::Check(on) | MenuCheck::Radio(on) = item.check {
                    built = built.checked(on);
                }
                menu.item(built)
            }
            MenuEntry::Separator => menu.separator(),
            MenuEntry::Submenu(sub) => menu.submenu(menu_of(sub, chosen, user)),
        };
    }
    menu
}

/// Lets a container take files and folders dropped on it from the
/// platform's file manager: `folders`, and files with these extensions
/// (without the dot), or any file if `any_file`. Nothing taken: none.
/// It reports `DropHover` and `FilesDropped`.
///
/// # Safety
/// `extensions` points to `count` strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_set_file_drop(
    id: u32,
    folders: bool,
    any_file: bool,
    extensions: *const MitsuamiStr,
    count: usize,
) -> bool {
    guard(|| {
        let extensions = unsafe { strings(extensions, count)? };
        let drop = match (folders, any_file, extensions.is_empty()) {
            (false, false, true) => None,
            (_, true, _) => Some(FileDrop { extensions: None, folders }),
            (_, false, _) => Some(FileDrop { extensions: Some(extensions), folders }),
        };
        ui()?.set_prop(node(id), Prop::FileDrop(drop));
        Ok(())
    })
    .is_some()
}

#[repr(u32)]
pub enum MitsuamiColorProp {
    /// A text's or an icon's colour; an icon in full colour keeps its own.
    TextColor = 0,
    /// A colour well's colour: fixed, its alpha ignored.
    ColorValue = 1,
}

/// Sets a colour: `semantic` is one of the platform's own, which follow
/// dark mode, high contrast and the accent (`Label`, `SecondaryLabel`,
/// `Accent`, `Separator`, `ControlBackground`, `WindowBackground`, `Error`,
/// `Warning`, `Success`: 0 to 8; `Placeholder`: 10; `OnAccent`: 11), or 9 for the fixed
/// `r`, `g`, `b`, `a`.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_color(id: u32, prop: u32, semantic: u32, r: u8, g: u8, b: u8, a: u8) -> bool {
    guard(|| {
        let color = color(MitsuamiColor { semantic, r, g, b, a })?;
        let prop = match prop {
            0 => Prop::TextColor(color),
            1 => match color {
                Color::Rgba(r, g, b, _) => Prop::ColorValue(Color::rgb(r, g, b)),
                _ => return Err("a colour well's colour is fixed (semantic 9)".into()),
            },
            _ => return Err(format!("unknown colour prop {prop}")),
        };
        ui()?.set_prop(node(id), prop);
        Ok(())
    })
    .is_some()
}

/// A colour as for [`mitsuami_set_color`]: `semantic`, or 9 for the fixed
/// `r`, `g`, `b`, `a`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MitsuamiColor {
    pub semantic: u32,
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

pub(crate) fn color(c: MitsuamiColor) -> Result<Color, String> {
    Ok(match c.semantic {
        0 => Color::Label,
        1 => Color::SecondaryLabel,
        2 => Color::Accent,
        3 => Color::Separator,
        4 => Color::ControlBackground,
        5 => Color::WindowBackground,
        6 => Color::Error,
        7 => Color::Warning,
        8 => Color::Success,
        9 => Color::Rgba(c.r, c.g, c.b, c.a),
        10 => Color::Placeholder,
        11 => Color::OnAccent,
        other => return Err(format!("bad colour {other}")),
    })
}

#[repr(u32)]
pub enum MitsuamiStringsProp {
    /// Tabs' or document tabs' titles, in order.
    TabTitles = 0,
    /// A drop-down's options, in order.
    Options = 1,
    /// Tabs' icons, a name in the platform's own set per tab, in order (an
    /// empty one: none), where the platform's tabs show one.
    TabIcons = 2,
}

/// # Safety
/// `values` points to `count` strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_set_strings(id: u32, prop: u32, values: *const MitsuamiStr, count: usize) -> bool {
    guard(|| {
        let values = unsafe { strings(values, count)? };
        let prop = match prop {
            0 => {
                let ui = ui()?;
                TAB_TITLES.with(|t| t.borrow_mut().insert(id, values));
                sync_tabs(&ui, id);
                return Ok(());
            }
            1 => Prop::Options(values),
            2 => Prop::TabIcons(values),
            _ => return Err(format!("unknown strings prop {prop}")),
        };
        ui()?.set_prop(node(id), prop);
        Ok(())
    })
    .is_some()
}

/// What a search field suggests for its text: `count` titles, and as many
/// details (an empty one is none), shown under it as its platform shows a
/// field's suggestions. None: no list. Picking one reports
/// `SuggestionChosen` with its index.
///
/// # Safety
/// `titles` and `details` each point to `count` strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_set_suggestions(
    id: u32,
    titles: *const MitsuamiStr,
    details: *const MitsuamiStr,
    count: usize,
) -> bool {
    guard(|| {
        let titles = unsafe { strings(titles, count)? };
        let details = unsafe { strings(details, count)? };
        let list = titles
            .into_iter()
            .zip(details)
            .map(|(title, detail)| mitsuami::core::Suggestion { title, detail: (!detail.is_empty()).then_some(detail) })
            .collect();
        ui()?.set_prop(node(id), Prop::Suggestions(list));
        Ok(())
    })
    .is_some()
}

#[repr(u32)]
pub enum MitsuamiIndexProp {
    /// The chosen document tab, option, item or tab.
    SelectedIndex = 0,
}

/// Sets an index; a negative one is none.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_index(id: u32, prop: u32, index: isize) -> bool {
    guard(|| {
        let index = usize::try_from(index).ok();
        let prop = match prop {
            0 => Prop::SelectedIndex(index),
            _ => return Err(format!("unknown index prop {prop}")),
        };
        let ui = ui()?;
        // A sidebar's selection is one of its items, or none.
        if ui.kind(node(id)) == Some(WidgetKind::Sidebar)
            && let Some(i) = index.filter(|i| *i >= sidebar_items(&ui, id))
        {
            return Err(format!("item {i} isn't in sidebar {id}'s {} items", sidebar_items(&ui, id)));
        }
        ui.set_prop(node(id), prop);
        sync_tabs(&ui, id);
        Ok(())
    })
    .is_some()
}

#[repr(u32)]
pub enum MitsuamiEnumProp {
    /// `LargeTitle`, `Title`, `Headline`, `Body`, `Callout`, `Caption`,
    /// `Monospace`: 0 to 6.
    TextStyle = 0,
    /// `Normal`, `Default`, `Cancel`, `Destructive`: 0 to 3.
    ButtonRole = 1,
    /// `Automatic`, `Bordered`, `Borderless`, `Prominent`: 0 to 3.
    ButtonStyle = 2,
    /// A list's: `None`, `Single`, `Multiple`, 0 to 2.
    SelectionMode = 3,
    /// A list's: `Automatic`, `Plain`, `Framed`, 0 to 2.
    ListStyle = 4,
    /// Document tabs': `Automatic`, `Strip`, `Window`, `TitleRow`, 0 to 3.
    DocumentTabsStyle = 5,
    /// How a header meets what scrolls under it: `Automatic`, `Soft`,
    /// `Hard`, 0 to 2 (macOS 26.1 and later).
    HeaderEdge = 6,
    /// A split's: `Horizontal` (side by side), `Vertical`, 0 to 1.
    Orientation = 7,
    /// A text's, over its style's: `Regular`, `Medium`, `Semibold`,
    /// `Bold`, 0 to 3.
    FontWeight = 8,
    /// Tabs', where the platform has more than one way to show them:
    /// `Automatic`, `TabBar`, `Navigation`, 0 to 2.
    TabsStyle = 9,
    /// Where a file icon gets its icon: `Disk`, `FileName`, `Folder`, 0
    /// to 2. By name, nothing is read.
    FileLookup = 10,
    /// Where a text cut off at its line limit (`MaxLines`) puts its
    /// ellipsis: `Start`, `Middle`, `End`, 0 to 2.
    Truncation = 11,
    /// Where a text's lines go across its frame: `Start`, `Center`, `End`,
    /// 0 to 2, the start and end following its direction.
    TextAlign = 12,
    /// Which way a node and what's in it run: `Inherit` (its parent's, or
    /// the app's language's), `LeftToRight`, `RightToLeft`, 0 to 2.
    Direction = 13,
    /// What a text field is for, which the platform uses to pick an
    /// on-screen keyboard and to offer autofill: `Text`, `Email`, `Url`,
    /// `Phone`, 0 to 3.
    InputPurpose = 14,
    /// How an image fills a frame of another shape: `Contain` (as large as
    /// fits, keeping its proportions), `Stretch` (the whole frame), 0 to 1.
    ImageFit = 15,
    /// The pointer's cursor over a GPU surface: `Default`, `Hidden`, then
    /// the platform's own `Text`, `Wait`, `Progress`, `Pointer`,
    /// `Crosshair`, `NotAllowed`, `Help`, `Move`, `ResizeNorthSouth`,
    /// `ResizeEastWest`, `ResizeNorthWestSouthEast`,
    /// `ResizeNorthEastSouthWest`: 0 to 13. An image of the app's is
    /// `mitsuami_set_cursor_image`.
    Cursor = 16,
    /// Where a window opens: `System` (where the platform puts it),
    /// `Centred` on its screen's work area, 0 to 1. Where the platform
    /// places windows itself (Wayland), it still does.
    Placement = 17,
}

/// Sets one of a node's `MitsuamiEnumProp`s to one of that prop's
/// values, as its enum numbers them.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_enum(id: u32, prop: u32, value: u32) -> bool {
    guard(|| {
        match prop {
            16 => only(id, WidgetKind::GpuSurface, "GPU surface")?,
            17 => only(id, WidgetKind::Window, "window")?,
            _ => {}
        }
        let bad = || format!("bad value {value} for enum prop {prop}");
        let prop = match prop {
            0 => Prop::TextStyle(match value {
                0 => TextStyle::LargeTitle,
                1 => TextStyle::Title,
                2 => TextStyle::Headline,
                3 => TextStyle::Body,
                4 => TextStyle::Callout,
                5 => TextStyle::Caption,
                6 => TextStyle::Monospace,
                _ => return Err(bad()),
            }),
            1 => Prop::ButtonRole(match value {
                0 => ButtonRole::Normal,
                1 => ButtonRole::Default,
                2 => ButtonRole::Cancel,
                3 => ButtonRole::Destructive,
                _ => return Err(bad()),
            }),
            2 => Prop::ButtonStyle(match value {
                0 => ButtonStyle::Automatic,
                1 => ButtonStyle::Bordered,
                2 => ButtonStyle::Borderless,
                3 => ButtonStyle::Prominent,
                _ => return Err(bad()),
            }),
            3 => Prop::SelectionMode(match value {
                0 => SelectionMode::None,
                1 => SelectionMode::Single,
                2 => SelectionMode::Multiple,
                _ => return Err(bad()),
            }),
            4 => Prop::ListStyle(match value {
                0 => ListStyle::Automatic,
                1 => ListStyle::Plain,
                2 => ListStyle::Framed,
                _ => return Err(bad()),
            }),
            5 => Prop::DocumentTabsStyle(match value {
                0 => DocumentTabsStyle::Automatic,
                1 => DocumentTabsStyle::Strip,
                2 => DocumentTabsStyle::Window,
                3 => DocumentTabsStyle::TitleRow,
                _ => return Err(bad()),
            }),
            6 => Prop::HeaderEdge(match value {
                0 => HeaderEdge::Automatic,
                1 => HeaderEdge::Soft,
                2 => HeaderEdge::Hard,
                _ => return Err(bad()),
            }),
            7 => Prop::Orientation(match value {
                0 => mitsuami::core::Orientation::Horizontal,
                1 => mitsuami::core::Orientation::Vertical,
                _ => return Err(bad()),
            }),
            8 => Prop::FontWeight(match value {
                0 => mitsuami::core::FontWeight::Regular,
                1 => mitsuami::core::FontWeight::Medium,
                2 => mitsuami::core::FontWeight::Semibold,
                3 => mitsuami::core::FontWeight::Bold,
                _ => return Err(bad()),
            }),
            9 => Prop::TabsStyle(match value {
                0 => mitsuami::core::TabsStyle::Automatic,
                1 => mitsuami::core::TabsStyle::TabBar,
                2 => mitsuami::core::TabsStyle::Navigation,
                _ => return Err(bad()),
            }),
            10 => Prop::FileLookup(match value {
                0 => FileLookup::Disk,
                1 => FileLookup::FileName,
                2 => FileLookup::Folder,
                _ => return Err(bad()),
            }),
            11 => Prop::Truncation(match value {
                0 => Truncation::Start,
                1 => Truncation::Middle,
                2 => Truncation::End,
                _ => return Err(bad()),
            }),
            14 => Prop::InputPurpose(match value {
                0 => InputPurpose::Text,
                1 => InputPurpose::Email,
                2 => InputPurpose::Url,
                3 => InputPurpose::Phone,
                _ => return Err(bad()),
            }),
            16 => {
                use mitsuami::core::{Cursor, SystemCursor as S};
                const SYSTEM: [S; 12] = [
                    S::Text,
                    S::Wait,
                    S::Progress,
                    S::Pointer,
                    S::Crosshair,
                    S::NotAllowed,
                    S::Help,
                    S::Move,
                    S::ResizeNorthSouth,
                    S::ResizeEastWest,
                    S::ResizeNorthWestSouthEast,
                    S::ResizeNorthEastSouthWest,
                ];
                Prop::Cursor(match value {
                    0 => Cursor::Default,
                    1 => Cursor::Hidden,
                    n => Cursor::System(*SYSTEM.get(n as usize - 2).ok_or_else(bad)?),
                })
            }
            17 => Prop::Placement(match value {
                0 => mitsuami::core::Placement::System,
                1 => mitsuami::core::Placement::Centred,
                _ => return Err(bad()),
            }),
            15 => Prop::ImageFit(match value {
                0 => ImageFit::Contain,
                1 => ImageFit::Stretch,
                _ => return Err(bad()),
            }),
            // Style, which the core resolves against the direction.
            12 => {
                let align = match value {
                    0 => TextAlign::Start,
                    1 => TextAlign::Center,
                    2 => TextAlign::End,
                    _ => return Err(bad()),
                };
                ui()?.update_style(node(id), |s| s.text_align = Some(align));
                return Ok(());
            }
            13 => {
                let direction = match value {
                    0 => TextDirection::Inherit,
                    1 => TextDirection::Ltr,
                    2 => TextDirection::Rtl,
                    _ => return Err(bad()),
                };
                ui()?.update_style(node(id), |s| s.direction = direction);
                return Ok(());
            }
            _ => return Err(format!("unknown enum prop {prop}")),
        };
        ui()?.set_prop(node(id), prop);
        Ok(())
    })
    .is_some()
}

/// What a node is to assistive technology, for `mitsuami_set_a11y_role`:
/// a container composed of other controls can read out as one control.
#[repr(u32)]
pub enum MitsuamiRole {
    None = 0,
    Window = 1,
    Group = 2,
    StaticText = 3,
    Heading = 4,
    Button = 5,
    ToggleButton = 6,
    MenuButton = 7,
    TextField = 8,
    SearchField = 9,
    TextArea = 10,
    Checkbox = 11,
    Switch = 12,
    RadioGroup = 13,
    RadioButton = 14,
    ComboBox = 15,
    ProgressBar = 16,
    Image = 17,
    Separator = 18,
    Slider = 19,
    SpinButton = 20,
    ColorWell = 21,
    List = 22,
    ListItem = 23,
    Table = 24,
    ColumnHeader = 25,
    Row = 26,
    Cell = 27,
    Tree = 28,
    TreeItem = 29,
    ScrollArea = 30,
    TabGroup = 31,
    Tab = 32,
    TabList = 33,
}

/// Makes the node read out as `role` (a `MitsuamiRole`) to assistive
/// technology, in place of what its widget is; negative goes back to the
/// widget's own.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_a11y_role(id: u32, role: i32) -> bool {
    guard(|| {
        let role = match role {
            r if r < 0 => None,
            r => Some(role_of(r as u32)?),
        };
        ui()?.update_a11y(node(id), |a11y| a11y.role = role);
        Ok(())
    })
    .is_some()
}

fn role_of(role: u32) -> Result<Role, String> {
    Ok(match role {
        0 => Role::None,
        1 => Role::Window,
        2 => Role::Group,
        3 => Role::StaticText,
        4 => Role::Heading,
        5 => Role::Button,
        6 => Role::ToggleButton,
        7 => Role::MenuButton,
        8 => Role::TextField,
        9 => Role::SearchField,
        10 => Role::TextArea,
        11 => Role::Checkbox,
        12 => Role::Switch,
        13 => Role::RadioGroup,
        14 => Role::RadioButton,
        15 => Role::ComboBox,
        16 => Role::ProgressBar,
        17 => Role::Image,
        18 => Role::Separator,
        19 => Role::Slider,
        20 => Role::SpinButton,
        21 => Role::ColorWell,
        22 => Role::List,
        23 => Role::ListItem,
        24 => Role::Table,
        25 => Role::ColumnHeader,
        26 => Role::Row,
        27 => Role::Cell,
        28 => Role::Tree,
        29 => Role::TreeItem,
        30 => Role::ScrollArea,
        31 => Role::TabGroup,
        32 => Role::Tab,
        33 => Role::TabList,
        _ => return Err(format!("unknown role {role}")),
    })
}

/// Names the node by another's text, as a label beside a field does: what
/// assistive technology reads as its name. 0 takes it away.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_a11y_labelled_by(id: u32, label: u32) -> bool {
    guard(|| {
        ui()?.update_a11y(node(id), |a11y| a11y.labelled_by = (label != 0).then(|| node(label)));
        Ok(())
    })
    .is_some()
}

thread_local! {
    /// The titles the app gave each tab view, as it gave them: what's sent
    /// is fitted to its pages (`sync_tabs`).
    static TAB_TITLES: RefCell<HashMap<u32, Vec<String>>> = RefCell::default();
}

/// Keeps a tab view's titles one per page and its shown page one of them,
/// as backends take it: whatever order the app adds pages, sets titles and
/// chooses a page in. Titles past the pages wait for theirs; a page
/// without one has an empty title. With pages, one shows (the first if
/// the chosen one isn't there); without, none. Document tabs have no
/// pages: their titles are their tabs. Does nothing to other nodes.
pub(crate) fn sync_tabs(ui: &Ui, id: u32) {
    let kind = ui.kind(node(id));
    if !matches!(kind, Some(WidgetKind::Tabs | WidgetKind::DocumentTabs)) {
        return;
    }
    let given = TAB_TITLES.with(|t| t.borrow().get(&id).cloned()).unwrap_or_default();
    let (titles, count) = match kind {
        Some(WidgetKind::Tabs) => {
            let pages = ui.children(node(id)).len();
            let mut titles = given;
            titles.resize(pages, String::new());
            (titles, pages)
        }
        _ => {
            let count = given.len();
            (given, count)
        }
    };
    let chosen = ui.props(node(id)).iter().find_map(|p| match p {
        Prop::SelectedIndex(i) => Some(*i),
        _ => None,
    });
    let shown = chosen.flatten().filter(|i| *i < count).or((count > 0).then_some(0));
    ui.set_prop(node(id), Prop::TabTitles(titles));
    if chosen != Some(shown) {
        ui.set_prop(node(id), Prop::SelectedIndex(shown));
    }
}

/// Forgets a tab view's titles when it goes.
pub(crate) fn forget_tabs(id: u32) {
    TAB_TITLES.with(|t| t.borrow_mut().remove(&id));
}

/// An error unless node `id` is of `kind`: for props only it takes.
pub(crate) fn only(id: u32, kind: WidgetKind, name: &str) -> Result<(), String> {
    match ui()?.kind(node(id)) {
        Some(k) if k == kind => Ok(()),
        Some(k) => Err(format!("node {id} is a {k:?}, and only a {name} takes that prop")),
        None => Err(format!("no node {id}")),
    }
}
