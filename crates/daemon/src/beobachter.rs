// SPDX-License-Identifier: GPL-3.0-or-later
//! Beobachtet, ob ein neuer Datenträger eingesteckt wird, und fragt dann
//! „Als Sicherung verwenden?" (Desktop-Benachrichtigung).
//!
//! **Warum Nachfragen statt Machen?** Nichts geschieht ohne Zustimmung: Die
//! Eisscholle richtet nie von selbst eine Sicherung auf einer fremden Platte ein.
//! Die Benachrichtigung bietet „Einrichten", „Nicht jetzt" und „Nie fragen".
//! „Einrichten" öffnet die Oberfläche, denn dort wird der Wiederherstellungsschlüssel
//! gezeigt (das kann eine Benachrichtigung nicht).
//!
//! **Technik:** Der Dienst schaut alle paar Sekunden bei udisks2 nach. Das ist
//! genügsam (eine kleine Abfrage) und robuster als auf Signale zu warten, die je
//! nach Desktop-Version verschieden ankommen.

use std::collections::{HashMap, HashSet};
use std::process::Command;
use std::thread;
use std::time::Duration;

use eisscholle_core::datentraeger::Datentraeger;
use eisscholle_core::einstellungen::{self, Einstellungen};
use zbus::blocking::Connection;
use zbus::proxy;
use zbus::zvariant::Value;

use crate::einmal;
use crate::udisks;

/// Pause zwischen zwei Nachschauen.
const TAKT: Duration = Duration::from_secs(5);

/// Gegenstück zum Benachrichtigungsdienst des Desktops (freedesktop.org).
#[proxy(
    interface = "org.freedesktop.Notifications",
    default_service = "org.freedesktop.Notifications",
    default_path = "/org/freedesktop/Notifications",
    gen_async = false
)]
trait Benachrichtigungen {
    /// Zeigt eine Benachrichtigung; Rückgabe ist ihre Nummer.
    // Die Argumentliste schreibt die freedesktop-Spezifikation fest vor.
    #[allow(clippy::too_many_arguments)]
    fn notify(
        &self,
        app_name: &str,
        replaces_id: u32,
        app_icon: &str,
        summary: &str,
        body: &str,
        actions: &[&str],
        hints: HashMap<&str, Value<'_>>,
        expire_timeout: i32,
    ) -> zbus::Result<u32>;

    /// Wird gesendet, wenn der Nutzer eine Schaltfläche anklickt.
    #[zbus(signal)]
    fn action_invoked(&self, id: u32, action_key: String) -> zbus::Result<()>;
}

/// Liefert die Datenträger, die seit der letzten Nachschau neu eingehängt sind.
///
/// `bekannt` merkt sich, was schon gesehen wurde. Verschwindet ein Datenträger,
/// wird er vergessen, damit erneutes Einstecken wieder zählt. Nur **eingehängte**
/// Datenträger zählen: So wird der Moment erfasst, in dem Plasma die Platte
/// einhängt, nicht schon das bloße Erscheinen.
pub fn neu_eingehaengt(bekannt: &mut HashSet<String>, jetzt: &[Datentraeger]) -> Vec<Datentraeger> {
    let eingehaengt: Vec<&Datentraeger> = jetzt
        .iter()
        .filter(|d| d.einhaengepunkt.is_some())
        .collect();
    bekannt.retain(|uuid| eingehaengt.iter().any(|d| &d.uuid == uuid));
    eingehaengt
        .into_iter()
        .filter(|d| bekannt.insert(d.uuid.clone()))
        .cloned()
        .collect()
}

/// Zeigt die Frage zu einem neuen Datenträger und wartet auf die Antwort.
///
/// Läuft in einem eigenen Thread, damit das Warten die Nachschau nicht blockiert.
fn frage_stellen(platte: Datentraeger) {
    let Ok(bus) = Connection::session() else {
        return;
    };
    let Ok(proxy) = BenachrichtigungenProxy::new(&bus) else {
        return;
    };
    let text = format!(
        "„{}“ ({}) wurde eingesteckt. Soll die Eisscholle hier deine Sicherungen ablegen?",
        platte.anzeigename(),
        platte.groesse_text()
    );
    // Vor dem Senden auf das Signal abonnieren, sonst könnte eine schnelle
    // Antwort verloren gehen.
    let Ok(antworten) = proxy.receive_action_invoked() else {
        return;
    };
    let Ok(nummer) = proxy.notify(
        "Eisscholle",
        0,
        "drive-removable-media",
        "Als Sicherung verwenden?",
        &text,
        &[
            "einrichten",
            "Einrichten",
            "spaeter",
            "Nicht jetzt",
            "nie",
            "Nie fragen",
        ],
        HashMap::new(),
        30_000,
    ) else {
        return;
    };
    for signal in antworten {
        let Ok(args) = signal.args() else { continue };
        if *args.id() != nummer {
            continue;
        }
        match args.action_key().as_str() {
            "einrichten" => {
                // Die Oberfläche zeigt den Wiederherstellungsschlüssel. Der Starter
                // wählt die passende (KDE unter Plasma, sonst die COSMIC-App).
                let _ = Command::new("eisscholle-start").spawn();
            }
            "nie" => nicht_mehr_fragen(&platte.uuid),
            _ => {}
        }
        return;
    }
}

/// Merkt sich, dass für diesen Datenträger nicht mehr gefragt werden soll.
fn nicht_mehr_fragen(uuid: &str) {
    let Some(pfad) = einstellungen::standard_pfad() else {
        return;
    };
    let Ok(mut einst) = einstellungen::laden(&pfad) else {
        return;
    };
    if !einst.nicht_fragen.iter().any(|u| u == uuid) {
        einst.nicht_fragen.push(uuid.to_string());
        let _ = einstellungen::speichern(&pfad, &einst);
    }
}

