// SPDX-License-Identifier: GPL-3.0-or-later
//! Seite „Wiederherstellen": das Zuhause auf einem neuen Rechner zurückholen.
//!
//! **Ablauf in drei Schritten:**
//! 1. **Datenträger** mit der Sicherung wählen und den **Wiederherstellungsschlüssel**
//!    eingeben (steht auf dem Ausdruck vom Einrichten). Auf dem alten Rechner mit
//!    vorhandenem Schlüsselbund bleibt das Feld leer, dann reicht „Verbinden".
//! 2. **Verbinden**: Der Dienst prüft den Schlüssel und merkt sich den Datenträger.
//! 3. **Zurückholen** in einen **neuen Ordner** (`~/Wiederhergestellt-<Datum>`).
//!
//! **Warum ein neuer Ordner?** Die Eisscholle schreibt nie ins laufende Zuhause.
//! Konfiguration, Plasma-Einstellungen und Dateien liegen danach unter dem neuen
//! Ordner, und der Nutzer übernimmt, was er will. Die Liste der Programme liegt
//! als Textdatei dabei, samt fertigem Installationsbefehl zum Kopieren.

use std::path::PathBuf;
use std::process::Command;

use eisscholle_core::datentraeger::Datentraeger;
use iced::widget::{Column, Space, button, column, container, row, text, text_input};
use iced::{Alignment, Element, Fill, Task, clipboard};

use crate::{dienst, farben, stil};

/// Wo die Seite gerade steht.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Phase {
    /// Es wurde noch nichts gesucht.
    Start,
    /// Datenträger werden gesucht.
    Suchen,
    /// Datenträger zur Wahl, Schlüsselfeld sichtbar.
    Auswahl {
        /// Gefundene Datenträger.
        platten: Vec<Datentraeger>,
        /// Index des gewählten Datenträgers.
        gewaehlt: Option<usize>,
    },
    /// Der Dienst prüft den Schlüssel.
    Verbindet,
    /// Verbunden: so viele Versionen gibt es; bereit zum Zurückholen.
    Verbunden {
        /// Zahl der Versionen in der Sicherung.
        versionen: u32,
    },
    /// Das Zurückholen läuft (kann dauern).
    Holt,
    /// Fertig: Ordner mit dem gesicherten Zuhause.
    Fertig(PathBuf),
    /// Etwas ist schiefgegangen.
    Fehler(String),
}

/// Zustand der Seite.
#[derive(Debug, Clone)]
pub struct Zustand {
    /// Aktuelle Phase.
    pub phase: Phase,
    /// Eingabe im Schlüsselfeld.
    pub schluessel: String,
}

/// Was auf der Seite passieren kann.
#[derive(Debug, Clone)]
pub enum Nachricht {
    /// „Datenträger suchen" wurde gedrückt.
    Suchen,
    /// Der Dienst hat die Datenträger geliefert.
    PlattenErhalten(Result<Vec<Datentraeger>, String>),
    /// Ein Datenträger wurde angeklickt.
    Waehlen(usize),
    /// Der Text im Schlüsselfeld hat sich geändert.
    SchluesselGetippt(String),
    /// „Verbinden" wurde gedrückt.
    Verbinden,
    /// Der Dienst hat das Verbinden beantwortet (Zahl der Versionen).
    Verbunden(Result<u32, String>),
    /// „Zurückholen" wurde gedrückt.
    Zurueckholen,
    /// Das Zurückholen ist zu Ende (Ordner).
    Zurueckgeholt(Result<String, String>),
    /// „Ordner öffnen".
    OrdnerOeffnen,
    /// Den Befehl zum Einspielen der Programme kopieren.
    BefehlKopieren,
    /// Zurück zum Anfang.
    Zuruecksetzen,
}

/// Vorschlag für den Zielordner: `~/Wiederhergestellt-<Datum>`.
///
/// Das Datum kommt als Parameter, damit die Funktion testbar ist.
pub fn vorschlag_ordner(home: &str, datum: &str) -> String {
    format!("{}/Wiederhergestellt-{datum}", home.trim_end_matches('/'))
}

