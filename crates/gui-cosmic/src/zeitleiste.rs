// SPDX-License-Identifier: GPL-3.0-or-later
//! Seite „Zeitleiste": frühere Fassungen einer Datei ansehen und zurückholen.
//!
//! Die Datei wählt der Nutzer mit „Datei wählen …" im Dateidialog des Desktops
//! (XDG-Portal, unter COSMIC der COSMIC-Dateidialog). Alternativ kommt sie als
//! Startargument `--datei <Pfad>` an. Zurückgeholt wird
//! **immer als Kopie neben das Original**. Das Original zu ersetzen ist eine
//! Handlung, die man nicht rückgängig machen kann, und gehört nicht in den
//! einfachen Weg; deshalb gibt es sie hier (noch) nicht.

use std::path::PathBuf;
use std::process::Command;

use cosmic::widget::{self, button, settings, text};
use cosmic::{Element, Task};
use eisscholle_core::sicherung::Dateiversion;

use crate::{dienst, portal, stil};

/// Wo die Seite gerade steht.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Phase {
    /// Es ist noch keine Datei gewählt.
    Leer,
    /// Die Fassungen werden beim Dienst abgefragt.
    Laedt,
    /// Fassungen zur Wahl; `gewaehlt` ist ein Index in `fassungen`.
    Liste {
        /// Gefundene Fassungen, neueste zuerst.
        fassungen: Vec<Dateiversion>,
        /// Index der gewählten Fassung.
        gewaehlt: Option<usize>,
    },
    /// Die Kopie wird gerade zurückgeholt.
    Holt,
    /// Fertig: Pfad der abgelegten Kopie.
    Geholt(PathBuf),
    /// Etwas ist schiefgegangen.
    Fehler(String),
}

/// Zustand der Seite.
#[derive(Debug, Clone)]
pub struct Zustand {
    /// Die Datei, um die es geht.
    pub datei: Option<PathBuf>,
    /// Aktuelle Phase.
    pub phase: Phase,
}

/// Was auf der Seite passieren kann.
#[derive(Debug, Clone)]
pub enum Nachricht {
    /// Der Dienst hat die Fassungen geliefert.
    Erhalten(Result<Vec<Dateiversion>, String>),
    /// Eine Fassung wurde angeklickt (Index).
    Waehlen(usize),
    /// „Als Kopie zurückholen" wurde gedrückt.
    Holen,
    /// Der Dienst ist mit dem Zurückholen fertig.
    Geholt(Result<String, String>),
    /// „Ordner öffnen" wurde gedrückt.
    OrdnerOeffnen,
    /// „Datei wählen …" wurde gedrückt.
    DateiWaehlen,
    /// Der Dateidialog ist zu: gewählte Datei, `None` bei Abbruch, oder Fehler.
    DateiGewaehlt(Result<Option<PathBuf>, String>),
}

/// Öffnet den Dateidialog des Desktops und liefert die gewählte Datei.
///
/// Abbrechen ist kein Fehler, sondern `Ok(None)`.
async fn datei_im_dialog_waehlen() -> Result<Option<PathBuf>, String> {
    portal::datei_oeffnen("Datei für frühere Versionen wählen").await
}

impl Zustand {
    /// Seite ohne Datei.
    pub fn leer() -> Self {
        Self {
            datei: None,
            phase: Phase::Leer,
        }
    }

    /// Seite für eine Datei; die Abfrage beim Dienst muss der Aufrufer mit
    /// [`Zustand::laden`] anstoßen.
    pub fn fuer_datei(datei: PathBuf) -> Self {
        Self {
            datei: Some(datei),
            phase: Phase::Laedt,
        }
    }

    /// Fragt die Fassungen der Datei beim Dienst ab.
    pub fn laden(&self) -> Task<Nachricht> {
        match &self.datei {
            Some(d) => Task::perform(
                dienst::fassungen_abfragen(d.to_string_lossy().into_owned()),
                Nachricht::Erhalten,
            ),
            None => Task::none(),
        }
    }

