// SPDX-License-Identifier: GPL-3.0-or-later
//! Systemprüfung: Sind die Programme da, auf die sich die Eisscholle stützt?
//!
//! Das ist die Logik hinter der Karte „Systemprüfung" auf der Einstellungsseite
//! (siehe UI-Design). Sie beantwortet drei Fragen, jeweils mit einem Haken oder
//! einem Hinweis:
//!
//! 1. Gibt es die Plattenerkennung (`udisksctl`)?
//! 2. Gibt es einen Schlüsselbund (KWallet oder GNOME-Schlüsselbund)?
//! 3. Gibt es das Sicherungsprogramm `restic`?
//!
//! **Warum so?** Die Eisscholle soll nicht ins System eingreifen. Fehlt etwas,
//! installieren wir es nicht heimlich, sondern sagen dem Nutzer genau, welchen
//! Befehl er ausführen kann. Die Prüfung selbst verändert nichts und startet kein
//! einziges der gesuchten Programme; sie schaut nur, ob eine ausführbare Datei im
//! Suchpfad liegt.
//!
//! Die Suchpfade werden als Parameter übergeben (statt immer `PATH` zu lesen).
//! Das macht die Funktionen testbar, ohne die Umgebung des Testprozesses zu
//! verbiegen.

use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// Ergebnis einer einzelnen Prüfung.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pruefstatus {
    /// Mindestens eines der gesuchten Programme wurde gefunden.
    InOrdnung,
    /// Keines der gesuchten Programme wurde gefunden.
    Fehlt,
}

/// Beschreibt, was geprüft wird und was der Nutzer tun kann, wenn es fehlt.
///
/// Die Felder sind `&'static str`, weil die Prüfpunkte fest im Programm stehen und
/// nie zur Laufzeit entstehen. Das spart Kopien und macht den Typ trivial klonbar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pruefpunkt {
    /// Technischer, stabiler Name (z. B. für Skripte oder Tests), ohne Umlaute.
    pub kennung: &'static str,
    /// Name, wie er in der Oberfläche steht.
    pub anzeigename: &'static str,
    /// Programme, von denen eines genügt. Die Reihenfolge ist die Rangfolge:
    /// Gemeldet wird das erste, das gefunden wird.
    pub programme: &'static [&'static str],
    /// Befehl für Debian/Ubuntu, mit dem der Nutzer das Fehlende nachinstalliert.
    pub installationsbefehl: &'static str,
    /// Name des Debian-Pakets, das das Fehlende bringt. Nur dieser feste Name wird
    /// je an die Paketverwaltung gegeben (nie ein Name von außen), siehe Dienst.
    pub paket: &'static str,
}

/// Ergebnis der Prüfung eines [`Pruefpunkt`]s.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pruefergebnis {
    /// Der geprüfte Punkt (mitgegeben, damit die Oberfläche alles an einer Stelle hat).
    pub punkt: Pruefpunkt,
    /// Haken oder Hinweis.
    pub status: Pruefstatus,
    /// Vollständiger Pfad des gefundenen Programms; `None`, wenn nichts gefunden wurde.
    pub gefunden: Option<PathBuf>,
}

/// Die festen Prüfpunkte der Eisscholle, in der Reihenfolge der Oberfläche.
///
/// Zum Schlüsselbund: Plasma bringt mit `kwalletd6` einen Dienst mit, der die
/// Schnittstelle „Secret Service" bereitstellt. Deshalb zählt dort auch ein
/// GNOME-Schlüsselbund als Ersatz. Für den Installationshinweis nehmen wir das
/// KDE-Paket, weil die Zielsysteme auf KDE Plasma laufen.
pub fn standard_pruefpunkte() -> Vec<Pruefpunkt> {
    vec![
        Pruefpunkt {
            kennung: "plattenerkennung",
            anzeigename: "Plattenerkennung",
            programme: &["udisksctl"],
            installationsbefehl: "sudo apt install udisks2",
            paket: "udisks2",
        },
        Pruefpunkt {
            kennung: "schluesselbund",
            anzeigename: "Schlüsselbund",
            programme: &["kwalletd6", "gnome-keyring-daemon"],
            installationsbefehl: "sudo apt install kwallet6",
            paket: "kwallet6",
        },
        Pruefpunkt {
            kennung: "sicherungsprogramm",
            anzeigename: "Sicherungsprogramm (restic)",
            programme: &["restic"],
            installationsbefehl: "sudo apt install restic",
            paket: "restic",
        },
    ]
}

