// SPDX-License-Identifier: GPL-3.0-or-later
//! Sicherung und Versionen über `restic`.
//!
//! **Warum restic?** Eine eigene Sicherungs-Engine zu bauen wäre riskant: Fehler
//! dort kosten Daten. restic ist erprobt, verschlüsselt, dedupliziert und legt
//! jede Sicherung als Schnappschuss („Version") ab. Die Eisscholle ruft es als
//! Programm auf und liest die JSON-Ausgabe; sie ersetzt es nicht.
//!
//! **Passwort:** restic bekommt es über die Umgebungsvariable `RESTIC_PASSWORD`
//! des Kindprozesses, nie über die Befehlszeile (dort wäre es in der Prozessliste
//! für andere Nutzer sichtbar). Wo das Passwort dauerhaft liegt (Schlüsselbund),
//! entscheidet der Aufrufer; dieses Modul bekommt es nur übergeben.
//!
//! **Keine Eingriffe:** Es wird nur gelesen (Sicherungsquelle) und im gewählten
//! Repository geschrieben. Nichts außerhalb davon wird verändert.

use std::fmt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::Deserialize;

/// Was bei Aufrufen von restic schiefgehen kann.
#[derive(Debug)]
pub enum Fehler {
    /// restic ließ sich nicht starten (z. B. Datei nicht ausführbar).
    Start(std::io::Error),
    /// restic lief, meldete aber einen Fehler (Exit-Code, Meldung von stderr).
    Fehlgeschlagen {
        /// Exit-Code von restic, `None` bei Abbruch durch ein Signal.
        code: Option<i32>,
        /// Text, den restic auf stderr ausgegeben hat (gekürzt und bereinigt).
        meldung: String,
    },
    /// Die Ausgabe von restic war kein erwartetes JSON.
    Auswertung(String),
}

impl fmt::Display for Fehler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Fehler::Start(e) => write!(f, "restic konnte nicht gestartet werden: {e}"),
            Fehler::Fehlgeschlagen { code, meldung } => match code {
                Some(c) => write!(f, "restic meldet Fehler (Code {c}): {meldung}"),
                None => write!(f, "restic wurde abgebrochen: {meldung}"),
            },
            Fehler::Auswertung(was) => write!(f, "Ausgabe von restic nicht lesbar: {was}"),
        }
    }
}

impl std::error::Error for Fehler {}

/// Ein Sicherungsziel: Ordner des Repositories plus Passwort.
///
/// `Debug` ist bewusst von Hand geschrieben, damit das Passwort nie versehentlich
/// in einem Log landet.
#[derive(Clone)]
pub struct Repository {
    /// Ordner auf dem Sicherungsdatenträger, in dem restic seine Daten ablegt.
    pub pfad: PathBuf,
    /// Passwort des Repositories (siehe Moduldoku zur Weitergabe).
    pub passwort: String,
}

impl fmt::Debug for Repository {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Repository")
            .field("pfad", &self.pfad)
            .field("passwort", &"<verborgen>")
            .finish()
    }
}

/// Eine gespeicherte Version (restic-Schnappschuss).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Version {
    /// Vollständige Kennung des Schnappschusses.
    pub id: String,
    /// Zeitpunkt der Sicherung im Format RFC 3339 (so wie restic ihn liefert).
    pub time: String,
    /// Gesicherte Ordner.
    pub paths: Vec<String>,
    /// Rechnername, von dem gesichert wurde.
    #[serde(default)]
    pub hostname: String,
}

impl Version {
    /// Kurzform der Kennung (die ersten acht Zeichen, wie restic sie anzeigt).
    pub fn kurz_id(&self) -> &str {
        self.id.get(..8).unwrap_or(&self.id)
    }
}

/// Zusammenfassung einer abgeschlossenen Sicherung.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Zusammenfassung {
    /// Kennung der neuen Version.
    pub snapshot_id: String,
    /// Neu gesicherte Dateien.
    pub files_new: u64,
    /// Geänderte Dateien.
    pub files_changed: u64,
    /// Unveränderte Dateien (kosten fast keinen Platz).
    pub files_unmodified: u64,
    /// Verarbeitete Datenmenge in Bytes.
    pub total_bytes_processed: u64,
}