/// Der Befehl, der die gesicherte Programmliste einspielt.
///
/// Er wird nur **angezeigt und kopiert**, nie von der Eisscholle ausgeführt. Die
/// Liste enthält nur Namen von Hand installierter Pakete.
pub fn installationsbefehl(liste: &std::path::Path) -> String {
    format!("sudo apt install $(cat '{}')", liste.display())
}

/// Wo im zurückgeholten Zuhause die Programmliste liegt.
pub fn programmliste_in(zuhause: &std::path::Path) -> PathBuf {
    zuhause.join(".local/share/eisscholle/programme.txt")
}

impl Zustand {
    /// Neuer Zustand.
    pub fn neu() -> Self {
        Self {
            phase: Phase::Start,
            schluessel: String::new(),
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
                    Phase::Fehler("Kein Datenträger gefunden. Stecke die Sicherungsplatte ein und warte, bis sie im Dateimanager erscheint.".into())
                } else {
                    Phase::Auswahl {
                        platten,
                        gewaehlt: None,
                    }
                };
                Task::none()
            }
            Nachricht::PlattenErhalten(Err(g))
            | Nachricht::Verbunden(Err(g))
            | Nachricht::Zurueckgeholt(Err(g)) => {
                self.phase = Phase::Fehler(g);
                Task::none()
            }
            Nachricht::Waehlen(i) => {
                if let Phase::Auswahl { platten, gewaehlt } = &mut self.phase {
                    if i < platten.len() {
                        *gewaehlt = Some(i);
                    }
                }
                Task::none()
            }
            Nachricht::SchluesselGetippt(t) => {
                self.schluessel = t;
                Task::none()
            }
            Nachricht::Verbinden => {
                let uuid = match &self.phase {
                    Phase::Auswahl {
                        platten,
                        gewaehlt: Some(i),
                    } => platten[*i].uuid.clone(),
                    _ => return Task::none(),
                };
                self.phase = Phase::Verbindet;
                let schluessel = std::mem::take(&mut self.schluessel);
                Task::perform(
                    dienst::verbinden_mit_schluessel(uuid, schluessel),
                    Nachricht::Verbunden,
                )
            }
            Nachricht::Verbunden(Ok(n)) => {
                self.phase = Phase::Verbunden { versionen: n };
                Task::none()
            }
            Nachricht::Zurueckholen => {
                if !matches!(self.phase, Phase::Verbunden { .. }) {
                    return Task::none();
                }
                self.phase = Phase::Holt;
                let home = std::env::var("HOME").unwrap_or_default();
                let ziel = vorschlag_ordner(&home, &eisscholle_core::zeit::heute());
                Task::perform(dienst::zuhause_zurueckholen(ziel), Nachricht::Zurueckgeholt)
            }
            Nachricht::Zurueckgeholt(Ok(ordner)) => {
                self.phase = Phase::Fertig(PathBuf::from(ordner));
                Task::none()
            }
            Nachricht::OrdnerOeffnen => {
                if let Phase::Fertig(ordner) = &self.phase {
                    let _ = Command::new("xdg-open").arg(ordner).spawn();
                }
                Task::none()
            }
            Nachricht::BefehlKopieren => match &self.phase {
                Phase::Fertig(ordner) => {
                    clipboard::write(installationsbefehl(&programmliste_in(ordner)))
                }
                _ => Task::none(),
            },
            Nachricht::Zuruecksetzen => {
                self.phase = Phase::Start;
                self.schluessel.clear();
                Task::none()
            }
        }
    }

    /// Zeichnet die Seite.
    pub fn view(&self) -> Element<'_, Nachricht> {
        let kopf = column![
            text("Wiederherstellen")
                .size(28)
                .font(stil::FETT)
                .color(farben::TEXT),
            text("Hole dein Zuhause auf einen neuen Rechner oder nach einem Verlust zurück.")
                .size(15)
                .color(farben::GEDAEMPFT),
        ]
        .spacing(4);

        let inhalt: Element<'_, Nachricht> = match &self.phase {
            Phase::Start => column![
                text("Stecke die Platte mit deiner Sicherung ein. Du brauchst den Wiederherstellungsschlüssel, den du beim Einrichten bekommen hast.")
                    .size(15)
                    .color(farben::GEDAEMPFT),
                knopf_gefuellt("Datenträger suchen", Some(Nachricht::Suchen)),
            ]
            .spacing(16)
            .into(),
            Phase::Suchen => hinweis("Suche Datenträger …"),
            Phase::Auswahl { platten, gewaehlt } => self.auswahl(platten, *gewaehlt),
            Phase::Verbindet => hinweis("Prüfe den Schlüssel …"),
            Phase::Verbunden { versionen } => column![
                text(format!("Verbunden. Die Sicherung enthält {versionen} Version(en).")).size(16).color(farben::OK_TEXT),
                text(format!(
                    "Die neueste Version wird in einen neuen Ordner zurückgeholt: ~/Wiederhergestellt-{}. Dein aktuelles Zuhause bleibt unverändert.",
                    eisscholle_core::zeit::heute()
                ))
                .size(14)
                .color(farben::GEDAEMPFT),
                knopf_gefuellt("Zurückholen", Some(Nachricht::Zurueckholen)),
            ]
            .spacing(14)
            .into(),
            Phase::Holt => hinweis("Hole dein Zuhause zurück … das kann je nach Größe eine Weile dauern."),
            Phase::Fertig(ordner) => {
                let liste = programmliste_in(ordner);
                let befehl = installationsbefehl(&liste);
                column![
                    text("Fertig. Dein gesichertes Zuhause liegt hier:").size(16).color(farben::OK_TEXT),
                    text(ordner.display().to_string()).size(14).color(farben::TEXT),
                    text("Deine Einstellungen (auch die von Plasma) liegen darin unter „.config“. Übernimm, was du brauchst.")
                        .size(14)
                        .color(farben::GEDAEMPFT),
                    text("Programme von deinem alten Rechner einspielen (nur Programme, die du selbst installiert hattest):")
                        .size(14)
                        .color(farben::TEXT),
                    container(text(befehl).size(14).font(iced::Font::MONOSPACE).color(farben::TEXT))
                        .padding([10, 12])
                        .width(Fill)
                        .style(stil::codekasten),
                    row![
                        knopf_gefuellt("Ordner öffnen", Some(Nachricht::OrdnerOeffnen)),
                        knopf_umriss("Befehl kopieren", Nachricht::BefehlKopieren),
                    ]
                    .spacing(12),
                ]
                .spacing(12)
                .into()
            }
            Phase::Fehler(g) => column![
                text(g.clone()).size(15).color(farben::HINWEIS_TEXT),
                knopf_umriss("Nochmal versuchen", Nachricht::Zuruecksetzen),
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

    /// Datenträgerliste, Schlüsselfeld und „Verbinden".
    fn auswahl<'a>(
        &'a self,
        platten: &'a [Datentraeger],
        gewaehlt: Option<usize>,
    ) -> Element<'a, Nachricht> {
        let mut liste = Column::new().spacing(6);
        for (i, p) in platten.iter().enumerate() {
            let zeile = row![
                text(p.anzeigename()).size(16).color(farben::TEXT),
                Space::new().width(Fill),
                text(format!("{} · {}", p.dateisystem, p.groesse_text()))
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
                    .style(stil::nav_knopf(gewaehlt == Some(i))),
            );
        }
        let feld = text_input(
            "Wiederherstellungsschlüssel, z. B. ABCD-EFGH-…",
            &self.schluessel,
        )
        .on_input(Nachricht::SchluesselGetippt)
        .style(stil::eingabe)
        .on_submit_maybe(gewaehlt.map(|_| Nachricht::Verbinden))
        .padding(12)
        .size(16)
        .font(iced::Font::MONOSPACE);
        column![
            text("Wähle den Datenträger mit der Sicherung:").size(14).color(farben::GEDAEMPFT),
            liste,
            text("Auf einem neuen Rechner: Schlüssel eingeben. Auf dem alten (Schlüssel noch im Schlüsselbund) kannst du das Feld leer lassen.")
                .size(14)
                .color(farben::GEDAEMPFT),
            feld,
            knopf_gefuellt("Verbinden", gewaehlt.map(|_| Nachricht::Verbinden)),
        ]
        .spacing(12)
        .into()
    }
}

