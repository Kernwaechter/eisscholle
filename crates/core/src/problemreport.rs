// SPDX-License-Identifier: GPL-3.0-or-later
//! Problemreport: ein Bericht, der **nur auf diesem Rechner** entsteht.
//!
//! **Grundsätze:**
//! * **Nichts wird gesendet.** Der Bericht ist eine Textdatei im Zuhause. Der
//!   Nutzer liest sie und entscheidet selbst, ob und wem er sie gibt.
//! * **Der Nutzer wählt den Inhalt.** Jeder Bereich ist einzeln an- und abwählbar.
//! * **Persönliches wird geschwärzt**, bevor der Text überhaupt angezeigt wird:
//!   Benutzername, Rechnername, Zuhause-Pfad, E-Mail-Adressen, IP- und
//!   MAC-Adressen, UUIDs, lange Hex-Ketten und vor allem **Wiederherstellungs-
//!   schlüssel**. Geschwärzt wird lieber zu viel als zu wenig.
//! * Der Schlüsselbund wird nie gelesen; Passwörter kommen gar nicht erst in die
//!   Nähe des Berichts.

use std::fmt::Write as _;
use std::process::Command;

use regex::Regex;

use crate::pruefung::{Pruefstatus, pruefe_alle, suchpfade_aus_umgebung};

/// Bereiche, die in den Bericht kommen können.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bereich {
    /// Betriebssystem, Kernel, Sitzungsart (Wayland), Desktop.
    Systeminfo,
    /// Versionen von Eisscholle, restic und verwandten Paketen.
    Programmversionen,
    /// Ergebnis der Systemprüfung (was ist installiert).
    Systempruefung,
    /// Die letzten Meldungen der Eisscholle-Dienste aus dem Journal.
    Protokoll,
}

impl Bereich {
    /// Alle Bereiche in Anzeigereihenfolge.
    pub const ALLE: [Bereich; 4] = [
        Bereich::Systeminfo,
        Bereich::Programmversionen,
        Bereich::Systempruefung,
        Bereich::Protokoll,
    ];

    /// Überschrift im Bericht und Beschriftung in der Oberfläche.
    pub fn titel(self) -> &'static str {
        match self {
            Bereich::Systeminfo => "Systeminformationen",
            Bereich::Programmversionen => "Programmversionen",
            Bereich::Systempruefung => "Systemprüfung",
            Bereich::Protokoll => "Protokoll der Eisscholle",
        }
    }

    /// Ein Satz, was darin steht (für den Nutzer vor der Auswahl).
    pub fn beschreibung(self) -> &'static str {
        match self {
            Bereich::Systeminfo => {
                "Name und Version des Systems, Kernel, Wayland oder X11, Desktop"
            }
            Bereich::Programmversionen => {
                "Versionen von Eisscholle, restic, udisks2 und PackageKit"
            }
            Bereich::Systempruefung => "Welche nötigen Programme gefunden wurden",
            Bereich::Protokoll => "Die letzten 150 Zeilen aus dem Journal der Eisscholle-Dienste",
        }
    }
}

/// Persönliche Angaben dieses Rechners, die aus Texten entfernt werden.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Persoenliches {
    /// Anmeldename.
    pub benutzer: String,
    /// Rechnername.
    pub rechner: String,
    /// Zuhause-Ordner, z. B. `/home/anna`.
    pub home: String,
}

impl Persoenliches {
    /// Liest die Angaben dieses Rechners aus der Umgebung.
    pub fn aus_umgebung() -> Self {
        let umgebung = |n: &str| std::env::var(n).unwrap_or_default();
        let benutzer = Some(umgebung("USER"))
            .filter(|b| !b.is_empty())
            .unwrap_or_else(|| umgebung("LOGNAME"));
        let rechner = std::fs::read_to_string("/proc/sys/kernel/hostname")
            .map(|h| h.trim().to_string())
            .unwrap_or_default();
        Self {
            benutzer,
            rechner,
            home: umgebung("HOME"),
        }
    }
}

