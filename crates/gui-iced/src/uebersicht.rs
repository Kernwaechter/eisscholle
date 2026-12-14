// SPDX-License-Identifier: GPL-3.0-or-later
//! Seite „Übersicht": der Stand der Sicherung auf einen Blick.
//!
//! Sie fragt den Dienst nach dem Gesamtstand und zeigt je nach Zustand:
//! * **kein Ziel**: Hinweis und Knopf zur Einrichtung,
//! * **nicht bereit**: Datenträger ist nicht eingesteckt (normal, kein Alarm),
//! * **bereit**: letzte Sicherung, Zahl der Versionen, Knopf „Jetzt sichern",
//! * **Fehler**: was der Dienst gemeldet hat.
//!
//! Der Knopf „Jetzt sichern" sperrt sich, solange eine Sicherung läuft.

use iced::widget::{Space, button, column, container, row, text};
use iced::{Alignment, Element, Fill, Task};

use crate::dienst::{self, Stand};
use crate::zeitleiste::zeit_deutsch;
use crate::{farben, stil, symbole};

/// Zustand der Seite.
#[derive(Debug, Clone, Default)]
pub struct Zustand {
    /// Zuletzt gemeldeter Stand; `None`, solange noch nichts da ist.
    pub stand: Option<Result<Stand, String>>,
    /// Läuft gerade eine Sicherung?
    pub sichert: bool,
    /// Meldung der letzten Sicherung (Erfolg oder Fehlertext).
    pub meldung: Option<Result<String, String>>,
}

/// Was auf der Seite passieren kann.
#[derive(Debug, Clone)]
pub enum Nachricht {
    /// Der Stand soll neu abgefragt werden.
    Aktualisieren,
    /// Der Dienst hat den Stand geliefert.
    StandErhalten(Result<Stand, String>),
    /// „Jetzt sichern" wurde gedrückt.
    Sichern,
    /// Die Sicherung ist zu Ende.
    Gesichert(Result<String, String>),
    /// Der Nutzer will zur Einrichtung (wird vom Hauptprogramm behandelt).
    ZurEinrichtung,
}

impl Zustand {
    /// Fragt den Stand beim Dienst ab.
    pub fn laden() -> Task<Nachricht> {
        Task::perform(dienst::stand_abfragen(), Nachricht::StandErhalten)
    }

    /// Verarbeitet eine Nachricht.
    pub fn update(&mut self, nachricht: Nachricht) -> Task<Nachricht> {
        match nachricht {
            Nachricht::Aktualisieren => Self::laden(),
            Nachricht::StandErhalten(s) => {
                self.stand = Some(s);
                Task::none()
            }
            Nachricht::Sichern => {
                if self.sichert {
                    return Task::none();
                }
                self.sichert = true;
                self.meldung = None;
                Task::perform(dienst::jetzt_sichern(), Nachricht::Gesichert)
            }
            Nachricht::Gesichert(m) => {
                self.sichert = false;
                self.meldung = Some(m);
                // Nach der Sicherung stimmen letzte Zeit und Anzahl nicht mehr.
                Self::laden()
            }
            // Das Umschalten der Seite macht das Hauptprogramm.
            Nachricht::ZurEinrichtung => Task::none(),
        }
    }

    /// Zeichnet die Seite.
    pub fn view(&self) -> Element<'_, Nachricht> {
        let kopf = column![
            text("Übersicht")
                .size(28)
                .font(stil::FETT)
                .color(farben::TEXT),
            text("Hier siehst du auf einen Blick, ob alles gesichert ist.")
                .size(15)
                .color(farben::GEDAEMPFT),
        ]
        .spacing(4);

