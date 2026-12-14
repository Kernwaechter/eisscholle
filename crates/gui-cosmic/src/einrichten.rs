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

use cosmic::iced::clipboard;
use cosmic::widget::{self, button, settings};
use cosmic::{Element, Task};
use eisscholle_core::datentraeger::Datentraeger;

use crate::{dienst, stil};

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
                if let Phase::Auswahl { gewaehlt, platten } = &mut self.phase
                    && index < platten.len()
                {
                    *gewaehlt = Some(index);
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
        let erklaerung = stil::gedaempft(
            "Wähle einen externen Datenträger. Die Eisscholle legt dort einen eigenen Ordner \
             an und verändert sonst nichts.",
        );

        let inhalt: Element<'_, Nachricht> = match &self.phase {
            Phase::Ruhend => button::standard("Datenträger suchen")
                .on_press(Nachricht::Suchen)
                .into(),
            Phase::Suchen => stil::gedaempft("Suche Datenträger …").into(),
            Phase::Auswahl { platten, gewaehlt } => auswahl(platten, *gewaehlt),
            Phase::Laeuft => stil::gedaempft("Richte ein … das dauert nur einen Moment.").into(),
            Phase::Schluessel {
                schluessel,
                bestaetigt,
            } => schluesselansicht(schluessel, *bestaetigt),
            Phase::Fertig => stil::erfolg(
                "Eingerichtet. Die erste Sicherung startet beim nächsten Zeitplan-Lauf oder \
                 wenn du den Datenträger erneut einsteckst.",
            )
            .into(),
            Phase::Fehler(grund) => stil::spalte()
                .push(stil::warnung(grund.as_str()))
                .push(button::standard("Nochmal versuchen").on_press(Nachricht::Zuruecksetzen))
                .into(),
        };

        stil::karte(
            "Sicherung einrichten",
            stil::spalte().push(erklaerung).push(inhalt),
        )
    }
}

/// Liste der Datenträger zum Anklicken plus „Einrichten".
pub fn datentraegerliste<M: Clone + 'static>(
    platten: &[Datentraeger],
    gewaehlt: Option<usize>,
    waehlen: impl Fn(usize) -> M,
) -> Element<'_, M> {
    let mut liste = widget::list_column();
    for (i, platte) in platten.iter().enumerate() {
        let zeile = settings::item::builder(platte.anzeigename()).control(stil::gedaempft(
            format!("{} · {}", platte.dateisystem, platte.groesse_text()),
        ));
        liste = liste.add(
            widget::list::button(zeile)
                .selected(gewaehlt == Some(i))
                .on_press(waehlen(i)),
        );
    }
    liste.into()
}

/// Liste der Datenträger plus „Einrichten".
fn auswahl(platten: &[Datentraeger], gewaehlt: Option<usize>) -> Element<'_, Nachricht> {
    let einrichten =
        button::suggested("Einrichten").on_press_maybe(gewaehlt.map(|_| Nachricht::Einrichten));
    stil::spalte()
        .push(datentraegerliste(platten, gewaehlt, Nachricht::Waehlen))
        .push(einrichten)
        .into()
}

/// Anzeige des Wiederherstellungsschlüssels mit Bestätigung.
fn schluesselansicht(schluessel: &str, bestaetigt: bool) -> Element<'_, Nachricht> {
    let warnung = stil::hinweiskasten(widget::text::body(
        "Das ist dein Wiederherstellungsschlüssel. Er wird nur jetzt gezeigt. Ohne ihn ist \
         deine Sicherung auf einem neuen Rechner nicht lesbar. Schreibe ihn auf oder speichere \
         ihn in deinem Passwortmanager, getrennt vom Sicherungsdatenträger.",
    ));

    let fertig =
        button::suggested("Fertig").on_press_maybe(bestaetigt.then_some(Nachricht::Abschliessen));

    stil::spalte()
        .push(warnung)
        .push(stil::schluesselkasten(schluessel))
        .push(button::standard("Schlüssel kopieren").on_press(Nachricht::SchluesselKopieren))
        .push(
            widget::checkbox(bestaetigt)
                .label("Ich habe den Schlüssel sicher aufbewahrt")
                .on_toggle(Nachricht::Bestaetigt),
        )
        .push(fertig)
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
