// SPDX-License-Identifier: GPL-3.0-or-later
//! Verbindung zum Hintergrunddienst (`eisscholle-daemon`) über D-Bus.
//!
//! **Warum?** Die Oberfläche soll nichts selbst entscheiden, was auch Tray-Symbol
//! und Kommandozeile wissen müssen. Alle fragen deshalb denselben Dienst. Ist der
//! Dienst (noch) nicht erreichbar, fällt die Oberfläche auf die lokale Prüfung
//! zurück und sagt das offen (siehe `main.rs`).

use std::path::PathBuf;

use eisscholle_core::datentraeger::Datentraeger;
use eisscholle_core::pruefung::{Pruefergebnis, Pruefstatus, standard_pruefpunkte};
use eisscholle_core::sicherung::Dateiversion;
use zbus::{Connection, proxy};

/// Gegenstück zur Schnittstelle `org.eisscholle.Daemon1` des Dienstes.
///
/// Die Zeilen der Systemprüfung sind (Kennung, Status `"ok"`/`"fehlt"`, Pfad).
#[proxy(
    interface = "org.eisscholle.Daemon1",
    default_service = "org.eisscholle.Daemon1",
    default_path = "/org/eisscholle/Daemon"
)]
trait Dienst {
    /// Version des Dienstes.
    fn version(&self) -> zbus::Result<String>;
    /// Ergebnis der Systemprüfung, eine Zeile je Prüfpunkt.
    fn systempruefung(&self) -> zbus::Result<Vec<(String, String, String)>>;
    /// Eingesteckte Datenträger: (Gerät, Bezeichnung, UUID, Dateisystem, Einhängepunkt, Größe).
    fn datentraeger(&self) -> zbus::Result<Vec<DatentraegerZeile>>;
    /// Richtet die Sicherung ein und gibt den Wiederherstellungsschlüssel zurück.
    fn sicherung_einrichten(&self, uuid: &str) -> zbus::Result<String>;
    /// Verbindet den Datenträger mit einer vorhandenen Sicherung; gibt die Zahl der Versionen zurück.
    fn sicherung_verbinden(&self, uuid: &str, schluessel: &str) -> zbus::Result<u32>;
    /// Holt die neueste Version in einen neuen Ordner; gibt den Ordner des gesicherten Zuhauses zurück.
    fn wiederherstellen(&self, zielordner: &str) -> zbus::Result<String>;
    /// Gesamtstand: (Zustand, Datenträgername, letzte Sicherung, Zahl der Versionen, Hinweis).
    fn status(&self) -> zbus::Result<(String, String, String, u32, String)>;
    /// Sichert jetzt auf das eingerichtete Ziel; gibt eine Meldung zurück.
    fn sichern_jetzt(&self) -> zbus::Result<String>;
    /// Installiert das fehlende Programm eines Prüfpunkts (Polkit fragt nach dem Passwort).
    fn paket_installieren(&self, kennung: &str) -> zbus::Result<String>;
    /// Frühere Fassungen einer Datei: (Kennung, Sicherungszeit, Änderungszeit, Größe).
    fn datei_versionen(&self, pfad: &str) -> zbus::Result<Vec<(String, String, String, u64)>>;
    /// Holt eine Fassung als Kopie neben die Datei; gibt den Pfad der Kopie zurück.
    fn datei_holen(&self, pfad: &str, snapshot_id: &str) -> zbus::Result<String>;
}

/// Eine Zeile der Datenträgerliste, wie sie über D-Bus kommt.
type DatentraegerZeile = (String, String, String, String, String, u64);

/// Öffnet die Verbindung zum Dienst (Benutzer-Bus).
async fn verbinden() -> Result<DienstProxy<'static>, String> {
    let verbindung = Connection::session()
        .await
        .map_err(|e| format!("Kein Benutzer-Bus: {e}"))?;
    DienstProxy::new(&verbindung)
        .await
        .map_err(|e| format!("Dienst nicht erreichbar: {e}"))
}

