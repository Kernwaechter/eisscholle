// SPDX-License-Identifier: GPL-3.0-or-later
//! QObject-Brücke zwischen Qt6/QML (Kirigami) und Rust (`eisscholle-core` + D-Bus).

use std::path::PathBuf;
use std::pin::Pin;
use std::thread;

use cxx_qt::Threading;
use cxx_qt_lib::QString;
use eisscholle_core::autostart;
use eisscholle_core::einstellungen::{self, Oberflaeche};
use eisscholle_core::problemreport::{Bereich, Persoenliches, bericht_bauen, sammeln};
use eisscholle_core::pruefung::{pruefe_alle, suchpfade_aus_umgebung};

use crate::{dienst, format};

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("kde_integration.h");
        include!("cxx-qt-lib/qqmlapplicationengine.h");
        include!("cxx-qt-lib/qstring.h");

        type QQmlApplicationEngine = cxx_qt_lib::QQmlApplicationEngine;
        type QString = cxx_qt_lib::QString;

        #[namespace = "eisscholle_kde"]
        fn init_kde_application();

        #[namespace = "eisscholle_kde"]
        fn setup_qml_engine(engine: Pin<&mut QQmlApplicationEngine>, initial_file: &QString);

        #[namespace = "eisscholle_kde"]
        fn copy_to_clipboard(text: &QString);

        #[namespace = "eisscholle_kde"]
        fn open_folder(path: &QString);
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        // Übersicht
        #[qproperty(bool, status_loading)]
        #[qproperty(QString, status_state)]
        #[qproperty(QString, status_drive_name)]
        #[qproperty(QString, status_last_time)]
        #[qproperty(u32, status_version_count)]
        #[qproperty(QString, status_hint)]
        #[qproperty(bool, backup_running)]
        #[qproperty(QString, backup_message)]
        #[qproperty(bool, backup_ok)]
        // Zeitleiste
        #[qproperty(QString, timeline_file)]
        #[qproperty(bool, timeline_loading)]
        #[qproperty(bool, timeline_restoring)]
        #[qproperty(QString, timeline_versions_json)]
        #[qproperty(QString, timeline_restored_path)]
        #[qproperty(QString, timeline_error)]
        // Wiederherstellen
        #[qproperty(bool, restore_drives_loading)]
        #[qproperty(QString, restore_drives_json)]
        #[qproperty(bool, restore_connecting)]
        #[qproperty(bool, restore_connected)]
        #[qproperty(u32, restore_version_count)]
        #[qproperty(bool, restore_running)]
        #[qproperty(QString, restore_target_dir)]
        #[qproperty(QString, restore_done_dir)]
        #[qproperty(QString, restore_install_cmd)]
        #[qproperty(QString, restore_error)]
        // Problemreport
        #[qproperty(QString, report_areas_json)]
        #[qproperty(bool, report_building)]
        #[qproperty(QString, report_preview)]
        #[qproperty(QString, report_saved_path)]
        #[qproperty(QString, report_error)]
        // Einstellungen & Einrichtung
        #[qproperty(QString, checks_json)]
        #[qproperty(QString, checks_daemon_notice)]
        #[qproperty(QString, installing_id)]
        #[qproperty(QString, install_message)]
        #[qproperty(bool, install_ok)]
        #[qproperty(bool, setup_drives_loading)]
        #[qproperty(QString, setup_drives_json)]
        #[qproperty(bool, setup_running)]
        #[qproperty(QString, setup_recovery_key)]
        #[qproperty(bool, setup_done)]
        #[qproperty(QString, setup_error)]
        // Start & Oberfläche
        #[qproperty(bool, autostart_enabled)]
        #[qproperty(QString, preferred_ui)]
        #[qproperty(QString, ui_settings_error)]
        type EisscholleController = super::EisscholleControllerRust;

        #[qinvokable]
        fn initialize(self: Pin<&mut EisscholleController>, initial_file: &QString);

        #[qinvokable]
        fn refresh_status(self: Pin<&mut EisscholleController>);

        #[qinvokable]
        fn backup_now(self: Pin<&mut EisscholleController>);

        #[qinvokable]
        fn load_timeline(self: Pin<&mut EisscholleController>, file_path: &QString);

        #[qinvokable]
        fn restore_file_version(self: Pin<&mut EisscholleController>, snapshot_id: &QString);

        #[qinvokable]
        fn search_restore_drives(self: Pin<&mut EisscholleController>);

        #[qinvokable]
        fn connect_restore_drive(
            self: Pin<&mut EisscholleController>,
            uuid: &QString,
            key: &QString,
        );

        #[qinvokable]
        fn restore_home(self: Pin<&mut EisscholleController>, target_dir: &QString);

        #[qinvokable]
        fn reset_restore(self: Pin<&mut EisscholleController>);

        #[qinvokable]
        fn build_report(
            self: Pin<&mut EisscholleController>,
            description: &QString,
            area_mask: u32,
        );

        #[qinvokable]
        fn save_report(self: Pin<&mut EisscholleController>, content: &QString);

        #[qinvokable]
        fn reset_report(self: Pin<&mut EisscholleController>);

        #[qinvokable]
        fn refresh_checks(self: Pin<&mut EisscholleController>);

        #[qinvokable]
        fn install_package(self: Pin<&mut EisscholleController>, id: &QString);

        #[qinvokable]
        fn search_setup_drives(self: Pin<&mut EisscholleController>);

        #[qinvokable]
        fn setup_backup(self: Pin<&mut EisscholleController>, uuid: &QString);

        #[qinvokable]
        fn finish_setup(self: Pin<&mut EisscholleController>);

        #[qinvokable]
        fn reset_setup(self: Pin<&mut EisscholleController>);

        #[qinvokable]
        fn update_autostart(self: Pin<&mut EisscholleController>, enabled: bool);

        #[qinvokable]
        fn update_preferred_ui(self: Pin<&mut EisscholleController>, ui: &QString);

        #[qinvokable]
        fn copy_text(self: &EisscholleController, text: &QString);

        #[qinvokable]
        fn open_path(self: &EisscholleController, path: &QString);

        #[qinvokable]
        fn open_parent_folder(self: &EisscholleController, file_path: &QString);
    }

    impl cxx_qt::Threading for EisscholleController {}
}

