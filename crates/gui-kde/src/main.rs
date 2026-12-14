// SPDX-License-Identifier: GPL-3.0-or-later
//! Oberfläche der Eisscholle für KDE Plasma (`eisscholle-kde`).
//!
//! Nutzt Qt6/QML mit KDE Kirigami (`org.kde.kirigami` + `FormCard`) über
//! `cxx-qt`, Breeze-Desktop-Stil, native Wayland-Integration und spricht mit
//! demselben Hintergrunddienst (`org.eisscholle.Daemon1`) wie Tray-Symbol und Kommandozeile.

mod bridge;
mod dienst;
mod format;

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QString, QUrl};

fn main() {
    let startdatei = format::datei_aus_argumenten(std::env::args().skip(1))
        .map(|p| p.display().to_string())
        .unwrap_or_default();

    let mut app = QGuiApplication::new();
    bridge::qobject::init_kde_application();

    let mut engine = QQmlApplicationEngine::new();
    if let Some(mut engine_mut) = engine.as_mut() {
        bridge::qobject::setup_qml_engine(engine_mut.as_mut(), &QString::from(&startdatei));
        engine_mut.load(&QUrl::from(
            "qrc:/qt/qml/org/eisscholle/Eisscholle/qml/Main.qml",
        ));
    }

    if let Some(app_mut) = app.as_mut() {
        app_mut.exec();
    }
}
