// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.kirigamiaddons.formcard as FormCard

FormCard.FormCardPage {
    id: page

    required property var controller
    required property var appWindow

    title: "Problemreport"

    property var areas: {
        try {
            return JSON.parse(controller.report_areas_json);
        } catch (e) {
            return [];
        }
    }

    // Bitmaske der gewählten Bereiche (Index 0..2 standardmäßig aktiv, Index 3 Protokoll aus).
    property int selectedMask: 7

    function toggleArea(idx, checked) {
        if (checked) {
            selectedMask = selectedMask | (1 << idx);
        } else {
            selectedMask = selectedMask & ~(1 << idx);
        }
    }

    Kirigami.InlineMessage {
        visible: controller.report_error.length > 0
        Layout.fillWidth: true
        Layout.maximumWidth: Kirigami.Units.gridUnit * 35
        Layout.alignment: Qt.AlignHCenter
        Layout.topMargin: Kirigami.Units.largeSpacing
        type: Kirigami.MessageType.Error
        text: controller.report_error
    }

    Kirigami.InlineMessage {
        visible: controller.report_saved_path.length > 0
        Layout.fillWidth: true
        Layout.maximumWidth: Kirigami.Units.gridUnit * 35
        Layout.alignment: Qt.AlignHCenter
        Layout.topMargin: Kirigami.Units.largeSpacing
        type: Kirigami.MessageType.Positive
        text: "Bericht lokal gespeichert unter: " + controller.report_saved_path
        actions: [
            Kirigami.Action {
                text: "Ordner öffnen"
                icon.name: "folder-open"
                onTriggered: controller.open_parent_folder(controller.report_saved_path)
            }
        ]
    }

    FormCard.FormHeader {
        title: "1. Beschreibung & Bereiche"
    }

    FormCard.FormCard {
        FormCard.FormTextAreaDelegate {
            id: descField
            label: "Was ist passiert?"
            placeholderText: "Kurze Beschreibung (optional) …"
        }

        Repeater {
            model: page.areas
            delegate: ColumnLayout {
                required property var modelData
                Layout.fillWidth: true
                spacing: 0

                FormCard.FormDelegateSeparator {}

                FormCard.FormCheckDelegate {
                    text: modelData.titel
                    description: modelData.beschreibung
                    checked: (page.selectedMask & (1 << modelData.index)) !== 0
                    onToggled: page.toggleArea(modelData.index, checked)
                }
            }
        }

        FormCard.FormDelegateSeparator {}

        FormCard.FormButtonDelegate {
            text: controller.report_building ? "Erstelle Vorschau …" : "Geschwärzten Bericht ansehen"
            icon.name: "document-preview"
            enabled: !controller.report_building
            onClicked: controller.build_report(descField.text, page.selectedMask)
        }
    }

    FormCard.FormHeader {
        visible: controller.report_preview.length > 0
        title: "2. Vorschau (persönliche Daten geschwärzt)"
    }

    FormCard.FormCard {
        visible: controller.report_preview.length > 0

        Controls.ScrollView {
            Layout.fillWidth: true
            Layout.preferredHeight: Kirigami.Units.gridUnit * 16
            Layout.margins: Kirigami.Units.largeSpacing

            Controls.TextArea {
                readOnly: true
                text: controller.report_preview
                font.family: "monospace"
                wrapMode: TextEdit.Wrap
            }
        }

        FormCard.FormDelegateSeparator {}

        FormCard.FormButtonDelegate {
            text: "Bericht im Zuhause speichern"
            description: "Speichert eine Markdown-Datei in deinem persönlichen Ordner. Es wird nichts versendet."
            icon.name: "document-save"
            onClicked: controller.save_report(controller.report_preview)
        }
    }

    FormCard.FormSectionText {
        text: "Datenschutz: Benutzername, Rechnername, Zuhause-Pfad, IP-/MAC-Adressen, UUIDs und Schlüssel werden automatisch geschwärzt. Eisscholle sendet niemals Daten ins Internet."
    }
}
