// SPDX-License-Identifier: GPL-3.0-or-later
//! Die beiden Abläufe, die der Dienst anbietet: Sicherung einrichten und sichern.
//!
//! Sie sind hier von D-Bus und udisks getrennt geschrieben: Sie bekommen den
//! Einhängepunkt des Datenträgers, das restic-Programm und die Schlüsselablage
//! als Parameter. So lassen sie sich mit einer Ersatz-Ablage und echtem restic
//! prüfen, ohne Bus und ohne echte Platte.
//!
//! **Sicherheitsregeln:**
//! * Ein vorhandener Ordner `Eisscholle-Sicherung` wird nie überschrieben oder
//!   neu angelegt; wer ihn schon hat, bekommt eine Meldung statt Datenverlust.
//! * Der Schlüssel wird **zuerst** im Schlüsselbund abgelegt und erst dann das
//!   Repository angelegt. So gibt es nie ein verschlüsseltes Repository, zu dem
//!   nirgends ein Schlüssel existiert.

use std::path::{Component, Path, PathBuf};

use eisscholle_core::schluessel::neuer_schluessel;
use eisscholle_core::sicherung::{Dateiversion, Repository, Restic, Zusammenfassung};

use crate::schluesselbund;

/// Name des Ordners auf dem Datenträger, in dem die Sicherung liegt.
pub const REPOSITORY_ORDNER: &str = "Eisscholle-Sicherung";

/// Wo Passwörter abgelegt und gelesen werden (echt: Schlüsselbund, im Test: Speicher).
pub trait Schluesselablage {
    /// Legt das Passwort zum Datenträger mit dieser UUID ab.
    fn speichern(&self, uuid: &str, passwort: &str) -> Result<(), String>;
    /// Liest das Passwort; `None`, wenn keines abgelegt ist.
    fn lesen(&self, uuid: &str) -> Result<Option<String>, String>;
}

/// Die echte Ablage im Schlüsselbund des Nutzers.
pub struct Bund;

impl Schluesselablage for Bund {
    fn speichern(&self, uuid: &str, passwort: &str) -> Result<(), String> {
        schluesselbund::speichern(uuid, passwort)
    }
    fn lesen(&self, uuid: &str) -> Result<Option<String>, String> {
        schluesselbund::lesen(uuid)
    }
}

/// Ordner des Repositories auf dem eingehängten Datenträger.
fn repository_pfad(einhaengepunkt: &Path) -> PathBuf {
    einhaengepunkt.join(REPOSITORY_ORDNER)
}

/// Richtet die Sicherung auf dem Datenträger ein und gibt den Wiederherstellungsschlüssel zurück.
///
/// Der Aufrufer muss ihn dem Nutzer **einmal** zeigen.
pub fn einrichten(
    restic: &Restic,
    ablage: &dyn Schluesselablage,
    uuid: &str,
    einhaengepunkt: &Path,
) -> Result<String, String> {
    let pfad = repository_pfad(einhaengepunkt);
    if pfad.exists() {
        return Err(format!(
            "Auf diesem Datenträger gibt es schon einen Ordner „{REPOSITORY_ORDNER}“. \
             Die Eisscholle legt nichts darüber, um keine Daten zu gefährden."
        ));
    }
    let schluessel = neuer_schluessel().map_err(|e| format!("Zufall nicht verfügbar: {e}"))?;
    ablage.speichern(uuid, &schluessel)?;
    let repo = Repository {
        pfad,
        passwort: schluessel.clone(),
    };
    restic.anlegen(&repo).map_err(|e| e.to_string())?;
    Ok(schluessel)
}

/// Sichert die Ordner `quellen` auf den eingerichteten Datenträger.
pub fn sichern(
    restic: &Restic,
    ablage: &dyn Schluesselablage,
    uuid: &str,
    einhaengepunkt: &Path,
    quellen: &[&Path],
) -> Result<Zusammenfassung, String> {
    let passwort = ablage.lesen(uuid)?.ok_or_else(|| {
        "Für diesen Datenträger ist noch keine Sicherung eingerichtet.".to_string()
    })?;
    let repo = Repository {
        pfad: repository_pfad(einhaengepunkt),
        passwort,
    };
    restic.sichern(&repo, quellen).map_err(|e| e.to_string())
}

