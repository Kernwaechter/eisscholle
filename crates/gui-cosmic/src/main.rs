// SPDX-License-Identifier: GPL-3.0-or-later
//! Eisscholle: Oberfläche als COSMIC-App (libcosmic, reines Rust, nur Wayland).
//!
//! **Was „COSMIC-App" heißt:** Das Programm nutzt libcosmic, die Bibliothek des
//! COSMIC-Desktops von System76. Damit bekommt es ohne eigenen Aufwand:
//! * die COSMIC-Kopfleiste mit Fensterknöpfen und die einklappbare Seitenleiste
//!   (`nav_bar`), wie bei den COSMIC-Einstellungen und COSMIC-Dateien,
//! * das Thema des Systems: hell/dunkel, Akzentfarbe, Eckenradien, Abstände und
//!   Schrift kommen aus den COSMIC-Einstellungen und ändern sich live mit,
//! * die Bausteine der COSMIC-Einstellungen (`settings::section`, Listen,
//!   Schalter), dazu die Seite „Über" im Kontextbereich.
//!
//! Läuft auch außerhalb von COSMIC (z. B. unter KDE Plasma oder GNOME), dann mit
//! dem Standardthema von COSMIC.
//!
//! **Aufbau (Elm-Muster, wie libcosmic/iced es vorsieht):**
//! * [`Eisscholle`] hält den gesamten Zustand und setzt [`cosmic::Application`] um.
//! * [`Nachricht`] beschreibt alles, was passieren kann (Klick, Ergebnis ...).
//! * `update` ändert den Zustand als Antwort auf eine Nachricht.
//! * `view` baut aus dem Zustand die Oberfläche; es verändert nichts.
//!
//! Jede Seite steckt in einem eigenen Modul mit eigenem Zustand, eigener
//! Nachricht und eigenem `update`/`view`; dieses Modul verteilt nur.
//!
//! **Wayland-only:** libcosmic ist ohne sein `x11`-Feature eingebunden (siehe
//! `Cargo.toml`), die CI prüft das.

mod dienst;
mod einrichten;
mod problemreport;
mod stil;
mod symbole;
mod uebersicht;
mod wiederherstellen;
mod zeitleiste;

use std::path::PathBuf;

use cosmic::app::{Core, Settings, Task};
use cosmic::iced::{Alignment, Length, Limits, Size, clipboard};
use cosmic::widget::{self, about::About, button, nav_bar, settings, text};
use cosmic::{Application, ApplicationExt, Element, executor, theme};
use eisscholle_core::autostart;
use eisscholle_core::einstellungen::{self, Oberflaeche};
use eisscholle_core::pruefung::{Pruefergebnis, Pruefstatus, pruefe_alle, suchpfade_aus_umgebung};

use crate::symbole::Statusfarbe;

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
    /// Eine Seite soll angezeigt werden (Seitenleiste oder Sprung aus einer Seite).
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
    /// Bevorzugte Oberfläche wählen (`auto`, `kde`, `cosmic`).
    OberflaecheWaehlen(Oberflaeche),
    /// Den Bereich „Über Eisscholle" ein- oder ausblenden.
    UeberUmschalten,
    /// Einen Link aus „Über Eisscholle" im Browser öffnen.
    LinkOeffnen(String),
}

