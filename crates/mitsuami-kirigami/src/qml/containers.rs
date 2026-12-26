//! Items that hold other nodes: plain containers, groups, tab views, scroll views and lists; and
//! document tabs, which hold none.

use super::{a11y_hover, a11y_with, context_menu_handlers};

pub(crate) fn container() -> String {
    format!("Item {{ {} }}", a11y_hover("\"\""))
}

/// A popover: a `QQC2.Popup` under its parent (the item it points at),
/// as KDE's pop-ups open under what opened them. It closes on Escape and
/// on a press outside, as theirs do, and isn't modal: a press elsewhere
/// still reaches what's there. A press on its parent closes it and goes
/// no further, as Kirigami's buttons do with their menus: it would reach
/// the button that opens it, which opened it again. Its content item is
/// the node's host, which the core lays out at its natural size, inside
/// the style's padding, as every platform's popover insets its content.
pub(crate) fn popover() -> String {
    r#"
QQC2.Popup {
    id: popup
    modal: false
    focus: true
    closePolicy: QQC2.Popup.CloseOnEscape | QQC2.Popup.CloseOnPressOutsideParent
    y: parent ? parent.height : 0
    property Item mitsuamiCatcher: MouseArea {
        parent: popup.parent
        anchors.fill: parent
        z: 1000000
        visible: popup.visible
        onPressed: popup.close()
    }
}
"#
    .to_owned()
}

/// A group: a `QQC2.GroupBox` (Breeze draws its frame and title) behind
/// the content item the core's children go in, both filling the host.
/// The box has no content of its own; the core lays the children out
/// inside its paddings (`theme.rs`, `group_insets`). One group to
/// assistive technology, the host, named by the heading.
pub(crate) fn group() -> String {
    format!(
        r#"
Item {{
    property string mitsuamiTitle: ""
    Accessible.role: Accessible.Grouping
    QQC2.GroupBox {{
        objectName: "mitsuamiGroupBox"
        anchors.fill: parent
        title: parent.mitsuamiTitle
        Accessible.ignored: true
    }}
    Item {{
        objectName: "mitsuamiGroupContent"
        anchors.fill: parent
    }}
    {}
}}
"#,
        a11y_hover("mitsuamiTitle")
    )
}

/// A split: Qt's `SplitView`, filling the host, its two pane hosts its
/// items (`mitsuamiInsert` and `mitsuamiTake`, with `mitsuamiItem` and
/// `mitsuamiIndex`), which it places itself. The core's frames say where:
/// Rust sets `mitsuamiPosition`, the first pane's length, which is its
/// preferred length; the second fills the rest, so the first keeps its
/// length as the split grows. `mitsuamiMinimumFirst` and
/// `mitsuamiMinimumSecond` are the panes' least lengths, where the split
/// view stops its handle. `mitsuamiShownFirst` and `mitsuamiShownSecond`
/// show or hide the panes: the split view hides the handle beside a hidden
/// item itself. A drag of the handle
/// (`resizing`) is reported with `mitsuamiMoved`, the first pane's length
/// in `mitsuamiReported`; setting `mitsuamiMoveTo` moves the handle as a
/// drag would, and reports it.
pub(crate) fn split() -> String {
    format!(
        r#"
Item {{
    id: mitsuamiSplitRoot
    property bool mitsuamiVertical: false
    property real mitsuamiPosition: -1
    property real mitsuamiMinimumFirst: 0
    property real mitsuamiMinimumSecond: 0
    property bool mitsuamiShownFirst: true
    property bool mitsuamiShownSecond: true
    property real mitsuamiReported: -1
    property real mitsuamiMoveTo: -1
    property Item mitsuamiItem: null
    property int mitsuamiIndex: 0
    readonly property Item mitsuamiFirst: mitsuamiSplit.count > 0 ? mitsuamiSplit.itemAt(0) : null
    readonly property Item mitsuamiSecond: mitsuamiSplit.count > 1 ? mitsuamiSplit.itemAt(1) : null
    signal mitsuamiMoved()
    QQC2.SplitView {{
        id: mitsuamiSplit
        objectName: "mitsuamiSplitView"
        anchors.fill: parent
        orientation: mitsuamiSplitRoot.mitsuamiVertical ? Qt.Vertical : Qt.Horizontal
        // The end of a drag: where the handle was let go.
        onResizingChanged: if (!resizing) mitsuamiSplitRoot.mitsuamiReport()
    }}
    // During a drag, as the first pane follows the handle.
    Connections {{
        target: mitsuamiSplitRoot.mitsuamiFirst
        function onWidthChanged() {{ if (mitsuamiSplit.resizing) mitsuamiSplitRoot.mitsuamiReport() }}
        function onHeightChanged() {{ if (mitsuamiSplit.resizing) mitsuamiSplitRoot.mitsuamiReport() }}
    }}
    function mitsuamiLength(item) {{
        return item ? (mitsuamiVertical ? item.height : item.width) : 0
    }}
    function mitsuamiReport() {{
        const length = mitsuamiLength(mitsuamiFirst)
        if (mitsuamiFirst && length !== mitsuamiReported) {{
            mitsuamiReported = length
            mitsuamiMoved()
        }}
    }}
    // The panes' sizes as the split view takes them: the first at its
    // position, the second filling the rest, each at least its least. With
    // the second hidden, the first fills.
    function mitsuamiApply() {{
        const first = mitsuamiFirst, second = mitsuamiSecond
        if (first) {{
            first.visible = mitsuamiShownFirst
            const fills = !(second && mitsuamiShownSecond)
            first.QQC2.SplitView.fillWidth = fills && !mitsuamiVertical
            first.QQC2.SplitView.fillHeight = fills && mitsuamiVertical
            if (mitsuamiPosition >= 0) {{
                if (mitsuamiVertical) first.QQC2.SplitView.preferredHeight = mitsuamiPosition
                else first.QQC2.SplitView.preferredWidth = mitsuamiPosition
            }}
            first.QQC2.SplitView.minimumWidth = mitsuamiVertical ? 0 : mitsuamiMinimumFirst
            first.QQC2.SplitView.minimumHeight = mitsuamiVertical ? mitsuamiMinimumFirst : 0
        }}
        if (second) {{
            second.visible = mitsuamiShownSecond
            second.QQC2.SplitView.fillWidth = !mitsuamiVertical
            second.QQC2.SplitView.fillHeight = mitsuamiVertical
            second.QQC2.SplitView.minimumWidth = mitsuamiVertical ? 0 : mitsuamiMinimumSecond
            second.QQC2.SplitView.minimumHeight = mitsuamiVertical ? mitsuamiMinimumSecond : 0
        }}
    }}
    onMitsuamiPositionChanged: mitsuamiApply()
    onMitsuamiMinimumFirstChanged: mitsuamiApply()
    onMitsuamiMinimumSecondChanged: mitsuamiApply()
    onMitsuamiVerticalChanged: mitsuamiApply()
    onMitsuamiShownFirstChanged: mitsuamiApply()
    onMitsuamiShownSecondChanged: mitsuamiApply()
    // Each pane is cut at the divider: one smaller than its content (the
    // app's least size lets it be) doesn't draw over the other. Its own
    // clip is kept for when it goes, with the pane.
    property var mitsuamiClips: []
    function mitsuamiInsert() {{
        mitsuamiClips.push([mitsuamiItem, mitsuamiItem.clip])
        mitsuamiItem.clip = true
        mitsuamiSplit.insertItem(mitsuamiIndex, mitsuamiItem)
        mitsuamiItem = null
        mitsuamiApply()
    }}
    // Out of the split view, not destroyed: it may go elsewhere.
    function mitsuamiTake() {{
        for (let i = 0; i < mitsuamiSplit.count; i++) {{
            if (mitsuamiSplit.itemAt(i) === mitsuamiItem) {{
                mitsuamiSplit.takeItem(i)
                const kept = mitsuamiClips.findIndex(c => c[0] === mitsuamiItem)
                if (kept >= 0) {{
                    mitsuamiItem.clip = mitsuamiClips[kept][1]
                    mitsuamiClips.splice(kept, 1)
                }}
                break
            }}
        }}
        mitsuamiItem = null
        mitsuamiApply()
    }}
    // As if the handle were dragged there and let go, within the panes'
    // least lengths: reported as the user's.
    onMitsuamiMoveToChanged: {{
        if (mitsuamiMoveTo < 0) return
        const target = mitsuamiMoveTo
        mitsuamiMoveTo = -1
        if (!mitsuamiFirst) return
        const total = mitsuamiVertical ? mitsuamiSplit.height : mitsuamiSplit.width
        const handle = mitsuamiSecond ? total - mitsuamiLength(mitsuamiFirst) - mitsuamiLength(mitsuamiSecond) : 0
        const length = Math.max(mitsuamiMinimumFirst, Math.min(target, total - handle - mitsuamiMinimumSecond))
        if (mitsuamiVertical) mitsuamiFirst.QQC2.SplitView.preferredHeight = length
        else mitsuamiFirst.QQC2.SplitView.preferredWidth = length
        mitsuamiReported = length
        mitsuamiMoved()
    }}
    {}
}}
"#,
        a11y_hover("\"\"")
    )
}