/// Rust-Zustand hinter [`qobject::EisscholleController`].
pub struct EisscholleControllerRust {
    status_loading: bool,
    status_state: QString,
    status_drive_name: QString,
    status_last_time: QString,
    status_version_count: u32,
    status_hint: QString,
    backup_running: bool,
    backup_message: QString,
    backup_ok: bool,

    timeline_file: QString,
    timeline_loading: bool,
    timeline_restoring: bool,
    timeline_versions_json: QString,
    timeline_restored_path: QString,
    timeline_error: QString,

    restore_drives_loading: bool,
    restore_drives_json: QString,
    restore_connecting: bool,
    restore_connected: bool,
    restore_version_count: u32,
    restore_running: bool,
    restore_target_dir: QString,
    restore_done_dir: QString,
    restore_install_cmd: QString,
    restore_error: QString,

    report_areas_json: QString,
    report_building: bool,
    report_preview: QString,
    report_saved_path: QString,
    report_error: QString,

    checks_json: QString,
    checks_daemon_notice: QString,
    installing_id: QString,
    install_message: QString,
    install_ok: bool,
    setup_drives_loading: bool,
    setup_drives_json: QString,
    setup_running: bool,
    setup_recovery_key: QString,
    setup_done: bool,
    setup_error: QString,
    autostart_enabled: bool,
    preferred_ui: QString,
    ui_settings_error: QString,
}

