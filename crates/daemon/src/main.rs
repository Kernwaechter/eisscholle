// SPDX-License-Identifier: GPL-3.0-or-later
//! Hintergrunddienst der Eisscholle (`eisscholle-daemon`).
//!
//! Ein Benutzerdienst: läuft ohne Root, meldet sich im Benutzer-Bus an und
//! beantwortet Anfragen der Oberflächen. Er ist später der einzige Ort, der
//! Sicherungen anstößt; die GUIs fragen ihn nur ab.
//!
//! **Heute:** Version und Systemprüfung. Sicherungen folgen mit der
//! restic-Anbindung. Der Dienst wartet nach dem Anmelden einfach auf Anfragen und
//! endet, wenn systemd ihn beendet (SIGTERM).

mod ablauf;
mod beobachter;
mod einmal;
mod paketkit;
mod programme;
mod schluesselbund;
mod schnittstelle;
mod status;
mod udisks;

use std::process::ExitCode;

use schnittstelle::{BUS_NAME, Dienst, OBJEKT_PFAD};
use zbus::blocking::connection::Builder;

/// Meldet den Dienst im Benutzer-Bus an und wartet dann dauerhaft.
fn starten() -> zbus::Result<()> {
    let _verbindung = Builder::session()?
        .name(BUS_NAME)?
        .serve_at(OBJEKT_PFAD, Dienst)?
        .build()?;
    beobachter::starten();
    eprintln!("eisscholle-daemon: bereit als {BUS_NAME}");
    // zbus bedient Anfragen in eigenen Threads; hier muss der Hauptthread nur
    // am Leben bleiben. `park` kehrt gelegentlich zurück, daher die Schleife.
    loop {
        std::thread::park();
    }
}

/// Einstiegspunkt. Fehler (z. B. kein Benutzer-Bus) werden verständlich gemeldet.
fn main() -> ExitCode {
    // `--einmal-sichern`: ruft der systemd-Timer auf. Kein Bus, kein Dauerbetrieb:
    // einmal prüfen, ggf. sichern, beenden.
    if std::env::args().nth(1).as_deref() == Some("--einmal-sichern") {
        return match einmal::einmal_sichern() {
            Ok(meldung) => {
                eprintln!("eisscholle-daemon: {meldung}");
                ExitCode::SUCCESS
            }
            Err(fehler) => {
                eprintln!("eisscholle-daemon: {fehler}");
                ExitCode::FAILURE
            }
        };
    }
    match starten() {
        Ok(()) => ExitCode::SUCCESS,
        Err(fehler) => {
            eprintln!("eisscholle-daemon: konnte nicht starten: {fehler}");
            ExitCode::FAILURE
        }
    }
}