/// Ordner, die nie mitgesichert werden: Zwischenspeicher und Papierkorb.
///
/// Sie sind groß, ersetzbar und machen Versionen nur unübersichtlich.
pub fn standard_ausschluesse() -> &'static [&'static str] {
    &[".cache", ".local/share/Trash"]
}

/// Liest die JSON-Liste von `restic snapshots --json`.
///
/// Das Ergebnis ist nach Zeit sortiert, neueste zuerst. Als eigene Funktion, damit
/// sie ohne restic testbar ist.
pub fn versionen_lesen(json: &str) -> Result<Vec<Version>, Fehler> {
    // restic gibt `null` statt `[]` aus, wenn es noch keine Schnappschüsse gibt.
    let roh: Option<Vec<Version>> =
        serde_json::from_str(json).map_err(|e| Fehler::Auswertung(e.to_string()))?;
    let mut liste = roh.unwrap_or_default();
    // RFC-3339-Zeiten mit gleichem Offset sortieren als Text richtig; über
    // Zeitzonen hinweg wäre das falsch. Der Rechner sichert aber immer in
    // seiner eigenen Zeitzone, daher genügt es hier, und restic liefert ohnehin
    // aufsteigend. Wir drehen nur um.
    liste.reverse();
    Ok(liste)
}

/// Sucht in der Ausgabe von `restic backup --json` die Abschlusszeile.
pub fn zusammenfassung_lesen(ausgabe: &str) -> Result<Zusammenfassung, Fehler> {
    for zeile in ausgabe.lines().rev() {
        let Ok(wert) = serde_json::from_str::<serde_json::Value>(zeile) else {
            continue;
        };
        if wert.get("message_type").and_then(|t| t.as_str()) == Some("summary") {
            return serde_json::from_value(wert).map_err(|e| Fehler::Auswertung(e.to_string()));
        }
    }
    Err(Fehler::Auswertung(
        "keine Zusammenfassung in der Ausgabe".into(),
    ))
}

/// Aufrufer für ein vorhandenes `restic`-Programm.
#[derive(Debug, Clone)]
pub struct Restic {
    /// Pfad zum Programm, z. B. von [`crate::pruefung::finde_programm`].
    pub programm: PathBuf,
}

impl Restic {
    /// Legt einen Aufrufer für das Programm unter `programm` an.
    pub fn neu(programm: impl Into<PathBuf>) -> Self {
        Self {
            programm: programm.into(),
        }
    }

    /// Führt restic mit den Argumenten aus und gibt stdout zurück.
    ///
    /// Das Passwort geht nur über die Umgebung des Kindprozesses. Die Sprache wird
    /// auf `C` gestellt, damit Meldungen unabhängig von der Systemsprache bleiben.
    fn ausfuehren(&self, repo: &Repository, args: &[&str]) -> Result<String, Fehler> {
        let ausgabe = Command::new(&self.programm)
            .arg("--repo")
            .arg(&repo.pfad)
            .args(args)
            .env("RESTIC_PASSWORD", &repo.passwort)
            .env("LC_ALL", "C")
            .stdin(Stdio::null())
            .output()
            .map_err(Fehler::Start)?;
        if !ausgabe.status.success() {
            let mut meldung = String::from_utf8_lossy(&ausgabe.stderr).trim().to_string();
            meldung.truncate(500);
            return Err(Fehler::Fehlgeschlagen {
                code: ausgabe.status.code(),
                meldung,
            });
        }
        Ok(String::from_utf8_lossy(&ausgabe.stdout).into_owned())
    }

    /// Legt ein neues, verschlüsseltes Repository an.
    pub fn anlegen(&self, repo: &Repository) -> Result<(), Fehler> {
        self.ausfuehren(repo, &["init", "--quiet"]).map(|_| ())
    }