    /// Verarbeitet eine Nachricht.
    pub fn update(&mut self, nachricht: Nachricht) -> Task<Nachricht> {
        match nachricht {
            Nachricht::Erhalten(Ok(fassungen)) => {
                self.phase = if fassungen.is_empty() {
                    Phase::Fehler(
                        "Zu dieser Datei gibt es noch keine gesicherten Fassungen.".into(),
                    )
                } else {
                    Phase::Liste {
                        fassungen,
                        gewaehlt: None,
                    }
                };
                Task::none()
            }
            Nachricht::Erhalten(Err(grund)) | Nachricht::Geholt(Err(grund)) => {
                self.phase = Phase::Fehler(grund);
                Task::none()
            }
            Nachricht::Waehlen(i) => {
                if let Phase::Liste {
                    fassungen,
                    gewaehlt,
                } = &mut self.phase
                    && i < fassungen.len()
                {
                    *gewaehlt = Some(i);
                }
                Task::none()
            }
            Nachricht::Holen => {
                let (
                    Some(datei),
                    Phase::Liste {
                        fassungen,
                        gewaehlt: Some(i),
                    },
                ) = (&self.datei, &self.phase)
                else {
                    return Task::none();
                };
                let aufgabe = Task::perform(
                    dienst::fassung_holen(
                        datei.to_string_lossy().into_owned(),
                        fassungen[*i].snapshot_id.clone(),
                    ),
                    Nachricht::Geholt,
                );
                self.phase = Phase::Holt;
                aufgabe
            }
            Nachricht::DateiWaehlen => {
                Task::perform(datei_im_dialog_waehlen(), Nachricht::DateiGewaehlt)
            }
            Nachricht::DateiGewaehlt(Ok(Some(datei))) => {
                *self = Self::fuer_datei(datei);
                self.laden()
            }
            Nachricht::DateiGewaehlt(Ok(None)) => Task::none(),
            Nachricht::DateiGewaehlt(Err(grund)) => {
                self.phase = Phase::Fehler(grund);
                Task::none()
            }
            Nachricht::Geholt(Ok(pfad)) => {
                self.phase = Phase::Geholt(PathBuf::from(pfad));
                Task::none()
            }
            Nachricht::OrdnerOeffnen => {
                if let Phase::Geholt(kopie) = &self.phase
                    && let Some(ordner) = kopie.parent()
                {
                    // xdg-open öffnet den Ordner im Dateimanager des Nutzers (unter COSMIC: Dateien).
                    let _ = Command::new("xdg-open").arg(ordner).spawn();
                }
                Task::none()
            }
        }
    }

    /// Zeichnet die Seite.
    pub fn view(&self) -> Element<'_, Nachricht> {
        let name = self
            .datei
            .as_ref()
            .and_then(|d| d.file_name())
            .map(|n| n.to_string_lossy().into_owned());
        let titel = name.map_or_else(
            || "Frühere Versionen".to_string(),
            |n| format!("Frühere Versionen von „{n}“"),
        );
        let pfad = self.datei.as_ref().map_or_else(
            || "Wähle eine Datei, um ihre früheren Fassungen zu sehen.".to_string(),
            |d| d.display().to_string(),
        );

        let kopf = stil::seitenkopf(titel, pfad);
        let waehlen = widget::row::with_capacity(1).push(
            button::standard(if self.datei.is_some() {
                "Andere Datei wählen …"
            } else {
                "Datei wählen …"
            })
            .on_press_maybe(
                (!matches!(self.phase, Phase::Laedt | Phase::Holt))
                    .then_some(Nachricht::DateiWaehlen),
            ),
        );