impl Default for EisscholleControllerRust {
    fn default() -> Self {
        let lokal = pruefe_alle(&suchpfade_aus_umgebung());
        let home = std::env::var("HOME").unwrap_or_else(|_| "/home".into());
        let vorschlag = format::vorschlag_ordner(&home, &eisscholle_core::zeit::heute());
        let oberflaeche = einstellungen::standard_pfad()
            .and_then(|p| einstellungen::laden(&p).ok())
            .map(|e| e.oberflaeche)
            .unwrap_or_default();

        Self {
            status_loading: false,
            status_state: QString::default(),
            status_drive_name: QString::default(),
            status_last_time: QString::default(),
            status_version_count: 0,
            status_hint: QString::default(),
            backup_running: false,
            backup_message: QString::default(),
            backup_ok: false,

            timeline_file: QString::default(),
            timeline_loading: false,
            timeline_restoring: false,
            timeline_versions_json: QString::from("[]"),
            timeline_restored_path: QString::default(),
            timeline_error: QString::default(),

            restore_drives_loading: false,
            restore_drives_json: QString::from("[]"),
            restore_connecting: false,
            restore_connected: false,
            restore_version_count: 0,
            restore_running: false,
            restore_target_dir: QString::from(&vorschlag),
            restore_done_dir: QString::default(),
            restore_install_cmd: QString::default(),
            restore_error: QString::default(),

            report_areas_json: QString::from(&format::bereiche_zu_json()),
            report_building: false,
            report_preview: QString::default(),
            report_saved_path: QString::default(),
            report_error: QString::default(),

            checks_json: QString::from(&format::pruefung_zu_json(&lokal)),
            checks_daemon_notice: QString::default(),
            installing_id: QString::default(),
            install_message: QString::default(),
            install_ok: false,
            setup_drives_loading: false,
            setup_drives_json: QString::from("[]"),
            setup_running: false,
            setup_recovery_key: QString::default(),
            setup_done: false,
            setup_error: QString::default(),
            autostart_enabled: autostart::ist_aktiv(),
            preferred_ui: QString::from(oberflaeche.kennung()),
            ui_settings_error: QString::default(),
        }
    }
}

impl qobject::EisscholleController {
    /// Initialisiert die Daten beim Start (Übersicht, Systemprüfung, ggf. `--datei`).
    pub fn initialize(mut self: Pin<&mut Self>, initial_file: &QString) {
        self.as_mut().refresh_status();
        self.as_mut().refresh_checks();
        let path = initial_file.to_string();
        if !path.is_empty() {
            self.as_mut().load_timeline(initial_file);
        }
    }

    /// Fragt den Sicherungsstand beim Hintergrunddienst ab.
    pub fn refresh_status(mut self: Pin<&mut Self>) {
        self.as_mut().set_status_loading(true);
        let qt_thread = self.qt_thread();
        thread::spawn(move || {
            let ergebnis = dienst::stand_abfragen();
            let _ = qt_thread.queue(move |mut obj| {
                obj.as_mut().set_status_loading(false);
                match ergebnis {
                    Ok(stand) => {
                        obj.as_mut().set_status_state(QString::from(&stand.zustand));
                        obj.as_mut()
                            .set_status_drive_name(QString::from(&stand.ziel_name));
                        let zeit = if stand.letzte_zeit.is_empty() {
                            String::new()
                        } else {
                            format::zeit_deutsch(&stand.letzte_zeit)
                        };
                        obj.as_mut().set_status_last_time(QString::from(&zeit));
                        obj.as_mut().set_status_version_count(stand.anzahl);
                        obj.as_mut().set_status_hint(QString::from(&stand.hinweis));
                    }
                    Err(grund) => {
                        obj.as_mut()
                            .set_status_state(QString::from("dienst_fehler"));
                        obj.as_mut().set_status_hint(QString::from(&grund));
                    }
                }
            });
        });
    }

    /// Löst sofort eine Sicherung über den Dienst aus.
    pub fn backup_now(mut self: Pin<&mut Self>) {
        if *self.backup_running() {
            return;
        }
        self.as_mut().set_backup_running(true);
        self.as_mut().set_backup_message(QString::default());
        let qt_thread = self.qt_thread();
        thread::spawn(move || {
            let ergebnis = dienst::jetzt_sichern();
            let stand = dienst::stand_abfragen();
            let _ = qt_thread.queue(move |mut obj| {
                obj.as_mut().set_backup_running(false);
                match ergebnis {
                    Ok(msg) => {
                        obj.as_mut().set_backup_ok(true);
                        obj.as_mut().set_backup_message(QString::from(&msg));
                    }
                    Err(err) => {
                        obj.as_mut().set_backup_ok(false);
                        obj.as_mut().set_backup_message(QString::from(&err));
                    }
                }
                if let Ok(s) = stand {
                    obj.as_mut().set_status_state(QString::from(&s.zustand));
                    obj.as_mut()
                        .set_status_drive_name(QString::from(&s.ziel_name));
                    let zeit = if s.letzte_zeit.is_empty() {
                        String::new()
                    } else {
                        format::zeit_deutsch(&s.letzte_zeit)
                    };
                    obj.as_mut().set_status_last_time(QString::from(&zeit));
                    obj.as_mut().set_status_version_count(s.anzahl);
                    obj.as_mut().set_status_hint(QString::from(&s.hinweis));
                }
            });
        });
    }