    /// Sichert die angegebenen Ordner als neue Version.
    pub fn sichern(&self, repo: &Repository, quellen: &[&Path]) -> Result<Zusammenfassung, Fehler> {
        let mut args: Vec<String> = vec!["backup".into(), "--json".into()];
        for muster in standard_ausschluesse() {
            args.push("--exclude".into());
            args.push((*muster).into());
        }
        args.push("--tag".into());
        args.push("eisscholle".into());
        for q in quellen {
            args.push(q.to_string_lossy().into_owned());
        }
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let ausgabe = self.ausfuehren(repo, &args)?;
        zusammenfassung_lesen(&ausgabe)
    }

    /// Listet alle Versionen, neueste zuerst.
    pub fn versionen(&self, repo: &Repository) -> Result<Vec<Version>, Fehler> {
        let ausgabe = self.ausfuehren(repo, &["snapshots", "--json"])?;
        versionen_lesen(&ausgabe)
    }
}

/// Eine frühere Fassung einer einzelnen Datei.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dateiversion {
    /// Version (Schnappschuss), aus der diese Fassung geholt wird.
    pub snapshot_id: String,
    /// Zeitpunkt der Sicherung (RFC 3339).
    pub snapshot_zeit: String,
    /// Änderungszeit der Datei in dieser Fassung (RFC 3339); sie zeigt der Nutzer an.
    pub mtime: String,
    /// Größe der Datei in dieser Fassung, in Bytes.
    pub groesse: u64,
}

/// Ein Treffer von `restic find --json`: je Schnappschuss die passenden Einträge.
#[derive(Debug, Deserialize)]
struct FindTreffer {
    snapshot: String,
    matches: Vec<FindEintrag>,
}

/// Ein einzelner gefundener Eintrag in einem Schnappschuss.
#[derive(Debug, Deserialize)]
struct FindEintrag {
    path: String,
    #[serde(rename = "type")]
    art: String,
    mtime: String,
    size: Option<u64>,
}

/// Prüft, ob eine Datei zu einem Schnappschuss gehört, und gibt ihren Pfad darin zurück.
///
/// Die Eisscholle sichert immer mit **absoluten** Pfaden; restic legt sie dann
/// unverändert ab (`/home/anna/a.txt` bleibt `/home/anna/a.txt`). Die Datei gehört
/// dazu, wenn sie in einer der gesicherten Quellen liegt. `None`, wenn nicht.
pub fn pfad_im_schnappschuss(quellen: &[String], original: &Path) -> Option<String> {
    quellen
        .iter()
        .any(|q| original.starts_with(q))
        .then(|| original.to_string_lossy().into_owned())
}

/// Schützt Sonderzeichen für restics Mustersuche (`* ? [ ] \`) mit einem Rückwärtsstrich.
fn muster_schuetzen(name: &str) -> String {
    let mut aus = String::with_capacity(name.len());
    for z in name.chars() {
        if matches!(z, '*' | '?' | '[' | ']' | '\\') {
            aus.push('\\');
        }
        aus.push(z);
    }
    aus
}

/// Erzeugt den Namen der zurückgeholten Kopie: `brief (Version 2026-12-06 10-00).txt`.
///
/// Das Original wird dabei nie angefasst; die Kopie liegt daneben. `zeit` ist ein
/// RFC-3339-Zeitpunkt; ist er unlesbar, wird nur „Version" ohne Datum verwendet.
pub fn kopie_name(original: &Path, zeit: &str) -> PathBuf {
    let stempel = zeit
        .get(..16)
        .filter(|z| z.as_bytes().get(10) == Some(&b'T'))
        .map(|z| z.replace('T', " ").replace(':', "-"));
    let marke = match stempel {
        Some(st) => format!("Version {st}"),
        None => "Version".to_string(),
    };
    let stamm = original
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let name = match original.extension() {
        Some(endung) => format!("{stamm} ({marke}).{}", endung.to_string_lossy()),
        None => format!("{stamm} ({marke})"),
    };
    original.with_file_name(name)
}

