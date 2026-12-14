// SPDX-License-Identifier: GPL-3.0-or-later
//! Karte „Sicherung einrichten": Datenträger wählen, Schlüssel einmal zeigen.
//!
//! Ablauf in Phasen (jede Phase ist ein Wert von [`Phase`]):
//! 1. **Ruhend**: Nur der Knopf „Datenträger suchen".
//! 2. **Auswahl**: Liste der eingesteckten Datenträger; einer wird gewählt.
//! 3. **Laeuft**: Der Dienst legt Repository und Schlüssel an.
//! 4. **Schluessel**: Der Wiederherstellungsschlüssel wird **einmal** gezeigt.
//!    Weiter geht es erst, wenn der Nutzer bestätigt, ihn gesichert zu haben.
//! 5. **Fertig**: Der Schlüssel ist aus dem Speicher der Oberfläche gelöscht.
//!
//! **Warum diese Strenge beim Schlüssel?** Geht der Rechner verloren und niemand
//! hat den Schlüssel, ist die Sicherung nicht mehr lesbar. Das lässt sich nicht
//! nachträglich reparieren. Darum wird er groß gezeigt und der Abschluss an eine
//! bewusste Bestätigung geknüpft.

use eisscholle_core::datentraeger::Datentraeger;
use iced::widget::{Column, Space, button, checkbox, column, container, row, text};
use iced::{Alignment, Element, Fill, Task, clipboard};

use crate::{dienst, farben, stil};

/// Wo die Einrichtung gerade steht.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Phase {
    /// Nichts passiert.
    Ruhend,
    /// Die Liste der Datenträger wird geholt.
    Suchen,
    /// Datenträger stehen zur Wahl; `gewaehlt` ist ein Index in `platten`.
    Auswahl {
        /// Gefundene Datenträger.
        platten: Vec<Datentraeger>,
        /// Index des gewählten Datenträgers.
        gewaehlt: Option<usize>,
    },
    /// Der Dienst richtet gerade ein.
    Laeuft,
    /// Der Schlüssel wird gezeigt.
    Schluessel {
        /// Der Wiederherstellungsschlüssel (nur hier im Speicher, bis „Fertig").
        schluessel: String,
        /// Hat der Nutzer bestätigt, ihn gesichert zu haben?
        bestaetigt: bool,
    },
    /// Eingerichtet.
    Fertig,
    /// Etwas ist schiefgegangen (Meldung für den Nutzer).
    Fehler(String),
}

/// Zustand der Karte.
#[derive(Debug, Clone)]
pub struct Zustand {
    /// Aktuelle Phase.
    pub phase: Phase,
}

/// Was in dieser Karte passieren kann.
#[derive(Debug, Clone)]
pub enum Nachricht {
    /// „Datenträger suchen" wurde gedrückt.
    Suchen,
    /// Der Dienst hat die Datenträgerliste geliefert.
    PlattenErhalten(Result<Vec<Datentraeger>, String>),
    /// Ein Datenträger wurde angeklickt (Index in der Liste).
    Waehlen(usize),
    /// „Einrichten" wurde gedrückt.
    Einrichten,
    /// Der Dienst ist fertig (Schlüssel oder Fehlermeldung).
    Eingerichtet(Result<String, String>),
    /// Der Schlüssel soll in die Zwischenablage.
    SchluesselKopieren,
    /// Das Häkchen „Ich habe ihn gesichert" wurde gesetzt oder entfernt.
    Bestaetigt(bool),
    /// „Fertig" wurde gedrückt.
    Abschliessen,
    /// Zurück zum Anfang (nach einem Fehler oder zum Abbrechen).
    Zuruecksetzen,
}

impl Zustand {
    /// Neuer Zustand: nichts läuft.
    pub fn neu() -> Self {
        Self {
            phase: Phase::Ruhend,
        }
    }