    /// Lädt frühere Fassungen einer Datei für die Zeitleiste.
    pub fn load_timeline(mut self: Pin<&mut Self>, file_path: &QString) {
        let pfad = file_path.to_string();
        self.as_mut().set_timeline_file(QString::from(&pfad));
        self.as_mut().set_timeline_loading(true);
        self.as_mut().set_timeline_error(QString::default());
        self.as_mut().set_timeline_restored_path(QString::default());
        self.as_mut()
            .set_timeline_versions_json(QString::from("[]"));

        if pfad.is_empty() {
            self.as_mut().set_timeline_loading(false);
            return;
        }

        let qt_thread = self.qt_thread();
        thread::spawn(move || {
            let ergebnis = dienst::fassungen_abfragen(&pfad);
            let _ = qt_thread.queue(move |mut obj| {
                obj.as_mut().set_timeline_loading(false);
                match ergebnis {
                    Ok(fassungen) => {
                        if fassungen.is_empty() {
                            obj.as_mut().set_timeline_error(QString::from(
                                "Zu dieser Datei gibt es noch keine gesicherten Fassungen.",
                            ));
                        } else {
                            let json = format::versionen_zu_json(&fassungen);
                            obj.as_mut()
                                .set_timeline_versions_json(QString::from(&json));
                        }
                    }
                    Err(err) => {
                        obj.as_mut().set_timeline_error(QString::from(&err));
                    }
                }
            });
        });
    }

    /// Holt eine gewählte Dateifassung als Kopie neben das Original.
    pub fn restore_file_version(mut self: Pin<&mut Self>, snapshot_id: &QString) {
        let pfad = self.timeline_file().to_string();
        let snap = snapshot_id.to_string();
        if pfad.is_empty() || snap.is_empty() {
            return;
        }
        self.as_mut().set_timeline_restoring(true);
        self.as_mut().set_timeline_error(QString::default());
        self.as_mut().set_timeline_restored_path(QString::default());

        let qt_thread = self.qt_thread();
        thread::spawn(move || {
            let ergebnis = dienst::fassung_holen(&pfad, &snap);
            let _ = qt_thread.queue(move |mut obj| {
                obj.as_mut().set_timeline_restoring(false);
                match ergebnis {
                    Ok(kopie) => {
                        obj.as_mut()
                            .set_timeline_restored_path(QString::from(&kopie));
                    }
                    Err(err) => {
                        obj.as_mut().set_timeline_error(QString::from(&err));
                    }
                }
            });
        });
    }

    /// Sucht Datenträger für die Wiederherstellung.
    pub fn search_restore_drives(mut self: Pin<&mut Self>) {
        self.as_mut().set_restore_drives_loading(true);
        self.as_mut().set_restore_error(QString::default());
        let qt_thread = self.qt_thread();
        thread::spawn(move || {
            let ergebnis = dienst::datentraeger_abfragen();
            let _ = qt_thread.queue(move |mut obj| {
                obj.as_mut().set_restore_drives_loading(false);
                match ergebnis {
                    Ok(platten) => {
                        if platten.is_empty() {
                            obj.as_mut().set_restore_drives_json(QString::from("[]"));
                            obj.as_mut().set_restore_error(QString::from(
                                "Kein geeigneter Datenträger gefunden. Bitte stecke die Sicherungsplatte an.",
                            ));
                        } else {
                            let json = format::datentraeger_zu_json(&platten);
                            obj.as_mut().set_restore_drives_json(QString::from(&json));
                        }
                    }
                    Err(err) => {
                        obj.as_mut().set_restore_error(QString::from(&err));
                    }
                }
            });
        });
    }