/// A tab view: a strip of tabs over the page hosts. The strip is Kirigami's
/// `NavigationTabBar` (`mitsuamiNavigation`, the default), as Kirigami apps
/// switch views and libadwaita's view switcher does, or a `QQC2.TabBar` of
/// `TabButton`s, as KDE's settings pages pair a tab bar with the pages it
/// picks; `mitsuamiStrip` is the one shown. The pages are in
/// `mitsuamiPages`, below it, each at its top-left at the size the core
/// gave it; the one shown is visible, the others hidden, as a `StackLayout`
/// hides them (one would size them itself). Rust sets `mitsuamiTitles` and
/// `mitsuamiSelected`, calls `mitsuamiShow` once pages or titles come or
/// go, and reads the titles back from `mitsuamiShownTitles` (joined with
/// U+001F). The user's choice (a click, the arrow keys) is reported with
/// `mitsuamiChosen`; setting `mitsuamiChoice` chooses as the user does.
pub(crate) fn tabs() -> String {
    format!(
        r#"
Item {{
    id: mitsuamiTabs
    property var mitsuamiTitles: []
    // Themed icons' names by tab, empty for none.
    property var mitsuamiIcons: []
    property int mitsuamiSelected: -1
    property int mitsuamiChoice: -1
    property bool mitsuamiNavigation: true
    readonly property Item mitsuamiStrip: mitsuamiNavigation ? mitsuamiNavBar : mitsuamiBar
    readonly property int mitsuamiCount: mitsuamiNavigation ? mitsuamiNavBar.count
        : mitsuamiTitles.length > 0 ? mitsuamiBar.count : 0
    readonly property string mitsuamiShownTitles: {{
        const titles = []
        if (mitsuamiNavigation) {{
            for (let i = 0; i < mitsuamiNavBar.actions.length; i++) titles.push(mitsuamiNavBar.actions[i].text)
        }} else {{
            for (let i = 0; i < mitsuamiCount; i++) titles.push(mitsuamiBar.itemAt(i).text)
        }}
        return titles.join("\u001f")
    }}
    readonly property string mitsuamiShownIcons: {{
        const icons = []
        if (mitsuamiNavigation) {{
            for (let i = 0; i < mitsuamiNavBar.actions.length; i++) icons.push(mitsuamiNavBar.actions[i].icon.name)
        }} else {{
            for (let i = 0; i < mitsuamiCount; i++) icons.push(mitsuamiBar.itemAt(i).icon.name)
        }}
        return icons.join("\u001f")
    }}
    function mitsuamiIcon(index) {{
        return index >= 0 && index < mitsuamiIcons.length ? mitsuamiIcons[index] : ""
    }}
    // The navigation bar's natural width: its buttons, all as wide as the
    // widest, as it lays them out. Its own implicit width makes room for
    // five, however many there are.
    readonly property real mitsuamiStripWidth: {{
        if (!mitsuamiNavigation) return mitsuamiBar.implicitWidth
        const buttons = mitsuamiNavBar.tabGroup.buttons
        let widest = 0
        for (let i = 0; i < buttons.length; i++) widest = Math.max(widest, buttons[i].implicitWidth)
        return widest * buttons.length + mitsuamiNavBar.leftPadding + mitsuamiNavBar.rightPadding
    }}
    signal mitsuamiChosen()
    // Sizes the strip now, for measuring: its layouts, and its buttons',
    // size themselves when they're polished, before a frame.
    function mitsuamiPolishStrip() {{
        const polish = item => {{
            for (let i = 0; i < item.children.length; i++) polish(item.children[i])
            item.ensurePolished()
        }}
        polish(mitsuamiStrip)
    }}
    function mitsuamiChoose(index) {{
        if (index !== mitsuamiSelected) {{
            mitsuamiSelected = index
            mitsuamiChosen()
        }}
        mitsuamiShow()
    }}
    // The strips and the pages follow the page chosen: a strip resets its
    // current tab when its buttons are made again. The navigation bar's
    // button is checked, not its `currentIndex` set: that triggers the
    // tab's action, which is the user's.
    function mitsuamiShow() {{
        mitsuamiBar.currentIndex = mitsuamiSelected
        const button = mitsuamiNavBar.tabGroup.buttons[mitsuamiSelected]
        if (button) button.checked = true
        else if (mitsuamiNavBar.tabGroup.checkedButton) mitsuamiNavBar.tabGroup.checkedButton.checked = false
        const pages = mitsuamiPages.children
        for (let i = 0; i < pages.length; i++) pages[i].visible = i === mitsuamiSelected
    }}
    // After the bar's current tab or its buttons changed, once they've
    // settled. Made again, the bar moves its current tab itself, and it's
    // put back; otherwise a new current tab is the user's: the style's
    // wheel picks the tab beside, as KDE's widget tab bars do.
    property bool mitsuamiRemade: false
    function mitsuamiSettleBar() {{
        const index = mitsuamiBar.currentIndex
        if (mitsuamiRemade) {{
            mitsuamiRemade = false
            mitsuamiShow()
        }} else if (!mitsuamiNavigation && index >= 0 && index < mitsuamiCount && index !== mitsuamiSelected) mitsuamiChoose(index)
    }}
    // An action for each title, in the navigation bar; the old ones go.
    function mitsuamiMakeActions() {{
        const old = []
        for (let i = 0; i < mitsuamiNavBar.actions.length; i++) old.push(mitsuamiNavBar.actions[i])
        const made = []
        for (let i = 0; i < mitsuamiTitles.length; i++)
            made.push(mitsuamiAction.createObject(mitsuamiNavBar, {{ text: mitsuamiTitles[i], mitsuamiIndex: i }}))
        mitsuamiNavBar.actions = made
        for (const action of old) action.destroy()
    }}
    // The arrow keys pick the tab beside, as KDE's widget tab bars and
    // every other platform's tab views do; neither Qt Quick's bar nor
    // Kirigami's has keys.
    function mitsuamiStep(by) {{
        const index = mitsuamiSelected + by
        if (index < 0 || index >= mitsuamiCount) return
        mitsuamiChoose(index)
        const button = mitsuamiNavigation ? mitsuamiNavBar.tabGroup.buttons[index] : mitsuamiBar.itemAt(index)
        button.forceActiveFocus(Qt.TabFocusReason)
    }}
    onMitsuamiTitlesChanged: mitsuamiMakeActions()
    onMitsuamiSelectedChanged: mitsuamiShow()
    onMitsuamiChoiceChanged: if (mitsuamiChoice >= 0) {{
        mitsuamiChoose(mitsuamiChoice)
        mitsuamiChoice = -1
    }}
    QQC2.TabBar {{
        id: mitsuamiBar
        objectName: "mitsuamiTabBar"
        visible: !mitsuamiTabs.mitsuamiNavigation
        width: parent.width
        position: QQC2.TabBar.Header
        onCountChanged: {{
            mitsuamiTabs.mitsuamiRemade = true
            Qt.callLater(mitsuamiTabs.mitsuamiSettleBar)
        }}
        onCurrentIndexChanged: Qt.callLater(mitsuamiTabs.mitsuamiSettleBar)
        // Focused, the bar's selected tab takes it, as Tab focuses it.
        onActiveFocusChanged: if (activeFocus && currentItem) currentItem.forceActiveFocus(focusReason)
        // The first tab is always there, hidden without titles: the desktop
        // style's bar is as high as its first tab, and warned while a
        // repeater had yet to make one.
        MitsuamiTab {{
            text: mitsuamiTabs.mitsuamiTitles.length > 0 ? mitsuamiTabs.mitsuamiTitles[0] : ""
            visible: mitsuamiTabs.mitsuamiTitles.length > 0
        }}
        Repeater {{
            model: mitsuamiTabs.mitsuamiTitles.slice(1)
            MitsuamiTab {{
                required property string modelData
                required property int index
                text: modelData
                mitsuamiIndex: index + 1
            }}
        }}
    }}
    component MitsuamiTab: QQC2.TabButton {{
        property int mitsuamiIndex: 0
        icon.name: mitsuamiTabs.mitsuamiIcon(mitsuamiIndex)
        // `clicked` is the user's (and assistive technology's Press); the
        // bar's `currentIndexChanged` is anyone's.
        onClicked: mitsuamiTabs.mitsuamiChoose(mitsuamiIndex)
        Keys.onLeftPressed: mitsuamiTabs.mitsuamiStep(mirrored ? 1 : -1)
        Keys.onRightPressed: mitsuamiTabs.mitsuamiStep(mirrored ? -1 : 1)
    }}
    Component {{
        id: mitsuamiAction
        Kirigami.Action {{
            property int mitsuamiIndex: -1
            icon.name: mitsuamiTabs.mitsuamiIcon(mitsuamiIndex)
            checkable: true
            // `triggered` is the user's (a click, assistive technology's
            // Press); the bar's `currentIndex` is anyone's.
            onTriggered: mitsuamiTabs.mitsuamiChoose(mitsuamiIndex)
        }}
    }}
    Kirigami.NavigationTabBar {{
        id: mitsuamiNavBar
        objectName: "mitsuamiNavigationBar"
        visible: mitsuamiTabs.mitsuamiNavigation
        width: parent.width
        // Above the pages: its line below, as a Kirigami page's header.
        position: QQC2.ToolBar.Header
        // Its buttons are made after their actions: one is checked then.
        onCountChanged: mitsuamiTabs.mitsuamiShow()
        // Focused, the bar's selected tab takes it, as Tab focuses it.
        onActiveFocusChanged: if (activeFocus && tabGroup.checkedButton) tabGroup.checkedButton.forceActiveFocus(focusReason)
        // Kirigami's own, with the arrow keys.
        delegate: Kirigami.NavigationTabButton {{
            required property QtObject modelData
            parent: mitsuamiNavBar.contentItem
            action: modelData
            Layout.minimumWidth: mitsuamiNavBar.buttonWidth
            Layout.maximumWidth: mitsuamiNavBar.buttonWidth
            Layout.fillHeight: true
            Keys.onLeftPressed: mitsuamiTabs.mitsuamiStep(mirrored ? 1 : -1)
            Keys.onRightPressed: mitsuamiTabs.mitsuamiStep(mirrored ? -1 : 1)
        }}
    }}
    Item {{
        id: mitsuamiPages
        objectName: "mitsuamiPages"
        anchors.top: mitsuamiTabs.mitsuamiStrip.bottom
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
    }}
    {}
}}
"#,
        a11y_hover("\"\"")
    )
}