/// Prüft einen Dateipfad, den eine Oberfläche oder ein Menü schickt.
///
/// Er muss absolut sein, im Zuhause des Nutzers liegen und darf keine `..`
/// enthalten. So kann über den Dienst nichts außerhalb des eigenen Zuhauses
/// abgefragt oder daneben abgelegt werden.
pub fn pfad_pruefen(home: &Path, pfad: &str) -> Result<PathBuf, String> {
    let pfad = PathBuf::from(pfad);
    if !pfad.is_absolute() {
        return Err("Der Pfad muss vollständig angegeben werden.".into());
    }
    if pfad.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err("Der Pfad darf kein „..“ enthalten.".into());
    }
    if !pfad.starts_with(home) {
        return Err("Die Eisscholle sichert nur das eigene Zuhause.".into());
    }
    Ok(pfad)
}

/// Baut das Repository aus Einhängepunkt und gespeichertem Passwort.
fn repository_oeffnen(
    ablage: &dyn Schluesselablage,
    uuid: &str,
    einhaengepunkt: &Path,
) -> Result<Repository, String> {
    let passwort = ablage.lesen(uuid)?.ok_or_else(|| {
        "Für diesen Datenträger ist noch keine Sicherung eingerichtet.".to_string()
    })?;
    Ok(Repository {
        pfad: repository_pfad(einhaengepunkt),
        passwort,
    })
}

/// Verbindet den Datenträger mit einer vorhandenen Sicherung (z. B. auf einem neuen
/// Rechner): prüft den Wiederherstellungsschlüssel und legt ihn im Schlüsselbund ab.
///
/// Es wird nur gelesen. Gibt die Zahl der Versionen zurück. Ein falscher Schlüssel
/// wird **nicht** gespeichert.
pub fn verbinden(
    restic: &Restic,
    ablage: &dyn Schluesselablage,
    uuid: &str,
    einhaengepunkt: &Path,
    schluessel: &str,
) -> Result<usize, String> {
    let pfad = repository_pfad(einhaengepunkt);
    if !pfad.is_dir() {
        return Err(format!(
            "Auf diesem Datenträger gibt es keinen Ordner „{REPOSITORY_ORDNER}“."
        ));
    }
    // Der Schlüssel besteht aus Großbuchstaben und Ziffern; Leerzeichen am Rand und
    // Kleinschreibung beim Abtippen sollen nicht stören.
    let schluessel = schluessel.trim().to_uppercase();
    let repo = Repository {
        pfad,
        passwort: schluessel.clone(),
    };
    let anzahl = restic.schluessel_pruefen(&repo).map_err(|_| {
        "Der Wiederherstellungsschlüssel passt nicht zu dieser Sicherung. Prüfe die Eingabe."
            .to_string()
    })?;
    ablage.speichern(uuid, &schluessel)?;
    Ok(anzahl)
}

/// Holt die neueste Version komplett in einen **neuen** Ordner im Zuhause.
///
/// Gibt den Ordner zurück, in dem das gesicherte Zuhause liegt. Das aktuelle Zuhause
/// wird nicht angefasst.
pub fn wiederherstellen(
    restic: &Restic,
    ablage: &dyn Schluesselablage,
    uuid: &str,
    einhaengepunkt: &Path,
    ziel: &Path,
) -> Result<PathBuf, String> {
    let repo = repository_oeffnen(ablage, uuid, einhaengepunkt)?;
    let version = restic
        .neueste_zurueckholen(&repo, ziel)
        .map_err(|e| e.to_string())?;
    let quelle = version
        .paths
        .first()
        .ok_or("Die Version nennt keinen Ordner.")?;
    Ok(ziel.join(quelle.trim_start_matches('/')))
}

