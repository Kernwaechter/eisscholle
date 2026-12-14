// SPDX-License-Identifier: GPL-3.0-or-later
//! # eisscholle-core
//!
//! Die Kernlogik der Eisscholle. Hier liegt alles, was nichts mit Fenstern zu tun
//! hat: Systemprüfung, später Sicherungsziel, Versionen, Wiederherstellung und
//! Problemreport.
//!
//! **Warum eine eigene Bibliothek?** Die Kommandozeile, der Hintergrunddienst und
//! beide Oberflächen (COSMIC/libcosmic und KDE/Qt) sollen exakt dasselbe tun. Wer die Logik in
//! die GUI packt, baut sie zweimal. Deshalb gilt: Die Frontends zeigen nur an und
//! lösen aus, gerechnet wird hier.
//!
//! Der Stand heute: Das Modul [`pruefung`] (Systemprüfung) ist fertig und getestet.
//! Alles Weitere folgt Stück für Stück in der Reihenfolge der Planung.

pub mod autostart;
pub mod datentraeger;
pub mod einstellungen;
pub mod problemreport;
pub mod pruefung;
pub mod schluessel;
pub mod sicherung;
pub mod zeit;