/// Sorgt dafür, dass ein Name frei ist: hängt bei Bedarf ` (2)`, ` (3)` … an.
fn freier_name(wunsch: PathBuf) -> PathBuf {
    if !wunsch.exists() {
        return wunsch;
    }
    let stamm = wunsch
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let endung = wunsch.extension().map(|e| e.to_string_lossy().into_owned());
    for n in 2.. {
        let name = match &endung {
            Some(e) => format!("{stamm} ({n}).{e}"),
            None => format!("{stamm} ({n})"),
        };
        let kandidat = wunsch.with_file_name(name);
        if !kandidat.exists() {
            return kandidat;
        }
    }
    unreachable!("die Schleife endet erst mit einem freien Namen")
}

impl Restic {
    /// Listet die früheren Fassungen einer Datei, neueste zuerst.
    ///
    /// Fassungen, die sich nicht unterscheiden (gleiche Änderungszeit und Größe in
    /// mehreren Schnappschüssen), erscheinen nur einmal, und zwar mit dem neuesten
    /// Schnappschuss, der sie enthält.
    pub fn dateiversionen(
        &self,
        repo: &Repository,
        original: &Path,
    ) -> Result<Vec<Dateiversion>, Fehler> {
        let name = original
            .file_name()
            .ok_or_else(|| Fehler::Auswertung("Pfad ohne Dateinamen".into()))?
            .to_string_lossy();
        let schnappschuesse = self.versionen(repo)?;
        let muster = muster_schuetzen(&name);
        let ausgabe = self.ausfuehren(repo, &["find", "--json", "--", &muster])?;
        let treffer: Vec<FindTreffer> =
            serde_json::from_str(&ausgabe).map_err(|e| Fehler::Auswertung(e.to_string()))?;

        let mut ergebnis: Vec<Dateiversion> = Vec::new();
        for snap in &schnappschuesse {
            let Some(erwartet) = pfad_im_schnappschuss(&snap.paths, original) else {
                continue;
            };
            let Some(t) = treffer.iter().find(|t| t.snapshot == snap.id) else {
                continue;
            };
            let Some(eintrag) = t
                .matches
                .iter()
                .find(|m| m.path == erwartet && m.art == "file")
            else {
                continue;
            };
            let groesse = eintrag.size.unwrap_or(0);
            if ergebnis
                .iter()
                .any(|v| v.mtime == eintrag.mtime && v.groesse == groesse)
            {
                continue;
            }
            ergebnis.push(Dateiversion {
                snapshot_id: snap.id.clone(),
                snapshot_zeit: snap.time.clone(),
                mtime: eintrag.mtime.clone(),
                groesse,
            });
        }
        Ok(ergebnis)
    }

    /// Holt eine frühere Fassung als **Kopie neben das Original** zurück.
    ///
    /// Das Original bleibt unverändert. Die Datei wird zuerst in einen Ordner
    /// neben dem Ziel entpackt (gleiches Laufwerk, damit das Umbenennen sofort und
    /// ganz geschieht) und dann unter dem Kopiernamen abgelegt. Gibt den Pfad der
    /// Kopie zurück.
    pub fn datei_als_kopie_holen(
        &self,
        repo: &Repository,
        fassung: &Dateiversion,
        original: &Path,
    ) -> Result<PathBuf, Fehler> {
        let ordner = original
            .parent()
            .ok_or_else(|| Fehler::Auswertung("Pfad ohne Ordner".into()))?;
        let schnappschuesse = self.versionen(repo)?;
        let snap = schnappschuesse
            .iter()
            .find(|s| s.id == fassung.snapshot_id)
            .ok_or_else(|| Fehler::Auswertung("Version nicht mehr vorhanden".into()))?;
        let im_snap = pfad_im_schnappschuss(&snap.paths, original)
            .ok_or_else(|| Fehler::Auswertung("Datei gehört nicht zu dieser Version".into()))?;

        let zwischen = ordner.join(format!(".eisscholle-holen-{}", std::process::id()));
        std::fs::create_dir_all(&zwischen).map_err(Fehler::Start)?;
        let zwischen_str = zwischen.to_string_lossy().into_owned();
        let lauf = self.ausfuehren(
            repo,
            &[
                "restore",
                &fassung.snapshot_id,
                "--target",
                &zwischen_str,
                "--include",
                &im_snap,
            ],
        );
        let entpackt = zwischen.join(im_snap.trim_start_matches('/'));
        let ergebnis = lauf.and_then(|_| {
            let ziel = freier_name(kopie_name(original, &fassung.mtime));
            std::fs::rename(&entpackt, &ziel).map_err(Fehler::Start)?;
            Ok(ziel)
        });
        // Aufräumen in jedem Fall, damit kein Zwischenordner liegen bleibt.
        let _ = std::fs::remove_dir_all(&zwischen);
        ergebnis
    }
}

