import QtQuick 2.15
import QtQuick.Controls 2.15
import QtQuick.Layouts 1.15
import org.kde.kirigami 2.20 as Kirigami

Kirigami.ApplicationWindow {
    id: root
    title: i18n("404 Connect Settings")
    width: 960
    height: 640

    property int activeSection: 0
    readonly property var sections: [
        "Paired Devices",
        "Connection",
        "Clipboard",
        "File Transfer",
        "Notifications",
        "Privacy & Security",
        "About"
    ]

    globalDrawer: Kirigami.GlobalDrawer {
        title: "404 Connect"
        titleIcon: "smartphone"
        isMenu: true
        actions: sections.map(function(name, idx) {
            return Kirigami.Action {
                text: name
                checkable: true
                checked: root.activeSection === idx
                onTriggered: root.activeSection = idx
            }
        })
    }

    pageStack.initialPage: Kirigami.Page {
        title: root.sections[root.activeSection]

        ColumnLayout {
            anchors.fill: parent
            anchors.margins: Kirigami.Units.largeSpacing
            spacing: Kirigami.Units.largeSpacing

            Kirigami.InlineMessage {
                Layout.fillWidth: true
                visible: true
                type: Kirigami.MessageType.Information
                text: "404 Connect KDE/QML settings panel — consumes org._404OS.Connect via D-Bus. Launch 404-connect-ui for full desktop control."
            }

            StackLayout {
                Layout.fillWidth: true
                Layout.fillHeight: true
                currentIndex: root.activeSection

                // 0: Paired Devices
                Kirigami.FormLayout {
                    Kirigami.Heading { text: "Paired Android Devices"; level: 3 }
                    Label { text: "Manage paired phones, battery/charging telemetry, connect/disconnect, and supported MPRIS2 media sessions." ; wrapMode: Text.WordWrap }
                    Button { text: "Open Full Control Center (404-connect-ui)" }
                }

                // 1: Connection
                Kirigami.FormLayout {
                    Kirigami.Heading { text: "Daemon & LAN Connection"; level: 3 }
                    Label { text: "Service: org._404OS.Connect (/org/404OS/Connect)"; wrapMode: Text.WordWrap }
                    Label { text: "Transports: UDP 40404 discovery • TCP 40405 mTLS 1.3 control • 404B binary transfer stream"; wrapMode: Text.WordWrap }
                }

                // 2: Clipboard
                Kirigami.FormLayout {
                    Kirigami.Heading { text: "Universal Clipboard"; level: 3 }
                    CheckBox { text: "Enable Universal Clipboard sync"; checked: true }
                    Label { text: "Sensitive hints (x-kde-passwordManagerHint, tokens, private keys) are automatically excluded." ; wrapMode: Text.WordWrap }
                }

                // 3: File Transfer
                Kirigami.FormLayout {
                    Kirigami.Heading { text: "Wireless File Transfer"; level: 3 }
                    CheckBox { text: "Enable wireless file transfers (SHA-256 verified)"; checked: true }
                    Label { text: "Right-click files in Dolphin → Send to 404 Connect Device." ; wrapMode: Text.WordWrap }
                }

                // 4: Notifications
                Kirigami.FormLayout {
                    Kirigami.Heading { text: "Android Notifications"; level: 3 }
                    CheckBox { text: "Bridge notifications to KDE Plasma notification center"; checked: true }
                    CheckBox { text: "Synchronize notification dismissals back to Android"; checked: true }
                }

                // 5: Privacy & Security
                Kirigami.FormLayout {
                    Kirigami.Heading { text: "Privacy & Security"; level: 3 }
                    Label { text: "All peer links require mutual TLS 1.3 pinning, path canonicalization, and per-feature permissions."; wrapMode: Text.WordWrap }
                }

                // 6: About
                Kirigami.FormLayout {
                    Kirigami.Heading { text: "About 404 Connect"; level: 3 }
                    Label { text: "Version 0.4.0 — Phase 4 KDE Plasma 6 & 404OS Native Integration"; wrapMode: Text.WordWrap }
                    Label { text: "Portable across Debian/Kali Linux (.deb) and 404OS / Arch Linux (PKGBUILD)."; wrapMode: Text.WordWrap }
                }
            }
        }
    }
}
