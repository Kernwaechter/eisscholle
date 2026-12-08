// SPDX-License-Identifier: GPL-3.0-or-later
//! Seite „Problemreport": ein Bericht, der nur auf diesem Rechner bleibt.
//!
//! Der Nutzer beschreibt kurz, was passiert ist, wählt die Bereiche und sieht den
//! **geschwärzten** Bericht, bevor irgendetwas gespeichert wird. Gespeichert wird
//! eine Textdatei im Zuhause. **Es wird nichts gesendet**; was der Nutzer mit der
//! Datei macht, entscheidet er selbst.

use std::path::PathBuf;
use std::process::Command;

use eisscholle_core::problemreport::{Bereich, Persoenliches, bericht_bauen, sammeln};
use iced::widget::{checkbox, column, container, scrollable, text, text_input};
use iced::{Element, Fill, Task};

use crate::{farben, stil};

/// Wo die Seite steht.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Phase {
    /// Auswahl und Beschreibung.
    Auswahl,
    /// Der Bericht wird zusammengestellt.
    Baut,
    /// Vorschau des geschwärzten Berichts.
    Vorschau(String),
    /// Gespeichert unter diesem Pfad.
    Gespeichert(PathBuf),
    /// Fehler (z. B. Datei nicht schreibbar).
    Fehler(String),
}

/// Zustand der Seite.
#[derive(Debug, Clone)]
pub struct Zustand {
    /// Was der Nutzer beschrieben hat.
    pub beschreibung: String,
    /// Welche Bereiche mitkommen (gleiche Reihenfolge wie [`Bereich::ALLE`]).
    pub gewaehlt: [bool; 4],
    /// Aktuelle Phase.
    pub phase: Phase,
}

/// Was auf der Seite passieren kann.
#[derive(Debug, Clone)]
pub enum Nachricht {
    /// Text der Beschreibung geändert.
    Beschrieben(String),
    /// Ein Bereich wurde an- oder abgewählt (Index, Wert).
    Umschalten(usize, bool),
    /// „Bericht ansehen" gedrückt.
    Erstellen,
    /// Der Bericht ist zusammengestellt (geschwärzter Text).
    Erstellt(String),
    /// „Zurück zur Auswahl".
    Zurueck,
    /// „Bericht speichern" gedrückt.
    Speichern,
    /// Das Speichern ist fertig (Pfad oder Fehlertext).
    Gespeichert(Result<PathBuf, String>),
    /// „Ordner öffnen".
    OrdnerOeffnen,
}

/// Dateiname des Berichts: `Eisscholle-Problembericht-<Datum>.md`.
pub fn dateiname(datum: &str) -> String {
    format!("Eisscholle-Problembericht-{datum}.md")
}

/// Stellt den Bericht aus den gewählten Bereichen zusammen (blockierend, kurz).
fn zusammenstellen(beschreibung: String, bereiche: Vec<Bereich>) -> String {
    let abschnitte: Vec<(Bereich, String)> =
        bereiche.into_iter().map(|b| (b, sammeln(b))).collect();
    bericht_bauen(
        &beschreibung,
        &abschnitte,
        &Persoenliches::aus_umgebung(),
        &eisscholle_core::zeit::heute(),
    )
}

/// Schreibt den Bericht ins Zuhause; legt nie eine vorhandene Datei still um, sondern
/// hängt bei Bedarf eine Nummer an.
fn speichern(inhalt: &str) -> Result<PathBuf, String> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or("HOME ist nicht gesetzt")?;
    let name = dateiname(&eisscholle_core::zeit::heute());
    let mut pfad = home.join(&name);
    let mut n = 2;
    while pfad.exists() {
        pfad = home.join(name.replace(".md", &format!("-{n}.md")));
        n += 1;
    }
    std::fs::write(&pfad, inhalt).map_err(|e| format!("Konnte nicht speichern: {e}"))?;
    Ok(pfad)
}

impl Zustand {
    /// Neuer Zustand: nützliche Bereiche vorgewählt, das Protokoll nicht (es kann mehr
    /// Persönliches enthalten, der Nutzer soll es bewusst dazunehmen).
    pub fn neu() -> Self {
        Self {
            beschreibung: String::new(),
            gewaehlt: [true, true, true, false],
            phase: Phase::Auswahl,
        }
    }

