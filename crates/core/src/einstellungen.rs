// SPDX-License-Identifier: GPL-3.0-or-later
//! Einstellungen, die die Eisscholle sich merkt (eine kleine JSON-Datei).
//!
//! Liegt unter `~/.config/eisscholle/einstellungen.json` (bzw. `$XDG_CONFIG_HOME`).
//! Dort steht **kein Passwort**: Das liegt im Schlüsselbund. In der Datei steht
//! nur, welcher Datenträger das Sicherungsziel ist und bei welchen der Nutzer
//! „Nicht fragen" gewählt hat.
//!
//! Eine fehlende Datei ist normal (erster Start) und ergibt Standardwerte. Eine
//! kaputte Datei wird nicht stillschweigend überschrieben, sondern als Fehler
//! gemeldet, damit keine Einstellung unbemerkt verloren geht.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Bevorzugte grafische Oberfläche beim Start über `eisscholle-start`.
///
/// Früher hieß die reine-Rust-Oberfläche „iced"; seit sie eine COSMIC-App ist
/// (libcosmic), heißt sie `cosmic`. Alte Einstellungsdateien mit `"iced"` werden
/// weiter gelesen und gelten als `cosmic`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Oberflaeche {
    /// Automatisch: unter KDE Plasma `eisscholle-kde` (falls vorhanden), sonst `eisscholle-cosmic`.
    #[default]
    Auto,
    /// Immer KDE Plasma (Kirigami), sofern installiert.
    Kde,
    /// Immer die COSMIC-App (libcosmic).
    #[serde(alias = "iced")]
    Cosmic,
}

impl Oberflaeche {
    /// Alle Varianten in Anzeigereihenfolge.
    pub const ALLE: [Self; 3] = [Self::Auto, Self::Kde, Self::Cosmic];

    /// Technischer Bezeichner (`"auto"`, `"kde"`, `"cosmic"`).
    pub fn kennung(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Kde => "kde",
            Self::Cosmic => "cosmic",
        }
    }

    /// Parst einen Bezeichner; unbekannte Werte fallen auf [`Self::Auto`] zurück.
    /// Das alte `iced` gilt als `cosmic`.
    pub fn aus_kennung(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "kde" => Self::Kde,
            "cosmic" | "iced" => Self::Cosmic,
            _ => Self::Auto,
        }
    }

    /// Lesbare Bezeichnung für die Einstellungen.
    pub fn anzeigename(self) -> &'static str {
        match self {
            Self::Auto => "Automatisch (Plasma → KDE, sonst COSMIC)",
            Self::Kde => "KDE Plasma (Kirigami)",
            Self::Cosmic => "COSMIC (libcosmic)",
        }
    }

    /// Wählt das auszuführende Programm anhand von Desktop-Umgebung und Verfügbarkeit von `eisscholle-kde`.
    pub fn programm(self, xdg_current_desktop: &str, hat_kde: bool) -> &'static str {
        match self {
            Self::Cosmic => "eisscholle-cosmic",
            Self::Kde => {
                if hat_kde {
                    "eisscholle-kde"
                } else {
                    "eisscholle-cosmic"
                }
            }
            Self::Auto => {
                let d = xdg_current_desktop.to_ascii_lowercase();
                if hat_kde && (d.contains("kde") || d.contains("plasma")) {
                    "eisscholle-kde"
                } else {
                    "eisscholle-cosmic"
                }
            }
        }
    }
}

/// Alles, was dauerhaft gemerkt wird.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Einstellungen {
    /// UUID des Sicherungsdatenträgers; `None`, solange nichts eingerichtet ist.
    pub ziel_uuid: Option<String>,
    /// Datenträger, bei denen der Nutzer die Frage „Als Sicherung verwenden?"
    /// nicht mehr sehen will.
    pub nicht_fragen: Vec<String>,
    /// Bevorzugte grafische Oberfläche (`auto`, `kde` oder `cosmic`).
    pub oberflaeche: Oberflaeche,
}

impl Einstellungen {
    /// Soll beim Einstecken dieses Datenträgers gefragt werden?
    ///
    /// Nein, wenn er schon das Ziel ist oder der Nutzer „nicht fragen" gewählt hat.
    pub fn soll_fragen(&self, uuid: &str) -> bool {
        self.ziel_uuid.as_deref() != Some(uuid) && !self.nicht_fragen.iter().any(|u| u == uuid)
    }
}

/// Standardpfad der Einstellungsdatei; `None`, wenn weder `XDG_CONFIG_HOME` noch `HOME` gesetzt ist.
pub fn standard_pfad() -> Option<PathBuf> {
    let basis = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(basis.join("eisscholle").join("einstellungen.json"))
}