/// Fragt die eingesteckten Datenträger beim Dienst ab.
pub async fn datentraeger_abfragen() -> Result<Vec<Datentraeger>, String> {
    let zeilen = verbinden()
        .await?
        .datentraeger()
        .await
        .map_err(|e| meldung(&e))?;
    Ok(zeilen_in_datentraeger(&zeilen))
}

/// Richtet die Sicherung auf dem Datenträger mit dieser UUID ein.
///
/// Gibt den Wiederherstellungsschlüssel zurück.
pub async fn einrichten(uuid: String) -> Result<String, String> {
    verbinden()
        .await?
        .sicherung_einrichten(&uuid)
        .await
        .map_err(|e| meldung(&e))
}

/// Verbindet einen Datenträger mit einer vorhandenen Sicherung (neuer Rechner).
pub async fn verbinden_mit_schluessel(uuid: String, schluessel: String) -> Result<u32, String> {
    verbinden()
        .await?
        .sicherung_verbinden(&uuid, &schluessel)
        .await
        .map_err(|e| meldung(&e))
}

/// Holt die neueste Version in einen neuen Ordner zurück.
pub async fn zuhause_zurueckholen(zielordner: String) -> Result<String, String> {
    verbinden()
        .await?
        .wiederherstellen(&zielordner)
        .await
        .map_err(|e| meldung(&e))
}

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

/// Fragt den Gesamtstand beim Dienst ab.
pub async fn stand_abfragen() -> Result<Stand, String> {
    let (zustand, ziel_name, letzte_zeit, anzahl, hinweis) =
        verbinden().await?.status().await.map_err(|e| meldung(&e))?;
    Ok(Stand {
        zustand,
        ziel_name,
        letzte_zeit,
        anzahl,
        hinweis,
    })
}

/// Lässt den Dienst jetzt sichern. Die Antwort kommt nach Ende der Sicherung.
pub async fn jetzt_sichern() -> Result<String, String> {
    verbinden()
        .await?
        .sichern_jetzt()
        .await
        .map_err(|e| meldung(&e))
}

/// Lässt den Dienst das fehlende Programm des Prüfpunkts `kennung` installieren.
///
/// Das Passwortfenster zeigt der Desktop (Polkit), nicht die Eisscholle. Die Antwort
/// kommt erst nach der Installation.
pub async fn paket_installieren(kennung: String) -> Result<String, String> {
    verbinden()
        .await?
        .paket_installieren(&kennung)
        .await
        .map_err(|e| meldung(&e))
}