/// Ersetzt jedes Vorkommen von `suche` (ohne Beachtung von Groß-/Kleinschreibung)
/// in `text` durch `ersatz`. Zu kurze Suchbegriffe (unter 3 Zeichen) werden
/// ignoriert, sonst würde z. B. der Benutzer „al" halbe Wörter zerstören.
fn ersetze_wort(text: &str, suche: &str, ersatz: &str) -> String {
    if suche.chars().count() < 3 {
        return text.to_string();
    }
    match Regex::new(&format!("(?i){}", regex::escape(suche))) {
        Ok(r) => r.replace_all(text, ersatz).into_owned(),
        Err(_) => text.to_string(),
    }
}

/// Schwärzt Persönliches in `text`. Siehe Moduldoku für die Liste.
///
/// Die Reihenfolge ist wichtig: erst der Schlüssel, dann der Zuhause-Pfad (damit
/// `/home/anna/x` zu `~/x` wird und nicht zu `/home/<benutzer>/x`), dann der
/// Rechnername, dann allgemeine Muster (E-Mail, IP …) und zuletzt der Benutzername.
pub fn schwaerzen(text: &str, p: &Persoenliches) -> String {
    // (Muster, Ersatz). Die Muster sind fest und gültig; ein Fehler beim Bauen
    // würde nur dazu führen, dass dieses Muster übersprungen wird.
    const MUSTER: [(&str, &str); 7] = [
        // Wiederherstellungsschlüssel: 8 Gruppen zu 4 Zeichen (auch in Kleinbuchstaben).
        (
            r"(?i)\b[A-Z2-9]{4}(?:-[A-Z2-9]{4}){7}\b",
            "<schlüssel-entfernt>",
        ),
        (r"(?i)\b[A-Z0-9._%+-]+@[A-Z0-9.-]+\.[A-Z]{2,}\b", "<e-mail>"),
        (
            r"\b[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}\b",
            "<uuid>",
        ),
        (r"\b(?:[0-9a-fA-F]{2}[:-]){5}[0-9a-fA-F]{2}\b", "<mac>"),
        (r"\b(?:\d{1,3}\.){3}\d{1,3}\b", "<ip>"),
        (r"(?i)\b(?:[0-9a-f]{1,4}:){2,7}[0-9a-f]{1,4}\b", "<ip6>"),
        (r"\b[0-9a-fA-F]{32,}\b", "<hex>"),
    ];

    let mut aus = text.to_string();
    // Schlüssel zuerst, dann Persönliches, dann die übrigen Muster.
    if let Ok(r) = Regex::new(MUSTER[0].0) {
        aus = r.replace_all(&aus, MUSTER[0].1).into_owned();
    }
    if !p.home.is_empty() && p.home != "/" {
        aus = aus.replace(&p.home, "~");
    }
    // Der Rechnername zuerst: Er enthält oft den Benutzernamen („annas-laptop“),
    // und der darf nicht vorab zerstückelt werden.
    aus = ersetze_wort(&aus, &p.rechner, "<rechner>");
    for (muster, ersatz) in &MUSTER[1..] {
        if let Ok(r) = Regex::new(muster) {
            aus = r.replace_all(&aus, *ersatz).into_owned();
        }
    }
    // Der Benutzername zuletzt: Adressen, in denen er vorkommt (E-Mail), sind dann
    // schon als Ganzes ersetzt, und übrig bleibende Vorkommen fängt dieser Schritt.
    aus = ersetze_wort(&aus, &p.benutzer, "<benutzer>");
    aus
}

/// Führt ein Programm aus und gibt Ausgabe oder eine kurze Notiz zurück.
fn programm(name: &str, args: &[&str]) -> String {
    match Command::new(name).args(args).output() {
        Ok(a) if a.status.success() => String::from_utf8_lossy(&a.stdout).trim().to_string(),
        Ok(a) => format!(
            "({name} meldete Fehler: {})",
            String::from_utf8_lossy(&a.stderr).trim()
        ),
        Err(_) => format!("({name} nicht verfügbar)"),
    }
}