/// Lädt die Einstellungen; fehlende Datei ergibt Standardwerte.
pub fn laden(pfad: &Path) -> io::Result<Einstellungen> {
    match fs::read_to_string(pfad) {
        Ok(text) => serde_json::from_str(&text).map_err(|e| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{}: {e}", pfad.display()),
            )
        }),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Einstellungen::default()),
        Err(e) => Err(e),
    }
}

/// Speichert die Einstellungen sicher: erst in eine Nebendatei, dann umbenennen,
/// damit bei einem Absturz mittendrin nie eine halbe Datei zurückbleibt.
pub fn speichern(pfad: &Path, einstellungen: &Einstellungen) -> io::Result<()> {
    if let Some(ordner) = pfad.parent() {
        fs::create_dir_all(ordner)?;
    }
    let neben = pfad.with_extension("json.neu");
    let text = serde_json::to_string_pretty(einstellungen).map_err(io::Error::other)?;
    fs::write(&neben, text)?;
    fs::rename(&neben, pfad)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let p =
            std::env::temp_dir().join(format!("eisscholle-einst-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        p
    }

    /// Fehlende Datei ergibt Standardwerte.
    #[test]
    fn fehlende_datei_ist_standard() {
        let e = laden(&temp("fehlt").join("x.json")).unwrap();
        assert_eq!(e, Einstellungen::default());
    }

    /// Speichern und Laden ergeben dasselbe.
    #[test]
    fn speichern_und_laden() {
        let pfad = temp("rund").join("unter/e.json");
        let e = Einstellungen {
            ziel_uuid: Some("A-1".into()),
            nicht_fragen: vec!["B-2".into()],
            oberflaeche: Oberflaeche::Kde,
        };
        speichern(&pfad, &e).unwrap();
        assert_eq!(laden(&pfad).unwrap(), e);
    }

    /// Kaputte Datei ist ein Fehler und wird nicht überschrieben.
    #[test]
    fn kaputte_datei_ist_fehler() {
        let pfad = temp("kaputt").join("e.json");
        fs::create_dir_all(pfad.parent().unwrap()).unwrap();
        fs::write(&pfad, "{ kaputt").unwrap();
        assert!(laden(&pfad).is_err());
        assert_eq!(fs::read_to_string(&pfad).unwrap(), "{ kaputt");
    }

    /// Unbekannte oder fehlende Felder (neuere/ältere Version) stören nicht.
    #[test]
    fn fehlende_felder_bekommen_standard() {
        let pfad = temp("teil").join("e.json");
        fs::create_dir_all(pfad.parent().unwrap()).unwrap();
        fs::write(&pfad, r#"{"ziel_uuid":"Z"}"#).unwrap();
        let e = laden(&pfad).unwrap();
        assert_eq!(e.ziel_uuid.as_deref(), Some("Z"));
        assert!(e.nicht_fragen.is_empty());
    }

    /// Gefragt wird nur bei fremden, nicht abgelehnten Datenträgern.
    #[test]
    fn soll_fragen_regeln() {
        let e = Einstellungen {
            ziel_uuid: Some("ZIEL".into()),
            nicht_fragen: vec!["NEIN".into()],
            ..Einstellungen::default()
        };
        assert!(!e.soll_fragen("ZIEL"));
        assert!(!e.soll_fragen("NEIN"));
        assert!(e.soll_fragen("NEU"));
    }

    /// Alte Dateien mit `"iced"` gelten als COSMIC; gespeichert wird `"cosmic"`.
    #[test]
    fn altes_iced_wird_cosmic() {
        let pfad = temp("iced").join("e.json");
        fs::create_dir_all(pfad.parent().unwrap()).unwrap();
        fs::write(&pfad, r#"{"oberflaeche":"iced"}"#).unwrap();
        let e = laden(&pfad).unwrap();
        assert_eq!(e.oberflaeche, Oberflaeche::Cosmic);
        speichern(&pfad, &e).unwrap();
        assert!(fs::read_to_string(&pfad).unwrap().contains(r#""cosmic""#));
        assert_eq!(Oberflaeche::aus_kennung("iced"), Oberflaeche::Cosmic);
        assert_eq!(Oberflaeche::aus_kennung("COSMIC"), Oberflaeche::Cosmic);
    }

    /// Unter Plasma startet KDE (wenn installiert), sonst immer die COSMIC-App.
    #[test]
    fn programmwahl() {
        let auto = Oberflaeche::Auto;
        assert_eq!(auto.programm("KDE", true), "eisscholle-kde");
        assert_eq!(auto.programm("KDE", false), "eisscholle-cosmic");
        assert_eq!(auto.programm("COSMIC", true), "eisscholle-cosmic");
        assert_eq!(auto.programm("GNOME", true), "eisscholle-cosmic");
        assert_eq!(Oberflaeche::Kde.programm("COSMIC", true), "eisscholle-kde");
        assert_eq!(
            Oberflaeche::Cosmic.programm("KDE", true),
            "eisscholle-cosmic"
        );
    }
}
