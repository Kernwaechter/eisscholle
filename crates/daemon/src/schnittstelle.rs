// SPDX-License-Identifier: GPL-3.0-or-later
//! Die D-Bus-Schnittstelle des Dienstes.
//!
//! **Warum D-Bus?** Beide Oberflächen (COSMIC und KDE) sowie später die
//! Dolphin-Verknüpfung sollen dasselbe sehen und auslösen können, ohne die Logik
//! doppelt zu bauen. D-Bus ist auf jedem Plasma-Desktop vorhanden, braucht keine
//! Rechte und ist für Qt wie für Rust gleich gut nutzbar.
//!
//! Die Schnittstelle liegt im Benutzer-Bus („Session-Bus"), nicht im System-Bus:
//! Der Dienst läuft als der Nutzer selbst und greift nicht ins System ein.

use eisscholle_core::datentraeger::Datentraeger;
use eisscholle_core::pruefung::{Pruefergebnis, Pruefstatus, pruefe_alle, suchpfade_aus_umgebung};
use zbus::interface;

use std::path::Path;

use eisscholle_core::einstellungen;
use eisscholle_core::pruefung::finde_programm;
use eisscholle_core::sicherung::Restic;

use crate::ablauf::{self, Bund};
use crate::udisks;

/// Bus-Name, unter dem sich der Dienst anmeldet.
pub const BUS_NAME: &str = "org.eisscholle.Daemon1";
/// Objektpfad der Schnittstelle.
pub const OBJEKT_PFAD: &str = "/org/eisscholle/Daemon";

/// Das Objekt, das der Dienst auf dem Bus anbietet.
pub struct Dienst;

/// Eine Zeile der Systemprüfung, wie sie über D-Bus geht:
/// (Kennung, Status `"ok"` oder `"fehlt"`, gefundener Pfad oder leer).
pub type PruefZeile = (String, String, String);

/// Wandelt ein Prüfergebnis des Kerns in die D-Bus-Zeile um.
///
/// Als eigene Funktion, damit sie ohne laufenden Bus testbar ist.
pub fn zeile_aus_ergebnis(ergebnis: &Pruefergebnis) -> PruefZeile {
    let status = match ergebnis.status {
        Pruefstatus::InOrdnung => "ok",
        Pruefstatus::Fehlt => "fehlt",
    };
    let pfad = ergebnis
        .gefunden
        .as_ref()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    (ergebnis.punkt.kennung.to_string(), status.to_string(), pfad)
}

/// Ein Datenträger über D-Bus:
/// (Gerät, Bezeichnung, UUID, Dateisystem, Einhängepunkt oder leer, Größe in Bytes).
pub type DatentraegerZeile = (String, String, String, String, String, u64);

/// Wandelt einen Datenträger des Kerns in die D-Bus-Zeile um.
pub fn zeile_aus_datentraeger(d: &Datentraeger) -> DatentraegerZeile {
    let punkt = d
        .einhaengepunkt
        .as_ref()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    (
        d.gerat.clone(),
        d.bezeichnung.clone(),
        d.uuid.clone(),
        d.dateisystem.clone(),
        punkt,
        d.groesse,
    )
}

/// Findet restic und den Einhängepunkt des Datenträgers mit dieser UUID.
fn vorbereiten(uuid: &str) -> zbus::fdo::Result<(Restic, std::path::PathBuf)> {
    let programm = finde_programm("restic", &suchpfade_aus_umgebung())
        .ok_or_else(|| zbus::fdo::Error::Failed("restic ist nicht installiert".into()))?;
    let liste = udisks::datentraeger_lesen()
        .map_err(|e| zbus::fdo::Error::Failed(format!("udisks2 nicht erreichbar: {e}")))?;
    let platte = liste
        .into_iter()
        .find(|d| d.uuid == uuid)
        .ok_or_else(|| zbus::fdo::Error::Failed("Datenträger ist nicht eingesteckt".into()))?;
    let punkt = platte
        .einhaengepunkt
        .ok_or_else(|| zbus::fdo::Error::Failed("Datenträger ist nicht eingehängt".into()))?;
    Ok((Restic::neu(programm), punkt))
}

