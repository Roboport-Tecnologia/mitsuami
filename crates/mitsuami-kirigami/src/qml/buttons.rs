//! Buttons, and the controls that are checked or not.

use super::{TEXT_STYLE, a11y};

/// A button. `mitsuamiDefault` marks it as the default button, which the
/// desktop style draws from `Accessible.defaultButton` (`highlighted` only
/// draws it as focused).
/// Its icon is a themed icon's name (`mitsuamiIcon`, empty for none), or
/// the app's own (`mitsuamiIconFile`, an SVG file's URL, which wins and
/// is shown by its name, see `vector_icon.rs`),
/// tinted in the button's text colour as the style tints symbolic icons;
/// beside the text unless `mitsuamiIconOnly`, which keeps the text as its
/// accessible name, as Qt's `IconOnly` buttons do. A colour the app gave
/// (`mitsuamiColor`, as a label's) goes to the icon only: the text and the
/// checked look stay the style's. `mitsuamiShown*` read back what the
/// button shows.
pub(crate) fn button() -> String {
    button_with("")
}

/// A button that opens a menu, as KDE's buttons with one do: a button
/// whose accessible role is `ButtonMenu`, which Qt's desktop style draws
/// with the style's menu arrow (Breeze's), as it draws a `QPushButton`
/// with a menu. A click (or Space, or assistive technology's press) pops
/// up `mitsuamiButtonMenu` under it, and it shows pressed while that's
/// open. The menu is a context menu's (see `ContextMenu::for_button`): in
/// the window's overlay while it's open, back in the button once closed.
/// One the app builds as it opens (`mitsuamiButtonMenuOnOpen`) is asked for
/// first, and the backend makes it again if it changed.
pub(crate) fn menu_button() -> String {
    button_with(
        r#"
    property QtObject mitsuamiButtonMenu: null
    property bool mitsuamiButtonMenuOnOpen: false
    signal mitsuamiButtonMenuWanted()
    Accessible.role: Accessible.ButtonMenu
    // As wide as the style draws it, the menu's arrow included: the style
    // makes an icon-only button square, which has no room for both.
    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
        implicitContentWidth + leftPadding + rightPadding)
    down: pressed || (mitsuamiButtonMenu !== null && mitsuamiButtonMenu.visible)
    onClicked: {
        if (mitsuamiButtonMenuOnOpen && !(mitsuamiButtonMenu && mitsuamiButtonMenu.visible))
            mitsuamiButtonMenuWanted()
        const menu = mitsuamiButtonMenu
        if (!menu || menu.visible) return
        const window = Window.window
        if (window) window.mitsuamiShownMenu = menu
        const overlay = QQC2.Overlay.overlay
        if (overlay) {
            menu.mitsuamiOwner = menu.parent
            menu.parent = overlay
        }
        const at = mapToItem(menu.parent, 0, height)
        menu.popup(at.x, at.y)
    }
"#,
    )
}