/// Gesamter Zustand der Anwendung.
struct Eisscholle {
    /// Zustand, den libcosmic für Fenster, Kopfleiste und Thema braucht.
    core: Core,
    /// Einträge der Seitenleiste; jeder trägt seine [`Seite`] als Daten.
    nav: nav_bar::Model,
    /// Inhalt des Bereichs „Über Eisscholle".
    ueber: About,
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

/// Hebt eine Aufgabe einer Seite auf die Ebene der App (libcosmic verpackt
/// eigene Nachrichten in [`cosmic::Action::App`]).
fn app_aufgabe(aufgabe: cosmic::Task<Nachricht>) -> Task<Nachricht> {
    aufgabe.map(cosmic::Action::App)
}

impl Eisscholle {
    /// Startzustand: Übersicht offen. Die Systemprüfung wird sofort lokal
    /// ausgeführt (schnell, damit nie eine leere Karte erscheint) und zusätzlich
    /// beim Dienst angefragt; kommt dessen Antwort, ersetzt sie das lokale Ergebnis.
    ///
    /// Kommt eine Datei (aus dem Dateimanager), öffnet die Oberfläche gleich die
    /// Zeitleiste und fragt deren Fassungen ab.
    fn neu_mit_datei(core: Core, datei: Option<PathBuf>) -> (Self, Task<Nachricht>) {
        let oberflaeche = einstellungen::standard_pfad()
            .and_then(|p| einstellungen::laden(&p).ok())
            .map(|e| e.oberflaeche)
            .unwrap_or_default();

        let mut nav = nav_bar::Model::default();
        for seite in Seite::ALLE {
            nav.insert()
                .text(seite.titel())
                .icon(symbole::symbol(seite.symbol(), 16))
                .data(seite);
        }

        let ueber = About::default()
            .name("Eisscholle")
            .icon(widget::icon::from_svg_bytes(symbole::LOGO.as_bytes()))
            .version(env!("CARGO_PKG_VERSION"))
            .comments("Sicherung mit früheren Versionen, in der Art von Time Machine.")
            .license("GPL-3.0-or-later")
            .license_url("https://www.gnu.org/licenses/gpl-3.0.html")
            .links([
                ("Webseite", "https://eisscholle.rust-werkstatt.de"),
                ("Quellcode", "https://github.com/Kernwaechter/eisscholle"),
            ]);

        let mut zustand = Self {
            core,
            nav,
            ueber,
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
            app_aufgabe(uebersicht::Zustand::laden().map(Nachricht::Uebersicht)),
        ];
        if let Some(datei) = datei {
            zustand.zeitleiste = zeitleiste::Zustand::fuer_datei(datei);
            aufgaben.push(app_aufgabe(
                zustand.zeitleiste.laden().map(Nachricht::Zeitleiste),
            ));
            zustand.seite_zeigen(Seite::Zeitleiste);
        } else {
            zustand.seite_zeigen(Seite::Uebersicht);
        }
        (zustand, Task::batch(aufgaben))
    }

    /// Zeigt eine Seite und hält die Markierung in der Seitenleiste gleich.
    fn seite_zeigen(&mut self, seite: Seite) {
        self.seite = seite;
        let eintrag = self
            .nav
            .iter()
            .find(|id| self.nav.data::<Seite>(*id) == Some(&seite));
        if let Some(id) = eintrag {
            self.nav.activate(id);
        }
    }

    /// Startet die Abfrage der Systemprüfung beim Dienst im Hintergrund.
    fn beim_dienst_pruefen() -> Task<Nachricht> {
        app_aufgabe(cosmic::Task::perform(
            dienst::systempruefung_abfragen(),
            Nachricht::PruefungErhalten,
        ))
    }

    /// Die eigentliche Seite (ohne Rand und Rollbalken).
    fn seiteninhalt(&self) -> Element<'_, Nachricht> {
        match self.seite {
            Seite::Einstellungen => self.seite_einstellungen(),
            Seite::Wiederherstellen => self
                .wiederherstellen
                .view()
                .map(Nachricht::Wiederherstellen),
            Seite::Problemreport => self.problemreport.view().map(Nachricht::Problemreport),
            Seite::Uebersicht => self.uebersicht.view().map(Nachricht::Uebersicht),
            Seite::Zeitleiste => self.zeitleiste.view().map(Nachricht::Zeitleiste),
        }
    }