/// Grauer Hinweistext.
fn hinweis<'a>(satz: &'a str) -> Element<'a, Nachricht> {
    text(satz).size(15).color(farben::GEDAEMPFT).into()
}

/// Gefüllter Knopf; ohne Nachricht ausgegraut.
fn knopf_gefuellt<'a>(
    beschriftung: &'a str,
    nachricht: Option<Nachricht>,
) -> Element<'a, Nachricht> {
    button(stil::knopf_text(beschriftung))
        .on_press_maybe(nachricht)
        .height(44)
        .padding([0, 24])
        .style(stil::knopf_gefuellt)
        .into()
}

/// Umriss-Knopf.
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

    fn platte() -> Datentraeger {
        Datentraeger {
            gerat: "/dev/sdb1".into(),
            bezeichnung: "Sicherung".into(),
            uuid: "U".into(),
            dateisystem: "ext4".into(),
            einhaengepunkt: None,
            groesse: 1,
        }
    }

    /// Der Ordnername enthält das Datum, ohne doppelten Schrägstrich.
    #[test]
    fn ordnervorschlag() {
        assert_eq!(
            vorschlag_ordner("/home/anna/", "2026-12-07"),
            "/home/anna/Wiederhergestellt-2026-12-07"
        );
    }

    /// Das berechnete Datum hat die Form JJJJ-MM-TT und ein plausibles Jahr.
    #[test]
    fn datum_hat_form() {
        let d = eisscholle_core::zeit::heute();
        assert_eq!(d.len(), 10);
        assert!(d.starts_with("20"), "{d}");
        assert_eq!(&d[4..5], "-");
    }

    /// Der Befehl nennt die Liste in einfachen Anführungszeichen und führt nichts selbst aus.
    #[test]
    fn befehl_nennt_die_liste() {
        let b = installationsbefehl(&programmliste_in(std::path::Path::new(
            "/home/a/Wiederhergestellt-1/home/b",
        )));
        assert_eq!(
            b,
            "sudo apt install $(cat '/home/a/Wiederhergestellt-1/home/b/.local/share/eisscholle/programme.txt')"
        );
    }

    /// Verbinden geht nur nach einer Wahl; Fehler werden angezeigt; Zurückholen nur nach Verbinden.
    #[test]
    fn ablauf_und_sperren() {
        let mut z = Zustand::neu();
        let _ = z.update(Nachricht::Zurueckholen);
        assert_eq!(z.phase, Phase::Start, "ohne Verbinden passiert nichts");
        let _ = z.update(Nachricht::PlattenErhalten(Ok(vec![platte()])));
        let _ = z.update(Nachricht::Verbinden);
        assert!(matches!(z.phase, Phase::Auswahl { gewaehlt: None, .. }));
        let _ = z.update(Nachricht::SchluesselGetippt("ABCD".into()));
        let _ = z.update(Nachricht::Waehlen(0));
        let _ = z.update(Nachricht::Verbinden);
        assert_eq!(z.phase, Phase::Verbindet);
        assert!(
            z.schluessel.is_empty(),
            "der Schlüssel wird nach dem Absenden aus dem Feld entfernt"
        );
        let _ = z.update(Nachricht::Verbunden(Err("falscher Schlüssel".into())));
        assert_eq!(z.phase, Phase::Fehler("falscher Schlüssel".into()));
        let _ = z.update(Nachricht::Verbunden(Ok(3)));
        assert_eq!(z.phase, Phase::Verbunden { versionen: 3 });
        let _ = z.update(Nachricht::Zurueckholen);
        assert_eq!(z.phase, Phase::Holt);
    }
}
