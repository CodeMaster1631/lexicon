import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

Kirigami.ApplicationWindow {
    id: window

    property string entryTitle
    property string entryDefinition
    property string entryAttribution

    width: 520
    height: 280
    visible: true
    title: qsTr("Lexicon")

    pageStack.initialPage: Kirigami.ScrollablePage {
        title: window.entryTitle || qsTr("Dictionary")

        ColumnLayout {
            Controls.Label {
                Layout.fillWidth: true
                text: window.entryDefinition || qsTr("Use Alt+Space to look up a word in KRunner.")
                textFormat: Text.PlainText
                wrapMode: Text.WordWrap
            }

            Controls.Label {
                Layout.fillWidth: true
                visible: window.entryAttribution.length > 0
                text: window.entryAttribution
                textFormat: Text.PlainText
                wrapMode: Text.WordWrap
            }
        }
    }
}
