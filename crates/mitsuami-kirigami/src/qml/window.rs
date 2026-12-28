//! The window and what's in it besides content: its sidebar, and toolbar items.

/// The window's menus' global drawer goes in its overlay once it's made (see
/// `create_window`), compiled apart: its text changes with the menus.
///
/// A modal window (`mitsuamiModal`) is a dialog, and Escape asks it to
/// close, as a `QDialog`'s does: through `close()`, whose close event the
/// backend reports and vetoes. `StandardKey.Cancel` is Escape (and ⌘. on
/// macOS). Qt matches window shortcuts by `active`, which a dialog reports
/// whenever its owner or another of its owner's dialogs has the keyboard,
/// so the shortcut is on only while its window has it (`mitsuamiFocused`).
pub(crate) fn window() -> String {
    // One page, with no padding: its content item is the content host.
    // The page's title goes in Kirigami's toolbar above it.
    r#"
Kirigami.ApplicationWindow {
    id: mitsuamiWindow
    // Kirigami's windows show themselves; the backend shows them after
    // their first layout, once modality is set: Qt ignores it on a
    // window already shown.
    visible: false
    width: 800
    height: 600
    property bool mitsuamiModal: false
    // Set by the backend: whether this is Qt's focus window.
    property bool mitsuamiFocused: false
    // The context menu last shown in the window (see `qml::CONTEXT_MENU`).
    property QtObject mitsuamiShownMenu: null
    // How many GPU surfaces are in the window (see `qml::gpu_surface`).
    property int mitsuamiSurfaces: 0
    // The window's menus: Kirigami's global drawer as a menu, opened by the
    // menu button in the page header, as KDE apps have them. Drawn in the
    // window, a menu is under a GPU surface's subsurface, so while the
    // window has one the button opens a menu of ours, a window of its own
    // above the surface, as a select's list is (see `qml::select`).
    // Kirigami's menu as a window took the empty menu's size about half the
    // time (it makes its items only as it opens) and never grew; ours has
    // them before it opens. It holds the drawer's own actions, so states
    // and shortcuts stay the drawer's, and goes as it closes, the button
    // getting Kirigami's back: an action's shortcut follows the items that
    // show it, and items in a closed menu's window would keep it from the
    // window with the keyboard.
    onMitsuamiSurfacesChanged: Qt.callLater(mitsuamiFindMenuButtons)
    Connections {
        target: mitsuamiWindow.pageStack
        function onDepthChanged() { Qt.callLater(mitsuamiWindow.mitsuamiFindMenuButtons) }
        function onWideModeChanged() { Qt.callLater(mitsuamiWindow.mitsuamiFindMenuButtons) }
    }
    // Kirigami's menu buttons (its `HandleButton`, one in each page's
    // header), each caught as its menu is about to open: the button pops
    // up whichever menu it holds right after.
    property var mitsuamiMenuButtons: []
    function mitsuamiFindMenuButtons() {
        mitsuamiMenuButtons = mitsuamiMenuButtons.filter(button => !!button)
        const visit = item => {
            if (!item) return
            if (item.menuAboutToShow !== undefined && item.drawer !== undefined
                && !mitsuamiMenuButtons.includes(item)) {
                const button = item
                mitsuamiMenuButtons.push(button)
                button.menuAboutToShow.connect(() => mitsuamiAboutToShow(button))
            }
            for (let i = 0; i < item.children.length; i++) visit(item.children[i])
        }
        visit(pageStack)
    }
    function mitsuamiAboutToShow(button) {
        if (mitsuamiSurfaces === 0 || !globalDrawer || button.drawer !== globalDrawer) return
        const kirigami = button.menu
        const menu = mitsuamiMakeMenu(button.menuActions)
        menu.closed.connect(() => {
            button.checked = false
            if (button.menu === menu) button.menu = kirigami
            Qt.callLater(() => menu.destroy())
        })
        button.menu = menu
    }
    function mitsuamiMakeMenu(actions) {
        const make = (qml, parent) => Qt.createQmlObject("import QtQuick.Controls as QQC2\n" + qml, parent)
        const menu = title => {
            // `actions` takes what Kirigami's button gives its menu.
            const m = make("QQC2.Menu { property var actions }", mitsuamiWindow)
            m.title = title
            // `popupType` is Qt 6.8's: before it, the menu is in the window
            if (m.popupType !== undefined) m.popupType = QQC2.Popup.Window
            return m
        }
        const fill = (into, list) => {
            for (let i = 0; i < list.length; i++) {
                const action = list[i]
                if (action.separator) into.addItem(make("QQC2.MenuSeparator { }", into))
                else if (action.children && action.children.length > 0) {
                    const sub = menu(action.text)
                    fill(sub, action.children)
                    into.addMenu(sub)
                } else into.addAction(action)
            }
        }
        const root = menu("")
        fill(root, actions)
        // As Kirigami's button sets its own menu's.
        root.closePolicy = QQC2.Popup.CloseOnEscape | QQC2.Popup.CloseOnPressOutsideParent
        return root
    }
    Shortcut {
        sequences: [StandardKey.Cancel]
        enabled: mitsuamiWindow.mitsuamiModal && mitsuamiWindow.mitsuamiFocused
        onActivated: mitsuamiWindow.close()
    }
    // The window's sidebar: a page ahead of the content's, as KDE's System
    // Settings has its categories. Side by side in a wide window, one at a
    // time in a narrow one, the sidebar first.
    property Item mitsuamiSidebar: null
    // The height the page row is laid out at: the window's own once its
    // resize has reached what's in it, which it hasn't in the same turn.
    readonly property real mitsuamiLaidOutHeight: pageStack.height
    // How much wider the window is than its content.
    readonly property real mitsuamiSidebarWidth:
        mitsuamiSidebar && mitsuamiSidebarIn && pageStack.wideMode ? mitsuamiSidebar.width : 0
    // Whether its page is in the row: the app can take it out
    // (`mitsuamiShown`), and put it back.
    property bool mitsuamiSidebarIn: false
    function mitsuamiShowSidebar() {
        mitsuamiSidebar.mitsuamiStack = pageStack
        if (mitsuamiSidebar.mitsuamiShown) mitsuamiAddSidebar()
    }
    function mitsuamiAddSidebar() {
        // `insertPage` pops the pages from its position on first, which
        // would take the content's: pushed after it, then moved ahead. A
        // push pops what's after the current page, so there has to be one.
        if (pageStack.currentIndex < 0) pageStack.currentIndex = pageStack.depth - 1
        pageStack.push(mitsuamiSidebar)
        pageStack.movePage(pageStack.depth - 1, 0)
        // As `wideMode` has it, once the row has a width: before Kirigami
        // 6.14 it's laid out after its window's first sidebar.
        const width = pageStack.width || mitsuamiWindow.width
        pageStack.currentIndex = width >= pageStack.defaultColumnWidth * 2 ? 1 : 0
        mitsuamiSidebarIn = true
    }
    function mitsuamiTakeSidebar() {
        // The content's page stays current: Kirigami leaves none, or none it
        // can push after, where the page it removes was.
        pageStack.currentIndex = pageStack.depth - 1
        pageStack.removePage(mitsuamiSidebar)
        mitsuamiSidebarIn = false
    }
    function mitsuamiApplySidebarShown() {
        if (!mitsuamiSidebar || mitsuamiSidebar.mitsuamiShown === mitsuamiSidebarIn) return
        if (mitsuamiSidebar.mitsuamiShown) {
            mitsuamiAddSidebar()
        } else {
            mitsuamiTakeSidebar()
        }
    }
    function mitsuamiHideSidebar() {
        if (mitsuamiSidebarIn) mitsuamiTakeSidebar()
        mitsuamiSidebar = null
    }
    // Kirigami's page row goes back and forward with Alt+Left and Alt+Right
    // (`StandardKey.Back`, `Forward`), on whenever a page but the first is
    // current: the content, beside a sidebar. The app's own items with
    // those keys (a file manager's Go menu) win, as on GTK: with both on,
    // Qt ran neither (mitsuamia's flows).
    property bool mitsuamiAppBack: false
    property bool mitsuamiAppForward: false
    function mitsuamiYieldNavigation() {
        for (const child of pageStack.data) {
            if (child.sequences === undefined || child.activated === undefined) continue
            if (child.sequences.includes(StandardKey.Back))
                child.enabled = Qt.binding(() => !mitsuamiAppBack
                    && (pageStack.layers.depth > 1 || pageStack.currentIndex > 0))
            else if (child.sequences.includes(StandardKey.Forward))
                child.enabled = Qt.binding(() => !mitsuamiAppForward
                    && pageStack.currentIndex < pageStack.depth - 1)
        }
    }
    Component.onCompleted: mitsuamiYieldNavigation()
    pageStack.initialPage: Kirigami.Page {
        id: mitsuamiContentPage
        objectName: "mitsuamiPage"
        padding: 0
        // Toolbar items are actions of the page, which Kirigami's toolbar
        // shows at its trailing end: the backend inserts and removes
        // `mitsuamiAction` at `mitsuamiIndex`.
        property QtObject mitsuamiAction: null
        property int mitsuamiIndex: 0
        function mitsuamiInsert() {
            const list = []
            for (let i = 0; i < actions.length; i++) list.push(actions[i])
            list.splice(mitsuamiIndex, 0, mitsuamiAction)
            actions = list
        }
        function mitsuamiRemove() {
            const list = []
            for (let i = 0; i < actions.length; i++)
                if (actions[i] !== mitsuamiAction) list.push(actions[i])
            actions = list
        }
        Item {
            objectName: "mitsuamiHost"
            anchors.fill: parent
        }
    }
}
"#
    .to_string()
}

