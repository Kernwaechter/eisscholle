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

    title: "Einstellungen"

    property string selectedSetupUuid: ""

    property var setupDrives: {
        try {
            return JSON.parse(controller.setup_drives_json);
        } catch (e) {
            return [];
        }
    }

    property var checks: {
        try {
            return JSON.parse(controller.checks_json);
        } catch (e) {
            return [];
        }
    }

    actions: [
        Kirigami.Action {
            text: "Systemprüfung wiederholen"
            icon.name: "view-refresh"
            onTriggered: controller.refresh_checks()
        }
    ]

    FormCard.FormHeader {
        title: "Sicherung einrichten"
    }

    FormCard.FormCard {
        Kirigami.InlineMessage {
            visible: controller.setup_error.length > 0
            Layout.fillWidth: true
            Layout.margins: Kirigami.Units.largeSpacing
            type: Kirigami.MessageType.Error
            text: controller.setup_error
        }

        // Schritt 1: Datenträger suchen & wählen
        FormCard.FormButtonDelegate {
            visible: controller.setup_recovery_key.length === 0 && !controller.setup_done
            text: controller.setup_drives_loading ? "Suche Datenträger …" : "Datenträger suchen"
            description: "Stecke eine externe Festplatte oder SSD ein, auf der dein Zuhause gesichert werden soll."
            icon.name: "drive-harddisk-usb"
            enabled: !controller.setup_drives_loading && !controller.setup_running
            onClicked: {
                page.selectedSetupUuid = "";
                controller.search_setup_drives();
            }
        }

        Repeater {
            model: controller.setup_recovery_key.length === 0 && !controller.setup_done ? page.setupDrives : []
            delegate: ColumnLayout {
                required property var modelData
                Layout.fillWidth: true
                spacing: 0

                FormCard.FormDelegateSeparator {}

                FormCard.FormRadioDelegate {
                    text: modelData.name + " (" + modelData.groesse + ")"
                    description: modelData.gerat + " · " + modelData.dateisystem + (modelData.einhaengepunkt ? " · " + modelData.einhaengepunkt : "")
                    checked: page.selectedSetupUuid === modelData.uuid
                    onClicked: page.selectedSetupUuid = modelData.uuid
                }
            }
        }

        FormCard.FormDelegateSeparator {
            visible: page.setupDrives.length > 0 && controller.setup_recovery_key.length === 0 && !controller.setup_done
        }

        FormCard.FormButtonDelegate {
            visible: page.setupDrives.length > 0 && controller.setup_recovery_key.length === 0 && !controller.setup_done
            text: controller.setup_running ? "Richte Sicherung ein …" : "Sicherung auf gewählter Platte einrichten"
            icon.name: "dialog-ok-apply"
            enabled: page.selectedSetupUuid.length > 0 && !controller.setup_running
            onClicked: controller.setup_backup(page.selectedSetupUuid)
        }

        // Schritt 2: Wiederherstellungsschlüssel einmalig anzeigen
        Kirigami.InlineMessage {
            visible: controller.setup_recovery_key.length > 0
            Layout.fillWidth: true
            Layout.margins: Kirigami.Units.largeSpacing
            type: Kirigami.MessageType.Warning
            text: "Wichtig: Dieser Wiederherstellungsschlüssel wird nur einmal angezeigt. Ohne ihn ist die Sicherung auf einem neuen Rechner nicht lesbar."
        }

        FormCard.FormTextDelegate {
            visible: controller.setup_recovery_key.length > 0
            text: "Dein Wiederherstellungsschlüssel"
            description: controller.setup_recovery_key
        }

        FormCard.FormDelegateSeparator {
            visible: controller.setup_recovery_key.length > 0
        }

        FormCard.FormButtonDelegate {
            visible: controller.setup_recovery_key.length > 0
            text: "Schlüssel in Zwischenablage kopieren"
            icon.name: "edit-copy"
            onClicked: {
                controller.copy_text(controller.setup_recovery_key);
                appWindow.notifyCopied();
            }
        }

        FormCard.FormDelegateSeparator {
            visible: controller.setup_recovery_key.length > 0
        }

        FormCard.FormCheckDelegate {
            id: keyConfirmedCheck
            visible: controller.setup_recovery_key.length > 0
            text: "Ich habe den Wiederherstellungsschlüssel sicher notiert"
        }

        FormCard.FormDelegateSeparator {
            visible: controller.setup_recovery_key.length > 0
        }

        FormCard.FormButtonDelegate {
            visible: controller.setup_recovery_key.length > 0
            text: "Einrichtung abschließen"
            icon.name: "dialog-ok-apply"
            enabled: keyConfirmedCheck.checked
            onClicked: {
                keyConfirmedCheck.checked = false;
                controller.finish_setup();
            }
        }

        // Schritt 3: Abgeschlossen
        FormCard.FormTextDelegate {
            visible: controller.setup_done
            text: "Sicherung ist eingerichtet"
            description: "Der Schlüssel wurde aus dem Speicher der Oberfläche entfernt. Du kannst jetzt auf der Übersicht sichern."
            leading: Kirigami.Icon {
                source: "dialog-ok-apply"
                color: Kirigami.Theme.positiveTextColor
                implicitWidth: Kirigami.Units.iconSizes.medium
                implicitHeight: Kirigami.Units.iconSizes.medium
            }
        }

        FormCard.FormDelegateSeparator {
            visible: controller.setup_done
        }

        FormCard.FormButtonDelegate {
            visible: controller.setup_done
            text: "Anderen Datenträger einrichten"
            icon.name: "view-refresh"
            onClicked: {
                page.selectedSetupUuid = "";
                controller.reset_setup();
            }
        }
    }

    FormCard.FormHeader {
        title: "Systemprüfung"
    }

    Kirigami.InlineMessage {
        visible: controller.checks_daemon_notice.length > 0
        Layout.fillWidth: true
        Layout.maximumWidth: Kirigami.Units.gridUnit * 35
        Layout.alignment: Qt.AlignHCenter
        Layout.bottomMargin: Kirigami.Units.smallSpacing
        type: Kirigami.MessageType.Information
        text: controller.checks_daemon_notice
    }

    Kirigami.InlineMessage {
        visible: controller.install_message.length > 0
        Layout.fillWidth: true
        Layout.maximumWidth: Kirigami.Units.gridUnit * 35
        Layout.alignment: Qt.AlignHCenter
        Layout.bottomMargin: Kirigami.Units.smallSpacing
        type: controller.install_ok ? Kirigami.MessageType.Positive : Kirigami.MessageType.Error
        text: controller.install_message
    }

    FormCard.FormCard {
        Repeater {
            model: page.checks
            delegate: ColumnLayout {
                required property var modelData
                required property int index
                Layout.fillWidth: true
                spacing: 0

                FormCard.FormDelegateSeparator {
                    visible: index > 0
                }

                FormCard.FormTextDelegate {
                    text: modelData.name
                    description: modelData.ok
                        ? "Gefunden: " + modelData.pfad
                        : "Fehlt — Terminal: " + modelData.befehl
                    leading: Kirigami.Icon {
                        source: modelData.ok ? "dialog-ok-apply" : "dialog-warning"
                        color: modelData.ok
                            ? Kirigami.Theme.positiveTextColor
                            : Kirigami.Theme.neutralTextColor
                        implicitWidth: Kirigami.Units.iconSizes.medium
                        implicitHeight: Kirigami.Units.iconSizes.medium
                    }
                    trailing: RowLayout {
                        spacing: Kirigami.Units.smallSpacing

                        Rectangle {
                            radius: height / 2
                            color: modelData.ok
                                ? (appWindow.isDark ? "#143d32" : "#e3f5ec")
                                : (appWindow.isDark ? "#3b2c0a" : "#fff3dc")
                            implicitWidth: badgeLabel.implicitWidth + Kirigami.Units.largeSpacing * 1.4
                            implicitHeight: badgeLabel.implicitHeight + Kirigami.Units.smallSpacing * 1.4

                            Controls.Label {
                                id: badgeLabel
                                anchors.centerIn: parent
                                text: modelData.ok ? "in Ordnung" : "fehlt"
                                font: Kirigami.Theme.smallFont
                                color: modelData.ok
                                    ? Kirigami.Theme.positiveTextColor
                                    : Kirigami.Theme.neutralTextColor
                            }
                        }

                        Controls.Button {
                            visible: !modelData.ok
                            highlighted: true
                            text: controller.installing_id === modelData.kennung ? "Installiere …" : "Installieren"
                            icon.name: "download"
                            enabled: controller.installing_id.length === 0
                            onClicked: controller.install_package(modelData.kennung)
                        }

                        Controls.ToolButton {
                            visible: !modelData.ok
                            icon.name: "edit-copy"
                            Controls.ToolTip.visible: hovered
                            Controls.ToolTip.text: "Befehl kopieren"
                            onClicked: {
                                controller.copy_text(modelData.befehl);
                                appWindow.notifyCopied();
                            }
                        }
                    }
                }
            }
        }
    }

    FormCard.FormHeader {
        title: "Start & Oberfläche"
    }

    Kirigami.InlineMessage {
        visible: controller.ui_settings_error.length > 0
        Layout.fillWidth: true
        Layout.maximumWidth: Kirigami.Units.gridUnit * 35
        Layout.alignment: Qt.AlignHCenter
        Layout.bottomMargin: Kirigami.Units.smallSpacing
        type: Kirigami.MessageType.Error
        text: controller.ui_settings_error
    }

    FormCard.FormCard {
        FormCard.FormSwitchDelegate {
            text: "Beim Anmelden automatisch starten"
            description: "Legt einen Eintrag im XDG-Autostart an, damit Eisscholle nach dem Login bereitsteht."
            checked: controller.autostart_enabled
            onToggled: controller.update_autostart(checked)
        }

        FormCard.FormDelegateSeparator {}

        FormCard.FormRadioDelegate {
            text: "Automatisch (KDE Plasma → KDE, sonst COSMIC)"
            description: "Empfohlen: Wählt passend zur aktuellen Desktop-Sitzung."
            checked: controller.preferred_ui === "auto"
            onClicked: controller.update_preferred_ui("auto")
        }

        FormCard.FormDelegateSeparator {}

        FormCard.FormRadioDelegate {
            text: "KDE Plasma (Kirigami)"
            description: "Startet immer die native Qt6-/Kirigami-Oberfläche."
            checked: controller.preferred_ui === "kde"
            onClicked: controller.update_preferred_ui("kde")
        }

        FormCard.FormDelegateSeparator {}

        FormCard.FormRadioDelegate {
            text: "COSMIC (libcosmic)"
            description: "Startet immer die COSMIC-App, passend zum COSMIC-Desktop."
            checked: controller.preferred_ui === "cosmic"
            onClicked: controller.update_preferred_ui("cosmic")
        }
    }

    FormCard.FormSectionText {
        text: "Die gewählte Oberfläche gilt ab dem nächsten Start über das Anwendungsmenü oder Dolphin."
    }
}
