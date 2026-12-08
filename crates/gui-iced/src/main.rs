// SPDX-License-Identifier: GPL-3.0-or-later
//! Eisscholle: Oberfläche in iced (reines Rust, nur Wayland).
//!
//! **Stand:** Gerüst mit Seitenleiste und fünf Seiten. Die Seite „Einstellungen"
//! zeigt bereits die echte Systemprüfung aus `eisscholle-core`; die anderen vier
//! Seiten sind Platzhalter, bis ihre Funktionen eingebaut werden (erst Design,
//! dann Funktionen Stück für Stück).
//!
//! **Aufbau (Elm-Muster, wie iced es vorsieht):**
//! * [`Eisscholle`] hält den gesamten Zustand.
//! * [`Nachricht`] beschreibt alles, was passieren kann (Klick, Ergebnis ...).
//! * [`Eisscholle::update`] ändert den Zustand als Antwort auf eine Nachricht.
//! * [`Eisscholle::view`] baut aus dem Zustand die Oberfläche; es verändert nichts.
//!
//! **Wayland-only:** Die Abhängigkeit `iced` ist ohne `x11`-Feature eingebunden
//! (siehe `Cargo.toml`). Es gibt also kein X11-Backend im Programm.

mod dienst;
mod einrichten;
mod farben;
mod problemreport;
mod stil;
mod symbole;
mod uebersicht;
mod wiederherstellen;
mod zeitleiste;

use eisscholle_core::autostart;
use eisscholle_core::einstellungen::{self, Oberflaeche};
use eisscholle_core::pruefung::{Pruefergebnis, Pruefstatus, pruefe_alle, suchpfade_aus_umgebung};
use iced::widget::{Column, Space, button, checkbox, column, container, row, scrollable, text};
use iced::{Alignment, Element, Fill, Length, Size, Task, Theme, clipboard, window};

/// Die fünf Seiten der Anwendung, in der Reihenfolge der Seitenleiste.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Seite {
    /// Status auf einen Blick.
    Uebersicht,
    /// Dateien und ihre früheren Versionen.
    Zeitleiste,
    /// Auf neues Gerät oder nach Verlust zurückspielen.
    Wiederherstellen,
    /// Lokaler Bericht bei Problemen.
    Problemreport,
    /// Datenträger, Zeitplan, Systemprüfung.
    Einstellungen,
}

impl Seite {
    /// Alle Seiten in Anzeigereihenfolge.
    const ALLE: [Seite; 5] = [
        Seite::Uebersicht,
        Seite::Zeitleiste,
        Seite::Wiederherstellen,
        Seite::Problemreport,
        Seite::Einstellungen,
    ];

    /// Beschriftung in der Seitenleiste und Überschrift der Seite.
    fn titel(self) -> &'static str {
        match self {
            Seite::Uebersicht => "Übersicht",
            Seite::Zeitleiste => "Zeitleiste",
            Seite::Wiederherstellen => "Wiederherstellen",
            Seite::Problemreport => "Problemreport",
            Seite::Einstellungen => "Einstellungen",
        }
    }

    /// SVG-Daten des Symbols der Seite.
    fn symbol(self) -> &'static str {
        match self {
            Seite::Uebersicht => symbole::UEBERSICHT,
            Seite::Zeitleiste => symbole::ZEITLEISTE,
            Seite::Wiederherstellen => symbole::WIEDERHERSTELLEN,
            Seite::Problemreport => symbole::PROBLEMREPORT,
            Seite::Einstellungen => symbole::EINSTELLUNGEN,
        }
    }

    /// Ein Satz, was die Seite später können wird (für den Platzhalter).
    fn kurzbeschreibung(self) -> &'static str {
        match self {
            Seite::Uebersicht => "Hier siehst du auf einen Blick, ob alles gesichert ist.",
            Seite::Zeitleiste => "Hier blätterst du durch frühere Versionen deiner Dateien.",
            Seite::Wiederherstellen => {
                "Hier holst du dein Zuhause auf ein neues Gerät oder nach einem Verlust zurück."
            }
            Seite::Problemreport => {
                "Hier stellst du einen Bericht zusammen, der nur auf deinem Gerät bleibt."
            }
            Seite::Einstellungen => "Datenträger, Zeitplan und Systemprüfung.",
        }
    }
}

