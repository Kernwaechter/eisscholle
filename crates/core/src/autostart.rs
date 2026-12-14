// SPDX-License-Identifier: GPL-3.0-or-later
//! XDG-Autostart-Verwaltung (`~/.config/autostart/eisscholle.desktop`).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Inhalt der Autostart-`.desktop`-Datei.
const AUTOSTART_DESKTOP: &str = "\
# SPDX-License-Identifier: GPL-3.0-or-later
[Desktop Entry]
Type=Application
Name=Eisscholle
GenericName=Sicherung mit früheren Versionen
Comment=Sichert dein Zuhause und holt frühere Fassungen von Dateien zurück
Exec=eisscholle-tray
Icon=eisscholle
Terminal=false
Categories=Utility;Archiving;
X-GNOME-Autostart-enabled=true
";

/// Standardpfad für den XDG-Autostart-Eintrag.
pub fn standard_pfad() -> Option<PathBuf> {
    let basis = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(basis.join("autostart").join("eisscholle.desktop"))
}

/// Systemweiter Autostart-Eintrag, den das Paket mitbringt.
///
/// Er heißt genauso wie der Eintrag im Nutzerordner. Nach XDG-Regel gewinnt der
/// Nutzereintrag; mit `Hidden=true` darin ist der Autostart für diesen Nutzer aus.
pub const SYSTEM_PFAD: &str = "/etc/xdg/autostart/eisscholle.desktop";

/// Prüft, ob der Autostart aktiv ist (Standardpfade).
pub fn ist_aktiv() -> bool {
    standard_pfad().is_some_and(|p| ist_aktiv_mit(&p, Path::new(SYSTEM_PFAD)))
}

/// Prüft den Autostart für einen Nutzer- und einen Systemeintrag.
///
/// Gibt es den Nutzereintrag, entscheidet er. Sonst zählt der Systemeintrag.
pub fn ist_aktiv_mit(nutzer: &Path, system: &Path) -> bool {
    if nutzer.exists() {
        ist_aktiv_in(nutzer)
    } else {
        ist_aktiv_in(system)
    }
}

/// Prüft, ob ein einzelner Autostart-Eintrag aktiv ist.
pub fn ist_aktiv_in(pfad: &Path) -> bool {
    match fs::read_to_string(pfad) {
        Ok(inhalt) => !inhalt.lines().any(|z| z.trim() == "Hidden=true"),
        Err(_) => false,
    }
}

/// Aktiviert oder deaktiviert den Autostart (Standardpfad).
pub fn setzen(aktiv: bool) -> io::Result<()> {
    let pfad = standard_pfad().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            "Weder XDG_CONFIG_HOME noch HOME ist gesetzt",
        )
    })?;
    setzen_in(&pfad, aktiv)
}

/// Aktiviert oder deaktiviert den Autostart über den Nutzereintrag.
///
/// Aus heißt: Eintrag mit `Hidden=true`. Nur Löschen reicht nicht, denn dann
/// würde der systemweite Eintrag des Pakets wieder greifen.
pub fn setzen_in(pfad: &Path, aktiv: bool) -> io::Result<()> {
    if let Some(ordner) = pfad.parent() {
        fs::create_dir_all(ordner)?;
    }
    if aktiv {
        fs::write(pfad, AUTOSTART_DESKTOP)
    } else {
        fs::write(pfad, format!("{AUTOSTART_DESKTOP}Hidden=true\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn autostart_an_und_aus() {
        let dir = std::env::temp_dir().join(format!("eisscholle-auto-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let pfad = dir.join("eisscholle.desktop");

        assert!(!ist_aktiv_in(&pfad));
        setzen_in(&pfad, true).unwrap();
        assert!(ist_aktiv_in(&pfad));
        assert!(
            fs::read_to_string(&pfad)
                .unwrap()
                .contains("Exec=eisscholle-tray")
        );

        setzen_in(&pfad, false).unwrap();
        assert!(!ist_aktiv_in(&pfad));
        // Zweites Deaktivieren darf keinen Fehler werfen.
        setzen_in(&pfad, false).unwrap();
        assert!(!ist_aktiv_in(&pfad));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn paketdatei_gleicht_nutzereintrag() {
        // Das Paket legt diese Datei nach /etc/xdg/autostart/. Sie muss zum
        // Nutzereintrag passen, sonst startet je nach Weg ein anderes Programm.
        let paket = include_str!("../../../packaging/autostart/eisscholle.desktop");
        assert_eq!(paket, AUTOSTART_DESKTOP);
    }

    #[test]
    fn systemeintrag_gilt_bis_nutzer_ihn_abschaltet() {
        let dir = std::env::temp_dir().join(format!("eisscholle-auto-sys-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let nutzer = dir.join("nutzer").join("eisscholle.desktop");
        let system = dir.join("system").join("eisscholle.desktop");

        // Weder Nutzer- noch Systemeintrag: aus.
        assert!(!ist_aktiv_mit(&nutzer, &system));

        // Paket installiert: an, ohne dass der Nutzer etwas tut.
        setzen_in(&system, true).unwrap();
        assert!(ist_aktiv_mit(&nutzer, &system));

        // Nutzer schaltet ab: Nutzereintrag mit Hidden=true überdeckt den Systemeintrag.
        setzen_in(&nutzer, false).unwrap();
        assert!(!ist_aktiv_mit(&nutzer, &system));

        // Und wieder an.
        setzen_in(&nutzer, true).unwrap();
        assert!(ist_aktiv_mit(&nutzer, &system));

        let _ = fs::remove_dir_all(&dir);
    }
}