/// Sammelt den (noch ungeschwärzten) Text eines Bereichs von diesem Rechner.
pub fn sammeln(bereich: Bereich) -> String {
    match bereich {
        Bereich::Systeminfo => {
            let os = std::fs::read_to_string("/etc/os-release")
                .ok()
                .and_then(|t| {
                    t.lines()
                        .find_map(|z| z.strip_prefix("PRETTY_NAME="))
                        .map(|v| v.trim_matches('"').to_string())
                })
                .unwrap_or_else(|| "unbekannt".into());
            let kernel = std::fs::read_to_string("/proc/sys/kernel/osrelease")
                .map(|k| k.trim().to_string())
                .unwrap_or_else(|_| "unbekannt".into());
            let umgebung = |n: &str| std::env::var(n).unwrap_or_else(|_| "nicht gesetzt".into());
            let mut t = String::new();
            let _ = writeln!(t, "System: {os}");
            let _ = writeln!(t, "Kernel: {kernel}");
            let _ = writeln!(t, "Sitzungsart: {}", umgebung("XDG_SESSION_TYPE"));
            let _ = writeln!(t, "Desktop: {}", umgebung("XDG_CURRENT_DESKTOP"));
            let _ = write!(
                t,
                "Wayland-Anzeige gesetzt: {}",
                if std::env::var_os("WAYLAND_DISPLAY").is_some() {
                    "ja"
                } else {
                    "nein"
                }
            );
            t
        }
        Bereich::Programmversionen => {
            let mut t = format!(
                "Eisscholle (dieses Programm): {}\n",
                env!("CARGO_PKG_VERSION")
            );
            t.push_str(&programm(
                "dpkg-query",
                &[
                    "-W",
                    "-f",
                    "${Package} ${Version}\n",
                    "eisscholle",
                    "restic",
                    "udisks2",
                    "gnome-keyring",
                    "packagekit",
                ],
            ));
            t
        }
        Bereich::Systempruefung => pruefe_alle(&suchpfade_aus_umgebung())
            .iter()
            .map(|e| {
                let status = if e.status == Pruefstatus::InOrdnung {
                    "ok"
                } else {
                    "FEHLT"
                };
                match &e.gefunden {
                    Some(p) => format!("{status}: {} ({})", e.punkt.anzeigename, p.display()),
                    None => format!("{status}: {}", e.punkt.anzeigename),
                }
            })
            .collect::<Vec<_>>()
            .join("\n"),
        Bereich::Protokoll => programm(
            "journalctl",
            &[
                "--user",
                "-b",
                "--no-pager",
                "-n",
                "150",
                "-u",
                "eisscholle-daemon.service",
                "-u",
                "eisscholle-sichern.service",
            ],
        ),
    }
}