        let inhalt: Element<'_, Nachricht> = match &self.stand {
            None => text("Frage den Stand ab …")
                .size(15)
                .color(farben::GEDAEMPFT)
                .into(),
            Some(Err(grund)) => column![
                text("Der Hintergrunddienst antwortet nicht.")
                    .size(18)
                    .color(farben::HINWEIS_TEXT),
                text(grund.clone()).size(14).color(farben::GEDAEMPFT),
                knopf_umriss("Erneut versuchen", Nachricht::Aktualisieren),
            ]
            .spacing(12)
            .into(),
            Some(Ok(s)) => self.stand_ansicht(s),
        };

        column![
            kopf,
            container(inhalt).padding(24).width(Fill).style(stil::karte)
        ]
        .spacing(24)
        .into()
    }

    /// Die Karte für einen gemeldeten Stand.
    fn stand_ansicht<'a>(&'a self, s: &'a Stand) -> Element<'a, Nachricht> {
        match s.zustand.as_str() {
            "kein_ziel" => column![
                text("Noch keine Sicherung eingerichtet").size(20).color(farben::TEXT),
                text("Stecke eine externe Platte ein und richte die Sicherung einmal ein. Danach läuft alles von selbst.")
                    .size(15)
                    .color(farben::GEDAEMPFT),
                button(stil::knopf_text("Jetzt einrichten"))
                    .on_press(Nachricht::ZurEinrichtung)
                    .height(44)
                    .padding([0, 24])
                    .style(stil::knopf_gefuellt),
            ]
            .spacing(12)
            .into(),
            "nicht_bereit" => column![
                text("Sicherungsdatenträger nicht eingesteckt").size(20).color(farben::TEXT),
                text(format!(
                    "Stecke „{}“ ein. Sobald er da ist, sichert die Eisscholle von selbst.",
                    s.ziel_name
                ))
                .size(15)
                .color(farben::GEDAEMPFT),
            ]
            .spacing(8)
            .into(),
            "bereit" => {
                let letzte = if s.letzte_zeit.is_empty() {
                    "Es gibt noch keine Sicherung.".to_string()
                } else {
                    format!("Letzte Sicherung: {}", zeit_deutsch(&s.letzte_zeit))
                };
                let jetzt = button(stil::knopf_text(if self.sichert {
                    "Sichere …"
                } else {
                    "Jetzt sichern"
                }))
                    .on_press_maybe((!self.sichert).then_some(Nachricht::Sichern))
                    .height(44)
                    .padding([0, 24])
                    .style(stil::knopf_gefuellt);
                let mut spalte = column![
                    row![
                        symbole::symbol(symbole::HAKEN, 26.0, farben::OK),
                        text("Datenträger bereit").size(20).color(farben::TEXT),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                    text(letzte).size(15).color(farben::TEXT),
                    text(format!("{} Versionen auf „{}“", s.anzahl, s.ziel_name))
                        .size(14)
                        .color(farben::GEDAEMPFT),
                    row![jetzt, Space::new().width(Fill)],
                ]
                .spacing(10);
                match &self.meldung {
                    Some(Ok(m)) => spalte = spalte.push(text(m.clone()).size(14).color(farben::OK_TEXT)),
                    Some(Err(m)) => {
                        spalte = spalte.push(
                            text(format!("Sicherung nicht möglich: {m}")).size(14).color(farben::HINWEIS_TEXT),
                        );
                    }
                    None => {}
                }
                spalte.into()
            }
            _ => column![
                text("Es gibt ein Problem mit der Sicherung").size(20).color(farben::HINWEIS_TEXT),
                text(s.hinweis.clone()).size(15).color(farben::GEDAEMPFT),
                knopf_umriss("Erneut prüfen", Nachricht::Aktualisieren),
            ]
            .spacing(10)
            .into(),
        }
    }
}

/// Umriss-Knopf in Standardhöhe.
fn knopf_umriss(beschriftung: &str, nachricht: Nachricht) -> Element<'_, Nachricht> {
    button(stil::knopf_text(beschriftung))
        .on_press(nachricht)
        .height(44)
        .padding([0, 22])
        .style(stil::knopf_umriss)
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Während einer Sicherung ist ein zweiter Start gesperrt; danach ist er wieder frei.
    #[test]
    fn sichern_sperrt_sich_selbst() {
        let mut z = Zustand::default();
        let _ = z.update(Nachricht::Sichern);
        assert!(z.sichert);
        let _ = z.update(Nachricht::Sichern);
        assert!(z.sichert, "bleibt bei einer Sicherung");
        let _ = z.update(Nachricht::Gesichert(Ok("fertig".into())));
        assert!(!z.sichert);
        assert_eq!(z.meldung, Some(Ok("fertig".to_string())));
    }

    /// Fehler des Dienstes landen im Zustand.
    #[test]
    fn stand_fehler_wird_gemerkt() {
        let mut z = Zustand::default();
        let _ = z.update(Nachricht::StandErhalten(Err("kein Bus".into())));
        assert_eq!(z.stand, Some(Err("kein Bus".to_string())));
    }
}
