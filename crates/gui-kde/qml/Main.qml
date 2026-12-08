// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.eisscholle.Eisscholle

Kirigami.ApplicationWindow {
    id: root

    title: "Eisscholle"
    width: 1120
    height: 720
    minimumWidth: 900
    minimumHeight: 600

    // Eisscholle-Farbpalette (abgestimmt auf die Landingpage, hell & dunkel passend zu Plasma)
    readonly property bool isDark: palette.window.hslLightness < 0.5
    Kirigami.Theme.inherit: false
    Kirigami.Theme.backgroundColor: isDark ? "#07141d" : "#f3f8fb"
    Kirigami.Theme.alternateBackgroundColor: isDark ? "#0b2230" : "#e6f0f6"
    Kirigami.Theme.highlightColor: isDark ? "#2f8fc7" : "#1b6a9a"
    Kirigami.Theme.highlightedTextColor: "#ffffff"
    Kirigami.Theme.focusColor: isDark ? "#7cc4e8" : "#1b6a9a"
    Kirigami.Theme.hoverColor: isDark ? "#0f3a52" : "#d3e6f1"
    Kirigami.Theme.textColor: isDark ? "#e8f3f9" : "#10202a"
    Kirigami.Theme.disabledTextColor: isDark ? "#9db6c4" : "#4a5f6c"
    Kirigami.Theme.linkColor: isDark ? "#7cc4e8" : "#14557d"
    Kirigami.Theme.positiveTextColor: isDark ? "#4fd1a1" : "#1f7a55"
    Kirigami.Theme.neutralTextColor: isDark ? "#ffd479" : "#8a5a00"
    Kirigami.Theme.negativeTextColor: isDark ? "#ff7b89" : "#b82535"

    property string currentPageId: "uebersicht"

    EisscholleController {
        id: controller
    }

    function openPage(pageId, qmlFile) {
        currentPageId = pageId;
        pageStack.clear();
        pageStack.push(Qt.resolvedUrl(qmlFile), { controller: controller, appWindow: root });
    }

    function notifyCopied() {
        showPassiveNotification("In die Zwischenablage kopiert", "short");
    }

    Component.onCompleted: {
        controller.initialize(initialTimelineFile);
        if (initialTimelineFile && initialTimelineFile.length > 0) {
            openPage("zeitleiste", "ZeitleistePage.qml");
        } else {
            openPage("uebersicht", "UebersichtPage.qml");
        }
    }

    globalDrawer: Kirigami.GlobalDrawer {
        id: drawer
        isMenu: false
        collapsible: true
        modal: !root.wideScreen

        Kirigami.Theme.inherit: false
        Kirigami.Theme.backgroundColor: root.isDark ? "#0b2230" : "#e6f0f6"
        Kirigami.Theme.alternateBackgroundColor: root.isDark ? "#0f3a52" : "#d3e6f1"
        Kirigami.Theme.highlightColor: root.isDark ? "#2f8fc7" : "#1b6a9a"
        Kirigami.Theme.textColor: root.isDark ? "#e8f3f9" : "#10202a"
        Kirigami.Theme.disabledTextColor: root.isDark ? "#9db6c4" : "#4a5f6c"

        header: ColumnLayout {
            Layout.fillWidth: true
            spacing: Kirigami.Units.smallSpacing

            RowLayout {
                Layout.fillWidth: true
                Layout.margins: Kirigami.Units.largeSpacing
                spacing: Kirigami.Units.mediumSpacing

                Kirigami.Icon {
                    source: "qrc:/icons/eisscholle.svg"
                    implicitWidth: Kirigami.Units.iconSizes.medium
                    implicitHeight: Kirigami.Units.iconSizes.medium
                }

                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 0

                    Kirigami.Heading {
                        level: 3
                        text: "Eisscholle"
                        elide: Text.ElideRight
                        Layout.fillWidth: true
                    }

                    Controls.Label {
                        text: "Einfache Sicherung"
                        font: Kirigami.Theme.smallFont
                        opacity: 0.72
                        elide: Text.ElideRight
                        Layout.fillWidth: true
                    }
                }
            }

            Kirigami.Separator {
                Layout.fillWidth: true
            }
        }

        actions: [
            Kirigami.Action {
                text: "Übersicht"
                icon.name: "security-high"
                checkable: true
                checked: root.currentPageId === "uebersicht" && pageStack.layers.depth <= 1
                onTriggered: root.openPage("uebersicht", "UebersichtPage.qml")
            },
            Kirigami.Action {
                text: "Zeitleiste"
                icon.name: "document-open-recent"
                checkable: true
                checked: root.currentPageId === "zeitleiste" && pageStack.layers.depth <= 1
                onTriggered: root.openPage("zeitleiste", "ZeitleistePage.qml")
            },
            Kirigami.Action {
                text: "Wiederherstellen"
                icon.name: "edit-undo"
                checkable: true
                checked: root.currentPageId === "wiederherstellen" && pageStack.layers.depth <= 1
                onTriggered: root.openPage("wiederherstellen", "WiederherstellenPage.qml")
            },
            Kirigami.Action {
                text: "Problemreport"
                icon.name: "document-edit"
                checkable: true
                checked: root.currentPageId === "problemreport" && pageStack.layers.depth <= 1
                onTriggered: root.openPage("problemreport", "ProblemreportPage.qml")
            },
            Kirigami.Action {
                text: "Einstellungen"
                icon.name: "configure"
                checkable: true
                checked: root.currentPageId === "einstellungen" && pageStack.layers.depth <= 1
                onTriggered: root.openPage("einstellungen", "EinstellungenPage.qml")
            },
            Kirigami.Action {
                separator: true
            },
            Kirigami.Action {
                text: "Über Eisscholle"
                icon.name: "help-about"
                onTriggered: pageStack.layers.push(Qt.resolvedUrl("AboutPage.qml"))
            },
            Kirigami.Action {
                text: "Beenden"
                icon.name: "application-exit"
                shortcut: StandardKey.Quit
                onTriggered: Qt.quit()
            }
        ]

        footer: Controls.Label {
            text: "Version 0.1.0"
            font: Kirigami.Theme.smallFont
            opacity: 0.6
            horizontalAlignment: Text.AlignLeft
            padding: Kirigami.Units.largeSpacing
        }
    }

    contextDrawer: Kirigami.ContextDrawer {
        id: contextDrawer
    }
}
