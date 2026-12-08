// SPDX-License-Identifier: GPL-3.0-or-later
//! Blockierende D-Bus-Verbindung zum Hintergrunddienst (`org.eisscholle.Daemon1`).

use std::path::PathBuf;

use eisscholle_core::datentraeger::Datentraeger;
use eisscholle_core::pruefung::{Pruefergebnis, Pruefstatus, standard_pruefpunkte};
use eisscholle_core::sicherung::Dateiversion;
use zbus::blocking::Connection;
use zbus::proxy;

/// Gegenstück zur Schnittstelle `org.eisscholle.Daemon1` des Dienstes.
#[proxy(
    interface = "org.eisscholle.Daemon1",
    default_service = "org.eisscholle.Daemon1",
    default_path = "/org/eisscholle/Daemon"
)]
trait Dienst {
    fn version(&self) -> zbus::Result<String>;
    fn systempruefung(&self) -> zbus::Result<Vec<(String, String, String)>>;
    fn datentraeger(&self) -> zbus::Result<Vec<DatentraegerZeile>>;
    fn sicherung_einrichten(&self, uuid: &str) -> zbus::Result<String>;
    fn sicherung_verbinden(&self, uuid: &str, schluessel: &str) -> zbus::Result<u32>;
    fn wiederherstellen(&self, zielordner: &str) -> zbus::Result<String>;
    fn status(&self) -> zbus::Result<(String, String, String, u32, String)>;
    fn sichern_jetzt(&self) -> zbus::Result<String>;
    fn paket_installieren(&self, kennung: &str) -> zbus::Result<String>;
    fn datei_versionen(&self, pfad: &str) -> zbus::Result<Vec<(String, String, String, u64)>>;
    fn datei_holen(&self, pfad: &str, snapshot_id: &str) -> zbus::Result<String>;
}

type DatentraegerZeile = (String, String, String, String, String, u64);

/// Gesamtstand der Sicherung, wie der Dienst ihn meldet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stand {
    /// `kein_ziel`, `nicht_bereit`, `bereit` oder `fehler`.
    pub zustand: String,
    /// Name des Sicherungsdatenträgers.
    pub ziel_name: String,
    /// Zeit der letzten Sicherung (RFC 3339), leer wenn keine.
    pub letzte_zeit: String,
    /// Zahl der Versionen.
    pub anzahl: u32,
    /// Erklärung bei `fehler`.
    pub hinweis: String,
}

fn verbinden() -> Result<DienstProxyBlocking<'static>, String> {
    let verbindung = Connection::session().map_err(|e| format!("Kein Benutzer-Bus: {e}"))?;
    DienstProxyBlocking::new(&verbindung).map_err(|e| format!("Dienst nicht erreichbar: {e}"))
}

fn meldung(fehler: &zbus::Error) -> String {
    match fehler {
        zbus::Error::MethodError(_, Some(text), _) => text.clone(),
        andere => andere.to_string(),
    }
}

/// Fragt den Gesamtstand beim Dienst ab.
pub fn stand_abfragen() -> Result<Stand, String> {
    let (zustand, ziel_name, letzte_zeit, anzahl, hinweis) =
        verbinden()?.status().map_err(|e| meldung(&e))?;
    Ok(Stand {
        zustand,
        ziel_name,
        letzte_zeit,
        anzahl,
        hinweis,
    })
}

/// Lässt den Dienst jetzt sichern.
pub fn jetzt_sichern() -> Result<String, String> {
    verbinden()?.sichern_jetzt().map_err(|e| meldung(&e))
}

/// Fragt die eingesteckten Datenträger beim Dienst ab.
pub fn datentraeger_abfragen() -> Result<Vec<Datentraeger>, String> {
    let zeilen = verbinden()?.datentraeger().map_err(|e| meldung(&e))?;
    Ok(zeilen
        .into_iter()
        .map(
            |(gerat, bezeichnung, uuid, dateisystem, punkt, groesse)| Datentraeger {
                gerat,
                bezeichnung,
                uuid,
                dateisystem,
                einhaengepunkt: (!punkt.is_empty()).then(|| PathBuf::from(punkt)),
                groesse,
            },
        )
        .collect())
}

/// Richtet die Sicherung auf dem Datenträger ein; gibt den Wiederherstellungsschlüssel zurück.
pub fn einrichten(uuid: &str) -> Result<String, String> {
    verbinden()?
        .sicherung_einrichten(uuid)
        .map_err(|e| meldung(&e))
}

/// Verbindet einen Datenträger mit einer vorhandenen Sicherung.
pub fn verbinden_mit_schluessel(uuid: &str, schluessel: &str) -> Result<u32, String> {
    verbinden()?
        .sicherung_verbinden(uuid, schluessel)
        .map_err(|e| meldung(&e))
}

/// Holt die neueste Version in einen neuen Ordner zurück.
pub fn zuhause_zurueckholen(zielordner: &str) -> Result<String, String> {
    verbinden()?
        .wiederherstellen(zielordner)
        .map_err(|e| meldung(&e))
}

/// Fragt die Systemprüfung beim Dienst ab.
pub fn systempruefung_abfragen() -> Result<Vec<Pruefergebnis>, String> {
    let zeilen = verbinden()?
        .systempruefung()
        .map_err(|e| format!("Dienst antwortet nicht: {e}"))?;
    let punkte = standard_pruefpunkte();
    Ok(zeilen
        .into_iter()
        .filter_map(|(kennung, status, pfad)| {
            let punkt = punkte.iter().find(|p| p.kennung == kennung)?.clone();
            let status = if status == "ok" {
                Pruefstatus::InOrdnung
            } else {
                Pruefstatus::Fehlt
            };
            let gefunden = (!pfad.is_empty()).then(|| PathBuf::from(pfad));
            Some(Pruefergebnis {
                punkt,
                status,
                gefunden,
            })
        })
        .collect())
}

/// Installiert ein fehlendes Paket über den Dienst (Polkit-Abfrage durch Plasma).
pub fn paket_installieren(kennung: &str) -> Result<String, String> {
    verbinden()?
        .paket_installieren(kennung)
        .map_err(|e| meldung(&e))
}

/// Fragt frühere Fassungen einer Datei ab.
pub fn fassungen_abfragen(pfad: &str) -> Result<Vec<Dateiversion>, String> {
    let zeilen = verbinden()?
        .datei_versionen(pfad)
        .map_err(|e| meldung(&e))?;
    Ok(zeilen
        .into_iter()
        .map(
            |(snapshot_id, snapshot_zeit, mtime, groesse)| Dateiversion {
                snapshot_id,
                snapshot_zeit,
                mtime,
                groesse,
            },
        )
        .collect())
}

/// Holt eine Fassung als Kopie neben die Datei.
pub fn fassung_holen(pfad: &str, snapshot_id: &str) -> Result<String, String> {
    verbinden()?
        .datei_holen(pfad, snapshot_id)
        .map_err(|e| meldung(&e))
}