/// Liest die Suchpfade aus der Umgebungsvariable `PATH`.
///
/// Fehlt `PATH` ganz, kommt eine leere Liste zurück; dann findet die Prüfung
/// nichts und meldet ehrlich „fehlt", statt zu raten.
pub fn suchpfade_aus_umgebung() -> Vec<PathBuf> {
    match env::var_os("PATH") {
        Some(pfad) => env::split_paths(&pfad).collect(),
        None => Vec::new(),
    }
}

/// Prüft, ob unter `pfad` eine ausführbare, normale Datei liegt.
///
/// „Ausführbar" heißt hier: irgendein Ausführungsbit ist gesetzt. Das genügt für
/// die Frage „ist das Programm installiert?". Ob der aktuelle Nutzer es wirklich
/// starten darf, klärt erst der Start selbst.
fn ist_ausfuehrbar(pfad: &Path) -> bool {
    match fs::metadata(pfad) {
        Ok(daten) => daten.is_file() && daten.permissions().mode() & 0o111 != 0,
        Err(_) => false,
    }
}

/// Sucht ein Programm anhand seines Namens in den angegebenen Suchpfaden.
///
/// Namen mit Schrägstrich werden abgelehnt (`None`). Warum: Ein Name wie
/// `../../bin/sh` würde sonst aus dem Suchverzeichnis herausführen, und wir
/// würden etwas „finden", das gar nicht im Suchpfad liegt.
pub fn finde_programm(name: &str, suchpfade: &[PathBuf]) -> Option<PathBuf> {
    if name.is_empty() || name.contains('/') {
        return None;
    }
    suchpfade
        .iter()
        .map(|verzeichnis| verzeichnis.join(name))
        .find(|kandidat| ist_ausfuehrbar(kandidat))
}

/// Prüft einen einzelnen [`Pruefpunkt`].
///
/// Die Programme werden in der Reihenfolge von [`Pruefpunkt::programme`] gesucht;
/// der erste Treffer gewinnt.
pub fn pruefe_punkt(punkt: &Pruefpunkt, suchpfade: &[PathBuf]) -> Pruefergebnis {
    let gefunden = punkt
        .programme
        .iter()
        .find_map(|name| finde_programm(name, suchpfade));
    let status = if gefunden.is_some() {
        Pruefstatus::InOrdnung
    } else {
        Pruefstatus::Fehlt
    };
    Pruefergebnis {
        punkt: punkt.clone(),
        status,
        gefunden,
    }
}

