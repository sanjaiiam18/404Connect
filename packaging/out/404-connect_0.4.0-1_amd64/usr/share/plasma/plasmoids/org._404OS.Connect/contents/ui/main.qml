import QtQuick
import QtQuick.Layouts
import org.kde.plasma.plasmoid
import org.kde.plasma.components as PlasmaComponents3
import org.kde.plasma.extras as PlasmaExtras
import org.kde.plasma.plasma5support as Plasma5Support
import org.kde.kirigami as Kirigami

PlasmoidItem {
    id: root

    property bool daemonOnline: false
    property int connectedCount: 0
    property string summaryText: "Checking 404-connectd..."
    property string devicesText: ""

    Plasmoid.icon: daemonOnline && connectedCount > 0 ? "network-connect" : "smartphone"
    toolTipMainText: "404 Connect"
    toolTipSubText: summaryText

    Plasma5Support.DataSource {
        id: execSource
        engine: "executable"
        connectedSources: []
        onNewData: function(sourceName, data) {
            var stdout = (data["stdout"] || "").trim()
            var exitCode = data["exit code"]
            if (sourceName.indexOf("GetConnectionStatus") !== -1) {
                if (exitCode === 0 && stdout.length > 0) {
                    root.daemonOnline = true
                    var parts = stdout.split(",")
                    root.connectedCount = parts.length >= 8 ? parseInt(parts[7].trim()) || 0 : 0
                    root.summaryText = root.connectedCount > 0
                        ? root.connectedCount + " device(s) connected"
                        : "Daemon online • No active device"
                } else {
                    root.daemonOnline = false
                    root.connectedCount = 0
                    root.summaryText = "404-connectd offline"
                }
            } else if (sourceName.indexOf("GetDevices") !== -1) {
                root.devicesText = stdout.length > 0 ? stdout : "No paired or discovered devices."
            }
            disconnectSource(sourceName)
        }
    }

    Timer {
        interval: 4000
        running: root.expanded
        repeat: true
        triggeredOnStart: true
        onTriggered: refreshStatus()
    }

    Component.onCompleted: refreshStatus()

    function refreshStatus() {
        execSource.connectSource("gdbus call --session --dest org._404OS.Connect --object-path /org/404OS/Connect --method org._404OS.Connect.Manager.GetConnectionStatus")
        execSource.connectSource("gdbus call --session --dest org._404OS.Connect --object-path /org/404OS/Connect --method org._404OS.Connect.Manager.GetDevices")
    }

    fullRepresentation: ColumnLayout {
        Layout.preferredWidth: Kirigami.Units.gridUnit * 20
        Layout.preferredHeight: Kirigami.Units.gridUnit * 16
        spacing: Kirigami.Units.smallSpacing

        PlasmaExtras.Heading {
            level: 3
            text: "404 Connect"
        }

        PlasmaComponents3.Label {
            Layout.fillWidth: true
            text: root.summaryText
            color: root.daemonOnline && root.connectedCount > 0 ? "#00E5FF" : Kirigami.Theme.disabledTextColor
            wrapMode: Text.WordWrap
        }

        PlasmaComponents3.ScrollView {
            Layout.fillWidth: true
            Layout.fillHeight: true
            PlasmaComponents3.TextArea {
                readOnly: true
                text: root.devicesText
                wrapMode: TextEdit.Wrap
            }
        }

        RowLayout {
            Layout.fillWidth: true
            PlasmaComponents3.Button {
                text: "Discover"
                icon.name: "network-wireless"
                enabled: root.daemonOnline
                onClicked: execSource.connectSource("gdbus call --session --dest org._404OS.Connect --object-path /org/404OS/Connect --method org._404OS.Connect.Manager.DiscoverDevices")
            }
            PlasmaComponents3.Button {
                text: "Open Settings"
                icon.name: "configure"
                Layout.fillWidth: true
                onClicked: execSource.connectSource("404-connect-ui &")
            }
        }
    }
}
