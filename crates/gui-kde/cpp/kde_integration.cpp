// SPDX-License-Identifier: GPL-3.0-or-later

#include "kde_integration.h"

#include <KAboutData>
#include <KIconTheme>
#include <KLocalizedQmlContext>
#include <KLocalizedString>
#include <QClipboard>
#include <QDesktopServices>
#include <QGuiApplication>
#include <QIcon>
#include <QQmlContext>
#include <QQuickStyle>
#include <QUrl>

namespace eisscholle_kde {

void init_kde_application() {
    // Breeze-Icons unter Wayland und Plasma zuverlässig initialisieren.
    KIconTheme::initTheme();

    // Wenn der Nutzer keinen eigenen Stil gesetzt hat, Breeze (qqc2-desktop-style) nutzen.
    if (qEnvironmentVariableIsEmpty("QT_QUICK_CONTROLS_STYLE")) {
        QQuickStyle::setStyle(QStringLiteral("org.kde.desktop"));
    }

    QGuiApplication::setApplicationName(QStringLiteral("eisscholle"));
    QGuiApplication::setApplicationDisplayName(QStringLiteral("Eisscholle"));
    QGuiApplication::setApplicationVersion(QStringLiteral("0.1.0"));
    QGuiApplication::setOrganizationDomain(QStringLiteral("eisscholle.rust-werkstatt.de"));
    // Ordnet das Wayland-Fenster dem gemeinsamen Startmenü-Eintrag eisscholle.desktop zu.
    QGuiApplication::setDesktopFileName(QStringLiteral("eisscholle"));
    QGuiApplication::setWindowIcon(
        QIcon::fromTheme(QStringLiteral("eisscholle"),
                         QIcon(QStringLiteral(":/icons/eisscholle.svg"))));

    KLocalizedString::setApplicationDomain(QByteArrayLiteral("eisscholle"));

    KAboutData aboutData(
        QStringLiteral("eisscholle"),
        QStringLiteral("Eisscholle"),
        QStringLiteral("0.1.0"),
        QStringLiteral("Einfache Sicherung mit früheren Versionen für KDE Plasma"),
        KAboutLicense::GPL_V3,
        QStringLiteral("© Eisscholle-Mitwirkende"),
        QStringLiteral("Platte anstecken, Frage beantworten, fertig. Nichts wird ohne dein Wissen gesendet."),
        QStringLiteral("https://eisscholle.rust-werkstatt.de"));
    aboutData.setDesktopFileName(QStringLiteral("eisscholle"));
    KAboutData::setApplicationData(aboutData);
}

void setup_qml_engine(QQmlApplicationEngine& engine, const QString& initial_file) {
    engine.rootContext()->setContextObject(new KLocalizedQmlContext(&engine));
    engine.rootContext()->setContextProperty(QStringLiteral("initialTimelineFile"), initial_file);
}

void copy_to_clipboard(const QString& text) {
    if (QClipboard* clipboard = QGuiApplication::clipboard()) {
        clipboard->setText(text);
    }
}

void open_folder(const QString& path) {
    if (!path.isEmpty()) {
        QDesktopServices::openUrl(QUrl::fromLocalFile(path));
    }
}

} // namespace eisscholle_kde