        let inhalt: Element<'_, Nachricht> = match &self.phase {
            Phase::Leer => stil::karte("Fassungen", stil::gedaempft("Noch keine Datei gewählt.")),
            Phase::Laedt => stil::karte("Fassungen", stil::gedaempft("Suche frühere Fassungen …")),
            Phase::Liste {
                fassungen,
                gewaehlt,
            } => liste(fassungen, *gewaehlt),
            Phase::Holt => stil::karte("Fassungen", stil::gedaempft("Hole die Fassung zurück …")),
            Phase::Geholt(kopie) => stil::karte(
                "Zurückgeholt",
                stil::spalte()
                    .push(stil::erfolg(
                        "Fertig. Die Fassung liegt als Kopie neben dem Original:",
                    ))
                    .push(text::body(kopie.display().to_string()))
                    .push(button::standard("Ordner öffnen").on_press(Nachricht::OrdnerOeffnen)),
            ),
            Phase::Fehler(grund) => stil::karte("Fassungen", stil::warnung(grund.as_str())),
        };

        stil::spalte()
            .push(kopf)
            .push(waehlen)
            .push(inhalt)
            .spacing(cosmic::theme::spacing().space_l)
            .into()
    }
}

/// Liste der Fassungen zum Anklicken, darunter „Als Kopie zurückholen".
///
/// Die Liste ist eine COSMIC-Listenspalte; die gewählte Zeile wird wie in den
/// COSMIC-Einstellungen hervorgehoben.
fn liste(fassungen: &[Dateiversion], gewaehlt: Option<usize>) -> Element<'_, Nachricht> {
    let mut abschnitt = settings::section().title("Dateiversion vom");
    for (i, f) in fassungen.iter().enumerate() {
        let mut eintrag = settings::item::builder(zeit_deutsch(&f.mtime));
        if i == 0 {
            eintrag = eintrag.description("aktuellste Sicherung");
        }
        abschnitt = abschnitt.add(
            widget::list::button(eintrag.control(stil::gedaempft(groesse_text(f.groesse))))
                .selected(gewaehlt == Some(i))
                .on_press(Nachricht::Waehlen(i)),
        );
    }
    let holen = button::suggested("Als Kopie zurückholen")
        .on_press_maybe(gewaehlt.map(|_| Nachricht::Holen));
    stil::spalte()
        .push(abschnitt)
        .push(stil::gedaempft(
            "Das Original bleibt unverändert. Die Fassung wird als Kopie daneben abgelegt.",
        ))
        .push(holen)
        .into()
}

/// Wandelt `2026-12-06T10:15:00.1+01:00` in `06.12.2026 10:15`.
///
/// Ist die Zeit unlesbar, kommt sie unverändert zurück statt einer falschen Anzeige.
pub fn zeit_deutsch(zeit: &str) -> String {
    let (Some(datum), Some(uhr)) = (zeit.get(..10), zeit.get(11..16)) else {
        return zeit.to_string();
    };
    let teile: Vec<&str> = datum.split('-').collect();
    match teile.as_slice() {
        [j, m, t] if zeit.as_bytes().get(10) == Some(&b'T') => format!("{t}.{m}.{j} {uhr}"),
        _ => zeit.to_string(),
    }
}

/// Größe lesbar (dezimal: B, KB, MB, GB).
pub fn groesse_text(bytes: u64) -> String {
    const EINHEITEN: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut wert = bytes as f64;
    let mut stufe = 0;
    while wert >= 1000.0 && stufe < EINHEITEN.len() - 1 {
        wert /= 1000.0;
        stufe += 1;
    }
    if stufe == 0 {
        format!("{bytes} B")
    } else {
        format!("{wert:.1} {}", EINHEITEN[stufe])
    }
}

