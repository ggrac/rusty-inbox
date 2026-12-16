import QtQuick
import QtQuick.Controls
import QtQuick.Controls.impl

Item {
    id: header
    required property var inbox
    property alias pickerContent: picker.contentItem
    function openPicker() { picker.open() }
    readonly property var layouts: [qsTr("Focus list"), qsTr("Grouped list"), qsTr("Simple list")]
    readonly property int layoutIndex: !inbox.smart ? 2 : inbox.bundleGroups ? 0 : 1

    Rectangle {
        x: 14
        anchors.verticalCenter: parent.verticalCenter
        width: Math.min(Math.max(title.implicitWidth + 38, 122), actions.x - x - 4)
        height: 50
        radius: 15
        color: hit.hovered ? Theme.hover : "transparent"
        border.color: hit.hovered || picker.opened ? Theme.border : "transparent"
        HoverHandler { id: hit; enabled: header.inbox.inboxView; cursorShape: Qt.PointingHandCursor }
        TapHandler { enabled: header.inbox.inboxView; onTapped: picker.open() }
        Column {
            x: 10
            anchors.verticalCenter: parent.verticalCenter
            width: parent.width - 20
            Text {
                id: title
                width: Math.min(implicitWidth, parent.width - (arrow.visible ? 16 : 0))
                text: header.inbox.inboxView ? qsTr("Inbox") : header.inbox.title
                textFormat: Text.PlainText
                elide: Text.ElideRight
                font.pixelSize: 16
                font.weight: Font.DemiBold
                color: Theme.textStrong
                IconImage {
                    id: arrow
                    visible: header.inbox.inboxView
                    anchors.left: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    width: 13; height: 13
                    source: "qrc:/qt/qml/org/rustyinbox/icons/chevron-down.svg"
                    color: Theme.text
                }
            }
            Text {
                text: header.inbox.inboxView ? header.layouts[header.layoutIndex] : qsTr("%1 conversations").arg(header.inbox.visibleCount)
                width: parent.width
                elide: Text.ElideRight
                font.pixelSize: 12
                color: Theme.textMuted
            }
        }
    }
    Row {
        id: actions
        anchors.right: parent.right
        anchors.rightMargin: 12
        anchors.verticalCenter: parent.verticalCenter
        spacing: 3
        IconButton { visible: header.inbox.canShowDone; icon: "done"; active: header.inbox.showDone; tip: qsTr("Show done mail"); onClicked: header.inbox.toggleShowDone() }
        IconButton { icon: "select"; tip: qsTr("Select conversations"); onClicked: header.inbox.selectMode = true }
        IconButton { icon: "search"; tip: qsTr("Search (/)"); onClicked: header.inbox.openSearch() }
        IconButton { icon: "compose"; tip: qsTr("New message (C)"); onClicked: header.inbox.compose() }
    }
    Popup {
        id: picker
        x: 14; y: header.height - 6
        width: Math.min(546, header.Window.window ? header.Window.window.width - 36 : 546)
        margins: 12
        padding: 16
        focus: true
        Connections { target: header.inbox; function onSearchOpenChanged() { picker.close() } }
        background: Rectangle { radius: 16; color: Theme.surface; border.color: Theme.border }
        contentItem: Column {
            spacing: 12
            Item {
                width: parent.width; height: 30
                Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Choose your inbox"); color: Theme.text; font.pixelSize: 16; font.weight: Font.DemiBold }
                IconButton { anchors.right: parent.right; icon: "settings"; tip: qsTr("Inbox settings"); onClicked: { picker.close(); header.inbox.inboxSettings() } }
            }
            Row {
                spacing: 6
                Repeater {
                    model: header.layouts
                    delegate: Rectangle {
                        id: tile
                        required property int index
                        required property string modelData
                        width: (picker.availableWidth - 12) / 3; height: 160; radius: 10
                        color: index === header.layoutIndex ? Theme.selected : over.hovered ? Theme.hover : "transparent"
                        border.color: index === header.layoutIndex ? Theme.accent : "transparent"
                        HoverHandler { id: over; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: { picker.close(); header.inbox.changeInbox(tile.index) } }
                        Column {
                            anchors.centerIn: parent
                            spacing: 12
                            Rectangle {
                                anchors.horizontalCenter: parent.horizontalCenter
                                width: 86; height: 96; radius: 8
                                color: Theme.list; border.color: Theme.border
                                Column {
                                    anchors.centerIn: parent; spacing: 5
                                    Repeater {
                                        model: 5
                                        delegate: Rectangle {
                                            required property int index
                                            width: 72; height: 12; radius: 4
                                            color: tile.index === 0 && index < 2 ? "#ffe4bf" : "transparent"
                                            Rectangle { x: 3; y: 2; width: 8; height: 8; radius: 4; color: Theme.avatars[index] }
                                            Rectangle { x: 16; y: 2; width: 36; height: 3; radius: 1; color: Theme.textMuted }
                                            Rectangle { x: 16; y: 8; width: 48; height: 2; color: Theme.textMuted; opacity: 0.5 }
                                            visible: tile.index !== 1 || index !== 2
                                        }
                                    }
                                }
                            }
                            Text { text: tile.modelData; color: Theme.text; font.pixelSize: 13; font.weight: Font.DemiBold }
                        }
                    }
                }
            }
        }
    }
}