/// A window's sidebar: a page of `SubtitleDelegate`s (an `ItemDelegate`
/// whose subtitle shows under its title when it has one), its sections
/// under `ListSectionHeader`s, as KDE's settings list their categories.
/// Rust sets `mitsuamiSections` (JSON: `[{"title": "…" or null, "items":
/// [{"title": "…", "icon": "…" or null, "subtitle": "…" or null, "menu":
/// bool}]}]`), `mitsuamiSelected` (-1: none) and `mitsuamiContent`, the
/// content's page, which is titled after the item chosen. The user's
/// choice (a click, the arrow keys) is reported with `mitsuamiChosen`;
/// setting `mitsuamiChoice` chooses as the user does. In a narrow window,
/// a choice shows the content's page.
///
/// An item with a menu shows it on a right press or a long press: the page
/// says which (`mitsuamiMenuFor`, `mitsuamiItemMenuWanted()`), Rust puts
/// that item's menu on the page, and the page pops it up at the pointer. A
/// double-click, or Enter on the current item, chooses and activates it
/// (`mitsuamiActivatedIndex`, `mitsuamiActivated()`); setting
/// `mitsuamiActivation` does as the user does.
pub(crate) fn sidebar() -> String {
    let page = r#"import org.kde.kirigami.delegates as KD
Kirigami.ScrollablePage {
    id: mitsuamiSidebar
    padding: 0
    property Item mitsuamiContent: null
    // Shown as the app wants it: the window takes the page out of its row.
    property bool mitsuamiShown: true
    // The window's page row, set by the window: the page is made apart
    // from it, where Kirigami's `applicationWindow()` isn't defined.
    property QtObject mitsuamiStack: null
    property string mitsuamiSections: "[]"
    property int mitsuamiSelected: -1
    property int mitsuamiChoice: -1
    property int mitsuamiMenuFor: -1
    property int mitsuamiActivatedIndex: -1
    property int mitsuamiActivation: -1
    // Set while the list follows the app, not the user.
    property bool mitsuamiFollowing: false
    signal mitsuamiChosen()
    signal mitsuamiItemMenuWanted()
    signal mitsuamiActivated()
    function mitsuamiItemMenu(item, index, x, y) {
        mitsuamiMenuFor = index
        mitsuamiItemMenuWanted()
        mitsuamiPopupContextMenu(item, x, y)
    }
    function mitsuamiActivate(index) {
        mitsuamiChoose(index)
        mitsuamiActivatedIndex = index
        mitsuamiActivated()
    }
    onMitsuamiActivationChanged: if (mitsuamiActivation >= 0) {
        mitsuamiActivate(mitsuamiActivation)
        mitsuamiActivation = -1
    }
    function mitsuamiChoose(index) {
        if (index === mitsuamiSelected) return
        mitsuamiSelected = index
        mitsuamiChosen()
        const stack = mitsuamiStack
        if (stack && !stack.wideMode) stack.currentIndex = stack.depth - 1
    }
    function mitsuamiShow() {
        mitsuamiFollowing = true
        mitsuamiList.currentIndex = mitsuamiSelected
        mitsuamiFollowing = false
        if (mitsuamiContent)
            mitsuamiContent.title = mitsuamiSelected >= 0 && mitsuamiSelected < mitsuamiModel.count
                ? mitsuamiModel.get(mitsuamiSelected).title : ""
    }
    onMitsuamiChoiceChanged: if (mitsuamiChoice >= 0) {
        mitsuamiChoose(mitsuamiChoice)
        mitsuamiChoice = -1
    }
    onMitsuamiSelectedChanged: mitsuamiShow()
    onMitsuamiContentChanged: mitsuamiShow()
    onMitsuamiSectionsChanged: {
        mitsuamiFollowing = true
        mitsuamiModel.clear()
        JSON.parse(mitsuamiSections).forEach((section, index) => section.items.forEach(item =>
            mitsuamiModel.append({
                title: item.title,
                iconName: item.icon ?? "",
                subtitleText: item.subtitle ?? "",
                hasMenu: item.menu,
                section: index + "" + (section.title ?? "")
            })))
        mitsuamiFollowing = false
        mitsuamiShow()
    }
    ListModel { id: mitsuamiModel }
    ListView {
        id: mitsuamiList
        objectName: "mitsuamiSidebarList"
        model: mitsuamiModel
        keyNavigationEnabled: true
        activeFocusOnTab: true
        onCurrentIndexChanged: if (!mitsuamiSidebar.mitsuamiFollowing && currentIndex >= 0)
            mitsuamiSidebar.mitsuamiChoose(currentIndex)
        Keys.onReturnPressed: if (currentIndex >= 0) mitsuamiSidebar.mitsuamiActivate(currentIndex)
        Keys.onEnterPressed: if (currentIndex >= 0) mitsuamiSidebar.mitsuamiActivate(currentIndex)
        // Consecutive items of a section share its index and title. One
        // without a title is set apart by the header's line alone, and the
        // first has none. The list shows every section delegate, so it's
        // the header inside that's hidden.
        section.property: "section"
        section.delegate: Item {
            required property string section
            width: ListView.view.width
            height: header.visible ? header.implicitHeight : 0
            Kirigami.ListSectionHeader {
                id: header
                width: parent.width
                text: parent.section.slice(parent.section.indexOf("") + 1)
                visible: text !== "" || !parent.section.startsWith("0")
            }
        }
        delegate: KD.SubtitleDelegate {
            id: mitsuamiDelegate
            required property int index
            required property string title
            required property string iconName
            required property string subtitleText
            required property bool hasMenu
            width: ListView.view.width
            text: title
            subtitle: subtitleText
            icon.name: iconName
            highlighted: ListView.isCurrentItem
            // The current item has the focus: Return activates it, as the
            // list's own does, rather than pressing it as a button (Qt's
            // GNOME theme presses buttons on Return).
            Keys.onReturnPressed: mitsuamiSidebar.mitsuamiActivate(index)
            Keys.onEnterPressed: mitsuamiSidebar.mitsuamiActivate(index)
            onClicked: mitsuamiSidebar.mitsuamiChoose(index)
            onDoubleClicked: mitsuamiSidebar.mitsuamiActivate(index)
            TapHandler {
                acceptedButtons: Qt.RightButton
                gesturePolicy: TapHandler.WithinBounds
                enabled: mitsuamiDelegate.hasMenu
                onPressedChanged: if (pressed) mitsuamiSidebar.mitsuamiItemMenu(
                    mitsuamiDelegate, mitsuamiDelegate.index, point.position.x, point.position.y)
            }
            TapHandler {
                acceptedDevices: PointerDevice.TouchScreen | PointerDevice.Stylus
                enabled: mitsuamiDelegate.hasMenu
                onLongPressed: mitsuamiSidebar.mitsuamiItemMenu(
                    mitsuamiDelegate, mitsuamiDelegate.index, point.position.x, point.position.y)
            }
        }
    }
"#;
    // The page holds the menu shown (see `super::CONTEXT_MENU`).
    format!("{page}{}\n}}\n", super::CONTEXT_MENU)
}

/// A toolbar item: an action the page's toolbar shows as its own item,
/// never folded into the overflow menu, which holds the node's host
/// (`mitsuamiItem`) at the size the core gave it. Hidden while empty.
pub(crate) fn toolbar_action() -> String {
    r#"
Kirigami.Action {
    id: mitsuamiAction
    property Item mitsuamiItem: null
    visible: false
    displayHint: Kirigami.DisplayHint.KeepVisible
    displayComponent: Item {
        id: mitsuamiHolder
        readonly property Item held: mitsuamiAction.mitsuamiItem
        implicitWidth: held ? held.width : 0
        implicitHeight: held ? held.height : 0
        onHeldChanged: if (held) held.parent = mitsuamiHolder
        Component.onCompleted: if (held) held.parent = mitsuamiHolder
    }
}
"#
    .to_owned()
}