impl Restic {
    /// Prüft, ob das Repository mit diesem Passwort lesbar ist.
    ///
    /// Gibt die Zahl der Versionen zurück. Ein falscher Schlüssel ergibt einen
    /// Fehler, der Ordner bleibt unberührt (es wird nur gelesen).
    pub fn schluessel_pruefen(&self, repo: &Repository) -> Result<usize, Fehler> {
        self.versionen(repo).map(|v| v.len())
    }

    /// Holt die **neueste Version komplett** in einen neuen Ordner zurück.
    ///
    /// Der Zielordner darf noch nicht existieren: Die Eisscholle schreibt nie in
    /// einen vorhandenen Ordner und überschreibt nie das aktuelle Zuhause. Der
    /// Nutzer übernimmt, was er braucht, selbst aus dem Ergebnis.
    ///
    /// Gibt die zurückgeholte Version zurück (ihre `paths` sagen, wo darin das
    /// gesicherte Zuhause liegt).
    pub fn neueste_zurueckholen(&self, repo: &Repository, ziel: &Path) -> Result<Version, Fehler> {
        if ziel.exists() {
            return Err(Fehler::Auswertung(format!(
                "Der Ordner {} gibt es schon. Wähle einen neuen Namen.",
                ziel.display()
            )));
        }
        let neueste = self.versionen(repo)?.into_iter().next().ok_or_else(|| {
            Fehler::Auswertung("Das Repository enthält noch keine Version.".into())
        })?;
        let ziel_text = ziel.to_string_lossy().into_owned();
        let lauf = self.ausfuehren(repo, &["restore", &neueste.id, "--target", &ziel_text]);
        if let Err(e) = lauf {
            // Halb zurückgeholte Reste nicht liegen lassen.
            let _ = std::fs::remove_dir_all(ziel);
            return Err(e);
        }
        Ok(neueste)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BEISPIEL: &str = r#"[
        {"time":"2026-12-06T10:00:00.1+01:00","paths":["/home/v"],"hostname":"pc","id":"aaaaaaaa11112222"},
        {"time":"2026-12-07T10:00:00.1+01:00","paths":["/home/v"],"hostname":"pc","id":"bbbbbbbb33334444"}
    ]"#;