/// Alles, was in der Oberfläche passieren kann.
#[derive(Debug, Clone)]
enum Nachricht {
    /// Ein Eintrag der Seitenleiste wurde angeklickt.
    SeiteWaehlen(Seite),
    /// Die Systemprüfung soll neu laufen.
    PruefungWiederholen,
    /// Ein Befehl soll in die Zwischenablage (Text des Befehls).
    BefehlKopieren(String),
    /// Der Dienst hat auf die Systemprüfung geantwortet (oder nicht).
    PruefungErhalten(Result<Vec<Pruefergebnis>, String>),
    /// Fehlendes Programm über die Paketverwaltung installieren (Kennung des Prüfpunkts).
    PaketInstallieren(String),
    /// Die Installation ist fertig (Erfolgsmeldung oder Fehlertext).
    PaketFertig(Result<String, String>),
    /// Etwas in der Karte „Sicherung einrichten".
    Einrichten(einrichten::Nachricht),
    /// Etwas auf der Seite „Problemreport".
    Problemreport(problemreport::Nachricht),
    /// Etwas auf der Seite „Wiederherstellen".
    Wiederherstellen(wiederherstellen::Nachricht),
    /// Etwas auf der Seite „Übersicht".
    Uebersicht(uebersicht::Nachricht),
    /// Etwas auf der Seite „Zeitleiste".
    Zeitleiste(zeitleiste::Nachricht),
    /// Autostart beim Anmelden ein- oder ausschalten.
    AutostartUmschalten(bool),
    /// Bevorzugte Oberfläche wählen (`auto`, `kde`, `iced`).
    OberflaecheWaehlen(Oberflaeche),
}

/// Gesamter Zustand der Anwendung.
struct Eisscholle {
    /// Aktuell angezeigte Seite.
    seite: Seite,
    /// Letztes Ergebnis der Systemprüfung.
    pruefung: Vec<Pruefergebnis>,
    /// Hinweis, wenn der Dienst nicht erreichbar war und lokal geprüft wurde.
    dienst_hinweis: Option<String>,
    /// Kennung des Prüfpunkts, dessen Programm gerade installiert wird.
    installiert_gerade: Option<String>,
    /// Ergebnis der letzten Installation, als Satz für den Nutzer.
    paket_meldung: Option<Result<String, String>>,
    /// Zustand der Karte „Sicherung einrichten".
    einrichtung: einrichten::Zustand,
    /// Zustand der Seite „Problemreport".
    problemreport: problemreport::Zustand,
    /// Zustand der Seite „Wiederherstellen".
    wiederherstellen: wiederherstellen::Zustand,
    /// Zustand der Seite „Übersicht".
    uebersicht: uebersicht::Zustand,
    /// Zustand der Seite „Zeitleiste".
    zeitleiste: zeitleiste::Zustand,
    /// Ist der XDG-Autostart aktiv?
    autostart: bool,
    /// Bevorzugte Oberfläche beim Start über `eisscholle-start`.
    oberflaeche: Oberflaeche,
    /// Fehlermeldung beim Speichern von Autostart/Oberfläche.
    start_einstellung_fehler: Option<String>,
}

impl Eisscholle {
    /// Startzustand: Übersicht offen. Die Systemprüfung wird sofort lokal
    /// ausgeführt (schnell, damit nie eine leere Karte erscheint) und zusätzlich
    /// beim Dienst angefragt; kommt dessen Antwort, ersetzt sie das lokale Ergebnis.
    fn neu() -> (Self, Task<Nachricht>) {
        Self::neu_mit_datei(zeitleiste::datei_aus_argumenten(std::env::args().skip(1)))
    }

    /// Wie [`Eisscholle::neu`], aber mit ausdrücklich gegebener Datei (testbar).
    ///
    /// Kommt eine Datei (aus Dolphin), öffnet die Oberfläche gleich die Zeitleiste
    /// und fragt deren Fassungen ab.
    fn neu_mit_datei(datei: Option<std::path::PathBuf>) -> (Self, Task<Nachricht>) {
        let oberflaeche = einstellungen::standard_pfad()
            .and_then(|p| einstellungen::laden(&p).ok())
            .map(|e| e.oberflaeche)
            .unwrap_or_default();
        let mut zustand = Self {
            seite: Seite::Uebersicht,
            pruefung: pruefe_alle(&suchpfade_aus_umgebung()),
            dienst_hinweis: None,
            installiert_gerade: None,
            paket_meldung: None,
            einrichtung: einrichten::Zustand::neu(),
            problemreport: problemreport::Zustand::neu(),
            wiederherstellen: wiederherstellen::Zustand::neu(),
            uebersicht: uebersicht::Zustand::default(),
            zeitleiste: zeitleiste::Zustand::leer(),
            autostart: autostart::ist_aktiv(),
            oberflaeche,
            start_einstellung_fehler: None,
        };
        let mut aufgaben = vec![
            Self::beim_dienst_pruefen(),
            uebersicht::Zustand::laden().map(Nachricht::Uebersicht),
        ];
        if let Some(datei) = datei {
            zustand.seite = Seite::Zeitleiste;
            zustand.zeitleiste = zeitleiste::Zustand::fuer_datei(datei);
            aufgaben.push(zustand.zeitleiste.laden().map(Nachricht::Zeitleiste));
        }
        (zustand, Task::batch(aufgaben))
    }