    /// Verarbeitet eine Nachricht.
    pub fn update(&mut self, nachricht: Nachricht) -> Task<Nachricht> {
        match nachricht {
            Nachricht::Suchen => {
                self.phase = Phase::Suchen;
                Task::perform(dienst::datentraeger_abfragen(), Nachricht::PlattenErhalten)
            }
            Nachricht::PlattenErhalten(Ok(platten)) => {
                self.phase = if platten.is_empty() {
                    Phase::Fehler(
                        "Kein passender Datenträger gefunden. Stecke eine externe Platte ein \
                         und warte, bis sie im Dateimanager erscheint."
                            .into(),
                    )
                } else {
                    Phase::Auswahl {
                        platten,
                        gewaehlt: None,
                    }
                };
                Task::none()
            }
            Nachricht::PlattenErhalten(Err(grund)) | Nachricht::Eingerichtet(Err(grund)) => {
                self.phase = Phase::Fehler(grund);
                Task::none()
            }
            Nachricht::Waehlen(index) => {
                if let Phase::Auswahl { gewaehlt, platten } = &mut self.phase {
                    if index < platten.len() {
                        *gewaehlt = Some(index);
                    }
                }
                Task::none()
            }
            Nachricht::Einrichten => {
                let uuid = match &self.phase {
                    Phase::Auswahl {
                        platten,
                        gewaehlt: Some(i),
                    } => platten[*i].uuid.clone(),
                    _ => return Task::none(),
                };
                self.phase = Phase::Laeuft;
                Task::perform(dienst::einrichten(uuid), Nachricht::Eingerichtet)
            }
            Nachricht::Eingerichtet(Ok(schluessel)) => {
                self.phase = Phase::Schluessel {
                    schluessel,
                    bestaetigt: false,
                };
                Task::none()
            }
            Nachricht::SchluesselKopieren => match &self.phase {
                Phase::Schluessel { schluessel, .. } => clipboard::write(schluessel.clone()),
                _ => Task::none(),
            },
            Nachricht::Bestaetigt(wert) => {
                if let Phase::Schluessel { bestaetigt, .. } = &mut self.phase {
                    *bestaetigt = wert;
                }
                Task::none()
            }
            Nachricht::Abschliessen => {
                // Nur mit Bestätigung; der Schlüssel verschwindet hier aus dem Speicher.
                if matches!(
                    self.phase,
                    Phase::Schluessel {
                        bestaetigt: true,
                        ..
                    }
                ) {
                    self.phase = Phase::Fertig;
                }
                Task::none()
            }
            Nachricht::Zuruecksetzen => {
                self.phase = Phase::Ruhend;
                Task::none()
            }
        }
    }

    /// Zeichnet die Karte passend zur Phase.
    pub fn view(&self) -> Element<'_, Nachricht> {
        let kopf = column![
            text("Sicherung einrichten").size(18).color(farben::TEXT),
            text("Wähle einen externen Datenträger. Die Eisscholle legt dort einen eigenen Ordner an und verändert sonst nichts.")
                .size(14)
                .color(farben::GEDAEMPFT),
        ]
        .spacing(4);

        let inhalt: Element<'_, Nachricht> = match &self.phase {
            Phase::Ruhend => aktion("Datenträger suchen", Some(Nachricht::Suchen)),
            Phase::Suchen => hinweis("Suche Datenträger …"),
            Phase::Auswahl { platten, gewaehlt } => auswahl(platten, *gewaehlt),
            Phase::Laeuft => hinweis("Richte ein … das dauert nur einen Moment."),
            Phase::Schluessel { schluessel, bestaetigt } => schluesselansicht(schluessel, *bestaetigt),
            Phase::Fertig => column![
                text("Eingerichtet. Die erste Sicherung startet beim nächsten Zeitplan-Lauf oder wenn du den Datenträger erneut einsteckst.")
                    .size(15)
                    .color(farben::OK_TEXT),
            ]
            .into(),
            Phase::Fehler(grund) => column![
                text(grund.clone()).size(15).color(farben::HINWEIS_TEXT),
                aktion("Nochmal versuchen", Some(Nachricht::Zuruecksetzen)),
            ]
            .spacing(12)
            .into(),
        };

        container(column![kopf, inhalt].spacing(16))
            .padding(24)
            .width(Fill)
            .style(stil::karte)
            .into()
    }
}

/// Ein Umriss-Knopf in Standardhöhe. Ohne Nachricht ist er nicht klickbar.
fn aktion<'a>(beschriftung: &'a str, nachricht: Option<Nachricht>) -> Element<'a, Nachricht> {
    let mut b = button(stil::knopf_text(beschriftung))
        .height(44)
        .padding([0, 22])
        .style(stil::knopf_umriss);
    if let Some(n) = nachricht {
        b = b.on_press(n);
    }
    b.into()
}

/// Ein einfacher grauer Hinweistext.
fn hinweis<'a>(satz: &'a str) -> Element<'a, Nachricht> {
    text(satz).size(15).color(farben::GEDAEMPFT).into()
}

/// Liste der Datenträger zum Anklicken plus „Einrichten".
fn auswahl(platten: &[Datentraeger], gewaehlt: Option<usize>) -> Element<'_, Nachricht> {
    let mut liste = Column::new().spacing(6);
    for (i, platte) in platten.iter().enumerate() {
        let aktiv = gewaehlt == Some(i);
        let zeile = row![
            text(platte.anzeigename()).size(16).color(farben::TEXT),
            Space::new().width(Fill),
            text(format!(
                "{} · {}",
                platte.dateisystem,
                platte.groesse_text()
            ))
            .size(14)
            .color(farben::GEDAEMPFT),
        ]
        .align_y(Alignment::Center);
        liste = liste.push(
            button(container(zeile).height(Fill).align_y(Alignment::Center))
                .on_press(Nachricht::Waehlen(i))
                .width(Fill)
                .height(44)
                .padding([0, 12])
                .style(stil::nav_knopf(aktiv)),
        );
    }
    let einrichten = button(stil::knopf_text("Einrichten"))
        .height(44)
        .padding([0, 24])
        .style(stil::knopf_gefuellt)
        .on_press_maybe(gewaehlt.map(|_| Nachricht::Einrichten));
    column![liste, einrichten].spacing(16).into()
}