/// Document tabs: tabs without pages, built as KDE's own Qt Quick apps
/// build them (Angelfish's desktop tab bar, which Plasma Mobile's Konsole
/// took): each tab a `QQC2.TabButton` in a `QQC2.TabBar`, so the style
/// draws it as KDE's widget tab bars, with its title and a small close
/// button (red under the pointer) inside, and a `list-add` tool button for
/// a new tab at the bar's trailing end. The button is a plain cross, as
/// Breeze draws Kate's and Konsole's (the title bar's): its
/// `tab-close-symbolic` is a page with a red cross, a menu's icon. A
/// middle click closes a tab, as in Angelfish, Kate and Konsole; with
/// `mitsuamiReorderable`, a tab dragged along the bar moves among the
/// others, as Kate's and Konsole's movable tab bars do (Angelfish's
/// don't move). Tabs are as wide as their title and button, not shared
/// out over the bar, which scrolls when they don't fit.
///
/// The desktop style's tab draws its button's `text` itself (Breeze's has
/// no content item), with no room for a close button, so the title is a
/// label in the content item, and the button's own text is empty; its
/// accessible name is the title.
///
/// Rust sets `mitsuamiTitles`, `mitsuamiSelected` and the flags, and reads
/// the titles back from `mitsuamiShownTitles` (joined with U+001F). The
/// user's choice is `mitsuamiChosen`, a close asked `mitsuamiCloseAsked`
/// (`mitsuamiCloseIndex`), a move `mitsuamiMoved` (`mitsuamiMovedFrom`,
/// `mitsuamiMovedTo`), a new tab `mitsuamiNewAsked`. Setting
/// `mitsuamiChoice`, `mitsuamiCloseChoice`, or `mitsuamiMoveTo` then
/// `mitsuamiMoveChoice`, does what the user's click, close or drag does.
pub(crate) fn document_tabs() -> String {
    format!(
        r#"
Item {{
    id: mitsuamiDocTabs
    property var mitsuamiTitles: []
    property int mitsuamiSelected: -1
    property int mitsuamiChoice: -1
    property bool mitsuamiClosable: false
    property bool mitsuamiReorderable: false
    property bool mitsuamiNewButton: false
    property string mitsuamiNewText: ""
    property string mitsuamiCloseText: ""
    property int mitsuamiCloseChoice: -1
    property int mitsuamiMoveTo: -1
    property int mitsuamiMoveChoice: -1
    property int mitsuamiCloseIndex: -1
    property int mitsuamiMovedFrom: -1
    property int mitsuamiMovedTo: -1
    readonly property int mitsuamiCount: mitsuamiTitles.length > 0 ? mitsuamiBar.count : 0
    readonly property string mitsuamiShownTitles: {{
        const titles = []
        for (let i = 0; i < mitsuamiCount; i++) titles.push(mitsuamiBar.itemAt(i).mitsuamiTitle)
        return titles.join("\u001f")
    }}
    // Its tabs at their own widths, and the new-tab button.
    readonly property real mitsuamiStripWidth: mitsuamiBar.implicitWidth + (mitsuamiNewButton ? mitsuamiNew.implicitWidth : 0)
    readonly property real mitsuamiStripHeight: Math.max(mitsuamiBar.implicitHeight, mitsuamiNewButton ? mitsuamiNew.implicitHeight : 0)
    signal mitsuamiChosen()
    signal mitsuamiCloseAsked()
    signal mitsuamiMoved()
    signal mitsuamiNewAsked()
    // Sizes the strip now, for measuring: its layouts, and its buttons',
    // size themselves when they're polished, before a frame.
    function mitsuamiPolishStrip() {{
        const polish = item => {{
            for (let i = 0; i < item.children.length; i++) polish(item.children[i])
            item.ensurePolished()
        }}
        polish(mitsuamiDocTabs)
    }}
    function mitsuamiChoose(index) {{
        if (index !== mitsuamiSelected) {{
            mitsuamiSelected = index
            mitsuamiChosen()
        }}
        mitsuamiShow()
    }}
    // The bar resets its current tab when its buttons are made again.
    function mitsuamiShow() {{
        mitsuamiBar.currentIndex = mitsuamiSelected
    }}
    // After the bar's current tab or its buttons changed, once they've
    // settled. Made again, the bar moves its current tab itself, and it's
    // put back; otherwise a new current tab is the user's: the style's
    // wheel picks the tab beside, as KDE's widget tab bars do.
    property bool mitsuamiRemade: false
    function mitsuamiSettleBar() {{
        const index = mitsuamiBar.currentIndex
        if (mitsuamiRemade) {{
            mitsuamiRemade = false
            mitsuamiShow()
        }} else if (index >= 0 && index < mitsuamiCount && index !== mitsuamiSelected) mitsuamiChoose(index)
    }}
    // Asks; the tab stays until the app takes it away.
    function mitsuamiAskClose(index) {{
        if (!mitsuamiClosable || index < 0 || index >= mitsuamiCount) return
        mitsuamiCloseIndex = index
        mitsuamiCloseAsked()
    }}
    // Shows the tab moved, the chosen one still chosen, then says so.
    function mitsuamiMove(from, to) {{
        if (!mitsuamiReorderable || from === to || from < 0 || to < 0 || from >= mitsuamiCount || to >= mitsuamiCount) return
        const focused = mitsuamiBar.itemAt(from).activeFocus
        const titles = mitsuamiTitles.slice()
        titles.splice(to, 0, titles.splice(from, 1)[0])
        let chosen = mitsuamiSelected
        if (chosen === from) chosen = to
        else if (from < chosen && chosen <= to) chosen--
        else if (to <= chosen && chosen < from) chosen++
        mitsuamiTitles = titles
        mitsuamiSelected = chosen
        mitsuamiShow()
        if (focused) mitsuamiBar.itemAt(to).forceActiveFocus(Qt.OtherFocusReason)
        mitsuamiMovedFrom = from
        mitsuamiMovedTo = to
        mitsuamiMoved()
    }}
    // Where a dragged tab lands: past every tab whose middle its middle
    // passed, in the bar's direction.
    function mitsuamiDrop(tab, dx) {{
        const middle = tab.x + tab.width / 2 + dx
        let to = 0
        for (let i = 0; i < mitsuamiCount; i++) {{
            if (i === tab.mitsuamiIndex) continue
            const other = mitsuamiBar.itemAt(i)
            const theirs = other.x + other.width / 2
            if (mitsuamiBar.mirrored ? theirs > middle : theirs < middle) to++
        }}
        mitsuamiMove(tab.mitsuamiIndex, to)
    }}
    // The arrow keys pick the tab beside, as KDE's widget tab bars do; Qt
    // Quick's bar has no keys.
    function mitsuamiStep(by) {{
        const index = mitsuamiSelected + by
        if (index < 0 || index >= mitsuamiCount) return
        mitsuamiChoose(index)
        mitsuamiBar.itemAt(index).forceActiveFocus(Qt.TabFocusReason)
    }}
    onMitsuamiTitlesChanged: mitsuamiShow()
    onMitsuamiSelectedChanged: mitsuamiShow()
    onMitsuamiChoiceChanged: if (mitsuamiChoice >= 0) {{
        const index = mitsuamiChoice
        mitsuamiChoice = -1
        mitsuamiChoose(index)
    }}
    onMitsuamiCloseChoiceChanged: if (mitsuamiCloseChoice >= 0) {{
        const index = mitsuamiCloseChoice
        mitsuamiCloseChoice = -1
        mitsuamiAskClose(index)
    }}
    onMitsuamiMoveChoiceChanged: if (mitsuamiMoveChoice >= 0) {{
        const from = mitsuamiMoveChoice
        mitsuamiMoveChoice = -1
        mitsuamiMove(from, mitsuamiMoveTo)
    }}
    QQC2.TabBar {{
        id: mitsuamiBar
        objectName: "mitsuamiDocumentTabBar"
        anchors.left: parent.left
        anchors.right: mitsuamiDocTabs.mitsuamiNewButton ? mitsuamiNew.left : parent.right
        position: QQC2.TabBar.Header
        // Focused, the bar's chosen tab takes it, as Tab focuses it.
        onActiveFocusChanged: if (activeFocus && currentItem) currentItem.forceActiveFocus(focusReason)
        // Set while the bar moves its current tab for the buttons it
        // lost, ours is lost (and the style's list warns of a binding
        // loop).
        onCountChanged: {{
            mitsuamiDocTabs.mitsuamiRemade = true
            Qt.callLater(mitsuamiDocTabs.mitsuamiSettleBar)
        }}
        onCurrentIndexChanged: Qt.callLater(mitsuamiDocTabs.mitsuamiSettleBar)
        // The first tab is always there, hidden without titles: the
        // desktop style's bar is as high as its first tab.
        MitsuamiDocTab {{
            mitsuamiTitle: mitsuamiDocTabs.mitsuamiTitles.length > 0 ? mitsuamiDocTabs.mitsuamiTitles[0] : ""
            visible: mitsuamiDocTabs.mitsuamiTitles.length > 0
        }}
        Repeater {{
            model: mitsuamiDocTabs.mitsuamiTitles.slice(1)
            MitsuamiDocTab {{
                required property string modelData
                required property int index
                mitsuamiTitle: modelData
                mitsuamiIndex: index + 1
            }}
        }}
    }}
    QQC2.ToolButton {{
        id: mitsuamiNew
        objectName: "mitsuamiNewTab"
        anchors.right: parent.right
        anchors.verticalCenter: mitsuamiBar.verticalCenter
        visible: mitsuamiDocTabs.mitsuamiNewButton
        icon.name: "list-add"
        text: mitsuamiDocTabs.mitsuamiNewText
        display: QQC2.AbstractButton.IconOnly
        QQC2.ToolTip.text: text
        QQC2.ToolTip.visible: hovered
        QQC2.ToolTip.delay: Qt.styleHints.mousePressAndHoldInterval
        onClicked: mitsuamiDocTabs.mitsuamiNewAsked()
    }}
    component MitsuamiDocTab: QQC2.TabButton {{
        id: mitsuamiTab
        property int mitsuamiIndex: 0
        property string mitsuamiTitle: ""
        property real mitsuamiDragged: 0
        width: implicitWidth
        implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset, implicitContentWidth + leftPadding + rightPadding)
        implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset, implicitContentHeight + topPadding + bottomPadding)
        leftPadding: Kirigami.Units.largeSpacing
        rightPadding: mitsuamiDocTabs.mitsuamiClosable ? Kirigami.Units.smallSpacing : Kirigami.Units.largeSpacing
        Accessible.name: mitsuamiTitle
        contentItem: RowLayout {{
            spacing: Kirigami.Units.smallSpacing
            QQC2.Label {{
                text: mitsuamiTab.mitsuamiTitle
                font: mitsuamiTab.font
                elide: Text.ElideRight
                horizontalAlignment: Text.AlignHCenter
                Layout.fillWidth: true
                Accessible.ignored: true
            }}
            QQC2.AbstractButton {{
                id: mitsuamiClose
                objectName: "mitsuamiCloseTab"
                visible: mitsuamiDocTabs.mitsuamiClosable
                focusPolicy: Qt.NoFocus
                text: mitsuamiDocTabs.mitsuamiCloseText
                Accessible.role: Accessible.Button
                Accessible.name: text
                Accessible.onPressAction: clicked()
                contentItem: Kirigami.Icon {{
                    implicitWidth: Kirigami.Units.iconSizes.small
                    implicitHeight: Kirigami.Units.iconSizes.small
                    source: "window-close-symbolic"
                    color: mitsuamiClose.hovered ? Kirigami.Theme.negativeTextColor : Kirigami.Theme.textColor
                }}
                QQC2.ToolTip.text: text
                QQC2.ToolTip.visible: hovered
                QQC2.ToolTip.delay: Qt.styleHints.mousePressAndHoldInterval
                onClicked: mitsuamiDocTabs.mitsuamiAskClose(mitsuamiTab.mitsuamiIndex)
            }}
        }}
        // `clicked` is the user's (and assistive technology's Press); the
        // bar's `currentIndexChanged` is anyone's.
        onClicked: mitsuamiDocTabs.mitsuamiChoose(mitsuamiIndex)
        Keys.onLeftPressed: mitsuamiDocTabs.mitsuamiStep(mirrored ? 1 : -1)
        Keys.onRightPressed: mitsuamiDocTabs.mitsuamiStep(mirrored ? -1 : 1)
        TapHandler {{
            acceptedButtons: Qt.MiddleButton
            onTapped: mitsuamiDocTabs.mitsuamiAskClose(mitsuamiTab.mitsuamiIndex)
        }}
        // With the mouse or a touchpad (Qt's own device type, which a
        // mouse-only handler never sees): a touchscreen drag scrolls the
        // bar. The tab
        // follows the pointer, and lands where it's let go.
        DragHandler {{
            id: mitsuamiDrag
            target: null
            enabled: mitsuamiDocTabs.mitsuamiReorderable
            yAxis.enabled: false
            acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
            grabPermissions: PointerHandler.CanTakeOverFromAnything
            onActiveTranslationChanged: if (active) mitsuamiTab.mitsuamiDragged = activeTranslation.x
            onActiveChanged: if (!active) {{
                const dx = mitsuamiTab.mitsuamiDragged
                mitsuamiTab.mitsuamiDragged = 0
                mitsuamiDocTabs.mitsuamiDrop(mitsuamiTab, dx)
            }}
        }}
        z: mitsuamiDrag.active ? 1 : 0
        transform: Translate {{ x: mitsuamiTab.mitsuamiDragged }}
    }}
    {}
}}
"#,
        a11y_hover("\"\"")
    )
}

/// Our content goes in the flickable's content item; the scroll bars follow
/// `mitsuamiAxes` (1 horizontal, 2 vertical, 3 both). The flickable is
/// inside the view's padding, where the style makes room for classic
/// scroll bars (not overlay ones) and a frame: `mitsuamiInsets` (top,
/// right, bottom, left), and `mitsuamiBarRoom` as they'd be with every
/// bar it may show shown.
pub(crate) fn scroll_view() -> String {
    format!(
        r#"
QQC2.ScrollView {{
    id: scroll
    property int mitsuamiAxes: 2
    // Without scroll bars, the flickable still scrolls by wheel and touch.
    property bool mitsuamiBars: true
    QQC2.ScrollBar.horizontal.policy: mitsuamiBars && (mitsuamiAxes & 1) ? QQC2.ScrollBar.AsNeeded : QQC2.ScrollBar.AlwaysOff
    QQC2.ScrollBar.vertical.policy: mitsuamiBars && (mitsuamiAxes & 2) ? QQC2.ScrollBar.AsNeeded : QQC2.ScrollBar.AlwaysOff
    readonly property string mitsuamiInsets: [topPadding, rightPadding, bottomPadding, leftPadding].join(",")
    // The padding with every bar it may show shown: the desktop style's
    // take room while they're interactive (not under touch).
    readonly property var mitsuamiVertical: QQC2.ScrollBar.vertical
    readonly property var mitsuamiHorizontal: QQC2.ScrollBar.horizontal
    readonly property bool mitsuamiClassic: !!mitsuamiVertical && mitsuamiVertical.interactive
    readonly property string mitsuamiBarRoom: [
        topPadding,
        rightPadding + (mitsuamiClassic && mitsuamiBars && (mitsuamiAxes & 2) && !mitsuamiVertical.visible
            ? mitsuamiVertical.implicitWidth : 0),
        bottomPadding + (mitsuamiClassic && mitsuamiBars && (mitsuamiAxes & 1) && !!mitsuamiHorizontal
            && !mitsuamiHorizontal.visible ? mitsuamiHorizontal.implicitHeight : 0),
        leftPadding,
    ].join(",")
    Flickable {{
        objectName: "mitsuamiFlickable"
        boundsBehavior: Flickable.StopAtBounds
        flickableDirection: scroll.mitsuamiAxes === 1 ? Flickable.HorizontalFlick
            : scroll.mitsuamiAxes === 2 ? Flickable.VerticalFlick : Flickable.HorizontalAndVerticalFlick
        clip: true
        // On the flickable, where the scroll view puts its children's:
        // under the content, which shows its own menus first.
        {}
    }}
    {}
}}
"#,
        context_menu_handlers("scroll"),
        a11y_with("\"\"", "hovered")
    )
}

