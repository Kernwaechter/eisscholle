// SPDX-License-Identifier: GPL-3.0-or-later
//! Kommandozeile der Eisscholle (`eisscholle`).
//!
//! Die Kommandozeile bleibt vollständig erhalten, auch wenn es Oberflächen gibt:
//! Sie ist die einfachste Art, die Kernlogik zu testen, und sie lässt sich aus
//! Skripten und Fehlerberichten heraus aufrufen. Wer lieber klickt, nimmt die GUI;
//! beide rufen dieselbe Bibliothek `eisscholle-core` auf.
//!
//! Aktuell gibt es zwei Befehle:
//!
//! * `eisscholle pruefen` zeigt die Systemprüfung (siehe Einstellungsseite im Design).
//! * `eisscholle info` zeigt Version und Lizenz.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use eisscholle_core::pruefung::{Pruefergebnis, Pruefstatus, pruefe_alle, suchpfade_aus_umgebung};

/// Oberste Ebene der Argumente: genau ein Unterbefehl.
#[derive(Debug, Parser)]
#[command(
    name = "eisscholle",
    version,
    about = "Eisscholle: einfache Sicherung mit Versionen für Debian/Ubuntu mit COSMIC"
)]
struct Argumente {
    /// Der auszuführende Befehl.
    #[command(subcommand)]
    befehl: Befehl,
}

/// Alle Unterbefehle der Kommandozeile.
#[derive(Debug, Subcommand)]
enum Befehl {
    /// Prüft, ob alle nötigen Programme installiert sind, und nennt bei Lücken den Installationsbefehl
    Pruefen,
    /// Zeigt Version und Lizenz
    Info,
    /// Listet frühere Fassungen einer Datei aus deinem Zuhause
    Versionen {
        /// Die Datei, deren frühere Fassungen angezeigt werden
        datei: PathBuf,
    },
    /// Holt eine frühere Fassung als Kopie neben die Datei (das Original bleibt unverändert)
    Holen {
        /// Die Datei
        datei: PathBuf,
        /// Kennung der Fassung (aus `eisscholle versionen`, die ersten Zeichen genügen nicht: ganze Kennung)
        kennung: String,
    },
}

/// Kurze, lesbare Form einer Zeit wie `2026-12-06T10:15:00.1+01:00`: `2026-12-06 10:15`.
fn zeit_kurz(zeit: &str) -> String {
    zeit.get(..16)
        .map_or_else(|| zeit.to_string(), |z| z.replace('T', " "))
}

/// Formatiert eine Größe in Bytes lesbar (B, KB, MB, GB; dezimal).
fn groesse_text(bytes: u64) -> String {
    const EINHEITEN: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut wert = bytes as f64;
    let mut stufe = 0;
    while wert >= 1000.0 && stufe < EINHEITEN.len() - 1 {
        wert /= 1000.0;
        stufe += 1;
    }
    if stufe == 0 {
        format!("{bytes} B")
    } else {
        format!("{wert:.1} {}", EINHEITEN[stufe])
    }
}

/// Verbindet sich mit dem Dienst; verständliche Meldung, wenn er nicht antwortet.
fn dienst() -> Result<zbus::blocking::Proxy<'static>, String> {
    let bus =
        zbus::blocking::Connection::session().map_err(|e| format!("Kein Benutzer-Bus: {e}"))?;
    zbus::blocking::Proxy::new(
        &bus,
        "org.eisscholle.Daemon1",
        "/org/eisscholle/Daemon",
        "org.eisscholle.Daemon1",
    )
    .map_err(|e| format!("Dienst nicht erreichbar: {e}"))
}

/// Macht aus einem D-Bus-Fehler den Meldungstext des Dienstes.
fn meldung(fehler: &zbus::Error) -> String {
    match fehler {
        zbus::Error::MethodError(_, Some(text), _) => text.clone(),
        andere => andere.to_string(),
    }
}

/// Macht aus einem Pfad der Eingabe einen vollständigen (ohne die Datei zu brauchen).
fn voller_pfad(datei: &std::path::Path) -> Result<String, String> {
    std::path::absolute(datei)
        .map(|p| p.to_string_lossy().into_owned())
        .map_err(|e| format!("Pfad nicht lesbar: {e}"))
}

/// `eisscholle versionen <datei>`
fn befehl_versionen(datei: &std::path::Path) -> Result<(), String> {
    let pfad = voller_pfad(datei)?;
    let zeilen: Vec<(String, String, String, u64)> = dienst()?
        .call("DateiVersionen", &(pfad.as_str(),))
        .map_err(|e| meldung(&e))?;
    if zeilen.is_empty() {
        println!("Keine früheren Fassungen gefunden.");
        return Ok(());
    }
    println!("{:<17} {:>9}  Kennung", "Datei vom", "Größe");
    for (kennung, _gesichert, mtime, groesse) in zeilen {
        println!(
            "{:<17} {:>9}  {kennung}",
            zeit_kurz(&mtime),
            groesse_text(groesse)
        );
    }
    Ok(())
}