    /// Startet die Abfrage der Systemprüfung beim Dienst im Hintergrund.
    fn beim_dienst_pruefen() -> Task<Nachricht> {
        Task::perform(
            dienst::systempruefung_abfragen(),
            Nachricht::PruefungErhalten,
        )
    }

    /// Verarbeitet eine Nachricht und liefert ggf. eine Folgeaufgabe.
    fn update(&mut self, nachricht: Nachricht) -> Task<Nachricht> {
        match nachricht {
            Nachricht::SeiteWaehlen(seite) => {
                self.seite = seite;
                // Beim Wechsel auf die Übersicht den Stand frisch holen.
                if seite == Seite::Uebersicht {
                    uebersicht::Zustand::laden().map(Nachricht::Uebersicht)
                } else {
                    Task::none()
                }
            }
            Nachricht::Uebersicht(uebersicht::Nachricht::ZurEinrichtung) => {
                self.seite = Seite::Einstellungen;
                Task::none()
            }
            Nachricht::Problemreport(n) => {
                self.problemreport.update(n).map(Nachricht::Problemreport)
            }
            Nachricht::Wiederherstellen(n) => self
                .wiederherstellen
                .update(n)
                .map(Nachricht::Wiederherstellen),
            Nachricht::Uebersicht(n) => self.uebersicht.update(n).map(Nachricht::Uebersicht),
            Nachricht::PruefungWiederholen => Self::beim_dienst_pruefen(),
            Nachricht::PaketInstallieren(kennung) => {
                if self.installiert_gerade.is_some() {
                    return Task::none();
                }
                self.installiert_gerade = Some(kennung.clone());
                self.paket_meldung = None;
                Task::perform(dienst::paket_installieren(kennung), Nachricht::PaketFertig)
            }
            Nachricht::PaketFertig(ergebnis) => {
                self.installiert_gerade = None;
                let gelungen = ergebnis.is_ok();
                self.paket_meldung = Some(ergebnis);
                // Nach einer Installation die Prüfung gleich erneuern.
                if gelungen {
                    Self::beim_dienst_pruefen()
                } else {
                    Task::none()
                }
            }
            Nachricht::Zeitleiste(n) => self.zeitleiste.update(n).map(Nachricht::Zeitleiste),
            Nachricht::AutostartUmschalten(aktiv) => {
                match autostart::setzen(aktiv) {
                    Ok(()) => {
                        self.autostart = aktiv;
                        self.start_einstellung_fehler = None;
                    }
                    Err(e) => {
                        self.autostart = autostart::ist_aktiv();
                        self.start_einstellung_fehler =
                            Some(format!("Autostart konnte nicht geändert werden: {e}"));
                    }
                }
                Task::none()
            }
            Nachricht::OberflaecheWaehlen(wahl) => {
                if let Some(pfad) = einstellungen::standard_pfad() {
                    let mut e = einstellungen::laden(&pfad).unwrap_or_default();
                    e.oberflaeche = wahl;
                    match einstellungen::speichern(&pfad, &e) {
                        Ok(()) => {
                            self.oberflaeche = wahl;
                            self.start_einstellung_fehler = None;
                        }
                        Err(err) => {
                            self.start_einstellung_fehler = Some(format!(
                                "Einstellung konnte nicht gespeichert werden: {err}"
                            ));
                        }
                    }
                }
                Task::none()
            }
            Nachricht::Einrichten(n) => self.einrichtung.update(n).map(Nachricht::Einrichten),
            Nachricht::PruefungErhalten(Ok(ergebnisse)) => {
                self.pruefung = ergebnisse;
                self.dienst_hinweis = None;
                Task::none()
            }
            Nachricht::PruefungErhalten(Err(grund)) => {
                // Dienst nicht erreichbar: lokal prüfen und das offen sagen.
                self.pruefung = pruefe_alle(&suchpfade_aus_umgebung());
                self.dienst_hinweis = Some(grund);
                Task::none()
            }
            Nachricht::BefehlKopieren(befehl) => clipboard::write(befehl),
        }
    }