/// A list: a `ListView` over the row keys, in a scroll view, whose
/// delegates are Qt Quick Controls' item delegates, drawn by the style with
/// its own highlight. Its model is Rust's (`mq_rows_new`), which gives each
/// row its key (`mitsuamiKey`, as a string) and is changed a run of rows at
/// a time. A delegate holds its row's host (`mitsuamiHost`) once the backend
/// puts it there, and is as high as it, or the estimate until then.
///
/// The scroll view is the style's: Breeze's gives its scroll bar a column
/// of its own, so rows are narrower than the list, and draws its frame when
/// `mitsuamiFramed` is set (the list view is then on the View colours). Its
/// `background` is that frame; setting it directly works on styles from
/// before `Kirigami.StyleHints.showFramedBackground`.
///
/// Rust sets, on the list view (`mitsuamiListView`), `model`,
/// `mitsuamiKeys` (the keys as strings, for the selection to go through),
/// `mitsuamiSelected`, `mitsuamiMode` (0 none, 1 single, 2 multiple),
/// `mitsuamiEstimate` and `mitsuamiScrollTo` (an index), and listens to
/// `mitsuamiRowsChanged()` (delegates came or went, coalesced to once per
/// event loop turn), `mitsuamiSelectionChanged()` (the user changed the
/// selection) and `mitsuamiActivate()` (the row `mitsuamiActivated` was
/// double-clicked, or Return pressed on it).
///
/// Rows moved within the list (`Prop::RowMoves`): Rust sets `mitsuamiMoves`
/// and `mitsuamiListId`, and a row's drag also carries the dragged rows'
/// keys (`mitsuamiRowsMime`: the list's id, `|`, the keys), offering a move.
/// While a drag of its own rows is over it, the view proposes where they'd
/// land from the pointer (`on:KEY` in a row's middle, `before:KEY` in its
/// top quarter, the next row's `before:` or `end` in its bottom quarter,
/// `end` on the view's empty part) and asks Rust, which answers with
/// `RowMoves::target`: it sets `mitsuamiAskRows` and `mitsuamiAskTarget`,
/// emits `mitsuamiAskDrop()`, and reads `mitsuamiDropAnswer` (empty:
/// refused). The answer is shown (`mitsuamiDropShown`) and, on a drop,
/// reported with `mitsuamiDropped()`.
pub(crate) fn list() -> String {
    format!(
        r#"
QQC2.ScrollView {{
    id: scroll
    property bool mitsuamiFramed: false
    // How high it is with all its rows: as high as the view lays them
    // out, and estimates the rows it hasn't made (`List::natural_height`).
    readonly property real mitsuamiNaturalHeight: view.contentHeight + topPadding + bottomPadding
    QQC2.ScrollBar.horizontal.policy: QQC2.ScrollBar.AlwaysOff
    {}
    ListView {{
        id: view
        objectName: "mitsuamiListView"
        // In the list view: a scroll view with more than one child makes
        // its own flickable. Rows without a menu show the list's.
        {}
        Binding {{
            target: scroll.background
            when: scroll.background !== null
            property: "visible"
            value: scroll.mitsuamiFramed
        }}
        property var mitsuamiKeys: []
        // A splice of the rows, from Rust: the keys change in place, which
        // a binding on them doesn't see, so they bump the version too.
        property int mitsuamiKeysVersion: 0
        property int mitsuamiSpliceAt: 0
        property int mitsuamiSpliceRemove: 0
        property var mitsuamiSpliceKeys: []
        // In place, without spreading the new keys onto the stack: a
        // few hundred thousand overflow it.
        function mitsuamiSpliceRows() {{
            const keys = mitsuamiKeys
            const tail = keys.slice(mitsuamiSpliceAt + mitsuamiSpliceRemove)
            keys.length = mitsuamiSpliceAt
            for (const key of mitsuamiSpliceKeys) keys.push(key)
            for (const key of tail) keys.push(key)
            mitsuamiKeysVersion++
        }}
        property var mitsuamiSelected: []
        readonly property string mitsuamiSelectedKeys: mitsuamiSelected.join(",")
        // The selection by key, for delegates to look rows up in.
        readonly property var mitsuamiSelectedSet: {{
            const set = {{}}
            for (const key of mitsuamiSelected) set[key] = true
            return set
        }}
        property int mitsuamiMode: 0
        property real mitsuamiEstimate: 24
        property int mitsuamiScrollTo: -1
        property string mitsuamiActivated: ""
        property bool mitsuamiMuted: false
        // The rows' files (`Prop::RowFiles`), as file URLs by row key.
        property var mitsuamiFileKeys: []
        property var mitsuamiFileUrls: []
        readonly property var mitsuamiFiles: {{
            const files = {{}}
            for (let i = 0; i < mitsuamiFileKeys.length; i++) files[mitsuamiFileKeys[i]] = mitsuamiFileUrls[i]
            return files
        }}
        // What dragging a row carries: the selected rows' files when it's
        // selected, as Dolphin drags a selection, else its own. The
        // selection's are made once here, not by each row.
        readonly property var mitsuamiSelectedUrls: mitsuamiSelected.map(k => mitsuamiFiles[k]).filter(u => u !== undefined)
        readonly property string mitsuamiSelectedUriList: mitsuamiSelectedUrls.join("\r\n")
        function mitsuamiDragUrls(key) {{
            if (mitsuamiSelectedSet[key] === true) return mitsuamiSelectedUrls
            return mitsuamiFiles[key] !== undefined ? [mitsuamiFiles[key]] : []
        }}
        // The same, as `text/uri-list`.
        function mitsuamiUriList(key) {{
            return mitsuamiSelectedSet[key] === true ? mitsuamiSelectedUriList : (mitsuamiFiles[key] ?? "")
        }}
        // Rows moved within the list (`Prop::RowMoves`).
        property bool mitsuamiMoves: false
        property string mitsuamiListId: ""
        readonly property string mitsuamiRowsMime: "application/x-mitsuami-rows"
        property string mitsuamiAskRows: ""
        property string mitsuamiAskTarget: ""
        property string mitsuamiDropAnswer: ""
        property string mitsuamiDropShown: ""
        signal mitsuamiAskDrop()
        signal mitsuamiDropped()
        // The rows dragging `key` moves: the selection when it's selected.
        function mitsuamiMovedKeys(key) {{
            return (mitsuamiSelectedSet[key] === true ? mitsuamiSelected : [key]).join(",")
        }}
        // The keys a drag carries, if it's this list's own rows.
        function mitsuamiOwnRows(drag) {{
            if (!mitsuamiMoves || !drag.formats || drag.formats.indexOf(mitsuamiRowsMime) < 0) return ""
            const data = drag.getDataAsString(mitsuamiRowsMime)
            const bar = data.indexOf("|")
            return bar > 0 && data.slice(0, bar) === mitsuamiListId ? data.slice(bar + 1) : ""
        }}
        // Where a drag of `rows` proposed at `target` lands, as Rust says.
        function mitsuamiAsk(rows, target) {{
            mitsuamiAskRows = rows
            mitsuamiAskTarget = target
            mitsuamiDropAnswer = ""
            mitsuamiAskDrop()
            return mitsuamiDropAnswer
        }}
        function mitsuamiDragOver(drag, target) {{
            const rows = mitsuamiOwnRows(drag)
            const answer = rows === "" ? "" : mitsuamiAsk(rows, target)
            mitsuamiDropShown = answer
            if (answer === "") drag.accepted = false
            else drag.accept(Qt.MoveAction)
        }}
        function mitsuamiDropOn(drop, target) {{
            const rows = mitsuamiOwnRows(drop)
            const answer = rows === "" ? "" : mitsuamiAsk(rows, target)
            mitsuamiDropShown = ""
            if (answer === "") {{ drop.accepted = false; return }}
            drop.accept(Qt.MoveAction)
            mitsuamiAskRows = rows
            mitsuamiAskTarget = answer
            mitsuamiDropped()
        }}
        // The view's empty part: a drop there is at the end. Below the
        // delegates, whose own areas take drags over rows.
        DropArea {{
            parent: view
            anchors.fill: parent
            z: -1
            keys: [view.mitsuamiRowsMime]
            onEntered: (drag) => view.mitsuamiDragOver(drag, "end")
            onPositionChanged: (drag) => view.mitsuamiDragOver(drag, "end")
            onExited: view.mitsuamiDropShown = ""
            onDropped: (drop) => view.mitsuamiDropOn(drop, "end")
        }}
        // At the end, a list stays there as rows turn out taller than estimated.
        property bool mitsuamiAtEnd: false
        onContentYChanged: mitsuamiAtEnd = count > 0 && atYEnd
        onContentHeightChanged: if (mitsuamiAtEnd) Qt.callLater(view.positionViewAtEnd)
        signal mitsuamiRowsChanged()
        signal mitsuamiSelectionChanged()
        signal mitsuamiActivate()
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        keyNavigationEnabled: true
        currentIndex: -1
        activeFocusOnTab: true
        function mitsuamiNotify() {{ Qt.callLater(view.mitsuamiRowsChanged) }}
        // The delegates by slot ("key:column"), so the backend finds one
        // without going through them all: it sets `mitsuamiLookup`, calls
        // `mitsuamiFind()` and reads `mitsuamiFound`. Delegates the view let go
        // read as null once they're deleted.
        property var mitsuamiDelegates: ({{}})
        property string mitsuamiLookup: ""
        property Item mitsuamiFound: null
        function mitsuamiFind() {{
            const found = mitsuamiDelegates[mitsuamiLookup] ?? null
            if (!found) delete mitsuamiDelegates[mitsuamiLookup]
            mitsuamiFound = found
        }}
        function mitsuamiAdd(delegate) {{
            mitsuamiDelegates[delegate.mitsuamiSlot] = delegate
            mitsuamiNotify()
        }}
        function mitsuamiForget(delegate) {{
            if (mitsuamiDelegates[delegate.mitsuamiSlot] === delegate) delete mitsuamiDelegates[delegate.mitsuamiSlot]
            mitsuamiNotify()
        }}
        function mitsuamiShow(index) {{
            if (index >= 0) positionViewAtIndex(index, ListView.Contain)
        }}
        // Multiple selection is KDE's (Dolphin's, Qt's extended selection):
        // Ctrl-click toggles a row, Shift-click or Shift and the arrows
        // select the rows from the anchor, and Ctrl+A selects them all.
        property string mitsuamiAnchor: ""
        property int mitsuamiKeyModifiers: 0
        function mitsuamiPick(key, modifiers) {{
            if (mitsuamiMode === 0) return
            const anchor = mitsuamiKeys.indexOf(mitsuamiAnchor)
            if (mitsuamiMode === 2 && (modifiers & Qt.ShiftModifier) && anchor >= 0) {{
                const index = mitsuamiKeys.indexOf(key)
                mitsuamiSelected = mitsuamiKeys.slice(Math.min(anchor, index), Math.max(anchor, index) + 1)
            }} else if (mitsuamiMode === 2 && (modifiers & Qt.ControlModifier)) {{
                const on = mitsuamiSelectedSet[key] !== true
                mitsuamiSelected = mitsuamiKeys.filter(k => k === key ? on : mitsuamiSelectedSet[k] === true)
                mitsuamiAnchor = key
            }} else {{
                mitsuamiSelected = [key]
                mitsuamiAnchor = key
            }}
            mitsuamiMuted = true
            currentIndex = mitsuamiKeys.indexOf(key)
            mitsuamiMuted = false
            mitsuamiSelectionChanged()
        }}
        function mitsuamiOpen(key) {{
            mitsuamiActivated = key
            mitsuamiActivate()
        }}
        onMitsuamiScrollToChanged: if (mitsuamiScrollTo >= 0) {{
            mitsuamiShow(mitsuamiScrollTo)
            mitsuamiScrollTo = -1
        }}
        // The keyboard moves the current row; it's the selection.
        onCurrentIndexChanged: if (!mitsuamiMuted && currentIndex >= 0) {{
            mitsuamiShow(currentIndex)
            mitsuamiPick(mitsuamiKeys[currentIndex], mitsuamiKeyModifiers)
        }}
        // Before the view's own handling, which moves the current row.
        Keys.onPressed: (event) => mitsuamiPressed(event)
        function mitsuamiPressed(event) {{
            mitsuamiKeyModifiers = event.modifiers & Qt.ShiftModifier
            if (event.matches(StandardKey.SelectAll) && mitsuamiMode === 2) {{
                mitsuamiSelected = mitsuamiKeys.slice()
                mitsuamiSelectionChanged()
                event.accepted = true
            }}
            else if (event.key === Qt.Key_Home && count > 0) {{ currentIndex = 0; event.accepted = true }}
            else if (event.key === Qt.Key_End && count > 0) {{ currentIndex = count - 1; event.accepted = true }}
            // Return with Ctrl, Alt or Meta goes on up, to a node's keys.
            else if ((event.key === Qt.Key_Return || event.key === Qt.Key_Enter) && currentIndex >= 0
                     && !(event.modifiers & (Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier))) {{
                mitsuamiOpen(mitsuamiKeys[currentIndex])
                event.accepted = true
            }}
            // The Menu key shows the current row's menu, as in Dolphin.
            else if (scroll.mitsuamiIsMenuKey(event) && currentItem && currentItem.mitsuamiHost
                     && currentItem.mitsuamiHost.mitsuamiHasContextMenu) {{
                const host = currentItem.mitsuamiHost
                host.mitsuamiPopupContextMenu(host, host.width / 2, host.height / 2)
                event.accepted = true
            }}
        }}
        delegate: QQC2.ItemDelegate {{
            id: mitsuamiRow
            required property string mitsuamiKey
            readonly property string mitsuamiSlot: mitsuamiKey + ":0"
            property Item mitsuamiHost: null
            width: view.width
            height: mitsuamiHost ? mitsuamiHost.height : view.mitsuamiEstimate
            // The sides' padding and insets stay the style's: Breeze draws
            // the highlight from both, and rows don't use the padding.
            topInset: 0
            bottomInset: 0
            focusPolicy: Qt.NoFocus
            // The view gives its current row the focus, so keys come here
            // first: the list's go to it before the row takes them as a
            // button's (Qt's GNOME theme presses buttons on Return).
            Keys.onPressed: (event) => view.mitsuamiPressed(event)
            highlighted: view.mitsuamiSelectedSet[mitsuamiKey] === true
            contentItem: Item {{ }}
            // `clicked` doesn't say which modifiers were held.
            TapHandler {{
                onTapped: view.mitsuamiPick(mitsuamiKey, point.modifiers)
            }}
            // Dragging a row with a file carries it (or the selection's)
            // out as a copy, as a platform drag (`Drag.Automatic`). With
            // the mouse or a touchpad: a touchscreen drag scrolls. The list
            // can't take the drag over once it's begun.
            readonly property var mitsuamiDragUrls: view.mitsuamiDragUrls(mitsuamiKey)
            DragHandler {{
                id: mitsuamiDrag
                target: null
                enabled: view.mitsuamiFiles[mitsuamiKey] !== undefined || view.mitsuamiMoves
                acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                grabPermissions: PointerHandler.CanTakeOverFromAnything | PointerHandler.ApprovesTakeOverByHandlersOfSameType
            }}
            Drag.active: mitsuamiDrag.active
            Drag.dragType: Drag.Automatic
            // Files out as a copy; rows within the list as a move.
            Drag.supportedActions: view.mitsuamiMoves ? (Qt.CopyAction | Qt.MoveAction) : Qt.CopyAction
            Drag.mimeData: {{
                const data = {{}}
                const uris = view.mitsuamiUriList(mitsuamiKey)
                if (uris !== "") data["text/uri-list"] = uris
                if (view.mitsuamiMoves) data[view.mitsuamiRowsMime] = view.mitsuamiListId + "|" + view.mitsuamiMovedKeys(mitsuamiKey)
                return data
            }}
            // A drag of the list's own rows over this one: onto it in its
            // middle, before it in its top quarter, before the next one (or
            // at the end) in its bottom quarter.
            function mitsuamiProposal(y) {{
                if (y < height / 4) return "before:" + mitsuamiKey
                if (y <= height * 3 / 4) return "on:" + mitsuamiKey
                const next = view.mitsuamiKeys[view.mitsuamiKeys.indexOf(mitsuamiKey) + 1]
                return next === undefined ? "end" : "before:" + next
            }}
            DropArea {{
                anchors.fill: parent
                keys: [view.mitsuamiRowsMime]
                onEntered: (drag) => view.mitsuamiDragOver(drag, mitsuamiRow.mitsuamiProposal(drag.y))
                onPositionChanged: (drag) => view.mitsuamiDragOver(drag, mitsuamiRow.mitsuamiProposal(drag.y))
                onExited: view.mitsuamiDropShown = ""
                onDropped: (drop) => view.mitsuamiDropOn(drop, mitsuamiRow.mitsuamiProposal(drop.y))
            }}
            // Where the drop would land, in the theme's highlight: a frame
            // round the row it goes onto, a line where it goes between.
            Rectangle {{
                anchors.fill: parent
                z: 2
                visible: view.mitsuamiDropShown === "on:" + mitsuamiKey
                color: "transparent"
                border.color: Kirigami.Theme.highlightColor
                border.width: 2
                radius: Kirigami.Units.cornerRadius
            }}
            Rectangle {{
                z: 2
                width: parent.width
                height: 2
                y: view.mitsuamiDropShown === "end" ? parent.height - 1 : -1
                visible: view.mitsuamiDropShown === "before:" + mitsuamiKey
                    || (view.mitsuamiDropShown === "end" && view.mitsuamiKeysVersion >= 0
                        && view.mitsuamiKeys[view.mitsuamiKeys.length - 1] === mitsuamiKey)
                color: Kirigami.Theme.highlightColor
            }}
            onDoubleClicked: view.mitsuamiOpen(mitsuamiKey)
            Component.onCompleted: view.mitsuamiAdd(mitsuamiRow)
            Component.onDestruction: view.mitsuamiForget(mitsuamiRow)
        }}
    }}
}}
"#,
        a11y_with("\"\"", "hovered"),
        context_menu_handlers("scroll")
    )
}