/// Prüft einen Pfad gegen das Zuhause des Nutzers (siehe [`ablauf::pfad_pruefen`]).
fn eigener_pfad(pfad: &str) -> zbus::fdo::Result<std::path::PathBuf> {
    let home = std::env::var_os("HOME")
        .map(std::path::PathBuf::from)
        .ok_or_else(|| zbus::fdo::Error::Failed("HOME ist nicht gesetzt".into()))?;
    ablauf::pfad_pruefen(&home, pfad).map_err(zbus::fdo::Error::Failed)
}

/// Wie [`vorbereiten`], aber für das eingerichtete Ziel aus den Einstellungen.
fn vorbereiten_mit_ziel() -> zbus::fdo::Result<(Restic, std::path::PathBuf, String)> {
    let pfad = einstellungen::standard_pfad()
        .ok_or_else(|| zbus::fdo::Error::Failed("HOME fehlt".into()))?;
    let einst = einstellungen::laden(&pfad).map_err(|e| zbus::fdo::Error::Failed(e.to_string()))?;
    let uuid = einst
        .ziel_uuid
        .ok_or_else(|| zbus::fdo::Error::Failed("Noch keine Sicherung eingerichtet.".into()))?;
    let (restic, punkt) = vorbereiten(&uuid)?;
    Ok((restic, punkt, uuid))
}

#[interface(name = "org.eisscholle.Daemon1")]
impl Dienst {
    /// Version des Dienstes (gleich der Version des Pakets).
    fn version(&self) -> String {
        env!("CARGO_PKG_VERSION").to_string()
    }

    /// Führt die Systemprüfung aus und liefert eine Zeile je Prüfpunkt.
    ///
    /// Die Prüfung verändert nichts und startet keine Programme.
    fn systempruefung(&self) -> Vec<PruefZeile> {
        pruefe_alle(&suchpfade_aus_umgebung())
            .iter()
            .map(zeile_aus_ergebnis)
            .collect()
    }

    /// Richtet die Sicherung auf dem Datenträger mit dieser UUID ein.
    ///
    /// Gibt den Wiederherstellungsschlüssel zurück; die Oberfläche muss ihn dem
    /// Nutzer einmal zeigen. Der Datenträger muss eingehängt sein.
    fn sicherung_einrichten(&self, uuid: &str) -> zbus::fdo::Result<String> {
        let (restic, punkt) = vorbereiten(uuid)?;
        let schluessel =
            ablauf::einrichten(&restic, &Bund, uuid, &punkt).map_err(zbus::fdo::Error::Failed)?;
        // Erst nach erfolgreichem Einrichten merken wir uns das Ziel.
        let pfad = einstellungen::standard_pfad()
            .ok_or_else(|| zbus::fdo::Error::Failed("HOME fehlt".into()))?;
        let mut einst =
            einstellungen::laden(&pfad).map_err(|e| zbus::fdo::Error::Failed(e.to_string()))?;
        einst.ziel_uuid = Some(uuid.to_string());
        einstellungen::speichern(&pfad, &einst)
            .map_err(|e| zbus::fdo::Error::Failed(e.to_string()))?;
        Ok(schluessel)
    }

    /// Sichert das Zuhause des Nutzers auf den eingerichteten Datenträger.
    ///
    /// Gibt (Kennung der neuen Version, neue Dateien, geänderte Dateien) zurück.
    fn jetzt_sichern(&self, uuid: &str) -> zbus::fdo::Result<(String, u64, u64)> {
        let (restic, punkt) = vorbereiten(uuid)?;
        let home = std::env::var_os("HOME")
            .map(std::path::PathBuf::from)
            .ok_or_else(|| zbus::fdo::Error::Failed("HOME ist nicht gesetzt".into()))?;
        crate::programme::fuer_sicherung_schreiben();
        let z = ablauf::sichern(&restic, &Bund, uuid, &punkt, &[Path::new(&home)])
            .map_err(zbus::fdo::Error::Failed)?;
        Ok((z.snapshot_id, z.files_new, z.files_changed))
    }

    /// Listet die früheren Fassungen einer Datei im Zuhause, neueste zuerst.
    ///
    /// Zeilen: (Kennung der Version, Zeit der Sicherung, Änderungszeit der Datei, Größe).
    fn datei_versionen(&self, pfad: &str) -> zbus::fdo::Result<Vec<(String, String, String, u64)>> {
        let datei = eigener_pfad(pfad)?;
        let (restic, punkt, uuid) = vorbereiten_mit_ziel()?;
        let liste = ablauf::dateiversionen(&restic, &Bund, &uuid, &punkt, &datei)
            .map_err(zbus::fdo::Error::Failed)?;
        Ok(liste
            .into_iter()
            .map(|v| (v.snapshot_id, v.snapshot_zeit, v.mtime, v.groesse))
            .collect())
    }

