// SPDX-License-Identifier: GPL-3.0-or-later

#pragma once

#include <QQmlApplicationEngine>
#include <QString>

namespace eisscholle_kde {

/// Initialisiert KDE-Integration (Breeze-Icons, QQC2-Desktop-Style,
/// KAboutData, KLocalizedContext, Wayland-Desktop-Kennung).
void init_kde_application();

/// Bindet KLocalizedContext und optionale Startdatei an die QML-Engine.
void setup_qml_engine(QQmlApplicationEngine& engine, const QString& initial_file);

/// Kopiert Text in die System-Zwischenablage (Wayland/Plasma).
void copy_to_clipboard(const QString& text);

/// Öffnet einen lokalen Ordner im Standard-Dateimanager (Dolphin).
void open_folder(const QString& path);

} // namespace eisscholle_kde