/// A table: a QML `TableView` over the row keys, in the style's scroll
/// view, under a `QQC2.HorizontalHeaderView` synced to it. Its model is
/// Rust's, as a list's, with a column per table column, each cell showing
/// its row's key (`mitsuamiKey`). A cell delegate holds its cell's host (`mitsuamiHost`) in a slot centred in its row once the
/// backend puts it there, and is as high as it and its padding, at least
/// as high as the style's item delegates (the rows of its lists). Until
/// then it's as high as the last row with its hosts (the estimate before
/// any), so rows keep the height they're placed at. `TableView` makes a row as high as its highest
/// cell; hosts that change height lay the view out again. Rows show the
/// selection across their cells, and the style's alternate colour when
/// `alternatingRows` is set.
///
/// Columns start at their widths (with the padding), the ones that expand
/// share the room left, and the user resizes them from the header
/// (`resizableColumns`, Qt 6.5); a column resized stays at its width. The
/// widths cells get are `mitsuamiCellWidths` (comma-separated), updated
/// each time the view lays out. A column whose cells fill their rows
/// (`fillsRow`) has no padding: its cells get its whole width, and its
/// hosts start at the cell's corner. Its rows' heights without those cells
/// (their other cells', at least the style's row height) are
/// `mitsuamiBareHeights` (`key:height`, comma-separated), for the rows
/// whose other cells have their hosts, coalesced to once per event loop
/// turn with `mitsuamiBareChanged()`.
///
/// Rust sets, on the table view (`mitsuamiTableView`), `model`,
/// `mitsuamiColumnsJson` (JSON: `title`, `width`, `expand`, `sortable`,
/// `fillsRow`),
/// `mitsuamiKeys`,
/// `mitsuamiSelected`, `mitsuamiMode` (0 none, 1 single, 2 multiple),
/// `mitsuamiEstimate`, `mitsuamiScrollTo` (an index), `mitsuamiSortColumn`
/// and `mitsuamiDescending` (the sort shown), and `mitsuamiPressed` (a
/// column whose header to press), and listens to `mitsuamiRowsChanged()`,
/// `mitsuamiSelectionChanged()`, `mitsuamiActivate()` (as a list's),
/// `mitsuamiSortPressed()` (a header pressed changed the sort) and
/// `mitsuamiBareChanged()`.
pub(crate) fn table() -> String {
    format!(
        r#"
Item {{
    id: table
    property bool mitsuamiFramed: false
    // How high it is with all its rows: its header, and its rows as the
    // view lays them out and estimates the ones it hasn't made.
    readonly property real mitsuamiNaturalHeight: header.height + view.contentHeight + scroll.topPadding + scroll.bottomPadding
    Accessible.role: Accessible.Table
    HoverHandler {{ id: mitsuamiHover }}
    {}
    {}
    // The style's row height: its item delegates', as its lists' rows.
    QQC2.ItemDelegate {{ id: rowProbe; text: "M"; visible: false }}
    Rectangle {{
        anchors {{ left: parent.left; right: parent.right; top: parent.top }}
        height: header.height
        Kirigami.Theme.colorSet: Kirigami.Theme.Header
        Kirigami.Theme.inherit: false
        color: Kirigami.Theme.backgroundColor
        Kirigami.Separator {{ anchors {{ left: parent.left; right: parent.right; bottom: parent.bottom }} }}
    }}
    QQC2.HorizontalHeaderView {{
        id: header
        objectName: "mitsuamiTableHeader"
        syncView: view
        x: scroll.leftPadding
        width: view.width
        clip: true
        resizableColumns: true
        delegate: Item {{
            id: headerCell
            required property int column
            readonly property var mitsuamiColumn: view.mitsuamiColumns[column] ?? ({{ title: "", sortable: false }})
            readonly property bool mitsuamiSorted: view.mitsuamiSortColumn === column
            implicitHeight: headerLabel.implicitHeight + Kirigami.Units.smallSpacing * 2
            Accessible.role: Accessible.ColumnHeader
            Accessible.name: mitsuamiColumn.title
            QQC2.Label {{
                id: headerLabel
                anchors {{ left: parent.left; right: sortIcon.left; verticalCenter: parent.verticalCenter }}
                anchors.leftMargin: view.mitsuamiPadding
                text: headerCell.mitsuamiColumn.title
                elide: Text.ElideRight
            }}
            Kirigami.Icon {{
                id: sortIcon
                visible: headerCell.mitsuamiSorted
                width: visible ? Kirigami.Units.iconSizes.small : 0
                height: width
                anchors {{ right: parent.right; rightMargin: view.mitsuamiPadding; verticalCenter: parent.verticalCenter }}
                source: view.mitsuamiDescending ? "view-sort-descending" : "view-sort-ascending"
            }}
            Kirigami.Separator {{
                anchors {{ right: parent.right; top: parent.top; bottom: parent.bottom }}
                anchors.topMargin: Kirigami.Units.smallSpacing
                anchors.bottomMargin: Kirigami.Units.smallSpacing
            }}
            TapHandler {{
                enabled: headerCell.mitsuamiColumn.sortable
                onTapped: view.mitsuamiPress(headerCell.column)
            }}
        }}
    }}
    QQC2.ScrollView {{
        id: scroll
        anchors {{ left: parent.left; right: parent.right; top: header.bottom; bottom: parent.bottom }}
        TableView {{
            id: view
            objectName: "mitsuamiTableView"
            Binding {{
                target: scroll.background
                when: scroll.background !== null
                property: "visible"
                value: table.mitsuamiFramed
            }}
            property string mitsuamiColumnsJson: "[]"
            readonly property var mitsuamiColumns: JSON.parse(mitsuamiColumnsJson)
            property var mitsuamiKeys: []
            // A splice of the rows, from Rust: as a list's.
            property int mitsuamiKeysVersion: 0
            property int mitsuamiSpliceAt: 0
            property int mitsuamiSpliceRemove: 0
            property var mitsuamiSpliceKeys: []
            // In place, without spreading the new keys onto the stack: a
            // few hundred thousand overflow it.
            function mitsuamiSpliceRows() {{
                const keys = mitsuamiKeys
                const tail = keys.slice(mitsuamiSpliceAt + mitsuamiSpliceRemove)
                keys.length = mitsuamiSpliceAt
                for (const key of mitsuamiSpliceKeys) keys.push(key)
                for (const key of tail) keys.push(key)
                mitsuamiKeysVersion++
            }}
            property var mitsuamiSelected: []
            readonly property string mitsuamiSelectedKeys: mitsuamiSelected.join(",")
            // The selection by key, for cells to look rows up in.
            readonly property var mitsuamiSelectedSet: {{
                const set = {{}}
                for (const key of mitsuamiSelected) set[key] = true
                return set
            }}
            property int mitsuamiMode: 0
            property real mitsuamiEstimate: 24
            property int mitsuamiScrollTo: -1
            property string mitsuamiActivated: ""
            property int mitsuamiSortColumn: -1
            property bool mitsuamiDescending: false
            property int mitsuamiPressed: -1
            property int mitsuamiCurrent: -1
            property string mitsuamiCellWidths: ""
            // The rows' files (`Prop::RowFiles`), as file URLs by row key.
            property var mitsuamiFileKeys: []
            property var mitsuamiFileUrls: []
            readonly property var mitsuamiFiles: {{
                const files = {{}}
                for (let i = 0; i < mitsuamiFileKeys.length; i++) files[mitsuamiFileKeys[i]] = mitsuamiFileUrls[i]
                return files
            }}
            // What dragging a row carries: the selected rows' files when it's
            // selected, as Dolphin drags a selection, else its own. The
            // selection's are made once here, not by each cell.
            readonly property var mitsuamiSelectedUrls: mitsuamiSelected.map(k => mitsuamiFiles[k]).filter(u => u !== undefined)
            readonly property string mitsuamiSelectedUriList: mitsuamiSelectedUrls.join("\r\n")
            function mitsuamiDragUrls(key) {{
                if (mitsuamiSelectedSet[key] === true) return mitsuamiSelectedUrls
                return mitsuamiFiles[key] !== undefined ? [mitsuamiFiles[key]] : []
            }}
            // The same, as `text/uri-list`.
            function mitsuamiUriList(key) {{
                return mitsuamiSelectedSet[key] === true ? mitsuamiSelectedUriList : (mitsuamiFiles[key] ?? "")
            }}
            readonly property real mitsuamiPadding: Kirigami.Units.smallSpacing
            readonly property real mitsuamiMinRow: rowProbe.implicitHeight
            // The height of the last row whose cells got their hosts: its
            // highest cell's.
            property real mitsuamiLastRowHeight: -1
            property int mitsuamiLastRow: -1
            function mitsuamiLearn(row, height) {{
                if (row !== mitsuamiLastRow) {{
                    mitsuamiLastRow = row
                    mitsuamiLastRowHeight = height
                }} else mitsuamiLastRowHeight = Math.max(mitsuamiLastRowHeight, height)
            }}
            signal mitsuamiRowsChanged()
            signal mitsuamiSelectionChanged()
            signal mitsuamiActivate()
            signal mitsuamiSortPressed()
            signal mitsuamiBareChanged()
            // Whether a column's cells fill their rows.
            function mitsuamiFills(column) {{ return mitsuamiColumns[column]?.fillsRow === true }}
            readonly property bool mitsuamiAnyFills: mitsuamiColumns.some(c => c.fillsRow === true)
            // The rows whose height without their filling cells may have
            // changed, measured once the turn's changes are in.
            property var mitsuamiBarePending: ({{}})
            property string mitsuamiBareHeights: ""
            function mitsuamiBareDirty(key) {{
                if (!mitsuamiAnyFills) return
                const first = Object.keys(mitsuamiBarePending).length === 0
                mitsuamiBarePending[key] = true
                if (first) Qt.callLater(mitsuamiBareFlush)
            }}
            function mitsuamiBareFlush() {{
                const heights = []
                for (const key of Object.keys(mitsuamiBarePending)) {{
                    let height = mitsuamiMinRow, known = true
                    for (let column = 0; column < mitsuamiColumns.length; column++) {{
                        if (mitsuamiFills(column)) continue
                        const other = mitsuamiDelegates[key + ":" + column] ?? null
                        if (!other || !other.mitsuamiHost) {{ known = false; break }}
                        height = Math.max(height, other.implicitHeight)
                    }}
                    if (known) heights.push(key + ":" + height)
                }}
                mitsuamiBarePending = {{}}
                if (heights.length === 0) return
                mitsuamiBareHeights = heights.join(",")
                mitsuamiBareChanged()
            }}
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            reuseItems: false
            resizableColumns: true
            activeFocusOnTab: true
            function mitsuamiNotify() {{ Qt.callLater(view.mitsuamiRowsChanged) }}
            // The delegates by slot ("key:column"), so the backend finds one
            // without going through them all: it sets `mitsuamiLookup`, calls
            // `mitsuamiFind()` and reads `mitsuamiFound`. Delegates the view let go
            // read as null once they're deleted.
            property var mitsuamiDelegates: ({{}})
            property string mitsuamiLookup: ""
            property Item mitsuamiFound: null
            function mitsuamiFind() {{
                const found = mitsuamiDelegates[mitsuamiLookup] ?? null
                if (!found) delete mitsuamiDelegates[mitsuamiLookup]
                mitsuamiFound = found
            }}
            function mitsuamiAdd(delegate) {{
                mitsuamiDelegates[delegate.mitsuamiSlot] = delegate
                mitsuamiNotify()
            }}
            function mitsuamiForget(delegate) {{
                if (mitsuamiDelegates[delegate.mitsuamiSlot] === delegate) delete mitsuamiDelegates[delegate.mitsuamiSlot]
                mitsuamiNotify()
            }}
            function mitsuamiRelayout() {{ Qt.callLater(view.mitsuamiLayOut) }}
            // A forced layout drops a pending `positionViewAtRow`: the row
            // being scrolled to is positioned again until it shows (a sort
            // brings cells whose heights change as a scroll to a row waits).
            function mitsuamiLayOut() {{
                forceLayout()
                if (mitsuamiShowing >= 0) mitsuamiShow(mitsuamiShowing)
            }}
            // The model is Rust's (a column per column, each cell showing
            // its row's key); the columns' widths go with the columns.
            onMitsuamiColumnsChanged: mitsuamiRelayout()
            function mitsuamiBaseWidth(column) {{
                const width = mitsuamiColumns[column].width
                return width >= 0 ? width : Kirigami.Units.gridUnit * 6
            }}
            // A column's width, unless the user resized it: its own, and
            // for one that expands, a share of the room left.
            function mitsuamiWidth(column) {{
                const data = mitsuamiColumns[column]
                if (!data) return 0
                const base = mitsuamiBaseWidth(column)
                if (!data.expand) return base
                let used = 0, sharing = 0
                for (let i = 0; i < mitsuamiColumns.length; i++) {{
                    const explicit = explicitColumnWidth(i)
                    if (explicit >= 0) used += explicit
                    else {{
                        used += mitsuamiBaseWidth(i)
                        if (mitsuamiColumns[i].expand) sharing++
                    }}
                }}
                return base + Math.floor(Math.max(0, width - used) / Math.max(1, sharing))
            }}
            columnWidthProvider: function(column) {{
                const explicit = explicitColumnWidth(column)
                return explicit >= 0 ? explicit : mitsuamiWidth(column)
            }}
            // Not while laying out: a scroll bar coming changes the width.
            onWidthChanged: mitsuamiRelayout()
            onLayoutChanged: {{
                mitsuamiCellWidths = mitsuamiColumns.map((_, column) => {{
                    const explicit = explicitColumnWidth(column)
                    const padding = mitsuamiFills(column) ? 0 : 2 * mitsuamiPadding
                    return Math.max(0, (explicit >= 0 ? explicit : mitsuamiWidth(column)) - padding)
                }}).join(",")
                if (topRow <= mitsuamiShowing && mitsuamiShowing <= bottomRow) mitsuamiShowing = -1
            }}
            property int mitsuamiShowing: -1
            function mitsuamiShow(index) {{
                mitsuamiShowing = index >= 0 && index < mitsuamiKeys.length ? index : -1
                if (mitsuamiShowing >= 0) positionViewAtRow(index, TableView.Contain)
            }}
            // Once rows just set are laid out: the view ignores rows it
            // hasn't.
            onMitsuamiScrollToChanged: if (mitsuamiScrollTo >= 0) {{
                const index = mitsuamiScrollTo
                mitsuamiScrollTo = -1
                Qt.callLater(() => mitsuamiShow(index))
            }}
            // Sorts as KDE's views do: the same column the other way
            // round, another one ascending.
            function mitsuamiPress(column) {{
                const data = mitsuamiColumns[column]
                if (!data || !data.sortable) return
                if (mitsuamiSortColumn === column) mitsuamiDescending = !mitsuamiDescending
                else {{
                    mitsuamiSortColumn = column
                    mitsuamiDescending = false
                }}
                mitsuamiSortPressed()
            }}
            onMitsuamiPressedChanged: if (mitsuamiPressed >= 0) {{
                mitsuamiPress(mitsuamiPressed)
                mitsuamiPressed = -1
            }}
            // Multiple selection is KDE's, as the list's (`qml::list`).
            property string mitsuamiAnchor: ""
            function mitsuamiPick(key, modifiers) {{
                if (mitsuamiMode === 0) return
                const anchor = mitsuamiKeys.indexOf(mitsuamiAnchor)
                if (mitsuamiMode === 2 && (modifiers & Qt.ShiftModifier) && anchor >= 0) {{
                    const index = mitsuamiKeys.indexOf(key)
                    mitsuamiSelected = mitsuamiKeys.slice(Math.min(anchor, index), Math.max(anchor, index) + 1)
                }} else if (mitsuamiMode === 2 && (modifiers & Qt.ControlModifier)) {{
                    const on = mitsuamiSelectedSet[key] !== true
                    mitsuamiSelected = mitsuamiKeys.filter(k => k === key ? on : mitsuamiSelectedSet[k] === true)
                    mitsuamiAnchor = key
                }} else {{
                    mitsuamiSelected = [key]
                    mitsuamiAnchor = key
                }}
                mitsuamiCurrent = mitsuamiKeys.indexOf(key)
                mitsuamiSelectionChanged()
            }}
            function mitsuamiOpen(key) {{
                mitsuamiActivated = key
                mitsuamiActivate()
            }}
            // The arrows, Home and End move the current row, which is the
            // selection; Return opens it.
            Keys.onPressed: (event) => {{
                const count = mitsuamiKeys.length
                const last = count - 1
                let next = -2
                if (event.matches(StandardKey.SelectAll) && mitsuamiMode === 2) {{
                    mitsuamiSelected = mitsuamiKeys.slice()
                    mitsuamiSelectionChanged()
                    event.accepted = true
                }}
                else if (event.key === Qt.Key_Up) next = mitsuamiCurrent < 0 ? last : Math.max(0, mitsuamiCurrent - 1)
                else if (event.key === Qt.Key_Down) next = mitsuamiCurrent < 0 ? 0 : Math.min(last, mitsuamiCurrent + 1)
                else if (event.key === Qt.Key_Home) next = 0
                else if (event.key === Qt.Key_End) next = last
                // Return with Ctrl, Alt or Meta goes on up, to a node's keys.
                else if ((event.key === Qt.Key_Return || event.key === Qt.Key_Enter) && mitsuamiCurrent >= 0
                         && !(event.modifiers & (Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier))) {{
                    mitsuamiOpen(mitsuamiKeys[mitsuamiCurrent])
                    event.accepted = true
                }}
                if (next > -2) {{
                    if (count > 0 && mitsuamiMode !== 0) {{
                        mitsuamiShow(next)
                        mitsuamiPick(mitsuamiKeys[next], event.modifiers & Qt.ShiftModifier)
                    }}
                    event.accepted = true
                }}
            }}
            delegate: Rectangle {{
                id: cell
                required property int row
                required property int column
                required property string mitsuamiKey
                property int mitsuamiColumn: column
                readonly property string mitsuamiSlot: mitsuamiKey + ":" + column
                property Item mitsuamiHost: null
                // A filling cell has no padding: its host is laid out as
                // high as the row without it.
                readonly property bool mitsuamiFills: view.mitsuamiFills(column)
                readonly property real mitsuamiInset: mitsuamiFills ? 0 : view.mitsuamiPadding
                // Without its host yet, as high as the last row with its
                // hosts: `TableView` loses track of its extent when rows
                // it placed change height, and the scroll range shrank
                // each time rows were scrolled past quickly.
                implicitHeight: mitsuamiHost
                    ? Math.max(view.mitsuamiMinRow, mitsuamiHost.height + 2 * mitsuamiInset)
                    : Math.max(view.mitsuamiMinRow, view.mitsuamiLastRowHeight >= 0 ? view.mitsuamiLastRowHeight
                        : view.mitsuamiEstimate)
                onMitsuamiHostChanged: {{
                    if (mitsuamiHost) view.mitsuamiLearn(row, implicitHeight)
                    if (!mitsuamiFills) view.mitsuamiBareDirty(mitsuamiKey)
                }}
                color: view.mitsuamiSelectedSet[mitsuamiKey] === true ? Kirigami.Theme.highlightColor
                    : view.alternatingRows && row % 2 === 1 ? Kirigami.Theme.alternateBackgroundColor : "transparent"
                // The host, centred in the row's height.
                Item {{
                    objectName: "mitsuamiCellSlot"
                    x: cell.mitsuamiInset
                    y: Math.round((cell.height - height) / 2)
                    width: cell.mitsuamiHost ? cell.mitsuamiHost.width : 0
                    height: cell.mitsuamiHost ? cell.mitsuamiHost.height : 0
                }}
                // `tapped` says which modifiers were held.
                TapHandler {{
                    onTapped: view.mitsuamiPick(cell.mitsuamiKey, point.modifiers)
                    onDoubleTapped: view.mitsuamiOpen(cell.mitsuamiKey)
                }}
                // Dragging a row's cell with a file carries it (or the selection's)
                // out as a copy, as a platform drag (`Drag.Automatic`). With
                // the mouse or a touchpad: a touchscreen drag scrolls. The
                // table can't take the drag over once it's begun.
                readonly property var mitsuamiDragUrls: view.mitsuamiDragUrls(cell.mitsuamiKey)
                DragHandler {{
                    id: mitsuamiDrag
                    target: null
                    enabled: view.mitsuamiFiles[cell.mitsuamiKey] !== undefined
                    acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                    grabPermissions: PointerHandler.CanTakeOverFromAnything | PointerHandler.ApprovesTakeOverByHandlersOfSameType
                }}
                Drag.active: mitsuamiDrag.active
                Drag.dragType: Drag.Automatic
                Drag.supportedActions: Qt.CopyAction
                Drag.mimeData: ({{ "text/uri-list": view.mitsuamiUriList(cell.mitsuamiKey) }})
                onImplicitHeightChanged: {{
                    view.mitsuamiRelayout()
                    if (!mitsuamiFills) view.mitsuamiBareDirty(mitsuamiKey)
                }}
                Component.onCompleted: view.mitsuamiAdd(cell)
                Component.onDestruction: view.mitsuamiForget(cell)
            }}
        }}
    }}
}}
"#,
        a11y_with("\"\"", "mitsuamiHover.hovered"),
        context_menu_handlers("table")
    )
}