    /// Holt eine frühere Fassung als Kopie neben die Datei. Das Original bleibt
    /// unverändert. Gibt den Pfad der Kopie zurück.
    fn datei_holen(&self, pfad: &str, snapshot_id: &str) -> zbus::fdo::Result<String> {
        let datei = eigener_pfad(pfad)?;
        let (restic, punkt, uuid) = vorbereiten_mit_ziel()?;
        let kopie = ablauf::datei_holen(&restic, &Bund, &uuid, &punkt, &datei, snapshot_id)
            .map_err(zbus::fdo::Error::Failed)?;
        Ok(kopie.to_string_lossy().into_owned())
    }

    /// Verbindet einen Datenträger mit einer vorhandenen Sicherung (neuer Rechner).
    ///
    /// Prüft den Wiederherstellungsschlüssel, legt ihn im Schlüsselbund ab und macht
    /// den Datenträger zum Sicherungsziel. Gibt die Zahl der Versionen zurück.
    fn sicherung_verbinden(&self, uuid: &str, schluessel: &str) -> zbus::fdo::Result<u32> {
        let (restic, punkt) = vorbereiten(uuid)?;
        let anzahl = ablauf::verbinden(&restic, &Bund, uuid, &punkt, schluessel)
            .map_err(zbus::fdo::Error::Failed)?;
        let pfad = einstellungen::standard_pfad()
            .ok_or_else(|| zbus::fdo::Error::Failed("HOME fehlt".into()))?;
        let mut einst =
            einstellungen::laden(&pfad).map_err(|e| zbus::fdo::Error::Failed(e.to_string()))?;
        einst.ziel_uuid = Some(uuid.to_string());
        einstellungen::speichern(&pfad, &einst)
            .map_err(|e| zbus::fdo::Error::Failed(e.to_string()))?;
        Ok(u32::try_from(anzahl).unwrap_or(u32::MAX))
    }

    /// Holt die neueste Version komplett in einen neuen Ordner im Zuhause.
    ///
    /// Das aktuelle Zuhause wird nicht angefasst. Gibt den Ordner zurück, in dem das
    /// gesicherte Zuhause liegt. Läuft auf einem eigenen Thread (kann dauern).
    async fn wiederherstellen(&self, zielordner: &str) -> zbus::fdo::Result<String> {
        let ziel = eigener_pfad(zielordner)?;
        let (restic, punkt, uuid) = vorbereiten_mit_ziel()?;
        let ordner = blocking::unblock(move || {
            ablauf::wiederherstellen(&restic, &Bund, &uuid, &punkt, &ziel)
        })
        .await
        .map_err(zbus::fdo::Error::Failed)?;
        Ok(ordner.to_string_lossy().into_owned())
    }

    /// Gesamtstand der Sicherung für die Übersicht.
    ///
    /// Zeilen: (Zustand, Name des Datenträgers, Zeit der letzten Sicherung, Zahl der
    /// Versionen, Hinweis). Zustand: `kein_ziel`, `nicht_bereit`, `bereit`, `fehler`.
    fn status(&self) -> (String, String, String, u32, String) {
        let einst = einstellungen::standard_pfad()
            .map(|p| einstellungen::laden(&p))
            .unwrap_or_else(|| Ok(Default::default()));
        let s = match einst {
            Err(e) => {
                let mut s =
                    crate::status::ermitteln(&Default::default(), &[], |_, _| unreachable!());
                s.zustand = "fehler";
                s.hinweis = format!("Einstellungen nicht lesbar: {e}");
                s
            }
            Ok(einst) if einst.ziel_uuid.is_none() => {
                crate::status::ermitteln(&einst, &[], |_, _| unreachable!())
            }
            Ok(einst) => match udisks::datentraeger_lesen() {
                Err(e) => {
                    let mut s = crate::status::ermitteln(&einst, &[], |_, _| unreachable!());
                    s.zustand = "fehler";
                    s.hinweis = format!("udisks2 nicht erreichbar: {e}");
                    s
                }
                Ok(platten) => crate::status::ermitteln(&einst, &platten, |uuid, punkt| {
                    let programm = finde_programm("restic", &suchpfade_aus_umgebung())
                        .ok_or_else(|| "restic ist nicht installiert".to_string())?;
                    ablauf::letzter_stand(&Restic::neu(programm), &Bund, uuid, punkt)
                }),
            },
        };
        (
            s.zustand.to_string(),
            s.ziel_name,
            s.letzte_zeit,
            s.anzahl,
            s.hinweis,
        )
    }

