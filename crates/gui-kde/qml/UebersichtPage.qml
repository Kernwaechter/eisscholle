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

    title: "Übersicht"

    actions: [
        Kirigami.Action {
            text: "Aktualisieren"
            icon.name: "view-refresh"
            shortcut: StandardKey.Refresh
            enabled: !controller.status_loading
            onTriggered: controller.refresh_status()
        }
    ]

    FormCard.FormHeader {
        title: "Sicherungsstatus"
    }

    FormCard.FormCard {
        // Ladezustand
        Kirigami.LoadingPlaceholder {
            visible: controller.status_loading && controller.status_state === ""
            Layout.fillWidth: true
            Layout.margins: Kirigami.Units.largeSpacing
            text: "Frage den Hintergrunddienst ab …"
        }

        // Dienst nicht erreichbar
        Kirigami.PlaceholderMessage {
            visible: controller.status_state === "dienst_fehler"
            Layout.fillWidth: true
            Layout.margins: Kirigami.Units.largeSpacing
            icon.name: "network-disconnect"
            text: "Der Hintergrunddienst antwortet nicht"
            explanation: controller.status_hint
            helpfulAction: Kirigami.Action {
                text: "Erneut versuchen"
                icon.name: "view-refresh"
                onTriggered: controller.refresh_status()
            }
        }

        // Noch kein Ziel eingerichtet
        Kirigami.PlaceholderMessage {
            visible: controller.status_state === "kein_ziel"
            Layout.fillWidth: true
            Layout.margins: Kirigami.Units.largeSpacing
            icon.name: "drive-harddisk-usb"
            text: "Noch keine Sicherung eingerichtet"
            explanation: "Stecke eine externe Platte ein und richte die Sicherung einmal ein. Danach läuft alles von selbst."
            helpfulAction: Kirigami.Action {
                text: "Sicherung einrichten"
                icon.name: "configure"
                onTriggered: appWindow.openPage("einstellungen", "EinstellungenPage.qml")
            }
        }

        // Bereit oder nicht bereit (Platte abgesteckt)
        FormCard.FormTextDelegate {
            visible: controller.status_state === "bereit" || controller.status_state === "nicht_bereit"
            text: controller.status_state === "bereit"
                ? "Sicherungsplatte angeschlossen"
                : "Sicherungsplatte nicht eingesteckt"
            description: controller.status_state === "bereit"
                ? "Alles bereit für die nächste Sicherung."
                : "Das ist ganz normal. Sobald du die Platte wieder ansteckst, sichert Eisscholle automatisch."
            leading: Kirigami.Icon {
                source: controller.status_state === "bereit" ? "dialog-ok-apply" : "drive-harddisk-usb"
                color: controller.status_state === "bereit"
                    ? Kirigami.Theme.positiveTextColor
                    : Kirigami.Theme.disabledTextColor
                implicitWidth: Kirigami.Units.iconSizes.medium
                implicitHeight: Kirigami.Units.iconSizes.medium
            }
        }

        FormCard.FormDelegateSeparator {
            visible: controller.status_state === "bereit" || controller.status_state === "nicht_bereit"
        }

        FormCard.FormTextDelegate {
            visible: controller.status_state === "bereit" || controller.status_state === "nicht_bereit"
            text: "Sicherungsziel"
            description: controller.status_drive_name.length > 0 ? controller.status_drive_name : "Unbekannt"
        }

        FormCard.FormDelegateSeparator {
            visible: controller.status_state === "bereit" || controller.status_state === "nicht_bereit"
        }

        FormCard.FormTextDelegate {
            visible: controller.status_state === "bereit" || controller.status_state === "nicht_bereit"
            text: "Letzte Sicherung"
            description: controller.status_last_time.length > 0 ? controller.status_last_time : "Noch keine Sicherung vorhanden"
        }

        FormCard.FormDelegateSeparator {
            visible: controller.status_state === "bereit" || controller.status_state === "nicht_bereit"
        }

        FormCard.FormTextDelegate {
            visible: controller.status_state === "bereit" || controller.status_state === "nicht_bereit"
            text: "Gesicherte Versionen"
            description: controller.status_version_count + (controller.status_version_count === 1 ? " Version" : " Versionen")
        }

        FormCard.FormDelegateSeparator {
            visible: controller.status_state === "bereit"
        }

        FormCard.FormButtonDelegate {
            visible: controller.status_state === "bereit"
            text: controller.backup_running ? "Sicherung läuft …" : "Jetzt sichern"
            description: "Sichert dein Zuhause sofort auf die angeschlossene Platte."
            icon.name: "document-save"
            enabled: !controller.backup_running
            onClicked: controller.backup_now()
        }
    }

    Kirigami.InlineMessage {
        visible: controller.status_state === "fehler"
        Layout.fillWidth: true
        Layout.maximumWidth: Kirigami.Units.gridUnit * 35
        Layout.alignment: Qt.AlignHCenter
        Layout.topMargin: Kirigami.Units.largeSpacing
        type: Kirigami.MessageType.Error
        text: controller.status_hint.length > 0 ? controller.status_hint : "Unbekannter Fehler beim Sicherungsstatus."
    }

    Kirigami.InlineMessage {
        visible: controller.backup_message.length > 0
        Layout.fillWidth: true
        Layout.maximumWidth: Kirigami.Units.gridUnit * 35
        Layout.alignment: Qt.AlignHCenter
        Layout.topMargin: Kirigami.Units.largeSpacing
        type: controller.backup_ok ? Kirigami.MessageType.Positive : Kirigami.MessageType.Error
        text: controller.backup_message
    }
}