    /// Verbindet einen Datenträger mit optionalem Wiederherstellungsschlüssel.
    pub fn connect_restore_drive(mut self: Pin<&mut Self>, uuid: &QString, key: &QString) {
        let uuid_s = uuid.to_string();
        let key_s = key.to_string();
        self.as_mut().set_restore_connecting(true);
        self.as_mut().set_restore_error(QString::default());
        let qt_thread = self.qt_thread();
        thread::spawn(move || {
            let ergebnis = dienst::verbinden_mit_schluessel(&uuid_s, &key_s);
            let _ = qt_thread.queue(move |mut obj| {
                obj.as_mut().set_restore_connecting(false);
                match ergebnis {
                    Ok(anzahl) => {
                        obj.as_mut().set_restore_connected(true);
                        obj.as_mut().set_restore_version_count(anzahl);
                    }
                    Err(err) => {
                        obj.as_mut().set_restore_error(QString::from(&err));
                    }
                }
            });
        });
    }

    /// Holt das gesicherte Zuhause in einen neuen Ordner zurück.
    pub fn restore_home(mut self: Pin<&mut Self>, target_dir: &QString) {
        let ziel = target_dir.to_string();
        if ziel.is_empty() {
            return;
        }
        self.as_mut().set_restore_running(true);
        self.as_mut().set_restore_error(QString::default());
        let qt_thread = self.qt_thread();
        thread::spawn(move || {
            let ergebnis = dienst::zuhause_zurueckholen(&ziel);
            let _ = qt_thread.queue(move |mut obj| {
                obj.as_mut().set_restore_running(false);
                match ergebnis {
                    Ok(ordner) => {
                        let pfad = PathBuf::from(&ordner);
                        let liste = format::programmliste_in(&pfad);
                        let cmd = format::installationsbefehl(&liste);
                        obj.as_mut().set_restore_done_dir(QString::from(&ordner));
                        obj.as_mut().set_restore_install_cmd(QString::from(&cmd));
                    }
                    Err(err) => {
                        obj.as_mut().set_restore_error(QString::from(&err));
                    }
                }
            });
        });
    }

    /// Setzt die Wiederherstellungsseite zurück.
    pub fn reset_restore(mut self: Pin<&mut Self>) {
        self.as_mut().set_restore_drives_loading(false);
        self.as_mut().set_restore_drives_json(QString::from("[]"));
        self.as_mut().set_restore_connecting(false);
        self.as_mut().set_restore_connected(false);
        self.as_mut().set_restore_version_count(0);
        self.as_mut().set_restore_running(false);
        self.as_mut().set_restore_done_dir(QString::default());
        self.as_mut().set_restore_install_cmd(QString::default());
        self.as_mut().set_restore_error(QString::default());
    }

    /// Erstellt die geschwärzte Vorschau des lokalen Problemberichts.
    pub fn build_report(mut self: Pin<&mut Self>, description: &QString, area_mask: u32) {
        let beschreibung = description.to_string();
        self.as_mut().set_report_building(true);
        self.as_mut().set_report_error(QString::default());
        self.as_mut().set_report_saved_path(QString::default());

        let bereiche: Vec<Bereich> = Bereich::ALLE
            .iter()
            .enumerate()
            .filter_map(|(i, b)| ((area_mask & (1 << i)) != 0).then_some(*b))
            .collect();

        let qt_thread = self.qt_thread();
        thread::spawn(move || {
            let abschnitte: Vec<(Bereich, String)> =
                bereiche.into_iter().map(|b| (b, sammeln(b))).collect();
            let text = bericht_bauen(
                &beschreibung,
                &abschnitte,
                &Persoenliches::aus_umgebung(),
                &eisscholle_core::zeit::heute(),
            );
            let _ = qt_thread.queue(move |mut obj| {
                obj.as_mut().set_report_building(false);
                obj.as_mut().set_report_preview(QString::from(&text));
            });
        });
    }