    /// Einstellungen: Systemprüfung, Einrichtung sowie Start & Oberfläche.
    fn seite_einstellungen(&self) -> Element<'_, Nachricht> {
        stil::spalte()
            .push(stil::seitenkopf(
                Seite::Einstellungen.titel(),
                Seite::Einstellungen.kurzbeschreibung(),
            ))
            .push(self.karte_systempruefung())
            .push(self.einrichtung.view().map(Nachricht::Einrichten))
            .push(self.karte_start_und_oberflaeche())
            .spacing(theme::spacing().space_l)
            .into()
    }

    /// Karte „Start & Oberfläche": XDG-Autostart und Wahl der Oberfläche.
    fn karte_start_und_oberflaeche(&self) -> Element<'_, Nachricht> {
        let mut abschnitt = settings::section().title("Start & Oberfläche").add(
            settings::item::builder("Beim Anmelden automatisch starten")
                .toggler(self.autostart, Nachricht::AutostartUmschalten),
        );
        for variante in Oberflaeche::ALLE {
            abschnitt = abschnitt.add(settings::item::builder(variante.anzeigename()).radio(
                variante,
                Some(self.oberflaeche),
                Nachricht::OberflaecheWaehlen,
            ));
        }

        let mut spalte = stil::spalte().push(abschnitt).push(stil::gedaempft(
            "Die bevorzugte Oberfläche gilt ab dem nächsten Start über das Menü oder den \
             Dateimanager.",
        ));
        if let Some(fehler) = &self.start_einstellung_fehler {
            spalte = spalte.push(stil::warnung(fehler.as_str()));
        }
        spalte.into()
    }

    /// Karte „Systemprüfung": je Prüfpunkt Haken oder Warnung; fehlt etwas, folgt
    /// darunter ein Hinweiskasten mit dem Installationsbefehl zum Kopieren.
    fn karte_systempruefung(&self) -> Element<'_, Nachricht> {
        let mut abschnitt = settings::section().title("Systemprüfung");
        let mut fehlend: Vec<&Pruefergebnis> = Vec::new();

        for ergebnis in &self.pruefung {
            let in_ordnung = ergebnis.status == Pruefstatus::InOrdnung;
            if !in_ordnung {
                fehlend.push(ergebnis);
            }
            let (symbol, beschriftung) = if in_ordnung {
                (
                    symbole::symbol_farbig(symbole::HAKEN, 20, Statusfarbe::Erfolg),
                    stil::erfolg("in Ordnung"),
                )
            } else {
                (
                    symbole::symbol_farbig(symbole::WARNUNG, 20, Statusfarbe::Warnung),
                    stil::warnung("fehlt"),
                )
            };
            abschnitt = abschnitt.add(
                settings::item::builder(ergebnis.punkt.anzeigename)
                    .icon(symbol)
                    .control(beschriftung),
            );
        }

        let mut spalte = stil::spalte().push(abschnitt).push(stil::gedaempft(
            "Die Eisscholle prüft nur, ob die Werkzeuge da sind. Sie installiert nichts \
                 von allein.",
        ));

        // Offen sagen, wenn die Anzeige nicht vom Dienst stammt.
        if let Some(grund) = &self.dienst_hinweis {
            spalte = spalte.push(stil::gedaempft(format!(
                "Hinweis: Der Hintergrunddienst antwortet nicht ({grund}). Die Prüfung lief lokal."
            )));
        }

        // Hinweiskasten nur zeigen, wenn wirklich etwas fehlt.
        for ergebnis in fehlend {
            spalte = spalte.push(hinweiskasten(ergebnis, self.installiert_gerade.as_deref()));
        }

        // Ergebnis der letzten Installation.
        match &self.paket_meldung {
            Some(Ok(m)) => spalte = spalte.push(stil::erfolg(m.as_str())),
            Some(Err(m)) => {
                spalte = spalte.push(stil::warnung(format!("Installation nicht möglich: {m}")));
            }
            None => {}
        }

        spalte
            .push(button::standard("Erneut prüfen").on_press(Nachricht::PruefungWiederholen))
            .into()
    }
}

/// Startwerte aus der Kommandozeile.
#[derive(Debug, Clone, Default)]
struct Startwerte {
    /// Datei, deren Fassungen gleich gezeigt werden sollen (`--datei <Pfad>`).
    datei: Option<PathBuf>,
}

impl Application for Eisscholle {
    type Executor = executor::Default;
    type Flags = Startwerte;
    type Message = Nachricht;

    /// Anwendungskennung unter Wayland. Sie entspricht dem Startmenüeintrag
    /// `eisscholle.desktop`, damit Dock und Fensterliste von COSMIC (und Plasma)
    /// Fenster und Starter zusammenführen.
    const APP_ID: &'static str = "eisscholle";

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(core: Core, flags: Self::Flags) -> (Self, Task<Self::Message>) {
        let (mut app, aufgabe) = Self::neu_mit_datei(core, flags.datei);
        app.set_header_title("Eisscholle".into());
        let titel = match app.core.main_window_id() {
            Some(fenster) => app.set_window_title("Eisscholle".into(), fenster),
            None => Task::none(),
        };
        (app, Task::batch([aufgabe, titel]))
    }

    /// Die Seitenleiste von COSMIC; ihre Einträge stehen in [`Eisscholle::nav`].
    fn nav_model(&self) -> Option<&nav_bar::Model> {
        Some(&self.nav)
    }

    fn on_nav_select(&mut self, id: nav_bar::Id) -> Task<Self::Message> {
        match self.nav.data::<Seite>(id).copied() {
            Some(seite) => self.update(Nachricht::SeiteWaehlen(seite)),
            None => Task::none(),
        }
    }