    /// Baut die gesamte Oberfläche: Seitenleiste links, aktuelle Seite rechts.
    fn view(&self) -> Element<'_, Nachricht> {
        let inhalt = match self.seite {
            Seite::Einstellungen => self.seite_einstellungen(),
            Seite::Wiederherstellen => self
                .wiederherstellen
                .view()
                .map(Nachricht::Wiederherstellen),
            Seite::Problemreport => self.problemreport.view().map(Nachricht::Problemreport),
            Seite::Uebersicht => self.uebersicht.view().map(Nachricht::Uebersicht),
            Seite::Zeitleiste => self.zeitleiste.view().map(Nachricht::Zeitleiste),
        };

        let rechts = container(scrollable(
            container(container(inhalt).max_width(820).width(Fill))
                .padding(32)
                .width(Fill)
                .align_x(Alignment::Center),
        ))
            .width(Fill)
            .height(Fill)
            .style(stil::fenster);

        row![self.seitenleiste(), rechts].into()
    }

    /// Die Seitenleiste mit Logo, fünf Einträgen und Versionsangabe.
    fn seitenleiste(&self) -> Element<'_, Nachricht> {
        let kopf = row![
            symbole::logo(34.0),
            text("Eisscholle").size(20).color(farben::TEXT),
        ]
        .spacing(10)
        .align_y(Alignment::Center);

        let mut eintraege = Column::new().spacing(4);
        for seite in Seite::ALLE {
            let aktiv = seite == self.seite;
            let farbe = if aktiv {
                farben::AKZENT
            } else {
                farben::GEDAEMPFT
            };
            let text_farbe = if aktiv { farben::AKZENT } else { farben::TEXT };
            let inhalt = container(
                row![
                    symbole::symbol(seite.symbol(), 20.0, farbe),
                    text(seite.titel()).size(15).color(text_farbe),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            )
            .height(Fill)
            .align_y(Alignment::Center);

            eintraege = eintraege.push(
                button(inhalt)
                    .on_press(Nachricht::SeiteWaehlen(seite))
                    .width(Fill)
                    .height(44) // Mindest-Tippfläche laut Design
                    .padding([0, 12])
                    .style(stil::nav_knopf(aktiv)),
            );
        }

        let fuss = text(format!("Version {}", env!("CARGO_PKG_VERSION")))
            .size(13)
            .color(farben::GEDAEMPFT);

        container(column![kopf, eintraege, Space::new().height(Fill), fuss].spacing(24))
            .padding(16)
            .width(232)
            .height(Fill)
            .style(stil::seitenleiste)
            .into()
    }

    /// Einstellungen: Systemprüfung, Einrichtung sowie Start & Oberfläche.
    fn seite_einstellungen(&self) -> Element<'_, Nachricht> {
        column![
            seitenkopf(Seite::Einstellungen),
            self.karte_systempruefung(),
            self.einrichtung.view().map(Nachricht::Einrichten),
            self.karte_start_und_oberflaeche(),
        ]
        .spacing(24)
        .into()
    }

    /// Karte „Start & Oberfläche": XDG-Autostart und Wahl zwischen KDE und iced.
    fn karte_start_und_oberflaeche(&self) -> Element<'_, Nachricht> {
        let mut auswahl = Column::new().spacing(6);
        for variante in Oberflaeche::ALLE {
            let aktiv = self.oberflaeche == variante;
            let zeile = container(text(variante.anzeigename()).size(15).color(if aktiv {
                farben::AKZENT
            } else {
                farben::TEXT
            }))
            .height(Fill)
            .align_y(Alignment::Center);
            auswahl = auswahl.push(
                button(zeile)
                    .on_press(Nachricht::OberflaecheWaehlen(variante))
                    .width(Fill)
                    .height(44)
                    .padding([0, 12])
                    .style(stil::nav_knopf(aktiv)),
            );
        }

        let mut karte = column![
            text("Start & Oberfläche").size(18).color(farben::TEXT),
            checkbox(self.autostart)
                .label("Beim Anmelden automatisch starten")
                .on_toggle(Nachricht::AutostartUmschalten)
                .style(stil::kaestchen),
            text("Bevorzugte Oberfläche (ab dem nächsten Start über Menü oder Dolphin):")
                .size(14)
                .color(farben::GEDAEMPFT),
            auswahl,
        ]
        .spacing(12);

        if let Some(fehler) = &self.start_einstellung_fehler {
            karte = karte.push(text(fehler.clone()).size(14).color(farben::HINWEIS_TEXT));
        }

        container(karte)
            .padding(24)
            .width(Fill)
            .style(stil::karte)
            .into()
    }

    /// Karte „Systemprüfung": je Prüfpunkt Haken oder Warnung; fehlt etwas, folgt
    /// darunter ein Hinweiskasten mit dem Installationsbefehl zum Kopieren.
    fn karte_systempruefung(&self) -> Element<'_, Nachricht> {
        let mut zeilen = Column::new().spacing(12);
        let mut fehlend: Vec<&Pruefergebnis> = Vec::new();

        for (idx, ergebnis) in self.pruefung.iter().enumerate() {
            let in_ordnung = ergebnis.status == Pruefstatus::InOrdnung;
            if !in_ordnung {
                fehlend.push(ergebnis);
            }
            let (daten, farbe, beschriftung, beschr_farbe) = if in_ordnung {
                (symbole::HAKEN, farben::OK, "in Ordnung", farben::OK_TEXT)
            } else {
                (
                    symbole::WARNUNG,
                    farben::HINWEIS_SYMBOL,
                    "fehlt",
                    farben::HINWEIS_TEXT,
                )
            };
            if idx > 0 {
                zeilen = zeilen.push(
                    container(Space::new().height(1))
                        .width(Fill)
                        .style(stil::trennlinie),
                );
            }
            let plakette = container(text(beschriftung).size(13).color(beschr_farbe))
                .padding([4, 12])
                .style(stil::status_plakette(in_ordnung));
            zeilen = zeilen.push(
                row![
                    symbole::symbol(daten, 20.0, farbe),
                    text(ergebnis.punkt.anzeigename)
                        .size(15)
                        .color(farben::TEXT),
                    Space::new().width(Fill),
                    plakette,
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            );
        }

        let mut karte = column![
            text("Systemprüfung").size(18).color(farben::TEXT),
            text("Die Eisscholle prüft nur, ob die Werkzeuge da sind. Sie installiert nichts von allein.")
                .size(14)
                .color(farben::GEDAEMPFT),
            zeilen,
        ]
        .spacing(16);

        // Offen sagen, wenn die Anzeige nicht vom Dienst stammt.
        if let Some(grund) = &self.dienst_hinweis {
            karte = karte.push(
                text(format!("Hinweis: Der Hintergrunddienst antwortet nicht ({grund}). Die Prüfung lief lokal."))
                    .size(13)
                    .color(farben::GEDAEMPFT),
            );
        }

        // Hinweiskasten nur zeigen, wenn wirklich etwas fehlt.
        for ergebnis in fehlend {
            karte = karte.push(hinweiskasten(ergebnis, self.installiert_gerade.as_deref()));
        }

        // Ergebnis der letzten Installation, in Hinweis- oder Erfolgsfarbe.
        match &self.paket_meldung {
            Some(Ok(m)) => {
                karte = karte.push(text(m.clone()).size(14).color(farben::OK_TEXT));
            }
            Some(Err(m)) => {
                karte = karte.push(
                    text(format!("Installation nicht möglich: {m}"))
                        .size(14)
                        .color(farben::HINWEIS_TEXT),
                );
            }
            None => {}
        }

        karte = karte.push(
            button(stil::knopf_text("Erneut prüfen"))
                .on_press(Nachricht::PruefungWiederholen)
                .height(44)
                .padding([0, 22])
                .style(stil::knopf_umriss),
        );

        container(karte)
            .padding(24)
            .width(Fill)
            .style(stil::karte)
            .into()
    }
}

