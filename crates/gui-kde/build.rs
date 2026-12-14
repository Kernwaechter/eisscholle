// SPDX-License-Identifier: GPL-3.0-or-later
//! Build-Skript für `eisscholle-gui-kde`: kompiliert QML-Modul, QRC-Ressourcen,
//! die `cxx-qt`-Brücke und die KDE-Frameworks-Integration.

use cxx_qt_build::{CxxQtBuilder, QmlModule};

fn main() {
    println!("cargo:rustc-link-lib=KF6CoreAddons");
    println!("cargo:rustc-link-lib=KF6I18n");
    println!("cargo:rustc-link-lib=KF6I18nQml");
    println!("cargo:rustc-link-lib=KF6IconThemes");

    cc::Build::new()
        .cpp(true)
        .std("c++17")
        .include("cpp")
        .include("/usr/include/KF6/KCoreAddons")
        .include("/usr/include/KF6/KI18n")
        .include("/usr/include/KF6/KI18nQml")
        .include("/usr/include/KF6/KIconThemes")
        .include("/usr/include/x86_64-linux-gnu/qt6")
        .include("/usr/include/x86_64-linux-gnu/qt6/QtCore")
        .include("/usr/include/x86_64-linux-gnu/qt6/QtGui")
        .include("/usr/include/x86_64-linux-gnu/qt6/QtQml")
        .include("/usr/include/x86_64-linux-gnu/qt6/QtQmlIntegration")
        .include("/usr/include/x86_64-linux-gnu/qt6/QtQuickControls2")
        .file("cpp/kde_integration.cpp")
        .compile("eisscholle_kde_integration");

    CxxQtBuilder::new_qml_module(
        QmlModule::new("org.eisscholle.Eisscholle")
            .depend("QtQuick")
            .depend("QtQuick.Controls")
            .depend("QtQuick.Layouts")
            .depend("QtQuick.Dialogs")
            .depend("org.kde.kirigami")
            .depend("org.kde.kirigamiaddons.formcard")
            .qml_files([
                "qml/Main.qml",
                "qml/UebersichtPage.qml",
                "qml/ZeitleistePage.qml",
                "qml/WiederherstellenPage.qml",
                "qml/ProblemreportPage.qml",
                "qml/EinstellungenPage.qml",
                "qml/AboutPage.qml",
            ]),
    )
    .qt_module("QuickControls2")
    .qt_module("Svg")
    .include_dir("cpp")
    .qrc("qml/resources.qrc")
    .file("src/bridge.rs")
    .build();
}
