// SPDX-License-Identifier: GPL-3.0-or-later
//! System-Tray-Symbol (`eisscholle-tray`) über StatusNotifierItem (SNI).
//!
//! Läuft im Hintergrund (z. B. über den XDG-Autostart) und zeigt auf KDE Plasma,
//! Linux Mint (Cinnamon), COSMIC und GNOME (mit AppIndicators) den aktuellen
//! Sicherungsstatus sowie schnellen Zugriff auf „Öffnen“ und „Jetzt sichern“.

use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use eisscholle_core::pruefung::suchpfade_aus_umgebung;
use ksni::blocking::TrayMethods;
use ksni::{MenuItem, ToolTip, menu::StandardItem};
use zbus::blocking::Connection;
use zbus::proxy;

#[proxy(
    interface = "org.eisscholle.Daemon1",
    default_service = "org.eisscholle.Daemon1",
    default_path = "/org/eisscholle/Daemon"
)]
trait Dienst {
    fn status(&self) -> zbus::Result<(String, String, String, u32, String)>;
    fn sichern_jetzt(&self) -> zbus::Result<String>;
}

#[derive(Debug, Clone, Default)]
struct TrayStatus {
    zustand: String,
    ziel_name: String,
    anzahl: u32,
    hinweis: String,
    sichert_gerade: bool,
    letzte_meldung: Option<String>,
}

struct EisscholleTray {
    status: TrayStatus,
    beenden: Arc<AtomicBool>,
}

impl EisscholleTray {
    fn status_text(&self) -> String {
        if self.status.sichert_gerade {
            return "Sicherung läuft …".into();
        }
        match self.status.zustand.as_str() {
            "bereit" => format!(
                "Bereit · {} ({} Versionen)",
                self.status.ziel_name, self.status.anzahl
            ),
            "nicht_bereit" => format!("Platte „{}“ nicht eingesteckt", self.status.ziel_name),
            "kein_ziel" => "Noch keine Sicherung eingerichtet".into(),
            "fehler" => format!("Fehler: {}", self.status.hinweis),
            "" => "Frage Hintergrunddienst ab …".into(),
            _ => format!("Dienst nicht erreichbar: {}", self.status.hinweis),
        }
    }
}

impl ksni::Tray for EisscholleTray {
    fn id(&self) -> String {
        "eisscholle".into()
    }

    fn title(&self) -> String {
        "Eisscholle".into()
    }

    fn icon_name(&self) -> String {
        if self.status.zustand == "fehler" {
            "dialog-warning".into()
        } else {
            "eisscholle".into()
        }
    }

    fn tool_tip(&self) -> ToolTip {
        let mut beschreibung = self.status_text();
        if let Some(m) = &self.status.letzte_meldung {
            beschreibung.push('\n');
            beschreibung.push_str(m);
        }
        ToolTip {
            title: "Eisscholle".into(),
            description: beschreibung,
            icon_name: self.icon_name(),
            icon_pixmap: Vec::new(),
        }
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        oberflaeche_oeffnen();
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let kann_sichern = self.status.zustand == "bereit" && !self.status.sichert_gerade;
        let mut items = vec![
            MenuItem::Standard(StandardItem {
                label: self.status_text(),
                enabled: false,
                ..Default::default()
            }),
            MenuItem::Separator,
            MenuItem::Standard(StandardItem {
                label: "Eisscholle öffnen".into(),
                icon_name: "eisscholle".into(),
                activate: Box::new(|_| oberflaeche_oeffnen()),
                ..Default::default()
            }),
            MenuItem::Standard(StandardItem {
                label: if self.status.sichert_gerade {
                    "Sicherung läuft …".into()
                } else {
                    "Jetzt sichern".into()
                },
                icon_name: "document-save".into(),
                enabled: kann_sichern,
                activate: Box::new(|this: &mut Self| {
                    this.status.sichert_gerade = true;
                    this.status.letzte_meldung = None;
                    thread::spawn(|| {
                        let _ = jetzt_sichern();
                    });
                }),
                ..Default::default()
            }),
        ];

        if let Some(meldung) = &self.status.letzte_meldung {
            items.push(MenuItem::Standard(StandardItem {
                label: meldung.clone(),
                enabled: false,
                ..Default::default()
            }));
        }

        items.push(MenuItem::Separator);
        items.push(MenuItem::Standard(StandardItem {
            label: "Beenden".into(),
            icon_name: "application-exit".into(),
            activate: Box::new(|this: &mut Self| {
                this.beenden.store(true, Ordering::SeqCst);
            }),
            ..Default::default()
        }));
        items
    }
}

fn status_abfragen() -> TrayStatus {
    let Ok(conn) = Connection::session() else {
        return TrayStatus {
            zustand: "dienst_fehler".into(),
            hinweis: "Kein Benutzer-D-Bus".into(),
            ..Default::default()
        };
    };
    let Ok(proxy) = DienstProxyBlocking::new(&conn) else {
        return TrayStatus {
            zustand: "dienst_fehler".into(),
            hinweis: "Dienst nicht erreichbar".into(),
            ..Default::default()
        };
    };
    match proxy.status() {
        Ok((zustand, ziel_name, _letzte, anzahl, hinweis)) => TrayStatus {
            zustand,
            ziel_name,
            anzahl,
            hinweis,
            sichert_gerade: false,
            letzte_meldung: None,
        },
        Err(e) => TrayStatus {
            zustand: "dienst_fehler".into(),
            hinweis: e.to_string(),
            ..Default::default()
        },
    }
}

fn jetzt_sichern() -> Result<String, String> {
    let conn = Connection::session().map_err(|e| e.to_string())?;
    let proxy = DienstProxyBlocking::new(&conn).map_err(|e| e.to_string())?;
    proxy.sichern_jetzt().map_err(|e| e.to_string())
}

fn finde_programm(name: &str) -> Option<PathBuf> {
    if let Ok(exe) = env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let kandidat = dir.join(name);
        if ist_ausfuehrbar(&kandidat) {
            return Some(kandidat);
        }
    }
    for dir in suchpfade_aus_umgebung() {
        let kandidat = dir.join(name);
        if ist_ausfuehrbar(&kandidat) {
            return Some(kandidat);
        }
    }
    None
}

fn ist_ausfuehrbar(pfad: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    pfad.is_file()
        && std::fs::metadata(pfad)
            .map(|m| m.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
}

fn oberflaeche_oeffnen() {
    let cmd = finde_programm("eisscholle-start")
        .or_else(|| finde_programm("eisscholle-kde"))
        .or_else(|| finde_programm("eisscholle-cosmic"));
    if let Some(pfad) = cmd {
        let _ = Command::new(pfad).spawn();
    }
}

fn main() {
    let beenden = Arc::new(AtomicBool::new(false));
    let initial = status_abfragen();
    let tray = EisscholleTray {
        status: initial,
        beenden: Arc::clone(&beenden),
    };

    let Ok(handle) = tray.spawn() else {
        eprintln!("eisscholle-tray: Konnte StatusNotifierItem nicht registrieren.");
        return;
    };

    while !beenden.load(Ordering::SeqCst) {
        thread::sleep(Duration::from_secs(15));
        if beenden.load(Ordering::SeqCst) {
            break;
        }
        let neu = status_abfragen();
        handle.update(|t| {
            t.status.zustand = neu.zustand;
            t.status.ziel_name = neu.ziel_name;
            t.status.anzahl = neu.anzahl;
            t.status.hinweis = neu.hinweis;
            t.status.sichert_gerade = false;
        });
    }
}