    /// Links in der Kopfleiste: das Logo.
    fn header_start(&self) -> Vec<Element<'_, Self::Message>> {
        vec![symbole::logo(24).into()]
    }

    /// Rechts in der Kopfleiste: „Über Eisscholle".
    fn header_end(&self) -> Vec<Element<'_, Self::Message>> {
        vec![
            button::icon(widget::icon::from_name("help-about-symbolic"))
                .on_press(Nachricht::UeberUmschalten)
                .into(),
        ]
    }

    /// Der Kontextbereich am rechten Rand zeigt „Über Eisscholle" (libcosmic
    /// blendet ihn nur ein, solange er per [`Nachricht::UeberUmschalten`] offen ist).
    fn context_drawer(&self) -> widget::ContextDrawer<'_, Self::Message> {
        widget::context_drawer(
            widget::about(&self.ueber, |url| Nachricht::LinkOeffnen(url.to_string())),
            Nachricht::UeberUmschalten,
        )
        .title("Über Eisscholle")
    }

    /// Verarbeitet eine Nachricht und liefert ggf. eine Folgeaufgabe.
    fn update(&mut self, nachricht: Self::Message) -> Task<Self::Message> {
        match nachricht {
            Nachricht::SeiteWaehlen(seite) => {
                self.seite_zeigen(seite);
                // Beim Wechsel auf die Übersicht den Stand frisch holen.
                if seite == Seite::Uebersicht {
                    app_aufgabe(uebersicht::Zustand::laden().map(Nachricht::Uebersicht))
                } else {
                    Task::none()
                }
            }
            Nachricht::Uebersicht(uebersicht::Nachricht::ZurEinrichtung) => {
                self.seite_zeigen(Seite::Einstellungen);
                Task::none()
            }
            Nachricht::Problemreport(n) => {
                app_aufgabe(self.problemreport.update(n).map(Nachricht::Problemreport))
            }
            Nachricht::Wiederherstellen(n) => app_aufgabe(
                self.wiederherstellen
                    .update(n)
                    .map(Nachricht::Wiederherstellen),
            ),
            Nachricht::Uebersicht(n) => {
                app_aufgabe(self.uebersicht.update(n).map(Nachricht::Uebersicht))
            }
            Nachricht::Zeitleiste(n) => {
                app_aufgabe(self.zeitleiste.update(n).map(Nachricht::Zeitleiste))
            }
            Nachricht::Einrichten(n) => {
                app_aufgabe(self.einrichtung.update(n).map(Nachricht::Einrichten))
            }
            Nachricht::PruefungWiederholen => Self::beim_dienst_pruefen(),
            Nachricht::PaketInstallieren(kennung) => {
                if self.installiert_gerade.is_some() {
                    return Task::none();
                }
                self.installiert_gerade = Some(kennung.clone());
                self.paket_meldung = None;
                app_aufgabe(cosmic::Task::perform(
                    dienst::paket_installieren(kennung),
                    Nachricht::PaketFertig,
                ))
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
            Nachricht::UeberUmschalten => {
                self.toggle_show_context();
                Task::none()
            }
            Nachricht::LinkOeffnen(url) => {
                // xdg-open übergibt an den Standardbrowser; Fehler sind hier nicht schlimm.
                let _ = std::process::Command::new("xdg-open").arg(url).spawn();
                Task::none()
            }
        }
    }

    /// Die aktuelle Seite, mittig, höchstens [`stil::INHALT_BREITE`] breit, mit
    /// Rollbalken. Kopfleiste und Seitenleiste zeichnet libcosmic selbst.
    fn view(&self) -> Element<'_, Self::Message> {
        let abstand = theme::spacing();
        widget::scrollable(
            widget::container(
                widget::container(self.seiteninhalt())
                    .max_width(stil::INHALT_BREITE)
                    .width(Length::Fill),
            )
            .padding([abstand.space_m, abstand.space_l])
            .width(Length::Fill)
            .align_x(Alignment::Center),
        )
        .into()
    }
}