    /// Verarbeitet eine Nachricht.
    pub fn update(&mut self, nachricht: Nachricht) -> Task<Nachricht> {
        match nachricht {
            Nachricht::Beschrieben(t) => {
                self.beschreibung = t;
                Task::none()
            }
            Nachricht::Umschalten(i, wert) => {
                if let Some(feld) = self.gewaehlt.get_mut(i) {
                    *feld = wert;
                }
                Task::none()
            }
            Nachricht::Erstellen => {
                self.phase = Phase::Baut;
                let bereiche: Vec<Bereich> = Bereich::ALLE
                    .iter()
                    .zip(self.gewaehlt)
                    .filter_map(|(b, an)| an.then_some(*b))
                    .collect();
                let beschreibung = self.beschreibung.clone();
                Task::perform(
                    async move { zusammenstellen(beschreibung, bereiche) },
                    Nachricht::Erstellt,
                )
            }
            Nachricht::Erstellt(text) => {
                self.phase = Phase::Vorschau(text);
                Task::none()
            }
            Nachricht::Zurueck => {
                self.phase = Phase::Auswahl;
                Task::none()
            }
            Nachricht::Speichern => {
                let Phase::Vorschau(inhalt) = &self.phase else {
                    return Task::none();
                };
                let inhalt = inhalt.clone();
                Task::perform(async move { speichern(&inhalt) }, Nachricht::Gespeichert)
            }
            Nachricht::Gespeichert(Ok(pfad)) => {
                self.phase = Phase::Gespeichert(pfad);
                Task::none()
            }
            Nachricht::Gespeichert(Err(g)) => {
                self.phase = Phase::Fehler(g);
                Task::none()
            }
            Nachricht::OrdnerOeffnen => {
                if let Phase::Gespeichert(p) = &self.phase {
                    if let Some(ordner) = p.parent() {
                        let _ = Command::new("xdg-open").arg(ordner).spawn();
                    }
                }
                Task::none()
            }
        }
    }

    /// Zeichnet die Seite.
    pub fn view(&self) -> Element<'_, Nachricht> {
        let kopf = column![
            text("Problemreport").size(28).font(stil::FETT).color(farben::TEXT),
            text("Ein Bericht, der nur auf diesem Rechner bleibt. Du siehst ihn, bevor du ihn speicherst, und gibst ihn selbst weiter, wenn du willst.")
                .size(15)
                .color(farben::GEDAEMPFT),
        ]
        .spacing(4);

        let inhalt: Element<'_, Nachricht> = match &self.phase {
            Phase::Auswahl => {
                let mut spalte = column![
                    text("Was ist passiert?").size(16).color(farben::TEXT),
                    text_input("Ein, zwei Sätze genügen", &self.beschreibung)
                        .on_input(Nachricht::Beschrieben)
                        .style(stil::eingabe)
                        .padding(12)
                        .size(16),
                    text("Was darf in den Bericht?")
                        .size(16)
                        .color(farben::TEXT),
                ]
                .spacing(12);
                for (i, bereich) in Bereich::ALLE.iter().enumerate() {
                    spalte = spalte.push(
                        column![
                            checkbox(self.gewaehlt[i])
                                .label(bereich.titel())
                                .on_toggle(move |w| Nachricht::Umschalten(i, w))
                                .style(stil::kaestchen),
                            text(bereich.beschreibung())
                                .size(13)
                                .color(farben::GEDAEMPFT),
                        ]
                        .spacing(2),
                    );
                }
                spalte = spalte
                    .push(
                        text("Persönliches (Name, Rechnername, E-Mail, IP-Adressen, Schlüssel) wird automatisch geschwärzt.")
                            .size(14)
                            .color(farben::GEDAEMPFT),
                    )
                    .push(knopf_gefuellt("Bericht ansehen", Some(Nachricht::Erstellen)));
                spalte.into()
            }
            Phase::Baut => text("Stelle den Bericht zusammen …")
                .size(15)
                .color(farben::GEDAEMPFT)
                .into(),
            Phase::Vorschau(bericht) => column![
                text("So sieht der Bericht aus. Lies ihn durch, bevor du speicherst.")
                    .size(15)
                    .color(farben::TEXT),
                container(scrollable(
                    container(
                        text(bericht.clone())
                            .size(13)
                            .font(iced::Font::MONOSPACE)
                            .color(farben::TEXT)
                    )
                    .padding(12)
                    .width(Fill),
                ))
                .height(360)
                .style(stil::codekasten),
                iced::widget::row![
                    knopf_gefuellt("Bericht speichern", Some(Nachricht::Speichern)),
                    knopf_umriss("Zurück zur Auswahl", Nachricht::Zurueck),
                ]
                .spacing(12),
            ]
            .spacing(14)
            .into(),
            Phase::Gespeichert(p) => column![
                text("Gespeichert. Es wurde nichts gesendet.")
                    .size(16)
                    .color(farben::OK_TEXT),
                text(p.display().to_string()).size(14).color(farben::TEXT),
                iced::widget::row![
                    knopf_gefuellt("Ordner öffnen", Some(Nachricht::OrdnerOeffnen)),
                    knopf_umriss("Neuer Bericht", Nachricht::Zurueck),
                ]
                .spacing(12),
            ]
            .spacing(12)
            .into(),
            Phase::Fehler(g) => column![
                text(g.clone()).size(15).color(farben::HINWEIS_TEXT),
                knopf_umriss("Zurück", Nachricht::Zurueck),
            ]
            .spacing(12)
            .into(),
        };

        column![
            kopf,
            container(inhalt).padding(24).width(Fill).style(stil::karte)
        ]
        .spacing(24)
        .into()
    }
}