    /// Die neueste Version steht vorn.
    #[test]
    fn versionen_neueste_zuerst() {
        let v = versionen_lesen(BEISPIEL).unwrap();
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].kurz_id(), "bbbbbbbb");
    }

    /// `null` (noch nichts gesichert) ergibt eine leere Liste statt eines Fehlers.
    #[test]
    fn null_ist_leere_liste() {
        assert!(versionen_lesen("null").unwrap().is_empty());
    }

    /// Kaputtes JSON wird als Auswertungsfehler gemeldet.
    #[test]
    fn kaputtes_json_ist_fehler() {
        assert!(matches!(versionen_lesen("{"), Err(Fehler::Auswertung(_))));
    }

    /// Die Zusammenfassung wird zwischen Fortschrittszeilen gefunden.
    #[test]
    fn zusammenfassung_wird_gefunden() {
        let ausgabe = r#"{"message_type":"status","percent_done":0.5}
{"message_type":"summary","files_new":3,"files_changed":1,"files_unmodified":10,"total_bytes_processed":999,"snapshot_id":"abc123"}
"#;
        let z = zusammenfassung_lesen(ausgabe).unwrap();
        assert_eq!(z.files_new, 3);
        assert_eq!(z.snapshot_id, "abc123");
    }

    /// Fehlt die Abschlusszeile, ist das ein Fehler.
    #[test]
    fn ohne_zusammenfassung_ist_fehler() {
        assert!(zusammenfassung_lesen(r#"{"message_type":"status"}"#).is_err());
    }

    /// Das Passwort taucht in der Debug-Ausgabe nicht auf.
    #[test]
    fn passwort_bleibt_im_debug_verborgen() {
        let repo = Repository {
            pfad: "/x".into(),
            passwort: "geheim123".into(),
        };
        assert!(!format!("{repo:?}").contains("geheim123"));
    }

    /// Ende-zu-Ende mit echtem restic: anlegen, sichern, ändern, erneut sichern.
    /// Läuft nur, wenn `restic` im Suchpfad liegt, sonst wird übersprungen.
    #[test]
    fn echter_kreislauf_mit_restic() {
        let Some(programm) =
            crate::pruefung::finde_programm("restic", &crate::pruefung::suchpfade_aus_umgebung())
        else {
            eprintln!("restic nicht gefunden, Test übersprungen");
            return;
        };
        let basis = std::env::temp_dir().join(format!("eisscholle-test-{}", std::process::id()));
        let quelle = basis.join("home");
        std::fs::create_dir_all(quelle.join(".cache")).unwrap();
        std::fs::write(quelle.join("brief.txt"), "Version 1").unwrap();
        std::fs::write(quelle.join(".cache/muell"), "weg damit").unwrap();

        let repo = Repository {
            pfad: basis.join("repo"),
            passwort: "testpasswort".into(),
        };
        let restic = Restic::neu(programm);
        restic.anlegen(&repo).unwrap();
        assert!(restic.versionen(&repo).unwrap().is_empty());

        let z1 = restic.sichern(&repo, &[quelle.as_path()]).unwrap();
        assert_eq!(z1.files_new, 1, "nur brief.txt, .cache ist ausgeschlossen");

        std::fs::write(quelle.join("brief.txt"), "Version 2, länger").unwrap();
        let z2 = restic.sichern(&repo, &[quelle.as_path()]).unwrap();
        assert_eq!(z2.files_changed, 1);

        let v = restic.versionen(&repo).unwrap();
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].id, z2.snapshot_id, "neueste zuerst");

        // Falsches Passwort muss sauber scheitern, nicht abstürzen.
        let falsch = Repository {
            passwort: "falsch".into(),
            ..repo.clone()
        };
        assert!(matches!(
            restic.versionen(&falsch),
            Err(Fehler::Fehlgeschlagen { .. })
        ));

        let _ = std::fs::remove_dir_all(&basis);
    }

    /// Eine Datei gehört zum Schnappschuss, wenn sie in einer gesicherten Quelle liegt.
    #[test]
    fn pfad_im_schnappschuss_gehoert_zur_quelle() {
        let quellen = vec!["/home/anna".to_string()];
        assert_eq!(
            pfad_im_schnappschuss(&quellen, Path::new("/home/anna/Dokumente/a.txt")).as_deref(),
            Some("/home/anna/Dokumente/a.txt")
        );
        assert_eq!(
            pfad_im_schnappschuss(&quellen, Path::new("/etc/passwd")),
            None
        );
    }

    /// Der Kopiename trägt das Datum der Fassung und behält die Endung.
    #[test]
    fn kopie_name_hat_datum_und_endung() {
        let n = kopie_name(Path::new("/h/brief.txt"), "2026-12-06T10:15:00.1+01:00");
        assert_eq!(n, PathBuf::from("/h/brief (Version 2026-12-06 10-15).txt"));
        let o = kopie_name(Path::new("/h/Makefile"), "kaputt");
        assert_eq!(o, PathBuf::from("/h/Makefile (Version)"));
    }

    /// Sonderzeichen im Dateinamen werden für die Suche geschützt.
    #[test]
    fn muster_wird_geschuetzt() {
        assert_eq!(muster_schuetzen("a[1]*.txt"), "a\\[1\\]\\*.txt");
    }

    /// Ende-zu-Ende: Versionen einer Datei finden, Gleiche zusammenfassen, als Kopie holen.
    #[test]
    fn echte_dateiversionen_und_kopie() {
        let Some(programm) =
            crate::pruefung::finde_programm("restic", &crate::pruefung::suchpfade_aus_umgebung())
        else {
            return;
        };
        let basis = std::env::temp_dir().join(format!("eisscholle-dv-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&basis);
        let home = basis.join("home");
        std::fs::create_dir_all(home.join("sub")).unwrap();
        let datei = home.join("sub/brief.txt");
        std::fs::write(&datei, "eins").unwrap();

        let repo = Repository {
            pfad: basis.join("repo"),
            passwort: "pw".into(),
        };
        let restic = Restic::neu(programm);
        restic.anlegen(&repo).unwrap();
        restic.sichern(&repo, &[home.as_path()]).unwrap();
        restic.sichern(&repo, &[home.as_path()]).unwrap(); // unverändert: keine neue Fassung
        std::thread::sleep(std::time::Duration::from_millis(30));
        std::fs::write(&datei, "zwei, laenger").unwrap();
        restic.sichern(&repo, &[home.as_path()]).unwrap();

        let fassungen = restic.dateiversionen(&repo, &datei).unwrap();
        assert_eq!(
            fassungen.len(),
            2,
            "zwei verschiedene Fassungen, nicht drei"
        );
        assert_eq!(
            fassungen[0].groesse,
            "zwei, laenger".len() as u64,
            "neueste zuerst"
        );

        // Die ältere Fassung als Kopie holen; das Original bleibt unberührt.
        let kopie = restic
            .datei_als_kopie_holen(&repo, &fassungen[1], &datei)
            .unwrap();
        assert_eq!(std::fs::read_to_string(&kopie).unwrap(), "eins");
        assert_eq!(std::fs::read_to_string(&datei).unwrap(), "zwei, laenger");
        assert!(
            kopie
                .file_name()
                .unwrap()
                .to_string_lossy()
                .contains("Version")
        );
        // Kein Zwischenordner bleibt liegen.
        let reste: Vec<_> = std::fs::read_dir(datei.parent().unwrap())
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().starts_with(".eisscholle"))
            .collect();
        assert!(reste.is_empty());
        // Zweites Holen derselben Fassung überschreibt die erste Kopie nicht.
        let kopie2 = restic
            .datei_als_kopie_holen(&repo, &fassungen[1], &datei)
            .unwrap();
        assert_ne!(kopie, kopie2);

        let _ = std::fs::remove_dir_all(&basis);
    }

    /// Zurückholen: falscher Schlüssel scheitert, vorhandener Ordner wird abgelehnt,
    /// sonst liegt die neueste Version vollständig im neuen Ordner.
    #[test]
    fn neueste_komplett_zurueckholen() {
        let Some(programm) =
            crate::pruefung::finde_programm("restic", &crate::pruefung::suchpfade_aus_umgebung())
        else {
            return;
        };
        let basis = std::env::temp_dir().join(format!("eisscholle-zr-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&basis);
        let home = basis.join("home");
        std::fs::create_dir_all(home.join("Dokumente")).unwrap();
        std::fs::write(home.join("Dokumente/a.txt"), "inhalt").unwrap();
        let repo = Repository {
            pfad: basis.join("repo"),
            passwort: "pw".into(),
        };
        let restic = Restic::neu(programm);
        restic.anlegen(&repo).unwrap();
        assert!(
            restic
                .neueste_zurueckholen(&repo, &basis.join("x"))
                .is_err(),
            "leeres Repository"
        );
        restic.sichern(&repo, &[home.as_path()]).unwrap();

        assert_eq!(restic.schluessel_pruefen(&repo).unwrap(), 1);
        let falsch = Repository {
            passwort: "falsch".into(),
            ..repo.clone()
        };
        assert!(restic.schluessel_pruefen(&falsch).is_err());

        let ziel = basis.join("zurueck");
        restic.neueste_zurueckholen(&repo, &ziel).unwrap();
        let wieder = ziel
            .join(home.strip_prefix("/").unwrap())
            .join("Dokumente/a.txt");
        assert_eq!(std::fs::read_to_string(wieder).unwrap(), "inhalt");
        assert!(
            restic.neueste_zurueckholen(&repo, &ziel).is_err(),
            "vorhandener Ordner"
        );

        let _ = std::fs::remove_dir_all(&basis);
    }
}