/// `eisscholle holen <datei> <kennung>`
fn befehl_holen(datei: &std::path::Path, kennung: &str) -> Result<(), String> {
    let pfad = voller_pfad(datei)?;
    let kopie: String = dienst()?
        .call("DateiHolen", &(pfad.as_str(), kennung))
        .map_err(|e| meldung(&e))?;
    println!("Kopie abgelegt: {kopie}");
    Ok(())
}

/// Gibt einen Fehler aus und liefert den Exit-Code 1.
fn fehler_ausgeben(ergebnis: Result<(), String>) -> ExitCode {
    match ergebnis {
        Ok(()) => ExitCode::SUCCESS,
        Err(m) => {
            eprintln!("eisscholle: {m}");
            ExitCode::from(1)
        }
    }
}

/// Formatiert ein einzelnes Prüfergebnis als Text für das Terminal.
///
/// Die Marker `[ OK ]` und `[FEHLT]` sind gleich lang und unterscheiden sich im
/// Wort, nicht nur in einer Farbe. Das funktioniert auch ohne Farbunterstützung
/// und in Logdateien.
fn formatiere_ergebnis(ergebnis: &Pruefergebnis) -> String {
    match ergebnis.status {
        Pruefstatus::InOrdnung => {
            let ort = ergebnis
                .gefunden
                .as_ref()
                .map(|pfad| pfad.display().to_string())
                .unwrap_or_default();
            format!("[ OK ]  {} ({})", ergebnis.punkt.anzeigename, ort)
        }
        Pruefstatus::Fehlt => format!(
            "[FEHLT] {}\n        Installieren mit: {}",
            ergebnis.punkt.anzeigename, ergebnis.punkt.installationsbefehl
        ),
    }
}

/// Führt die Systemprüfung aus und gibt sie aus.
///
/// Rückgabe: `true`, wenn alles in Ordnung ist. Der Aufrufer macht daraus den
/// Exit-Code, damit Skripte (`eisscholle pruefen && ...`) darauf reagieren können.
fn befehl_pruefen() -> bool {
    let ergebnisse = pruefe_alle(&suchpfade_aus_umgebung());
    for ergebnis in &ergebnisse {
        println!("{}", formatiere_ergebnis(ergebnis));
    }
    ergebnisse
        .iter()
        .all(|ergebnis| ergebnis.status == Pruefstatus::InOrdnung)
}

/// Gibt Version und Lizenz aus.
fn befehl_info() {
    println!("Eisscholle {}", env!("CARGO_PKG_VERSION"));
    println!("Lizenz: GPL-3.0-or-later (freie Software)");
}

/// Einstiegspunkt. Exit-Code 0: alles gut. Exit-Code 1: etwas fehlt.
fn main() -> ExitCode {
    let argumente = Argumente::parse();
    match argumente.befehl {
        Befehl::Pruefen => {
            if befehl_pruefen() {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        Befehl::Info => {
            befehl_info();
            ExitCode::SUCCESS
        }
        Befehl::Versionen { datei } => fehler_ausgeben(befehl_versionen(&datei)),
        Befehl::Holen { datei, kennung } => fehler_ausgeben(befehl_holen(&datei, &kennung)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eisscholle_core::pruefung::Pruefpunkt;
    use std::path::PathBuf;

    /// Baut einen Beispiel-Prüfpunkt für die Formatierungstests.
    fn beispielpunkt() -> Pruefpunkt {
        Pruefpunkt {
            kennung: "sicherungsprogramm",
            anzeigename: "Sicherungsprogramm (restic)",
            programme: &["restic"],
            installationsbefehl: "sudo apt install restic",
            paket: "restic",
        }
    }

    #[test]
    fn formatiert_gefundenes_programm_mit_pfad() {
        let ergebnis = Pruefergebnis {
            punkt: beispielpunkt(),
            status: Pruefstatus::InOrdnung,
            gefunden: Some(PathBuf::from("/usr/bin/restic")),
        };
        assert_eq!(
            formatiere_ergebnis(&ergebnis),
            "[ OK ]  Sicherungsprogramm (restic) (/usr/bin/restic)"
        );
    }

    #[test]
    fn formatiert_fehlendes_programm_mit_installationsbefehl() {
        let ergebnis = Pruefergebnis {
            punkt: beispielpunkt(),
            status: Pruefstatus::Fehlt,
            gefunden: None,
        };
        let text = formatiere_ergebnis(&ergebnis);
        assert!(text.starts_with("[FEHLT] Sicherungsprogramm (restic)"));
        assert!(text.contains("Installieren mit: sudo apt install restic"));
    }

    /// Zeiten werden auf Minuten gekürzt.
    #[test]
    fn zeit_wird_gekuerzt() {
        assert_eq!(zeit_kurz("2026-12-06T10:15:00.1+01:00"), "2026-12-06 10:15");
        assert_eq!(zeit_kurz("kurz"), "kurz");
    }

    /// Größen werden lesbar.
    #[test]
    fn groesse_wird_lesbar() {
        assert_eq!(groesse_text(999), "999 B");
        assert_eq!(groesse_text(1_500), "1.5 KB");
        assert_eq!(groesse_text(2_000_000_000), "2.0 GB");
    }
}