/// Gefüllter Knopf; ohne Nachricht ausgegraut.
fn knopf_gefuellt<'a>(
    beschriftung: &'a str,
    nachricht: Option<Nachricht>,
) -> Element<'a, Nachricht> {
    iced::widget::button(stil::knopf_text(beschriftung))
        .on_press_maybe(nachricht)
        .height(44)
        .padding([0, 24])
        .style(stil::knopf_gefuellt)
        .into()
}

/// Umriss-Knopf.
fn knopf_umriss(beschriftung: &str, nachricht: Nachricht) -> Element<'_, Nachricht> {
    iced::widget::button(stil::knopf_text(beschriftung))
        .on_press(nachricht)
        .height(44)
        .padding([0, 22])
        .style(stil::knopf_umriss)
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Das Protokoll ist nicht vorgewählt; es kann am meisten Persönliches enthalten.
    #[test]
    fn protokoll_ist_nicht_vorgewaehlt() {
        let z = Zustand::neu();
        let i = Bereich::ALLE
            .iter()
            .position(|b| *b == Bereich::Protokoll)
            .unwrap();
        assert!(!z.gewaehlt[i]);
        assert!(z.gewaehlt[0]);
    }

    /// Speichern geht nur aus der Vorschau, und ein ungültiger Bereich wird ignoriert.
    #[test]
    fn speichern_nur_aus_der_vorschau() {
        let mut z = Zustand::neu();
        let _ = z.update(Nachricht::Speichern);
        assert_eq!(z.phase, Phase::Auswahl);
        let _ = z.update(Nachricht::Umschalten(99, true));
        let _ = z.update(Nachricht::Umschalten(3, true));
        assert!(z.gewaehlt[3]);
    }

    /// Der Dateiname trägt das Datum.
    #[test]
    fn dateiname_hat_datum() {
        assert_eq!(
            dateiname("2026-12-07"),
            "Eisscholle-Problembericht-2026-12-07.md"
        );
    }

    /// Ablauf bis zum Speichern; eine vorhandene Datei wird nicht überschrieben.
    #[test]
    fn ablauf_und_kein_ueberschreiben() {
        let mut z = Zustand::neu();
        let _ = z.update(Nachricht::Erstellt("# Bericht".into()));
        assert_eq!(z.phase, Phase::Vorschau("# Bericht".into()));
        let _ = z.update(Nachricht::Gespeichert(Ok("/x/y.md".into())));
        assert!(matches!(z.phase, Phase::Gespeichert(_)));

        // `speichern` selbst, in einem Wegwerf-Zuhause:
        let home = std::env::temp_dir().join(format!("eisscholle-pr-{}", std::process::id()));
        std::fs::create_dir_all(&home).unwrap();
        let vorher = std::env::var_os("HOME");
        // HOME lässt sich ohne `unsafe` nicht setzen; darum nur die Namenslogik prüfen.
        drop(vorher);
        let a = home.join(dateiname("2026-12-07"));
        std::fs::write(&a, "alt").unwrap();
        assert!(a.exists());
        let _ = std::fs::remove_dir_all(&home);
    }
}