/// Hinweiskasten für einen fehlenden Prüfpunkt, mit Befehl und „Befehl kopieren".
/// `laufend` ist die Kennung des Prüfpunkts, der gerade installiert wird (falls einer).
/// Solange eine Installation läuft, sind die Installieren-Knöpfe gesperrt.
fn hinweiskasten<'a>(ergebnis: &Pruefergebnis, laufend: Option<&str>) -> Element<'a, Nachricht> {
    let befehl = ergebnis.punkt.installationsbefehl;
    let kennung = ergebnis.punkt.kennung;
    let dieses_laeuft = laufend == Some(kennung);

    stil::hinweiskasten(
        stil::spalte()
            .push(
                widget::row::with_capacity(2)
                    .push(symbole::symbol_farbig(
                        symbole::WARNUNG,
                        20,
                        Statusfarbe::Warnung,
                    ))
                    .push(text::heading(format!(
                        "{} fehlt",
                        ergebnis.punkt.anzeigename
                    )))
                    .spacing(theme::spacing().space_xs)
                    .align_y(Alignment::Center),
            )
            .push(text::body(
                "Die Eisscholle kann es über die Paketverwaltung nachinstallieren. Das System \
                 fragt dich dabei nach deinem Passwort.",
            ))
            .push(
                button::suggested(if dieses_laeuft {
                    "Installiere …"
                } else {
                    "Installieren"
                })
                .on_press_maybe(
                    laufend
                        .is_none()
                        .then(|| Nachricht::PaketInstallieren(kennung.to_string())),
                ),
            )
            .push(text::body("Oder selbst im Terminal:"))
            .push(stil::codekasten(befehl))
            .push(
                button::standard("Befehl kopieren")
                    .on_press(Nachricht::BefehlKopieren(befehl.to_string())),
            ),
    )
}

/// Einstiegspunkt: öffnet das Fenster (1120×720, nicht kleiner als 900×600).
fn main() -> cosmic::iced::Result {
    let startwerte = Startwerte {
        datei: zeitleiste::datei_aus_argumenten(std::env::args().skip(1)),
    };
    let einstellungen = Settings::default()
        .size(Size::new(1120.0, 720.0))
        .size_limits(Limits::NONE.min_width(900.0).min_height(600.0));
    cosmic::app::run::<Eisscholle>(einstellungen, startwerte)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ein Klick in der Seitenleiste wechselt die Seite.
    #[test]
    fn seitenwechsel_aendert_die_aktuelle_seite() {
        let (mut app, _) = Eisscholle::neu_mit_datei(Core::default(), None);
        assert_eq!(app.seite, Seite::Uebersicht);
        let _ = app.update(Nachricht::SeiteWaehlen(Seite::Einstellungen));
        assert_eq!(app.seite, Seite::Einstellungen);
        assert_eq!(
            app.nav.active_data::<Seite>(),
            Some(&Seite::Einstellungen),
            "die Seitenleiste zeigt dieselbe Seite"
        );
    }

    /// „Jetzt einrichten" auf der Übersicht springt zu den Einstellungen.
    #[test]
    fn zur_einrichtung_springt_zu_den_einstellungen() {
        let (mut app, _) = Eisscholle::neu_mit_datei(Core::default(), None);
        let _ = app.update(Nachricht::Uebersicht(uebersicht::Nachricht::ZurEinrichtung));
        assert_eq!(app.seite, Seite::Einstellungen);
        assert_eq!(app.nav.active_data::<Seite>(), Some(&Seite::Einstellungen));
    }

    /// Jede Seite steht genau einmal in der Seitenleiste.
    #[test]
    fn seitenleiste_hat_alle_seiten() {
        let (app, _) = Eisscholle::neu_mit_datei(Core::default(), None);
        let seiten: Vec<Seite> = app
            .nav
            .iter()
            .filter_map(|id| app.nav.data::<Seite>(id).copied())
            .collect();
        assert_eq!(seiten, Seite::ALLE);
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
        assert!(
            !Eisscholle::neu_mit_datei(Core::default(), None)
                .0
                .pruefung
                .is_empty()
        );
    }

    /// Mit einer Datei aus Dolphin öffnet die Oberfläche gleich die Zeitleiste.
    #[test]
    fn startdatei_oeffnet_die_zeitleiste() {
        let (app, _) = Eisscholle::neu_mit_datei(Core::default(), Some("/home/a/b.txt".into()));
        assert_eq!(app.seite, Seite::Zeitleiste);
        assert_eq!(
            app.zeitleiste.datei.as_deref(),
            Some(std::path::Path::new("/home/a/b.txt"))
        );
        let (ohne, _) = Eisscholle::neu_mit_datei(Core::default(), None);
        assert_eq!(ohne.seite, Seite::Uebersicht);
    }
}