/// Überschrift einer Seite.
fn seitenkopf<'a>(seite: Seite) -> Element<'a, Nachricht> {
    column![
        text(seite.titel()).size(28).font(stil::FETT).color(farben::TEXT),
        text(seite.kurzbeschreibung())
            .size(15)
            .color(farben::GEDAEMPFT),
    ]
    .spacing(4)
    .into()
}

/// Gelber Kasten für einen fehlenden Prüfpunkt, mit Befehl und „Befehl kopieren".
/// `laufend` ist die Kennung des Prüfpunkts, der gerade installiert wird (falls einer).
/// Solange eine Installation läuft, sind die Installieren-Knöpfe gesperrt.
fn hinweiskasten<'a>(ergebnis: &Pruefergebnis, laufend: Option<&str>) -> Element<'a, Nachricht> {
    let befehl = ergebnis.punkt.installationsbefehl;
    let kennung = ergebnis.punkt.kennung;
    let dieses_laeuft = laufend == Some(kennung);
    let code = container(
        text(befehl)
            .size(15)
            .font(iced::Font::MONOSPACE)
            .color(farben::TEXT),
    )
    .padding([10, 12])
    .width(Length::Fill)
    .style(stil::codekasten);

    container(
        column![
            row![
                symbole::symbol(symbole::WARNUNG, 20.0, farben::HINWEIS_SYMBOL),
                text(format!("{} fehlt", ergebnis.punkt.anzeigename))
                    .size(15)
                    .color(farben::HINWEIS_TEXT),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            text("Die Eisscholle kann es über die Paketverwaltung nachinstallieren. Plasma fragt dich dabei nach deinem Passwort.")
                .size(14)
                .color(farben::HINWEIS_FLIESSTEXT),
            button(stil::knopf_text(if dieses_laeuft {
                "Installiere …"
            } else {
                "Installieren"
            }))
                .on_press_maybe(
                    laufend.is_none().then(|| Nachricht::PaketInstallieren(kennung.to_string())),
                )
                .height(44)
                .padding([0, 24])
                .style(stil::knopf_gefuellt),
            text("Oder selbst im Terminal:").size(14).color(farben::HINWEIS_FLIESSTEXT),
            code,
            button(stil::knopf_text("Befehl kopieren"))
                .on_press(Nachricht::BefehlKopieren(befehl.to_string()))
                .height(44)
                .padding([0, 22])
                .style(stil::knopf_umriss),
        ]
        .spacing(10),
    )
    .padding(16)
    .width(Fill)
    .style(stil::hinweiskasten)
    .into()
}

/// Thema: zunächst das helle Standardthema; alle Farben kommen aus [`farben`].
fn thema(_zustand: &Eisscholle) -> Theme {
    Theme::Light
}

/// Einstiegspunkt: öffnet das Fenster (1120×720, nicht kleiner als 900×600).
///
/// Die Anwendungskennung `eisscholle` sorgt unter Wayland dafür, dass Plasma das
/// Fenster dem Startmenüeintrag (`eisscholle.desktop`) zuordnet.
fn main() -> iced::Result {
    iced::application(Eisscholle::neu, Eisscholle::update, Eisscholle::view)
        .title("Eisscholle")
        .theme(thema)
        .window(window::Settings {
            size: Size::new(1120.0, 720.0),
            min_size: Some(Size::new(900.0, 600.0)),
            platform_specific: window::settings::PlatformSpecific {
                application_id: "eisscholle".to_string(),
                ..Default::default()
            },
            ..window::Settings::default()
        })
        .run()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ein Klick in der Seitenleiste wechselt die Seite.
    #[test]
    fn seitenwechsel_aendert_die_aktuelle_seite() {
        let (mut app, _) = Eisscholle::neu();
        assert_eq!(app.seite, Seite::Uebersicht);
        let _ = app.update(Nachricht::SeiteWaehlen(Seite::Einstellungen));
        assert_eq!(app.seite, Seite::Einstellungen);
    }

    /// Jede Seite hat einen eigenen, nicht leeren Titel.
    #[test]
    fn alle_seiten_haben_verschiedene_titel() {
        let mut titel: Vec<&str> = Seite::ALLE.iter().map(|s| s.titel()).collect();
        assert!(titel.iter().all(|t| !t.is_empty()));
        titel.sort_unstable();
        titel.dedup();
        assert_eq!(titel.len(), Seite::ALLE.len());
    }

    /// Die Systemprüfung liefert für jeden Prüfpunkt ein Ergebnis.
    #[test]
    fn systempruefung_hat_ergebnisse() {
        assert!(!Eisscholle::neu().0.pruefung.is_empty());
    }

    /// Mit einer Datei aus Dolphin öffnet die Oberfläche gleich die Zeitleiste.
    #[test]
    fn startdatei_oeffnet_die_zeitleiste() {
        let (app, _) = Eisscholle::neu_mit_datei(Some("/home/a/b.txt".into()));
        assert_eq!(app.seite, Seite::Zeitleiste);
        assert_eq!(
            app.zeitleiste.datei.as_deref(),
            Some(std::path::Path::new("/home/a/b.txt"))
        );
        let (ohne, _) = Eisscholle::neu_mit_datei(None);
        assert_eq!(ohne.seite, Seite::Uebersicht);
    }
}