/// Prüft alle [`standard_pruefpunkte`] in einem Rutsch.
pub fn pruefe_alle(suchpfade: &[PathBuf]) -> Vec<Pruefergebnis> {
    standard_pruefpunkte()
        .iter()
        .map(|punkt| pruefe_punkt(punkt, suchpfade))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// Zähler, damit parallel laufende Tests nie dasselbe Verzeichnis benutzen.
    static ZAEHLER: AtomicU32 = AtomicU32::new(0);

    /// Legt ein frisches, leeres Verzeichnis im Temp-Ordner an.
    fn neues_tempverzeichnis() -> PathBuf {
        let nummer = ZAEHLER.fetch_add(1, Ordering::SeqCst);
        let pfad =
            env::temp_dir().join(format!("eisscholle-test-{}-{}", std::process::id(), nummer));
        fs::create_dir_all(&pfad).expect("Testverzeichnis anlegen");
        pfad
    }

    /// Schreibt eine winzige Datei und setzt die Rechte (ausführbar oder nicht).
    fn schreibe_programm(verzeichnis: &Path, name: &str, ausfuehrbar: bool) {
        let datei = verzeichnis.join(name);
        fs::write(&datei, "#!/bin/sh\n").expect("Testdatei schreiben");
        let rechte = if ausfuehrbar { 0o755 } else { 0o644 };
        fs::set_permissions(&datei, fs::Permissions::from_mode(rechte)).expect("Rechte setzen");
    }

    #[test]
    fn findet_ausfuehrbares_programm() {
        let dir = neues_tempverzeichnis();
        schreibe_programm(&dir, "restic", true);
        let treffer = finde_programm("restic", std::slice::from_ref(&dir));
        assert_eq!(treffer, Some(dir.join("restic")));
        fs::remove_dir_all(&dir).expect("aufräumen");
    }

    #[test]
    fn ignoriert_nicht_ausfuehrbare_datei() {
        let dir = neues_tempverzeichnis();
        schreibe_programm(&dir, "restic", false);
        assert_eq!(finde_programm("restic", std::slice::from_ref(&dir)), None);
        fs::remove_dir_all(&dir).expect("aufräumen");
    }

    #[test]
    fn meldet_nichts_bei_fehlendem_programm() {
        let dir = neues_tempverzeichnis();
        assert_eq!(
            finde_programm("gibtsnicht", std::slice::from_ref(&dir)),
            None
        );
        fs::remove_dir_all(&dir).expect("aufräumen");
    }

    #[test]
    fn lehnt_namen_mit_schraegstrich_ab() {
        let dir = neues_tempverzeichnis();
        schreibe_programm(&dir, "restic", true);
        // Selbst wenn die Datei existiert: Pfadangaben sind keine Programmnamen.
        assert_eq!(finde_programm("./restic", std::slice::from_ref(&dir)), None);
        assert_eq!(
            finde_programm("../x/restic", std::slice::from_ref(&dir)),
            None
        );
        assert_eq!(finde_programm("", std::slice::from_ref(&dir)), None);
        fs::remove_dir_all(&dir).expect("aufräumen");
    }

    #[test]
    fn nimmt_den_ersten_treffer_der_rangfolge() {
        let dir = neues_tempverzeichnis();
        // Beide Alternativen des Schlüsselbunds vorhanden: KWallet steht vorn.
        schreibe_programm(&dir, "gnome-keyring-daemon", true);
        schreibe_programm(&dir, "kwalletd6", true);
        let punkt = standard_pruefpunkte()
            .into_iter()
            .find(|p| p.kennung == "schluesselbund")
            .expect("Prüfpunkt vorhanden");
        let ergebnis = pruefe_punkt(&punkt, std::slice::from_ref(&dir));
        assert_eq!(ergebnis.status, Pruefstatus::InOrdnung);
        assert_eq!(ergebnis.gefunden, Some(dir.join("kwalletd6")));
        fs::remove_dir_all(&dir).expect("aufräumen");
    }

    #[test]
    fn alle_punkte_fehlen_in_leerem_suchpfad() {
        let dir = neues_tempverzeichnis();
        let ergebnisse = pruefe_alle(std::slice::from_ref(&dir));
        assert_eq!(ergebnisse.len(), 3);
        for e in &ergebnisse {
            assert_eq!(e.status, Pruefstatus::Fehlt);
            assert!(e.gefunden.is_none());
            // Jeder Hinweis muss etwas enthalten, das man kopieren kann.
            assert!(e.punkt.installationsbefehl.starts_with("sudo apt install "));
        }
        fs::remove_dir_all(&dir).expect("aufräumen");
    }

    /// Befehl und Paketname gehören zusammen: der Befehl nennt genau das Paket.
    #[test]
    fn befehl_nennt_das_paket() {
        for p in standard_pruefpunkte() {
            assert_eq!(
                p.installationsbefehl,
                format!("sudo apt install {}", p.paket)
            );
        }
    }

    #[test]
    fn kennungen_sind_eindeutig() {
        let punkte = standard_pruefpunkte();
        for (i, a) in punkte.iter().enumerate() {
            for b in &punkte[i + 1..] {
                assert_ne!(a.kennung, b.kennung);
            }
        }
    }
}