/// A button with a menu of other actions beside its own, as KDE apps pair
/// them where Qt Quick has no split button: the action's own button,
/// inset on its trailing side, and an arrow button joined to it there,
/// which pops up `mitsuamiButtonMenu` under the pair (Alt+Down does too,
/// as for a combo box). The arrow takes no focus, so the pair is one stop;
/// it's named by `mitsuamiMoreText` and reads as `ButtonDropDown`, as a split
/// tool button's arrow does.
pub(crate) fn split_button() -> String {
    button_with(
        r#"
    property QtObject mitsuamiButtonMenu: null
    property string mitsuamiMoreText: ""
    function mitsuamiPopupButtonMenu() {
        const menu = mitsuamiButtonMenu
        if (!menu || menu.visible) return
        const window = Window.window
        if (window) window.mitsuamiShownMenu = menu
        const overlay = QQC2.Overlay.overlay
        if (overlay) {
            menu.mitsuamiOwner = menu.parent
            menu.parent = overlay
        }
        const at = mapToItem(menu.parent, 0, height)
        menu.popup(at.x, at.y)
    }
    leftInset: mirrored ? mitsuamiArrow.width : 0
    rightInset: mirrored ? 0 : mitsuamiArrow.width
    leftPadding: padding + leftInset
    rightPadding: padding + rightInset
    // Not `Keys.onPressed`, which the context menu's handler has: a key's
    // own handler runs first, and what it leaves goes on to that one.
    Keys.onDownPressed: (event) => {
        event.accepted = (event.modifiers & Qt.AltModifier) !== 0
        if (event.accepted) mitsuamiPopupButtonMenu()
    }
    QQC2.Button {
        id: mitsuamiArrow
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.bottom: parent.bottom
        flat: parent.flat
        focusPolicy: Qt.NoFocus
        display: QQC2.AbstractButton.IconOnly
        icon.name: "arrow-down"
        // Qt's role for a split tool button's arrow. Not `ButtonMenu`,
        // which the style draws with its menu arrow at the right of an
        // empty button, off its centre.
        Accessible.role: Accessible.ButtonDropDown
        Accessible.name: parent.mitsuamiMoreText
        down: pressed || (parent.mitsuamiButtonMenu !== null && parent.mitsuamiButtonMenu.visible)
        onClicked: parent.mitsuamiPopupButtonMenu()
    }
"#,
    )
}

fn button_with(extra: &str) -> String {
    format!(
        r#"
QQC2.Button {{
    property int mitsuamiColor: -1
    property int mitsuamiRgba: 0
    property bool mitsuamiDefault: false
    property string mitsuamiIcon: ""
    property string mitsuamiIconFile: ""
    property bool mitsuamiIconOnly: false
    // The file's icon name: its folder is on the icon search path.
    readonly property string mitsuamiIconFileName:
        mitsuamiIconFile.substring(mitsuamiIconFile.lastIndexOf("/") + 1).replace(/\.svg$/, "")
    readonly property string mitsuamiShownIcon: mitsuamiIconFile !== "" ? mitsuamiIcon : icon.name
    readonly property string mitsuamiShownIconFile:
        mitsuamiIconFile !== "" && icon.name === mitsuamiIconFileName ? mitsuamiIconFile : ""
    readonly property bool mitsuamiShownIconOnly: display === QQC2.AbstractButton.IconOnly
    Accessible.defaultButton: mitsuamiDefault
    icon.name: mitsuamiIconFile !== "" ? mitsuamiIconFileName : mitsuamiIcon
    icon.color: {} ?? (mitsuamiIconFile !== "" ? palette.buttonText : "transparent")
    display: mitsuamiIconOnly && (mitsuamiIcon !== "" || mitsuamiIconFile !== "") ? QQC2.AbstractButton.IconOnly : QQC2.AbstractButton.TextBesideIcon
    {TEXT_STYLE}
    {}
    {extra}
}}
"#,
        color_binding!(),
        a11y("text")
    )
}

/// Assistive technology's toggle, as the user's. Before Qt 6.11 a button
/// has no toggle of its own, and Qt sets its `checked` without `toggled`:
/// the app wouldn't hear of it.
const A11Y_TOGGLE: &str = r#"
    Accessible.onToggleAction: {
        if (typeof accessibleToggleAction === "function") return accessibleToggleAction()
        toggle()
        toggled()
        clicked()
    }
"#;

/// A button that stays pressed: a checkable button, whose `toggled` is
/// the user's.
pub(crate) fn toggle_button() -> String {
    button_with(&format!("    checkable: true\n{A11Y_TOGGLE}"))
}

pub(crate) fn checkbox() -> String {
    format!("QQC2.CheckBox {{ {TEXT_STYLE} {} {A11Y_TOGGLE} }}", a11y("text"))
}

pub(crate) fn switch() -> String {
    // No caption: the label is the accessible name.
    format!("QQC2.Switch {{ text: \"\"; {TEXT_STYLE} {} {A11Y_TOGGLE} }}", a11y("\"\""))
}