/// Baut den fertigen Bericht (Markdown) aus Beschreibung und gesammelten Abschnitten.
///
/// Alles, was hineinkommt, wird zuvor geschwärzt, auch die Beschreibung des Nutzers.
pub fn bericht_bauen(
    beschreibung: &str,
    abschnitte: &[(Bereich, String)],
    p: &Persoenliches,
    datum: &str,
) -> String {
    let mut b = String::new();
    let _ = writeln!(b, "# Eisscholle: Problembericht\n");
    let _ = writeln!(
        b,
        "Erstellt am {datum}. Persönliche Angaben wurden geschwärzt.\n"
    );
    let _ = writeln!(b, "## Was ist passiert?\n");
    let beschr = beschreibung.trim();
    let _ = writeln!(
        b,
        "{}\n",
        if beschr.is_empty() {
            "(keine Beschreibung)".to_string()
        } else {
            schwaerzen(beschr, p)
        }
    );
    for (bereich, text) in abschnitte {
        let _ = writeln!(
            b,
            "## {}\n\n```text\n{}\n```\n",
            bereich.titel(),
            schwaerzen(text, p).trim_end()
        );
    }
    let _ = writeln!(
        b,
        "---\nDieser Bericht wurde nur auf diesem Rechner erstellt. Es wurde nichts gesendet."
    );
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ich() -> Persoenliches {
        Persoenliches {
            benutzer: "anna".into(),
            rechner: "annas-laptop".into(),
            home: "/home/anna".into(),
        }
    }

    /// Zuhause-Pfad wird zu „~“, der Benutzername davor nicht zerstückelt.
    #[test]
    fn pfad_und_benutzer() {
        let t = schwaerzen("Datei /home/anna/Dokumente/x.txt von anna", &ich());
        assert_eq!(t, "Datei ~/Dokumente/x.txt von <benutzer>");
    }

    /// Rechnername wird entfernt, auch in Großbuchstaben.
    #[test]
    fn rechnername() {
        assert_eq!(
            schwaerzen("Host ANNAS-LAPTOP läuft", &ich()),
            "Host <rechner> läuft"
        );
    }

    /// E-Mail, IPv4, IPv6, MAC, UUID, lange Hex-Kette.
    #[test]
    fn allgemeine_muster() {
        let t = schwaerzen(
            "mail a.b@example.org ip 192.168.1.20 v6 fe80:0:0:0:1:2:3:4 mac aa:bb:cc:dd:ee:ff uuid 123e4567-e89b-12d3-a456-426614174000 hex 0123456789abcdef0123456789abcdef0123",
            &Persoenliches::default(),
        );
        assert_eq!(
            t,
            "mail <e-mail> ip <ip> v6 <ip6> mac <mac> uuid <uuid> hex <hex>"
        );
    }

    /// Ein Wiederherstellungsschlüssel verschwindet, in Groß- und Kleinschreibung.
    #[test]
    fn schluessel_wird_entfernt() {
        let k = "ABCD-EFGH-JKLM-NPQR-STUV-WXYZ-2345-6789";
        let t = schwaerzen(
            &format!("Schlüssel {k} und {}", k.to_lowercase()),
            &Persoenliches::default(),
        );
        assert_eq!(t, "Schlüssel <schlüssel-entfernt> und <schlüssel-entfernt>");
        assert!(!t.contains("ABCD"));
    }

    /// Zu kurze Benutzernamen zerstören keine Wörter.
    #[test]
    fn kurzer_benutzername_wird_ignoriert() {
        let p = Persoenliches {
            benutzer: "al".into(),
            ..Default::default()
        };
        assert_eq!(schwaerzen("alles klar", &p), "alles klar");
    }

    /// Leere Angaben (kein HOME gesetzt) richten nichts an.
    #[test]
    fn leere_angaben() {
        assert_eq!(
            schwaerzen("nichts Besonderes", &Persoenliches::default()),
            "nichts Besonderes"
        );
    }

    /// Der Bericht schwärzt auch die Beschreibung, nennt Abschnitte und sagt, dass nichts gesendet wurde.
    #[test]
    fn bericht_ist_vollstaendig_geschwaerzt() {
        let b = bericht_bauen(
            "Fehler bei /home/anna/x, Mail anna@example.org",
            &[(Bereich::Systeminfo, "Kernel auf annas-laptop".to_string())],
            &ich(),
            "2026-12-07",
        );
        assert!(b.contains("## Systeminformationen"));
        assert!(b.contains("~/x"));
        assert!(b.contains("<e-mail>"));
        assert!(b.contains("<rechner>"));
        assert!(!b.contains("anna"), "kein Rest des Namens: {b}");
        assert!(b.contains("nichts gesendet"));
    }

    /// Leere Beschreibung ergibt einen Hinweis statt einer leeren Stelle.
    #[test]
    fn leere_beschreibung() {
        let b = bericht_bauen("  ", &[], &Persoenliches::default(), "2026-12-07");
        assert!(b.contains("(keine Beschreibung)"));
    }

    /// Das Sammeln liefert für jeden Bereich Text und läuft auch ohne die Werkzeuge.
    #[test]
    fn sammeln_liefert_text() {
        for bereich in Bereich::ALLE {
            assert!(!sammeln(bereich).is_empty(), "{bereich:?}");
        }
    }
}