    /// Speichert den Problembericht lokal ins Zuhause (ohne etwas zu senden).
    pub fn save_report(mut self: Pin<&mut Self>, content: &QString) {
        let inhalt = content.to_string();
        let home = match std::env::var_os("HOME") {
            Some(h) => PathBuf::from(h),
            None => {
                self.as_mut()
                    .set_report_error(QString::from("HOME ist nicht gesetzt."));
                return;
            }
        };
        let name = format::report_dateiname(&eisscholle_core::zeit::heute());
        let mut pfad = home.join(&name);
        let mut n = 2;
        while pfad.exists() {
            pfad = home.join(name.replace(".md", &format!("-{n}.md")));
            n += 1;
        }
        match std::fs::write(&pfad, inhalt) {
            Ok(()) => {
                self.as_mut()
                    .set_report_saved_path(QString::from(&pfad.display().to_string()));
                self.as_mut().set_report_error(QString::default());
            }
            Err(e) => {
                self.as_mut()
                    .set_report_error(QString::from(&format!("Konnte nicht speichern: {e}")));
            }
        }
    }

    /// Setzt die Problemreport-Vorschau zurück.
    pub fn reset_report(mut self: Pin<&mut Self>) {
        self.as_mut().set_report_preview(QString::default());
        self.as_mut().set_report_saved_path(QString::default());
        self.as_mut().set_report_error(QString::default());
    }

    /// Fragt die Systemprüfung beim Dienst ab (mit lokalem Rückfall).
    pub fn refresh_checks(self: Pin<&mut Self>) {
        let qt_thread = self.qt_thread();
        thread::spawn(move || {
            let ergebnis = dienst::systempruefung_abfragen();
            let _ = qt_thread.queue(move |mut obj| match ergebnis {
                Ok(punkte) => {
                    let json = format::pruefung_zu_json(&punkte);
                    obj.as_mut().set_checks_json(QString::from(&json));
                    obj.as_mut().set_checks_daemon_notice(QString::default());
                }
                Err(grund) => {
                    let lokal = pruefe_alle(&suchpfade_aus_umgebung());
                    let json = format::pruefung_zu_json(&lokal);
                    obj.as_mut().set_checks_json(QString::from(&json));
                    obj.as_mut().set_checks_daemon_notice(QString::from(&format!(
                        "Hintergrunddienst nicht erreichbar ({grund}) – lokale Prüfung wird angezeigt."
                    )));
                }
            });
        });
    }

    /// Installiert ein fehlendes Paket über PackageKit (Polkit-Dialog durch Plasma).
    pub fn install_package(mut self: Pin<&mut Self>, id: &QString) {
        if !self.installing_id().to_string().is_empty() {
            return;
        }
        let kennung = id.to_string();
        self.as_mut().set_installing_id(QString::from(&kennung));
        self.as_mut().set_install_message(QString::default());

        let qt_thread = self.qt_thread();
        thread::spawn(move || {
            let ergebnis = dienst::paket_installieren(&kennung);
            let _ = qt_thread.queue(move |mut obj| {
                obj.as_mut().set_installing_id(QString::default());
                match ergebnis {
                    Ok(msg) => {
                        obj.as_mut().set_install_ok(true);
                        obj.as_mut().set_install_message(QString::from(&msg));
                        obj.as_mut().refresh_checks();
                    }
                    Err(err) => {
                        obj.as_mut().set_install_ok(false);
                        obj.as_mut().set_install_message(QString::from(&err));
                    }
                }
            });
        });
    }

    /// Sucht externe Datenträger für die Ersteinrichtung.
    pub fn search_setup_drives(mut self: Pin<&mut Self>) {
        self.as_mut().set_setup_drives_loading(true);
        self.as_mut().set_setup_error(QString::default());
        let qt_thread = self.qt_thread();
        thread::spawn(move || {
            let ergebnis = dienst::datentraeger_abfragen();
            let _ = qt_thread.queue(move |mut obj| {
                obj.as_mut().set_setup_drives_loading(false);
                match ergebnis {
                    Ok(platten) => {
                        if platten.is_empty() {
                            obj.as_mut().set_setup_drives_json(QString::from("[]"));
                            obj.as_mut().set_setup_error(QString::from(
                                "Kein passender Datenträger gefunden. Stecke eine externe Platte ein und versuche es erneut.",
                            ));
                        } else {
                            let json = format::datentraeger_zu_json(&platten);
                            obj.as_mut().set_setup_drives_json(QString::from(&json));
                        }
                    }
                    Err(err) => {
                        obj.as_mut().set_setup_error(QString::from(&err));
                    }
                }
            });
        });
    }

