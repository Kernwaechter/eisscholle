// SPDX-License-Identifier: GPL-3.0-or-later
//! Liste der von Hand installierten Programme, damit sie auf einem neuen Rechner
//! wieder eingespielt werden kann.
//!
//! **Idee:** Bei jeder Sicherung schreibt der Dienst `apt-mark showmanual`
//! (Programme, die der Nutzer selbst gewählt hat, nicht deren Abhängigkeiten) in
//! eine Textdatei im Zuhause. Weil das Zuhause gesichert wird, liegt die Liste in
//! jeder Version. Nach der Wiederherstellung kann der Nutzer sie in einem Befehl
//! einspielen. Die Eisscholle installiert dabei nichts von selbst.
//!
//! Gibt es kein `apt-mark` (kein Debian-System), wird die Liste einfach nicht
//! geschrieben; das ist kein Fehler.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Ort der Liste: `~/.local/share/eisscholle/programme.txt` (bzw. `$XDG_DATA_HOME`).
pub fn standard_pfad() -> Option<PathBuf> {
    let basis = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))?;
    Some(basis.join("eisscholle").join("programme.txt"))
}

/// Macht aus der Ausgabe von `apt-mark showmanual` eine saubere, sortierte Liste.
///
/// Leere Zeilen und Zeilen mit Leerzeichen (kein gültiger Paketname) fallen weg;
/// so kann in der Datei nichts stehen, was als Befehl missverstanden würde.
pub fn aufbereiten(ausgabe: &str) -> String {
    let mut namen: Vec<&str> = ausgabe
        .lines()
        .map(str::trim)
        .filter(|z| {
            !z.is_empty()
                && z.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "+-.:".contains(c))
        })
        .collect();
    namen.sort_unstable();
    namen.dedup();
    let mut text = namen.join("\n");
    if !text.is_empty() {
        text.push('\n');
    }
    text
}

/// Schreibt die Liste nach `ziel`. Gibt die Zahl der Programme zurück, oder `None`,
/// wenn es `apt-mark` nicht gibt.
pub fn schreiben(ziel: &Path) -> std::io::Result<Option<usize>> {
    let ausgabe = match Command::new("apt-mark").arg("showmanual").output() {
        Ok(a) if a.status.success() => String::from_utf8_lossy(&a.stdout).into_owned(),
        Ok(_) => return Ok(None),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let text = aufbereiten(&ausgabe);
    if let Some(ordner) = ziel.parent() {
        std::fs::create_dir_all(ordner)?;
    }
    std::fs::write(ziel, &text)?;
    Ok(Some(text.lines().count()))
}

/// Schreibt die Liste an den Standardort; Fehler werden nur gemeldet, nie fatal:
/// Eine Sicherung soll nicht an einer fehlenden Liste scheitern.
pub fn fuer_sicherung_schreiben() {
    let Some(pfad) = standard_pfad() else { return };
    if let Err(e) = schreiben(&pfad) {
        eprintln!("eisscholle-daemon: Programmliste nicht geschrieben: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Doppelte, leere und ungültige Zeilen verschwinden; der Rest ist sortiert.
    #[test]
    fn aufbereiten_filtert_und_sortiert() {
        let t = aufbereiten("restic\n\nfirefox\nrestic\nbösartig; rm -rf /\nlibc6:amd64\n");
        assert_eq!(t, "firefox\nlibc6:amd64\nrestic\n");
    }

    /// Leere Ausgabe ergibt leeren Text, nicht nur einen Zeilenumbruch.
    #[test]
    fn leere_ausgabe() {
        assert_eq!(aufbereiten(""), "");
    }

    /// Mit echtem `apt-mark` (falls vorhanden) entsteht eine nicht leere Datei.
    #[test]
    fn schreibt_mit_echtem_apt_mark() {
        let ziel = std::env::temp_dir()
            .join(format!("eisscholle-prog-{}", std::process::id()))
            .join("unter/programme.txt");
        // Ohne `apt-mark` (None) gibt es nichts zu prüfen.
        if let Some(n) = schreiben(&ziel).unwrap() {
            assert!(n > 0);
            assert_eq!(std::fs::read_to_string(&ziel).unwrap().lines().count(), n);
        }
        let _ = std::fs::remove_dir_all(ziel.parent().unwrap().parent().unwrap());
    }
}
