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

use cosmic::iced::Length;
use cosmic::widget::{self, button, text};
use cosmic::{Element, Task};

use crate::dienst::{self, Stand};
use crate::stil;
use crate::symbole::{self, Statusfarbe};
use crate::zeitleiste::zeit_deutsch;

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
        let kopf = stil::seitenkopf(
            "Übersicht",
            "Hier siehst du auf einen Blick, ob alles gesichert ist.",
        );

        let inhalt: Element<'_, Nachricht> = match &self.stand {
            None => stil::gedaempft("Frage den Stand ab …").into(),
            Some(Err(grund)) => stil::spalte()
                .push(text::title4("Der Hintergrunddienst antwortet nicht."))
                .push(stil::gedaempft(grund.as_str()))
                .push(button::standard("Erneut versuchen").on_press(Nachricht::Aktualisieren))
                .into(),
            Some(Ok(s)) => self.stand_ansicht(s),
        };

        stil::spalte()
            .push(kopf)
            .push(stil::karte("Sicherung", inhalt))
            .spacing(cosmic::theme::spacing().space_l)
            .into()
    }

    /// Der Karteninhalt für einen gemeldeten Stand.
    fn stand_ansicht<'a>(&'a self, s: &'a Stand) -> Element<'a, Nachricht> {
        match s.zustand.as_str() {
            "kein_ziel" => stil::spalte()
                .push(text::title4("Noch keine Sicherung eingerichtet"))
                .push(stil::gedaempft(
                    "Stecke eine externe Platte ein und richte die Sicherung einmal ein. \
                     Danach läuft alles von selbst.",
                ))
                .push(button::suggested("Jetzt einrichten").on_press(Nachricht::ZurEinrichtung))
                .into(),
            "nicht_bereit" => stil::spalte()
                .push(text::title4("Sicherungsdatenträger nicht eingesteckt"))
                .push(stil::gedaempft(format!(
                    "Stecke „{}“ ein. Sobald er da ist, sichert die Eisscholle von selbst.",
                    s.ziel_name
                )))
                .into(),
            "bereit" => {
                let letzte = if s.letzte_zeit.is_empty() {
                    "Es gibt noch keine Sicherung.".to_string()
                } else {
                    format!("Letzte Sicherung: {}", zeit_deutsch(&s.letzte_zeit))
                };
                let jetzt = button::suggested(if self.sichert {
                    "Sichere …"
                } else {
                    "Jetzt sichern"
                })
                .on_press_maybe((!self.sichert).then_some(Nachricht::Sichern));
                let mut spalte = stil::spalte()
                    .push(
                        widget::row::with_capacity(2)
                            .push(symbole::symbol_farbig(
                                symbole::HAKEN,
                                24,
                                Statusfarbe::Erfolg,
                            ))
                            .push(text::title4("Datenträger bereit"))
                            .spacing(cosmic::theme::spacing().space_xs)
                            .align_y(cosmic::iced::Alignment::Center),
                    )
                    .push(text::body(letzte))
                    .push(stil::gedaempft(format!(
                        "{} Versionen auf „{}“",
                        s.anzahl, s.ziel_name
                    )))
                    .push(
                        widget::row::with_capacity(2)
                            .push(jetzt)
                            .width(Length::Fill),
                    );
                match &self.meldung {
                    Some(Ok(m)) => spalte = spalte.push(stil::erfolg(m.as_str())),
                    Some(Err(m)) => {
                        spalte =
                            spalte.push(stil::warnung(format!("Sicherung nicht möglich: {m}")));
                    }
                    None => {}
                }
                spalte.into()
            }
            _ => stil::spalte()
                .push(stil::warnung("Es gibt ein Problem mit der Sicherung").size(20))
                .push(stil::gedaempft(s.hinweis.as_str()))
                .push(button::standard("Erneut prüfen").on_press(Nachricht::Aktualisieren))
                .into(),
        }
    }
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