/// Anzeige des Wiederherstellungsschlüssels mit Bestätigung.
fn schluesselansicht(schluessel: &str, bestaetigt: bool) -> Element<'_, Nachricht> {
    let kasten = container(
        text(schluessel)
            .size(22)
            .font(iced::Font::MONOSPACE)
            .color(farben::TEXT),
    )
    .padding([16, 20])
    .width(Fill)
    .style(stil::codekasten);

    let warnung = container(
        text("Das ist dein Wiederherstellungsschlüssel. Er wird nur jetzt gezeigt. Ohne ihn ist deine Sicherung auf einem neuen Rechner nicht lesbar. Schreibe ihn auf oder speichere ihn in deinem Passwortmanager, getrennt vom Sicherungsdatenträger.")
            .size(14)
            .color(farben::HINWEIS_FLIESSTEXT),
    )
    .padding(16)
    .width(Fill)
    .style(stil::hinweiskasten);

    let fertig = button(stil::knopf_text("Fertig"))
        .height(44)
        .padding([0, 24])
        .style(stil::knopf_gefuellt)
        .on_press_maybe(bestaetigt.then_some(Nachricht::Abschliessen));

    column![
        warnung,
        kasten,
        aktion("Schlüssel kopieren", Some(Nachricht::SchluesselKopieren)),
        checkbox(bestaetigt)
            .label("Ich habe den Schlüssel sicher aufbewahrt")
            .on_toggle(Nachricht::Bestaetigt)
            .style(stil::kaestchen),
        fertig,
    ]
    .spacing(16)
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn platte(uuid: &str) -> Datentraeger {
        Datentraeger {
            gerat: "/dev/sdb1".into(),
            bezeichnung: "Sicherung".into(),
            uuid: uuid.into(),
            dateisystem: "ext4".into(),
            einhaengepunkt: None,
            groesse: 1,
        }
    }

    /// Eine leere Liste ist eine verständliche Fehlermeldung, kein leerer Dialog.
    #[test]
    fn keine_platten_ergibt_hinweis() {
        let mut z = Zustand::neu();
        let _ = z.update(Nachricht::PlattenErhalten(Ok(vec![])));
        assert!(matches!(z.phase, Phase::Fehler(_)));
    }

    /// Einrichten geht erst nach einer Auswahl.
    #[test]
    fn einrichten_braucht_auswahl() {
        let mut z = Zustand::neu();
        let _ = z.update(Nachricht::PlattenErhalten(Ok(vec![platte("A")])));
        let _ = z.update(Nachricht::Einrichten);
        assert!(
            matches!(z.phase, Phase::Auswahl { gewaehlt: None, .. }),
            "ohne Wahl bleibt es bei der Auswahl"
        );
        let _ = z.update(Nachricht::Waehlen(0));
        let _ = z.update(Nachricht::Einrichten);
        assert_eq!(z.phase, Phase::Laeuft);
    }

    /// Ein ungültiger Index wird ignoriert.
    #[test]
    fn ungueltiger_index_wird_ignoriert() {
        let mut z = Zustand::neu();
        let _ = z.update(Nachricht::PlattenErhalten(Ok(vec![platte("A")])));
        let _ = z.update(Nachricht::Waehlen(5));
        assert!(matches!(z.phase, Phase::Auswahl { gewaehlt: None, .. }));
    }

    /// „Fertig" wirkt nur mit Bestätigung, und danach ist der Schlüssel weg.
    #[test]
    fn abschluss_nur_mit_bestaetigung() {
        let mut z = Zustand::neu();
        let _ = z.update(Nachricht::Eingerichtet(Ok("AAAA-BBBB".into())));
        let _ = z.update(Nachricht::Abschliessen);
        assert!(
            matches!(z.phase, Phase::Schluessel { .. }),
            "ohne Häkchen geht es nicht weiter"
        );
        let _ = z.update(Nachricht::Bestaetigt(true));
        let _ = z.update(Nachricht::Abschliessen);
        assert_eq!(z.phase, Phase::Fertig);
    }

    /// Fehler des Dienstes landen als Meldung beim Nutzer.
    #[test]
    fn fehler_des_dienstes_wird_gezeigt() {
        let mut z = Zustand::neu();
        let _ = z.update(Nachricht::Eingerichtet(Err(
            "restic ist nicht installiert".into()
        )));
        assert_eq!(
            z.phase,
            Phase::Fehler("restic ist nicht installiert".into())
        );
    }
}