/// Zeit der letzten Version und Zahl der Versionen im Repository.
pub fn letzter_stand(
    restic: &Restic,
    ablage: &dyn Schluesselablage,
    uuid: &str,
    einhaengepunkt: &Path,
) -> Result<(Option<String>, usize), String> {
    let repo = repository_oeffnen(ablage, uuid, einhaengepunkt)?;
    let versionen = restic.versionen(&repo).map_err(|e| e.to_string())?;
    Ok((versionen.first().map(|v| v.time.clone()), versionen.len()))
}

/// Listet die früheren Fassungen einer Datei (neueste zuerst).
pub fn dateiversionen(
    restic: &Restic,
    ablage: &dyn Schluesselablage,
    uuid: &str,
    einhaengepunkt: &Path,
    datei: &Path,
) -> Result<Vec<Dateiversion>, String> {
    let repo = repository_oeffnen(ablage, uuid, einhaengepunkt)?;
    restic
        .dateiversionen(&repo, datei)
        .map_err(|e| e.to_string())
}

/// Holt eine frühere Fassung als Kopie neben die Datei und gibt den Pfad der Kopie zurück.
///
/// Das Original wird nie verändert. Die Fassung wird zuvor in der Liste der
/// Fassungen **dieser** Datei nachgeschlagen; eine fremde Version wird abgelehnt.
pub fn datei_holen(
    restic: &Restic,
    ablage: &dyn Schluesselablage,
    uuid: &str,
    einhaengepunkt: &Path,
    datei: &Path,
    snapshot_id: &str,
) -> Result<PathBuf, String> {
    let repo = repository_oeffnen(ablage, uuid, einhaengepunkt)?;
    let fassungen = restic
        .dateiversionen(&repo, datei)
        .map_err(|e| e.to_string())?;
    let fassung = fassungen
        .iter()
        .find(|f| f.snapshot_id == snapshot_id)
        .ok_or("Diese Version gehört nicht zu dieser Datei.")?;
    restic
        .datei_als_kopie_holen(&repo, fassung, datei)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;

    /// Ersatz-Ablage im Speicher.
    #[derive(Default)]
    struct Speicher(RefCell<HashMap<String, String>>);

    impl Schluesselablage for Speicher {
        fn speichern(&self, uuid: &str, passwort: &str) -> Result<(), String> {
            self.0.borrow_mut().insert(uuid.into(), passwort.into());
            Ok(())
        }
        fn lesen(&self, uuid: &str) -> Result<Option<String>, String> {
            Ok(self.0.borrow().get(uuid).cloned())
        }
    }

    /// Sucht restic; ohne restic werden die Tests still übersprungen.
    fn restic() -> Option<Restic> {
        eisscholle_core::pruefung::finde_programm(
            "restic",
            &eisscholle_core::pruefung::suchpfade_aus_umgebung(),
        )
        .map(Restic::neu)
    }

    fn temp(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("eisscholle-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    /// Vollständiger Weg: einrichten, sichern, nochmal einrichten wird abgelehnt.
    #[test]
    fn einrichten_und_sichern() {
        let Some(restic) = restic() else { return };
        let platte = temp("platte");
        let home = temp("home");
        std::fs::write(home.join("a.txt"), "hallo").unwrap();
        let ablage = Speicher::default();

        let schluessel = einrichten(&restic, &ablage, "UUID-1", &platte).unwrap();
        assert_eq!(schluessel.len(), 39, "8 Gruppen zu 4 plus 7 Bindestriche");
        assert_eq!(
            ablage.lesen("UUID-1").unwrap().as_deref(),
            Some(schluessel.as_str())
        );

        let z = sichern(&restic, &ablage, "UUID-1", &platte, &[home.as_path()]).unwrap();
        assert_eq!(z.files_new, 1);

        let nochmal = einrichten(&restic, &ablage, "UUID-1", &platte);
        assert!(nochmal.unwrap_err().contains("schon einen Ordner"));

        let _ = std::fs::remove_dir_all(&platte);
        let _ = std::fs::remove_dir_all(&home);
    }

    /// Ohne eingerichtete Sicherung gibt es eine verständliche Meldung.
    #[test]
    fn sichern_ohne_einrichtung_meldet_das() {
        let Some(restic) = restic() else { return };
        let platte = temp("leer");
        let fehler = sichern(&restic, &Speicher::default(), "X", &platte, &[]).unwrap_err();
        assert!(fehler.contains("noch keine Sicherung eingerichtet"));
        let _ = std::fs::remove_dir_all(&platte);
    }

    /// Nur Pfade im eigenen Zuhause, vollständig und ohne „..“, werden angenommen.
    #[test]
    fn pfadpruefung() {
        let home = Path::new("/home/anna");
        assert!(pfad_pruefen(home, "/home/anna/a/b.txt").is_ok());
        assert!(pfad_pruefen(home, "relativ/b.txt").is_err());
        assert!(pfad_pruefen(home, "/etc/passwd").is_err());
        assert!(pfad_pruefen(home, "/home/anna/../root/x").is_err());
        assert!(
            pfad_pruefen(home, "/home/annabel/x").is_err(),
            "ähnlicher Name ist kein Unterordner"
        );
    }

    /// Ganzer Weg über die Abläufe: sichern, ändern, sichern, ältere Fassung holen.
    #[test]
    fn versionen_und_holen() {
        let Some(restic) = restic() else { return };
        let platte = temp("v-platte");
        let home = temp("v-home");
        let datei = home.join("brief.txt");
        std::fs::write(&datei, "alt").unwrap();
        let ablage = Speicher::default();
        einrichten(&restic, &ablage, "U", &platte).unwrap();
        sichern(&restic, &ablage, "U", &platte, &[home.as_path()]).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(30));
        std::fs::write(&datei, "neu und länger").unwrap();
        sichern(&restic, &ablage, "U", &platte, &[home.as_path()]).unwrap();

        let v = dateiversionen(&restic, &ablage, "U", &platte, &datei).unwrap();
        assert_eq!(v.len(), 2);
        let kopie = datei_holen(&restic, &ablage, "U", &platte, &datei, &v[1].snapshot_id).unwrap();
        assert_eq!(std::fs::read_to_string(kopie).unwrap(), "alt");
        assert!(datei_holen(&restic, &ablage, "U", &platte, &datei, "gibtsnicht").is_err());

        let _ = std::fs::remove_dir_all(&platte);
        let _ = std::fs::remove_dir_all(&home);
    }

    /// Neuer Rechner: Sicherung verbinden (falscher Schlüssel wird nicht gespeichert),
    /// dann neueste Version in einen neuen Ordner zurückholen.
    #[test]
    fn verbinden_und_wiederherstellen() {
        let Some(restic) = restic() else { return };
        let platte = temp("w-platte");
        let home = temp("w-home");
        std::fs::write(home.join("wichtig.txt"), "daten").unwrap();
        let alt = Speicher::default();
        let schluessel = einrichten(&restic, &alt, "U", &platte).unwrap();
        sichern(&restic, &alt, "U", &platte, &[home.as_path()]).unwrap();

        // „Neuer Rechner": leerer Schlüsselbund.
        let neu = Speicher::default();
        assert!(verbinden(&restic, &neu, "U", &platte, "FALSCH-FALSCH").is_err());
        assert_eq!(
            neu.lesen("U").unwrap(),
            None,
            "falscher Schlüssel wird nicht gespeichert"
        );
        let getippt = format!("  {}  ", schluessel.to_lowercase());
        assert_eq!(verbinden(&restic, &neu, "U", &platte, &getippt).unwrap(), 1);
        assert!(neu.lesen("U").unwrap().is_some());

        let ziel = temp("w-ziel").join("Wiederhergestellt");
        let ordner = wiederherstellen(&restic, &neu, "U", &platte, &ziel).unwrap();
        assert_eq!(
            std::fs::read_to_string(ordner.join("wichtig.txt")).unwrap(),
            "daten"
        );
        assert!(
            wiederherstellen(&restic, &neu, "U", &platte, &ziel).is_err(),
            "Ordner gibt es schon"
        );

        let leer = temp("w-leer");
        assert!(
            verbinden(&restic, &neu, "U", &leer, &schluessel).is_err(),
            "kein Repository dort"
        );
        for p in [&platte, &home, &leer, ziel.parent().unwrap()] {
            let _ = std::fs::remove_dir_all(p);
        }
    }
}