    /// Sichert jetzt auf das eingerichtete Ziel. Läuft auf einem eigenen Thread, damit
    /// der Dienst währenddessen weiter antwortet. Gibt eine Meldung zurück.
    async fn sichern_jetzt(&self) -> zbus::fdo::Result<String> {
        blocking::unblock(crate::einmal::einmal_sichern)
            .await
            .map_err(zbus::fdo::Error::Failed)
    }

    /// Installiert das fehlende Programm eines Prüfpunkts über PackageKit.
    ///
    /// `kennung` ist die Kennung eines Prüfpunkts (z. B. `sicherungsprogramm`), nie
    /// ein Paketname: Das Paket kommt aus der festen Liste im Kern. Polkit fragt den
    /// Nutzer dabei nach dem Passwort. Die Methode kehrt erst nach der Installation
    /// zurück und blockiert den Dienst dabei nicht (asynchron).
    async fn paket_installieren(&self, kennung: &str) -> zbus::fdo::Result<String> {
        let paket = eisscholle_core::pruefung::standard_pruefpunkte()
            .into_iter()
            .find(|p| p.kennung == kennung)
            .map(|p| p.paket)
            .ok_or_else(|| zbus::fdo::Error::InvalidArgs("Unbekannter Prüfpunkt".into()))?;
        crate::paketkit::installieren(paket)
            .await
            .map_err(zbus::fdo::Error::Failed)
    }

    /// Listet eingesteckte Datenträger, die als Sicherungsziel taugen.
    ///
    /// Nur lesend: Der Dienst hängt nichts ein und formatiert nichts. Ist udisks2
    /// nicht erreichbar, kommt ein D-Bus-Fehler mit lesbarer Meldung zurück.
    fn datentraeger(&self) -> zbus::fdo::Result<Vec<DatentraegerZeile>> {
        let liste = udisks::datentraeger_lesen()
            .map_err(|e| zbus::fdo::Error::Failed(format!("udisks2 nicht erreichbar: {e}")))?;
        Ok(liste.iter().map(zeile_aus_datentraeger).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eisscholle_core::pruefung::standard_pruefpunkte;
    use std::path::PathBuf;

    /// Ein gefundenes Programm wird als „ok" mit Pfad übertragen.
    #[test]
    fn gefundenes_programm_wird_ok_mit_pfad() {
        let ergebnis = Pruefergebnis {
            punkt: standard_pruefpunkte().remove(0),
            status: Pruefstatus::InOrdnung,
            gefunden: Some(PathBuf::from("/usr/bin/udisksctl")),
        };
        let (kennung, status, pfad) = zeile_aus_ergebnis(&ergebnis);
        assert_eq!(kennung, "plattenerkennung");
        assert_eq!(status, "ok");
        assert_eq!(pfad, "/usr/bin/udisksctl");
    }

    /// Ein fehlendes Programm wird als „fehlt" mit leerem Pfad übertragen.
    #[test]
    fn fehlendes_programm_wird_fehlt_ohne_pfad() {
        let ergebnis = Pruefergebnis {
            punkt: standard_pruefpunkte().remove(2),
            status: Pruefstatus::Fehlt,
            gefunden: None,
        };
        let (_, status, pfad) = zeile_aus_ergebnis(&ergebnis);
        assert_eq!(status, "fehlt");
        assert!(pfad.is_empty());
    }

    /// Ein nicht eingehängter Datenträger hat einen leeren Einhängepunkt.
    #[test]
    fn datentraeger_zeile_ohne_einhaengepunkt() {
        let d = Datentraeger {
            gerat: "/dev/sdb1".into(),
            bezeichnung: "Sicherung".into(),
            uuid: "1234".into(),
            dateisystem: "ext4".into(),
            einhaengepunkt: None,
            groesse: 42,
        };
        let z = zeile_aus_datentraeger(&d);
        assert_eq!(z.0, "/dev/sdb1");
        assert!(z.4.is_empty());
        assert_eq!(z.5, 42);
    }
}