/// A tree: a QML `TreeView` over Rust's tree model (`mq_tree_new`), in the
/// style's scroll view, with the style's `TreeViewDelegate` (Breeze's draws
/// the branch indicator and its lines), one column as wide as the view. A
/// delegate holds its row's host in its content item (`mitsuamiCellSlot`),
/// after the indent and indicator, and is as high as it and the style's
/// padding, or the estimate until it comes; the selection is its highlight.
///
/// Rust sets, on the tree view (`mitsuamiTreeView`), `model`,
/// `mitsuamiKeys` (the rows that show, in order), `mitsuamiOpen` (the keys
/// of the rows open), `mitsuamiSelected`, `mitsuamiCurrent`,
/// `mitsuamiMode`, `mitsuamiEstimate` and `mitsuamiScrollTo`, as a table's,
/// calls `mitsuamiSync()` (opens and closes the rows, from the top, as
/// `mitsuamiOpen` says, without reporting it) and `mitsuamiExpand()` (opens
/// or closes the row `mitsuamiExpandKey` as `mitsuamiExpandOpen` says, as
/// the user does; `mitsuamiExpandDone` is whether it opens at all) and
/// `mitsuamiReadRows()` (`mitsuamiRowsText`: each row the view shows, as
/// `key:parent:depth:opens:open`, comma-separated). It listens to
/// `mitsuamiRowsChanged()`, `mitsuamiSelectionChanged()` and
/// `mitsuamiActivate()`, as a table's; `mitsuamiToggle()` (the user opened,
/// or closed, the row `mitsuamiToggled`: `mitsuamiToggledOpen`); and
/// `mitsuamiIndented()` (`mitsuamiIndentText`: where a top row's content
/// starts, what each level adds, and where content ends, as a delegate
/// measured them).
///
/// Rows moved within the tree (`Prop::RowMoves`) are a list's
/// (`qml::list`): the same drag, quarters, question to Rust
/// (`mitsuamiAskDrop()`) and highlight; onto a row is into it.
pub(crate) fn tree() -> String {
    format!(
        r#"
QQC2.ScrollView {{
    id: scroll
    property bool mitsuamiFramed: false
    // How high it is with all its rows: as high as the view lays them
    // out, and estimates the rows it hasn't made (`List::natural_height`).
    readonly property real mitsuamiNaturalHeight: view.contentHeight + topPadding + bottomPadding
    Accessible.role: Accessible.Tree
    QQC2.ScrollBar.horizontal.policy: QQC2.ScrollBar.AlwaysOff
    {}
    TreeView {{
        id: view
        objectName: "mitsuamiTreeView"
        {}
        Binding {{
            target: scroll.background
            when: scroll.background !== null
            property: "visible"
            value: scroll.mitsuamiFramed
        }}
        property var mitsuamiKeys: []
        property var mitsuamiOpen: []
        // The rows whose children are being read (`Prop::TreeLoading`):
        // a busy indicator shows in place of their branch indicator.
        property var mitsuamiLoading: []
        readonly property var mitsuamiLoadingSet: {{
            const set = {{}}
            for (const key of mitsuamiLoading) set[key] = true
            return set
        }}
        property string mitsuamiLoadingText: ""
        // Of the rows loading, those whose delegate shows its busy
        // indicator, and those without a delegate yet, which will.
        function mitsuamiReadLoading() {{
            mitsuamiLoadingText = mitsuamiKeys.filter(key => {{
                if (mitsuamiLoadingSet[key] !== true) return false
                const delegate = mitsuamiDelegates[key + ":0"]
                return !delegate || delegate.mitsuamiBusyShown
            }}).join(",")
        }}
        readonly property var mitsuamiOpenSet: {{
            const set = {{}}
            for (const key of mitsuamiOpen) set[key] = true
            return set
        }}
        property var mitsuamiSelected: []
        readonly property string mitsuamiSelectedKeys: mitsuamiSelected.join(",")
        // The selection by key, for delegates to look rows up in.
        readonly property var mitsuamiSelectedSet: {{
            const set = {{}}
            for (const key of mitsuamiSelected) set[key] = true
            return set
        }}
        property int mitsuamiMode: 0
        property real mitsuamiEstimate: 24
        property int mitsuamiScrollTo: -1
        property string mitsuamiActivated: ""
        property int mitsuamiCurrent: -1
        property bool mitsuamiMuted: false
        property string mitsuamiToggled: ""
        property bool mitsuamiToggledOpen: false
        property string mitsuamiExpandKey: ""
        property bool mitsuamiExpandOpen: false
        property bool mitsuamiExpandDone: false
        property string mitsuamiRowsText: ""
        property string mitsuamiIndentText: ""
        // The rows' files (`Prop::RowFiles`), as file URLs by row key.
        property var mitsuamiFileKeys: []
        property var mitsuamiFileUrls: []
        readonly property var mitsuamiFiles: {{
            const files = {{}}
            for (let i = 0; i < mitsuamiFileKeys.length; i++) files[mitsuamiFileKeys[i]] = mitsuamiFileUrls[i]
            return files
        }}
        // What dragging a row carries: the selected rows' files when it's
        // selected, as Dolphin drags a selection, else its own.
        readonly property var mitsuamiSelectedUrls: mitsuamiSelected.map(k => mitsuamiFiles[k]).filter(u => u !== undefined)
        readonly property string mitsuamiSelectedUriList: mitsuamiSelectedUrls.join("\r\n")
        function mitsuamiDragUrls(key) {{
            if (mitsuamiSelectedSet[key] === true) return mitsuamiSelectedUrls
            return mitsuamiFiles[key] !== undefined ? [mitsuamiFiles[key]] : []
        }}
        function mitsuamiUriList(key) {{
            return mitsuamiSelectedSet[key] === true ? mitsuamiSelectedUriList : (mitsuamiFiles[key] ?? "")
        }}
        // Rows moved within the tree (`Prop::RowMoves`), as a list's
        // (`qml::list`); Rust answers with `RowMoves::tree_target`.
        property bool mitsuamiMoves: false
        property string mitsuamiListId: ""
        readonly property string mitsuamiRowsMime: "application/x-mitsuami-rows"
        property string mitsuamiAskRows: ""
        property string mitsuamiAskTarget: ""
        // The row under the pointer: nothing lands over a dragged one.
        property string mitsuamiAskOver: ""
        property string mitsuamiDropAnswer: ""
        property string mitsuamiDropShown: ""
        signal mitsuamiAskDrop()
        signal mitsuamiDropped()
        function mitsuamiMovedKeys(key) {{
            return (mitsuamiSelectedSet[key] === true ? mitsuamiSelected : [key]).join(",")
        }}
        function mitsuamiOwnRows(drag) {{
            if (!mitsuamiMoves || !drag.formats || drag.formats.indexOf(mitsuamiRowsMime) < 0) return ""
            const data = drag.getDataAsString(mitsuamiRowsMime)
            const bar = data.indexOf("|")
            return bar > 0 && data.slice(0, bar) === mitsuamiListId ? data.slice(bar + 1) : ""
        }}
        function mitsuamiAsk(rows, target) {{
            mitsuamiAskRows = rows
            mitsuamiAskTarget = target
            mitsuamiDropAnswer = ""
            mitsuamiAskDrop()
            return mitsuamiDropAnswer
        }}
        function mitsuamiDragOver(drag, target) {{
            const rows = mitsuamiOwnRows(drag)
            const answer = rows === "" ? "" : mitsuamiAsk(rows, target)
            mitsuamiDropShown = answer
            if (answer === "") drag.accepted = false
            else drag.accept(Qt.MoveAction)
        }}
        function mitsuamiDropOn(drop, target) {{
            const rows = mitsuamiOwnRows(drop)
            const answer = rows === "" ? "" : mitsuamiAsk(rows, target)
            mitsuamiDropShown = ""
            if (answer === "") {{ drop.accepted = false; return }}
            drop.accept(Qt.MoveAction)
            mitsuamiAskRows = rows
            mitsuamiAskTarget = answer
            mitsuamiDropped()
        }}
        // The view's empty part: a drop there is at the end, after the top
        // rows. Below the delegates, whose own areas take drags over rows.
        DropArea {{
            parent: view
            anchors.fill: parent
            z: -1
            keys: [view.mitsuamiRowsMime]
            onEntered: (drag) => {{ view.mitsuamiAskOver = ""; view.mitsuamiDragOver(drag, "end") }}
            onPositionChanged: (drag) => {{ view.mitsuamiAskOver = ""; view.mitsuamiDragOver(drag, "end") }}
            onExited: view.mitsuamiDropShown = ""
            onDropped: (drop) => {{ view.mitsuamiAskOver = ""; view.mitsuamiDropOn(drop, "end") }}
        }}
        signal mitsuamiRowsChanged()
        signal mitsuamiSelectionChanged()
        signal mitsuamiActivate()
        signal mitsuamiToggle()
        signal mitsuamiIndented()
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        reuseItems: false
        activeFocusOnTab: true
        // One column, as wide as the view.
        columnWidthProvider: function(column) {{ return view.width }}
        onWidthChanged: Qt.callLater(view.forceLayout)
        function mitsuamiRelayout() {{ Qt.callLater(view.mitsuamiLayOut) }}
        // As a table's: a forced layout drops a pending `positionViewAtRow`.
        function mitsuamiLayOut() {{
            forceLayout()
            if (mitsuamiShowing >= 0) mitsuamiShow(mitsuamiShowing)
        }}
        onLayoutChanged: if (topRow <= mitsuamiShowing && mitsuamiShowing <= bottomRow) mitsuamiShowing = -1
        function mitsuamiNotify() {{ Qt.callLater(view.mitsuamiRowsChanged) }}
        // The delegates by slot ("key:0"), as a table's.
        property var mitsuamiDelegates: ({{}})
        property string mitsuamiLookup: ""
        property Item mitsuamiFound: null
        function mitsuamiFind() {{
            const found = mitsuamiDelegates[mitsuamiLookup] ?? null
            if (!found) delete mitsuamiDelegates[mitsuamiLookup]
            mitsuamiFound = found
        }}
        function mitsuamiAdd(delegate) {{
            mitsuamiDelegates[delegate.mitsuamiSlot] = delegate
            mitsuamiNotify()
        }}
        function mitsuamiForget(delegate) {{
            if (mitsuamiDelegates[delegate.mitsuamiSlot] === delegate) delete mitsuamiDelegates[delegate.mitsuamiSlot]
            mitsuamiNotify()
        }}
        // A row's key, as the model has it.
        function mitsuamiKeyAt(row) {{
            const index = view.index(row, 0)
            return index.valid ? String(view.model.data(index, 256)) : ""
        }}
        // Whether a row opens: the model's `hasChildren`.
        function mitsuamiOpens(row) {{
            const index = view.index(row, 0)
            return index.valid && view.model.hasChildren(index)
        }}
        // From the top, each row opened or closed as Rust says: opening
        // one shows its children's rows below it, which come next.
        function mitsuamiSync() {{
            mitsuamiMuted = true
            for (let row = 0; row < mitsuamiKeys.length; row++) {{
                const key = mitsuamiKeyAt(row)
                if (key !== mitsuamiKeys[row]) break
                const open = mitsuamiOpenSet[key] === true
                if (open !== isExpanded(row)) {{
                    if (open) expand(row)
                    else collapse(row)
                }}
            }}
            mitsuamiMuted = false
        }}
        function mitsuamiExpand() {{
            const row = mitsuamiKeys.indexOf(mitsuamiExpandKey)
            mitsuamiExpandDone = row >= 0 && mitsuamiOpens(row)
            if (mitsuamiExpandDone && mitsuamiExpandOpen !== isExpanded(row)) {{
                if (mitsuamiExpandOpen) expand(row)
                else collapse(row)
            }}
        }}
        // The view's own opening and closing (its indicator, the keys),
        // as the user's.
        function mitsuamiReport(row, open) {{
            if (mitsuamiMuted) return
            mitsuamiToggled = mitsuamiKeyAt(row)
            mitsuamiToggledOpen = open
            mitsuamiToggle()
        }}
        onExpanded: (row, depth) => mitsuamiReport(row, true)
        onCollapsed: (row, recursively) => mitsuamiReport(row, false)
        function mitsuamiReadRows() {{
            const rows = []
            for (let row = 0; ; row++) {{
                const index = view.index(row, 0)
                if (!index.valid) break
                const parent = index.parent
                rows.push([String(view.model.data(index, 256)), parent.valid ? String(view.model.data(parent, 256)) : "",
                    depth(row), mitsuamiOpens(row) ? 1 : 0, isExpanded(row) ? 1 : 0].join(":"))
            }}
            mitsuamiRowsText = rows.join(",")
        }}
        function mitsuamiMeasured(start, perLevel, end) {{
            const text = [start, perLevel, end].join(",")
            if (text === mitsuamiIndentText) return
            mitsuamiIndentText = text
            mitsuamiIndented()
        }}
        property int mitsuamiShowing: -1
        function mitsuamiShow(index) {{
            mitsuamiShowing = index >= 0 && index < mitsuamiKeys.length ? index : -1
            if (mitsuamiShowing >= 0) positionViewAtRow(index, TableView.Contain)
        }}
        onMitsuamiScrollToChanged: if (mitsuamiScrollTo >= 0) {{
            const index = mitsuamiScrollTo
            mitsuamiScrollTo = -1
            Qt.callLater(() => mitsuamiShow(index))
        }}
        // Multiple selection is KDE's, as the list's (`qml::list`).
        property string mitsuamiAnchor: ""
        function mitsuamiPick(key, modifiers) {{
            if (mitsuamiMode === 0) return
            const anchor = mitsuamiKeys.indexOf(mitsuamiAnchor)
            if (mitsuamiMode === 2 && (modifiers & Qt.ShiftModifier) && anchor >= 0) {{
                const index = mitsuamiKeys.indexOf(key)
                mitsuamiSelected = mitsuamiKeys.slice(Math.min(anchor, index), Math.max(anchor, index) + 1)
            }} else if (mitsuamiMode === 2 && (modifiers & Qt.ControlModifier)) {{
                const on = mitsuamiSelectedSet[key] !== true
                mitsuamiSelected = mitsuamiKeys.filter(k => k === key ? on : mitsuamiSelectedSet[k] === true)
                mitsuamiAnchor = key
            }} else {{
                mitsuamiSelected = [key]
                mitsuamiAnchor = key
            }}
            mitsuamiCurrent = mitsuamiKeys.indexOf(key)
            mitsuamiSelectionChanged()
        }}
        function mitsuamiOpenRow(key) {{
            mitsuamiActivated = key
            mitsuamiActivate()
        }}
        // The arrows, Home and End move the current row, which is the
        // selection; Right opens it and Left closes it, as Qt's trees do;
        // Return activates it.
        Keys.onPressed: (event) => {{
            const count = mitsuamiKeys.length
            const last = count - 1
            let next = -2
            if (event.matches(StandardKey.SelectAll) && mitsuamiMode === 2) {{
                mitsuamiSelected = mitsuamiKeys.slice()
                mitsuamiSelectionChanged()
                event.accepted = true
            }}
            else if (event.key === Qt.Key_Up) next = mitsuamiCurrent < 0 ? last : Math.max(0, mitsuamiCurrent - 1)
            else if (event.key === Qt.Key_Down) next = mitsuamiCurrent < 0 ? 0 : Math.min(last, mitsuamiCurrent + 1)
            else if (event.key === Qt.Key_Home) next = 0
            else if (event.key === Qt.Key_End) next = last
            else if ((event.key === Qt.Key_Right || event.key === Qt.Key_Left) && mitsuamiCurrent >= 0) {{
                const open = event.key === Qt.Key_Right
                if (mitsuamiOpens(mitsuamiCurrent) && isExpanded(mitsuamiCurrent) !== open) {{
                    if (open) expand(mitsuamiCurrent)
                    else collapse(mitsuamiCurrent)
                }}
                event.accepted = true
            }}
            // Return with Ctrl, Alt or Meta goes on up, to a node's keys.
            else if ((event.key === Qt.Key_Return || event.key === Qt.Key_Enter) && mitsuamiCurrent >= 0
                     && !(event.modifiers & (Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier))) {{
                mitsuamiOpenRow(mitsuamiKeys[mitsuamiCurrent])
                event.accepted = true
            }}
            if (next > -2) {{
                if (count > 0 && mitsuamiMode !== 0) {{
                    mitsuamiShow(next)
                    mitsuamiPick(mitsuamiKeys[next], event.modifiers & Qt.ShiftModifier)
                }}
                event.accepted = true
            }}
        }}
        delegate: QQC2.TreeViewDelegate {{
            id: cell
            required property string mitsuamiKey
            property int mitsuamiColumn: 0
            readonly property string mitsuamiSlot: mitsuamiKey + ":0"
            property Item mitsuamiHost: null
            implicitHeight: (mitsuamiHost ? mitsuamiHost.height : view.mitsuamiEstimate) + topPadding + bottomPadding
            highlighted: view.mitsuamiSelectedSet[mitsuamiKey] === true
            contentItem: Item {{ objectName: "mitsuamiCellSlot" }}
            // Where this row's content starts, less its levels, and ends.
            function mitsuamiMeasure() {{
                if (contentItem && width > 0)
                    view.mitsuamiMeasured(contentItem.x - depth * indentation, indentation, contentItem.x + contentItem.width)
            }}
            onWidthChanged: Qt.callLater(mitsuamiMeasure)
            onLeftPaddingChanged: Qt.callLater(mitsuamiMeasure)
            onImplicitHeightChanged: view.mitsuamiRelayout()
            // `tapped` says which modifiers were held.
            TapHandler {{
                onTapped: view.mitsuamiPick(cell.mitsuamiKey, point.modifiers)
                onDoubleTapped: view.mitsuamiOpenRow(cell.mitsuamiKey)
            }}
            // Dragging a row with a file carries it (or the selection's) out
            // as a copy, and with moves the dragged rows' keys too, as a
            // list's rows do.
            readonly property var mitsuamiDragUrls: view.mitsuamiDragUrls(cell.mitsuamiKey)
            DragHandler {{
                id: mitsuamiDrag
                target: null
                enabled: view.mitsuamiFiles[cell.mitsuamiKey] !== undefined || view.mitsuamiMoves
                acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                grabPermissions: PointerHandler.CanTakeOverFromAnything | PointerHandler.ApprovesTakeOverByHandlersOfSameType
            }}
            Drag.active: mitsuamiDrag.active
            Drag.dragType: Drag.Automatic
            Drag.supportedActions: view.mitsuamiMoves ? (Qt.CopyAction | Qt.MoveAction) : Qt.CopyAction
            Drag.mimeData: {{
                const data = {{}}
                const uris = view.mitsuamiUriList(cell.mitsuamiKey)
                if (uris !== "") data["text/uri-list"] = uris
                if (view.mitsuamiMoves) data[view.mitsuamiRowsMime] = view.mitsuamiListId + "|" + view.mitsuamiMovedKeys(cell.mitsuamiKey)
                return data
            }}
            // A drag of the tree's own rows over this one: Rust proposes,
            // as every tree does (`RowMoves::tree_proposal`), from the row
            // and where the pointer is in it.
            function mitsuamiOver(x, y) {{
                view.mitsuamiAskOver = cell.mitsuamiKey
                return "at:" + cell.mitsuamiKey + ":" + x + ":" + y + ":" + height
            }}
            // A closed folder a drag rests on opens, so rows can go further
            // in, as Dolphin's views open one after 750 ms
            // (`KItemListController`'s auto-activation): while the drop
            // would go onto it.
            function mitsuamiSpring() {{
                if (view.mitsuamiDropShown === "on:" + cell.mitsuamiKey && cell.hasChildren && !cell.expanded) {{
                    if (!mitsuamiSpringTimer.running) mitsuamiSpringTimer.start()
                }} else {{
                    mitsuamiSpringTimer.stop()
                }}
            }}
            Timer {{
                id: mitsuamiSpringTimer
                interval: 750
                onTriggered: {{
                    const row = view.mitsuamiKeys.indexOf(cell.mitsuamiKey)
                    if (row >= 0 && view.mitsuamiDropShown === "on:" + cell.mitsuamiKey && !view.isExpanded(row))
                        view.expand(row)
                }}
            }}
            DropArea {{
                anchors.fill: parent
                keys: [view.mitsuamiRowsMime]
                onEntered: (drag) => {{
                    view.mitsuamiDragOver(drag, cell.mitsuamiOver(drag.x, drag.y))
                    cell.mitsuamiSpring()
                }}
                onPositionChanged: (drag) => {{
                    view.mitsuamiDragOver(drag, cell.mitsuamiOver(drag.x, drag.y))
                    cell.mitsuamiSpring()
                }}
                onExited: {{
                    view.mitsuamiDropShown = ""
                    mitsuamiSpringTimer.stop()
                }}
                onDropped: (drop) => {{
                    mitsuamiSpringTimer.stop()
                    view.mitsuamiDropOn(drop, cell.mitsuamiOver(drop.x, drop.y))
                }}
            }}
            // While its children are being read, the platform's busy
            // indicator in place of the style's branch indicator, which
            // keeps its room.
            readonly property bool mitsuamiBusyShown: view.mitsuamiLoadingSet[mitsuamiKey] === true
            Binding {{
                target: cell.indicator
                when: cell.indicator !== null
                property: "opacity"
                value: cell.mitsuamiBusyShown ? 0 : 1
            }}
            QQC2.BusyIndicator {{
                objectName: "mitsuamiBusy"
                visible: cell.mitsuamiBusyShown
                running: visible
                padding: 0
                width: Kirigami.Units.iconSizes.small
                height: width
                x: cell.indicator ? cell.indicator.x + (cell.indicator.width - width) / 2 : cell.leftPadding - width
                y: (cell.height - height) / 2
                z: 3
            }}
            // Where the drop would land, in the theme's highlight, as a
            // list's: a frame round the row it goes into, a line where it
            // goes between.
            Rectangle {{
                anchors.fill: parent
                z: 2
                // Into this row, only while the pointer is over it: a drop
                // onto a folder from its last row is at its end, a line.
                visible: view.mitsuamiDropShown === "on:" + cell.mitsuamiKey && view.mitsuamiAskOver === cell.mitsuamiKey
                color: "transparent"
                border.color: Kirigami.Theme.highlightColor
                border.width: 2
                radius: Kirigami.Units.cornerRadius
            }}
            Rectangle {{
                z: 2
                height: 2
                // Under this row: at the end of the view, or of the folder
                // it's the last row of (onto that folder, from here).
                readonly property bool mitsuamiUnder: (view.mitsuamiDropShown === "end"
                        && view.mitsuamiKeys[view.mitsuamiKeys.length - 1] === cell.mitsuamiKey)
                    || (view.mitsuamiAskOver === cell.mitsuamiKey && view.mitsuamiDropShown.startsWith("on:")
                        && view.mitsuamiDropShown !== "on:" + cell.mitsuamiKey)
                y: mitsuamiUnder ? parent.height - 1 : -1
                // From where the rows of its level start: this row's before
                // it; under it, the folder's rows it ends (the top's at the
                // end), out by levels.
                readonly property int mitsuamiLevel: !mitsuamiUnder ? cell.depth
                    : view.mitsuamiDropShown === "end" ? 0
                    : view.depth(view.mitsuamiKeys.indexOf(view.mitsuamiDropShown.slice(3))) + 1
                x: cell.contentItem.x - (cell.depth - mitsuamiLevel) * cell.indentation
                width: parent.width - x
                visible: view.mitsuamiDropShown === "before:" + cell.mitsuamiKey || mitsuamiUnder
                color: Kirigami.Theme.highlightColor
            }}
            Component.onCompleted: {{
                view.mitsuamiAdd(cell)
                Qt.callLater(mitsuamiMeasure)
            }}
            Component.onDestruction: view.mitsuamiForget(cell)
        }}
    }}
}}
"#,
        a11y_with("\"\"", "hovered"),
        context_menu_handlers("scroll")
    )
}
