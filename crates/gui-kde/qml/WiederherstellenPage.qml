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

    title: "Wiederherstellen"

    property string selectedUuid: ""

    property var drives: {
        try {
            return JSON.parse(controller.restore_drives_json);
        } catch (e) {
            return [];
        }
    }

    actions: [
        Kirigami.Action {
            text: "Zurücksetzen"
            icon.name: "edit-clear"
            onTriggered: {
                page.selectedUuid = "";
                keyField.text = "";
                controller.reset_restore();
            }
        }
    ]

    Kirigami.InlineMessage {
        visible: controller.restore_error.length > 0
        Layout.fillWidth: true
        Layout.maximumWidth: Kirigami.Units.gridUnit * 35
        Layout.alignment: Qt.AlignHCenter
        Layout.topMargin: Kirigami.Units.largeSpacing
        type: Kirigami.MessageType.Error
        text: controller.restore_error
    }

    FormCard.FormHeader {
        title: "1. Datenträger und Schlüssel"
    }

    FormCard.FormCard {
        FormCard.FormButtonDelegate {
            text: controller.restore_drives_loading ? "Suche Datenträger …" : "Datenträger suchen"
            description: "Sucht nach eingesteckten externen Platten mit einer Sicherung."
            icon.name: "drive-harddisk-usb"
            enabled: !controller.restore_drives_loading && !controller.restore_connecting && !controller.restore_running
            onClicked: {
                page.selectedUuid = "";
                controller.search_restore_drives();
            }
        }

        Repeater {
            model: page.drives
            delegate: ColumnLayout {
                required property var modelData
                Layout.fillWidth: true
                spacing: 0

                FormCard.FormDelegateSeparator {}

                FormCard.FormRadioDelegate {
                    text: modelData.name + " (" + modelData.groesse + ")"
                    description: modelData.gerat + " · " + modelData.dateisystem + (modelData.einhaengepunkt ? " · " + modelData.einhaengepunkt : "")
                    checked: page.selectedUuid === modelData.uuid
                    onClicked: page.selectedUuid = modelData.uuid
                }
            }
        }

        FormCard.FormDelegateSeparator {
            visible: page.drives.length > 0
        }

        FormCard.FormTextFieldDelegate {
            id: keyField
            visible: page.drives.length > 0
            label: "Wiederherstellungsschlüssel (auf neuem Gerät)"
            placeholderText: "Leer lassen, falls der Schlüssel im Schlüsselbund liegt"
            echoMode: TextInput.Password
        }

        FormCard.FormDelegateSeparator {
            visible: page.drives.length > 0
        }

        FormCard.FormButtonDelegate {
            visible: page.drives.length > 0
            text: controller.restore_connecting ? "Prüfe Schlüssel …" : "Verbinden"
            icon.name: "network-connect"
            enabled: page.selectedUuid.length > 0 && !controller.restore_connecting && !controller.restore_running
            onClicked: controller.connect_restore_drive(page.selectedUuid, keyField.text)
        }
    }

    FormCard.FormHeader {
        visible: controller.restore_connected
        title: "2. Zuhause zurückholen"
    }

    FormCard.FormCard {
        visible: controller.restore_connected

        FormCard.FormTextDelegate {
            text: "Sicherung verbunden"
            description: controller.restore_version_count + " gesicherte Versionen gefunden."
            leading: Kirigami.Icon {
                source: "dialog-ok-apply"
                color: Kirigami.Theme.positiveTextColor
                implicitWidth: Kirigami.Units.iconSizes.medium
                implicitHeight: Kirigami.Units.iconSizes.medium
            }
        }

        FormCard.FormDelegateSeparator {}

        FormCard.FormTextFieldDelegate {
            id: targetField
            label: "Zielordner (es wird immer ein neuer Ordner angelegt)"
            text: controller.restore_target_dir
        }

        FormCard.FormDelegateSeparator {}

        FormCard.FormButtonDelegate {
            text: controller.restore_running ? "Hole Zuhause zurück …" : "Neueste Version zurückholen"
            icon.name: "edit-undo"
            enabled: targetField.text.length > 0 && !controller.restore_running
            onClicked: controller.restore_home(targetField.text)
        }
    }

    FormCard.FormHeader {
        visible: controller.restore_done_dir.length > 0
        title: "3. Abschluss"
    }

    FormCard.FormCard {
        visible: controller.restore_done_dir.length > 0

        FormCard.FormTextDelegate {
            text: "Wiederherstellung abgeschlossen"
            description: "Ordner: " + controller.restore_done_dir
            leading: Kirigami.Icon {
                source: "dialog-ok-apply"
                color: Kirigami.Theme.positiveTextColor
                implicitWidth: Kirigami.Units.iconSizes.medium
                implicitHeight: Kirigami.Units.iconSizes.medium
            }
        }

        FormCard.FormDelegateSeparator {}

        FormCard.FormButtonDelegate {
            text: "Ordner in Dolphin öffnen"
            icon.name: "folder-open"
            onClicked: controller.open_path(controller.restore_done_dir)
        }

        FormCard.FormDelegateSeparator {}

        FormCard.FormTextDelegate {
            text: "Gesicherte Programmliste einspielen (optional im Terminal)"
            description: controller.restore_install_cmd
        }

        FormCard.FormDelegateSeparator {}

        FormCard.FormButtonDelegate {
            text: "Installationsbefehl kopieren"
            icon.name: "edit-copy"
            onClicked: {
                controller.copy_text(controller.restore_install_cmd);
                appWindow.notifyCopied();
            }
        }
    }

    FormCard.FormSectionText {
        text: "Eisscholle schreibt bei der Wiederherstellung niemals direkt in dein laufendes Zuhause. So kannst du Einstellungen und Dateien in Ruhe prüfen."
    }
}
