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

/// Prüft, ob der Autostart aktiv ist (Standardpfad).
pub fn ist_aktiv() -> bool {
    standard_pfad().is_some_and(|p| ist_aktiv_in(&p))
}

/// Prüft, ob der Autostart für einen konkreten Pfad aktiv ist.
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

/// Aktiviert oder deaktiviert den Autostart für einen konkreten Pfad.
pub fn setzen_in(pfad: &Path, aktiv: bool) -> io::Result<()> {
    if aktiv {
        if let Some(ordner) = pfad.parent() {
            fs::create_dir_all(ordner)?;
        }
        fs::write(pfad, AUTOSTART_DESKTOP)
    } else {
        match fs::remove_file(pfad) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e),
        }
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
        // Zweites Deaktivieren ohne Datei darf keinen Fehler werfen.
        setzen_in(&pfad, false).unwrap();

        let _ = fs::remove_dir_all(&dir);
    }
}
