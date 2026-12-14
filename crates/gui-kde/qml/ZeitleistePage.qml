// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Dialogs
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.kirigamiaddons.formcard as FormCard

FormCard.FormCardPage {
    id: page

    required property var controller
    required property var appWindow

    title: "Zeitleiste"

    property var versions: {
        try {
            return JSON.parse(controller.timeline_versions_json);
        } catch (e) {
            return [];
        }
    }

    actions: [
        Kirigami.Action {
            text: "Datei wählen"
            icon.name: "document-open"
            onTriggered: fileDialog.open()
        },
        Kirigami.Action {
            text: "Aktualisieren"
            icon.name: "view-refresh"
            enabled: controller.timeline_file.length > 0 && !controller.timeline_loading
            onTriggered: controller.load_timeline(controller.timeline_file)
        }
    ]

    FileDialog {
        id: fileDialog
        title: "Datei für die Zeitleiste wählen"
        onAccepted: {
            let localPath = selectedFile.toString().replace(/^file:\/\//, "");
            controller.load_timeline(decodeURIComponent(localPath));
        }
    }

    FormCard.FormHeader {
        visible: controller.timeline_file.length > 0
        title: "Gewählte Datei"
    }

    FormCard.FormCard {
        visible: controller.timeline_file.length > 0

        FormCard.FormTextDelegate {
            text: "Pfad"
            description: controller.timeline_file
            leading: Kirigami.Icon {
                source: "text-x-generic"
                implicitWidth: Kirigami.Units.iconSizes.medium
                implicitHeight: Kirigami.Units.iconSizes.medium
            }
        }
    }

    Kirigami.InlineMessage {
        visible: controller.timeline_restored_path.length > 0
        Layout.fillWidth: true
        Layout.maximumWidth: Kirigami.Units.gridUnit * 35
        Layout.alignment: Qt.AlignHCenter
        Layout.topMargin: Kirigami.Units.largeSpacing
        type: Kirigami.MessageType.Positive
        text: "Kopie abgelegt unter: " + controller.timeline_restored_path
        actions: [
            Kirigami.Action {
                text: "Ordner öffnen"
                icon.name: "folder-open"
                onTriggered: controller.open_parent_folder(controller.timeline_restored_path)
            }
        ]
    }

    Kirigami.InlineMessage {
        visible: controller.timeline_error.length > 0
        Layout.fillWidth: true
        Layout.maximumWidth: Kirigami.Units.gridUnit * 35
        Layout.alignment: Qt.AlignHCenter
        Layout.topMargin: Kirigami.Units.largeSpacing
        type: Kirigami.MessageType.Warning
        text: controller.timeline_error
    }

    Kirigami.PlaceholderMessage {
        visible: controller.timeline_file.length === 0
        Layout.fillWidth: true
        Layout.topMargin: Kirigami.Units.gridUnit * 4
        icon.name: "document-open-recent"
        text: "Keine Datei gewählt"
        explanation: "Wähle hier eine Datei aus oder klicke in Dolphin mit rechts auf eine Datei → „Eisscholle“ → „Frühere Versionen anzeigen“."
        helpfulAction: Kirigami.Action {
            text: "Datei wählen …"
            icon.name: "document-open"
            onTriggered: fileDialog.open()
        }
    }

    Kirigami.LoadingPlaceholder {
        visible: controller.timeline_loading
        Layout.fillWidth: true
        Layout.topMargin: Kirigami.Units.gridUnit * 2
        text: "Suche frühere Versionen …"
    }

    FormCard.FormHeader {
        visible: versions.length > 0 && !controller.timeline_loading
        title: "Gesicherte Fassungen (neueste zuerst)"
    }

    FormCard.FormCard {
        visible: versions.length > 0 && !controller.timeline_loading

        Repeater {
            model: page.versions
            delegate: ColumnLayout {
                required property var modelData
                required property int index
                Layout.fillWidth: true
                spacing: 0

                FormCard.FormDelegateSeparator {
                    visible: index > 0
                }

                FormCard.FormTextDelegate {
                    text: "Gesichert am " + modelData.sicherungszeit
                    description: "Geändert: " + modelData.aenderungszeit + " · Größe: " + modelData.groesse
                    trailing: Controls.Button {
                        text: controller.timeline_restoring ? "Hole …" : "Als Kopie zurückholen"
                        icon.name: "document-save-as"
                        enabled: !controller.timeline_restoring
                        onClicked: controller.restore_file_version(modelData.id)
                    }
                }
            }
        }
    }

    FormCard.FormSectionText {
        visible: versions.length > 0
        text: "Zurückgeholte Fassungen werden immer als Kopie neben das Original gelegt. Bestehende Dateien werden nie überschrieben."
    }
}