    /// Richtet die Sicherung auf dem gewählten Datenträger ein.
    pub fn setup_backup(mut self: Pin<&mut Self>, uuid: &QString) {
        let uuid_s = uuid.to_string();
        if uuid_s.is_empty() {
            return;
        }
        self.as_mut().set_setup_running(true);
        self.as_mut().set_setup_error(QString::default());
        let qt_thread = self.qt_thread();
        thread::spawn(move || {
            let ergebnis = dienst::einrichten(&uuid_s);
            let _ = qt_thread.queue(move |mut obj| {
                obj.as_mut().set_setup_running(false);
                match ergebnis {
                    Ok(schluessel) => {
                        obj.as_mut()
                            .set_setup_recovery_key(QString::from(&schluessel));
                        obj.as_mut().refresh_status();
                    }
                    Err(err) => {
                        obj.as_mut().set_setup_error(QString::from(&err));
                    }
                }
            });
        });
    }

    /// Schließt die Einrichtung ab und löscht den Schlüssel aus dem Speicher.
    pub fn finish_setup(mut self: Pin<&mut Self>) {
        self.as_mut().set_setup_recovery_key(QString::default());
        self.as_mut().set_setup_done(true);
    }

    /// Setzt den Einrichtungsassistenten zurück.
    pub fn reset_setup(mut self: Pin<&mut Self>) {
        self.as_mut().set_setup_drives_loading(false);
        self.as_mut().set_setup_drives_json(QString::from("[]"));
        self.as_mut().set_setup_running(false);
        self.as_mut().set_setup_recovery_key(QString::default());
        self.as_mut().set_setup_done(false);
        self.as_mut().set_setup_error(QString::default());
    }

    /// Aktiviert oder deaktiviert den XDG-Autostart (`~/.config/autostart/eisscholle.desktop`).
    pub fn update_autostart(mut self: Pin<&mut Self>, enabled: bool) {
        match autostart::setzen(enabled) {
            Ok(()) => {
                self.as_mut().set_autostart_enabled(enabled);
                self.as_mut().set_ui_settings_error(QString::default());
            }
            Err(e) => {
                self.as_mut().set_autostart_enabled(autostart::ist_aktiv());
                self.as_mut().set_ui_settings_error(QString::from(&format!(
                    "Autostart konnte nicht geändert werden: {e}"
                )));
            }
        }
    }

    /// Speichert die bevorzugte Oberfläche (`auto`, `kde` oder `cosmic`).
    pub fn update_preferred_ui(mut self: Pin<&mut Self>, ui: &QString) {
        let wahl = Oberflaeche::aus_kennung(&ui.to_string());
        let Some(pfad) = einstellungen::standard_pfad() else {
            self.as_mut().set_ui_settings_error(QString::from(
                "Konfigurationspfad nicht verfügbar (HOME fehlt).",
            ));
            return;
        };
        let mut einstellungen = einstellungen::laden(&pfad).unwrap_or_default();
        einstellungen.oberflaeche = wahl;
        match einstellungen::speichern(&pfad, &einstellungen) {
            Ok(()) => {
                self.as_mut()
                    .set_preferred_ui(QString::from(wahl.kennung()));
                self.as_mut().set_ui_settings_error(QString::default());
            }
            Err(e) => {
                self.as_mut().set_ui_settings_error(QString::from(&format!(
                    "Einstellung konnte nicht gespeichert werden: {e}"
                )));
            }
        }
    }

    /// Kopiert Text in die System-Zwischenablage.
    pub fn copy_text(&self, text: &QString) {
        qobject::copy_to_clipboard(text);
    }

    /// Öffnet einen Ordner in Dolphin.
    pub fn open_path(&self, path: &QString) {
        qobject::open_folder(path);
    }

    /// Öffnet den übergeordneten Ordner einer Datei in Dolphin.
    pub fn open_parent_folder(&self, file_path: &QString) {
        let pfad = PathBuf::from(file_path.to_string());
        if let Some(parent) = pfad.parent() {
            qobject::open_folder(&QString::from(&parent.display().to_string()));
        }
    }
}