/// Entscheidet, was bei einem neu eingehängten Datenträger geschieht.
fn neu_behandeln(platte: Datentraeger, einst: &Einstellungen) {
    if einst.ziel_uuid.as_deref() == Some(platte.uuid.as_str()) {
        // Das Sicherungsziel ist zurück: gleich sichern.
        match einmal::einmal_sichern() {
            Ok(m) => eprintln!("eisscholle-daemon: {m}"),
            Err(e) => eprintln!("eisscholle-daemon: Sicherung fehlgeschlagen: {e}"),
        }
    } else if einst.soll_fragen(&platte.uuid) {
        thread::spawn(move || frage_stellen(platte));
    }
}

/// Startet die dauerhafte Nachschau in einem eigenen Thread.
///
/// Was beim Start schon eingesteckt ist, wird nur gemerkt, nicht erfragt:
/// Beim Anmelden soll keine Frage über Platten aufpoppen, die ohnehin dranhängen.
pub fn starten() {
    thread::spawn(|| {
        let mut bekannt = HashSet::new();
        let mut erster_lauf = true;
        loop {
            if let Ok(jetzt) = udisks::datentraeger_lesen() {
                let neue = neu_eingehaengt(&mut bekannt, &jetzt);
                if !erster_lauf {
                    let einst = einstellungen::standard_pfad()
                        .and_then(|p| einstellungen::laden(&p).ok())
                        .unwrap_or_default();
                    for platte in neue {
                        neu_behandeln(platte, &einst);
                    }
                }
                erster_lauf = false;
            }
            thread::sleep(TAKT);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn platte(uuid: &str, punkt: Option<&str>) -> Datentraeger {
        Datentraeger {
            gerat: "/dev/x".into(),
            bezeichnung: String::new(),
            uuid: uuid.into(),
            dateisystem: "ext4".into(),
            einhaengepunkt: punkt.map(PathBuf::from),
            groesse: 1,
        }
    }

    /// Eine neu eingehängte Platte wird genau einmal gemeldet.
    #[test]
    fn neue_platte_wird_einmal_gemeldet() {
        let mut bekannt = HashSet::new();
        let jetzt = [platte("A", Some("/a"))];
        assert_eq!(neu_eingehaengt(&mut bekannt, &jetzt).len(), 1);
        assert!(neu_eingehaengt(&mut bekannt, &jetzt).is_empty());
    }

    /// Nicht eingehängte Platten zählen noch nicht; beim Einhängen dann schon.
    #[test]
    fn erst_das_einhaengen_zaehlt() {
        let mut bekannt = HashSet::new();
        assert!(neu_eingehaengt(&mut bekannt, &[platte("A", None)]).is_empty());
        assert_eq!(
            neu_eingehaengt(&mut bekannt, &[platte("A", Some("/a"))]).len(),
            1
        );
    }

    /// Nach dem Abziehen zählt erneutes Einstecken wieder.
    #[test]
    fn erneutes_einstecken_zaehlt_wieder() {
        let mut bekannt = HashSet::new();
        let da = [platte("A", Some("/a"))];
        assert_eq!(neu_eingehaengt(&mut bekannt, &da).len(), 1);
        assert!(neu_eingehaengt(&mut bekannt, &[]).is_empty());
        assert_eq!(neu_eingehaengt(&mut bekannt, &da).len(), 1);
    }

    /// Ersatz für den Benachrichtigungsdienst des Desktops: nimmt die Nachricht an
    /// und „klickt" kurz darauf auf „Nie fragen".
    struct Attrappe;

    #[zbus::interface(name = "org.freedesktop.Notifications")]
    impl Attrappe {
        #[allow(clippy::too_many_arguments)]
        fn notify(
            &self,
            #[zbus(connection)] verbindung: &zbus::Connection,
            _app: String,
            _ersetzt: u32,
            _symbol: String,
            _titel: String,
            _text: String,
            aktionen: Vec<String>,
            _hinweise: HashMap<String, zbus::zvariant::OwnedValue>,
            _dauer: i32,
        ) -> u32 {
            assert!(
                aktionen.contains(&"nie".to_string()),
                "Schaltflächen fehlen"
            );
            // Das Signal muss von der Verbindung kommen, die den Namen besitzt.
            let bus = verbindung.clone();
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(300));
                let _ = zbus::block_on(bus.emit_signal(
                    None::<&str>,
                    "/org/freedesktop/Notifications",
                    "org.freedesktop.Notifications",
                    "ActionInvoked",
                    &(7u32, "nie"),
                ));
            });
            7
        }
    }

    /// Ende-zu-Ende der Frage: Benachrichtigung kommt an, „Nie fragen" wird gemerkt.
    /// Braucht einen Benutzer-Bus und `XDG_CONFIG_HOME` auf einen Wegwerf-Ordner.
    #[test]
    #[ignore = "braucht dbus-run-session und gesetztes XDG_CONFIG_HOME"]
    fn nie_fragen_wird_gemerkt() {
        let server = zbus::blocking::connection::Builder::session()
            .unwrap()
            .name("org.freedesktop.Notifications")
            .unwrap()
            .serve_at("/org/freedesktop/Notifications", Attrappe)
            .unwrap()
            .build()
            .unwrap();
        frage_stellen(platte("FREMD-1", Some("/m")));
        let pfad = einstellungen::standard_pfad().unwrap();
        let einst = einstellungen::laden(&pfad).unwrap();
        assert_eq!(einst.nicht_fragen, vec!["FREMD-1".to_string()]);
        drop(server);
    }
}