/// Liest `--datei <Pfad>` aus den Startargumenten (ohne Programmnamen).
///
/// Auch `--datei=<Pfad>` wird verstanden. Ein relativer Pfad wird vollständig
/// gemacht, denn der Dienst nimmt nur vollständige Pfade.
pub fn datei_aus_argumenten(args: impl IntoIterator<Item = String>) -> Option<PathBuf> {
    let mut args = args.into_iter();
    while let Some(a) = args.next() {
        let wert = if a == "--datei" {
            args.next()
        } else {
            a.strip_prefix("--datei=").map(str::to_string)
        };
        if let Some(w) = wert.filter(|w| !w.is_empty()) {
            return std::path::absolute(w).ok();
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fassung(id: &str) -> Dateiversion {
        Dateiversion {
            snapshot_id: id.into(),
            snapshot_zeit: "2026-12-07T10:00:00+01:00".into(),
            mtime: "2026-12-06T10:15:00+01:00".into(),
            groesse: 1500,
        }
    }

    /// Zeiten erscheinen deutsch; Unlesbares bleibt stehen.
    #[test]
    fn zeit_wird_deutsch() {
        assert_eq!(
            zeit_deutsch("2026-12-06T10:15:00.1+01:00"),
            "06.12.2026 10:15"
        );
        assert_eq!(zeit_deutsch("irgendwas"), "irgendwas");
    }

    /// Größen werden lesbar.
    #[test]
    fn groesse_lesbar() {
        assert_eq!(groesse_text(1500), "1.5 KB");
    }

    /// Das Startargument wird in beiden Schreibweisen gelesen.
    #[test]
    fn datei_argument() {
        let a = datei_aus_argumenten(["--datei".to_string(), "/home/a/b.txt".to_string()]);
        assert_eq!(a, Some(PathBuf::from("/home/a/b.txt")));
        let b = datei_aus_argumenten(["--datei=/home/a/c.txt".to_string()]);
        assert_eq!(b, Some(PathBuf::from("/home/a/c.txt")));
        assert_eq!(datei_aus_argumenten(Vec::<String>::new()), None);
        assert_eq!(datei_aus_argumenten(["--datei".to_string()]), None);
    }

    /// Zurückholen geht erst nach einer Wahl; ein leeres Ergebnis ist eine Meldung.
    #[test]
    fn wahl_vor_holen_und_leere_liste() {
        let mut z = Zustand::fuer_datei(PathBuf::from("/home/a/b.txt"));
        let _ = z.update(Nachricht::Erhalten(Ok(vec![])));
        assert!(matches!(z.phase, Phase::Fehler(_)));

        let mut z = Zustand::fuer_datei(PathBuf::from("/home/a/b.txt"));
        let _ = z.update(Nachricht::Erhalten(Ok(vec![fassung("x")])));
        let _ = z.update(Nachricht::Holen);
        assert!(
            matches!(z.phase, Phase::Liste { gewaehlt: None, .. }),
            "ohne Wahl passiert nichts"
        );
        let _ = z.update(Nachricht::Waehlen(0));
        let _ = z.update(Nachricht::Holen);
        assert_eq!(z.phase, Phase::Holt);
        let _ = z.update(Nachricht::Geholt(Ok("/home/a/b (Version).txt".into())));
        assert_eq!(
            z.phase,
            Phase::Geholt(PathBuf::from("/home/a/b (Version).txt"))
        );
    }

    /// Eine im Dialog gewählte Datei ersetzt die alte und lädt neu; Abbruch ändert nichts.
    #[test]
    fn dateidialog_ergebnis() {
        let mut z = Zustand::leer();
        let _ = z.update(Nachricht::DateiGewaehlt(Ok(None)));
        assert_eq!(z.phase, Phase::Leer);
        let _ = z.update(Nachricht::DateiGewaehlt(Ok(Some("/home/a/neu.txt".into()))));
        assert_eq!(z.datei, Some(PathBuf::from("/home/a/neu.txt")));
        assert_eq!(z.phase, Phase::Laedt);
        let _ = z.update(Nachricht::DateiGewaehlt(Err("kein Portal".into())));
        assert_eq!(z.phase, Phase::Fehler("kein Portal".into()));
    }
}
