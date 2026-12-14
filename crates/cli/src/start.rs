// SPDX-License-Identifier: GPL-3.0-or-later
//! Gemeinsamer Starter (`eisscholle-start`) für KDE Plasma und COSMIC.
//!
//! Liest die Nutzereinstellung (`oberflaeche`: `auto`, `kde`, `cosmic`) aus
//! `~/.config/eisscholle/einstellungen.json` und startet die passende
//! Oberfläche mit allen übergebenen Argumenten (z. B. `--datei <Pfad>`).

use std::env;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use eisscholle_core::einstellungen::{self, Oberflaeche};
use eisscholle_core::pruefung::suchpfade_aus_umgebung;

/// Sucht ein Programm neben der eigenen Binary oder im `PATH`.
fn finde_programm(name: &str) -> Option<PathBuf> {
    if let Ok(exe) = env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let kandidat = dir.join(name);
        if ist_ausfuehrbar(&kandidat) {
            return Some(kandidat);
        }
    }
    for dir in suchpfade_aus_umgebung() {
        let kandidat = dir.join(name);
        if ist_ausfuehrbar(&kandidat) {
            return Some(kandidat);
        }
    }
    None
}

fn ist_ausfuehrbar(pfad: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    pfad.is_file()
        && std::fs::metadata(pfad)
            .map(|m| m.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
}

fn main() -> ExitCode {
    let oberflaeche = einstellungen::standard_pfad()
        .and_then(|p| einstellungen::laden(&p).ok())
        .map(|e| e.oberflaeche)
        .unwrap_or(Oberflaeche::Auto);

    let desktop = env::var("XDG_CURRENT_DESKTOP")
        .or_else(|_| env::var("DESKTOP_SESSION"))
        .unwrap_or_default();

    let kde_pfad = finde_programm("eisscholle-kde");
    let cosmic_pfad = finde_programm("eisscholle-cosmic");

    let ziel_name = oberflaeche.programm(&desktop, kde_pfad.is_some());
    let ziel = match ziel_name {
        "eisscholle-kde" => kde_pfad.or(cosmic_pfad),
        _ => cosmic_pfad.or(kde_pfad),
    };

    let Some(programm) = ziel else {
        eprintln!("eisscholle-start: Weder eisscholle-kde noch eisscholle-cosmic gefunden.");
        return ExitCode::from(1);
    };

    let args: Vec<String> = env::args().skip(1).collect();
    let err = Command::new(&programm).args(&args).exec();
    eprintln!(
        "eisscholle-start: Konnte {} nicht starten: {err}",
        programm.display()
    );
    ExitCode::from(1)
}