/// Fragt die früheren Fassungen einer Datei ab, neueste zuerst.
pub async fn fassungen_abfragen(pfad: String) -> Result<Vec<Dateiversion>, String> {
    let zeilen = verbinden()
        .await?
        .datei_versionen(&pfad)
        .await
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

/// Holt eine Fassung als Kopie neben die Datei und gibt den Pfad der Kopie zurück.
pub async fn fassung_holen(pfad: String, snapshot_id: String) -> Result<String, String> {
    verbinden()
        .await?
        .datei_holen(&pfad, &snapshot_id)
        .await
        .map_err(|e| meldung(&e))
}

/// Macht aus einem D-Bus-Fehler einen lesbaren Satz (nur die Meldung des Dienstes).
fn meldung(fehler: &zbus::Error) -> String {
    match fehler {
        zbus::Error::MethodError(_, Some(text), _) => text.clone(),
        andere => andere.to_string(),
    }
}

/// Wandelt die D-Bus-Zeilen in Datenträger des Kerns um.
pub fn zeilen_in_datentraeger(zeilen: &[DatentraegerZeile]) -> Vec<Datentraeger> {
    zeilen
        .iter()
        .map(
            |(gerat, bezeichnung, uuid, dateisystem, punkt, groesse)| Datentraeger {
                gerat: gerat.clone(),
                bezeichnung: bezeichnung.clone(),
                uuid: uuid.clone(),
                dateisystem: dateisystem.clone(),
                einhaengepunkt: (!punkt.is_empty()).then(|| PathBuf::from(punkt)),
                groesse: *groesse,
            },
        )
        .collect()
}

/// Fragt die Systemprüfung beim Dienst ab.
///
/// Gibt bei jedem Problem (kein Bus, Dienst nicht da, falsche Antwort) eine
/// lesbare Fehlermeldung zurück; die Oberfläche entscheidet, was sie damit tut.
pub async fn systempruefung_abfragen() -> Result<Vec<Pruefergebnis>, String> {
    let verbindung = Connection::session()
        .await
        .map_err(|e| format!("Kein Benutzer-Bus: {e}"))?;
    let proxy = DienstProxy::new(&verbindung)
        .await
        .map_err(|e| format!("Dienst nicht erreichbar: {e}"))?;
    let zeilen = proxy
        .systempruefung()
        .await
        .map_err(|e| format!("Dienst antwortet nicht: {e}"))?;
    Ok(zeilen_in_ergebnisse(&zeilen))
}

/// Wandelt die D-Bus-Zeilen in Ergebnisse des Kerns um.
///
/// Prüfpunkte, die der Dienst kennt, die Oberfläche aber nicht (z. B. nach einem
/// Dienst-Update), werden übersprungen statt die ganze Anzeige zu kippen.
pub fn zeilen_in_ergebnisse(zeilen: &[(String, String, String)]) -> Vec<Pruefergebnis> {
    let punkte = standard_pruefpunkte();
    zeilen
        .iter()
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
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bekannte Kennungen werden übernommen, unbekannte übersprungen.
    #[test]
    fn unbekannte_kennungen_werden_uebersprungen() {
        let zeilen = vec![
            (
                "sicherungsprogramm".into(),
                "ok".into(),
                "/usr/bin/restic".into(),
            ),
            ("gibt-es-nicht".into(), "ok".into(), String::new()),
        ];
        let ergebnisse = zeilen_in_ergebnisse(&zeilen);
        assert_eq!(ergebnisse.len(), 1);
        assert_eq!(ergebnisse[0].status, Pruefstatus::InOrdnung);
        assert_eq!(
            ergebnisse[0].gefunden,
            Some(PathBuf::from("/usr/bin/restic"))
        );
    }

    /// Datenträger-Zeilen werden vollständig übernommen, leerer Einhängepunkt wird `None`.
    #[test]
    fn datentraeger_zeilen_werden_umgewandelt() {
        let z = vec![(
            "/dev/sdb1".to_string(),
            "Sicherung".to_string(),
            "U-1".to_string(),
            "ext4".to_string(),
            String::new(),
            5u64,
        )];
        let d = zeilen_in_datentraeger(&z);
        assert_eq!(d[0].uuid, "U-1");
        assert!(d[0].einhaengepunkt.is_none());
    }

    /// Alles außer „ok" gilt als fehlend; leerer Pfad bedeutet „nichts gefunden".
    #[test]
    fn fehlt_hat_keinen_pfad() {
        let zeilen = vec![("schluesselbund".into(), "fehlt".into(), String::new())];
        let ergebnisse = zeilen_in_ergebnisse(&zeilen);
        assert_eq!(ergebnisse[0].status, Pruefstatus::Fehlt);
        assert!(ergebnisse[0].gefunden.is_none());
    }

    /// Ende-zu-Ende: braucht einen laufenden Dienst im Benutzer-Bus, darum nur
    /// auf Anforderung (`cargo test -- --ignored` unter `dbus-run-session`).
    #[test]
    #[ignore = "braucht laufenden eisscholle-daemon im Benutzer-Bus"]
    fn gegen_laufenden_dienst() {
        let ergebnisse = zbus::block_on(systempruefung_abfragen()).expect("Dienst antwortet");
        assert_eq!(ergebnisse.len(), standard_pruefpunkte().len());
    }
}
