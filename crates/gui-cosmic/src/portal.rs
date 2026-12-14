// SPDX-License-Identifier: GPL-3.0-or-later
//! Dateiauswahl über das XDG-Desktop-Portal (`org.freedesktop.portal.FileChooser`).
//!
//! **Warum das Portal?** Es zeigt den Dateidialog des Desktops, unter COSMIC also
//! den COSMIC-Dialog (`xdg-desktop-portal-cosmic`), und die Eisscholle braucht
//! keinen eigenen. Unter anderen Desktops kommt deren Dialog.
//!
//! **Warum selbst über zbus statt mit libcosmics `xdg-portal`-Feature?** Jenes
//! bringt `ashpd` mit der tokio-Laufzeit mit, der Dienst nutzt `ashpd` (über
//! `oo7`) aber mit async-io; beides zusammen lässt sich im Workspace nicht bauen.
//! Der Aufruf selbst ist klein: Anfrage stellen, auf das Signal `Response` warten.

use std::collections::HashMap;
use std::path::PathBuf;

use cosmic::iced::futures::StreamExt;
use zbus::Connection;
use zbus::zvariant::{OwnedValue, Value};

/// Dienstname und Pfad des Portals.
const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PFAD: &str = "/org/freedesktop/portal/desktop";

/// Öffnet den Dialog „Datei öffnen" und liefert die gewählte Datei.
///
/// `Ok(None)` heißt: abgebrochen. Fehler sind lesbare Sätze.
pub async fn datei_oeffnen(titel: &str) -> Result<Option<PathBuf>, String> {
    let verbindung = Connection::session()
        .await
        .map_err(|e| format!("Kein Benutzer-Bus: {e}"))?;

    // Den Pfad der Anfrage vorher berechnen und das Antwortsignal abonnieren,
    // bevor die Anfrage gestellt wird; sonst kann die Antwort verloren gehen.
    let marke = format!("eisscholle{}", std::process::id());
    let absender = verbindung
        .unique_name()
        .map(|n| n.as_str().to_string())
        .unwrap_or_default();
    let anfrage_pfad = anfrage_pfad(&absender, &marke);
    let anfrage = zbus::Proxy::new(
        &verbindung,
        PORTAL,
        anfrage_pfad.as_str(),
        "org.freedesktop.portal.Request",
    )
    .await
    .map_err(|e| format!("Dateidialog nicht erreichbar: {e}"))?;
    let mut antworten = anfrage
        .receive_signal("Response")
        .await
        .map_err(|e| format!("Dateidialog nicht erreichbar: {e}"))?;

    let mut optionen: HashMap<&str, Value<'_>> = HashMap::new();
    optionen.insert("handle_token", Value::from(marke.as_str()));
    optionen.insert("modal", Value::from(true));
    verbindung
        .call_method(
            Some(PORTAL),
            PORTAL_PFAD,
            Some("org.freedesktop.portal.FileChooser"),
            "OpenFile",
            &("", titel, optionen),
        )
        .await
        .map_err(|e| format!("Der Dateidialog ließ sich nicht öffnen: {e}"))?;

    let antwort = antworten
        .next()
        .await
        .ok_or("Der Dateidialog hat nicht geantwortet.")?;
    let (code, ergebnis): (u32, HashMap<String, OwnedValue>) = antwort
        .body()
        .deserialize()
        .map_err(|e| format!("Unerwartete Antwort des Dateidialogs: {e}"))?;
    match code {
        0 => {}
        1 => return Ok(None),
        _ => return Err("Der Dateidialog wurde unerwartet beendet.".into()),
    }
    let uris: Vec<String> = ergebnis
        .get("uris")
        .and_then(|v| v.try_clone().ok())
        .and_then(|v| Vec::<String>::try_from(v).ok())
        .unwrap_or_default();
    let erste = uris.first().ok_or("Es wurde keine Datei gewählt.")?;
    datei_uri_in_pfad(erste)
        .map(Some)
        .ok_or_else(|| "Die gewählte Datei liegt nicht auf diesem Rechner.".to_string())
}

/// Pfad des Request-Objekts laut Portal-Spezifikation:
/// `/org/freedesktop/portal/desktop/request/<Absender>/<Marke>`, wobei aus dem
/// Absender (`:1.42`) der Doppelpunkt entfällt und Punkte zu `_` werden.
pub fn anfrage_pfad(absender: &str, marke: &str) -> String {
    let absender = absender.trim_start_matches(':').replace('.', "_");
    format!("{PORTAL_PFAD}/request/{absender}/{marke}")
}

/// Macht aus `file:///home/a/b%20c.txt` den Pfad `/home/a/b c.txt`.
///
/// Nur lokale Dateien (`file://` ohne oder mit `localhost` als Rechner) zählen.
pub fn datei_uri_in_pfad(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    if !rest.starts_with('/') {
        return None;
    }
    let bytes = rest.as_bytes();
    let mut roh = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = std::str::from_utf8(bytes.get(i + 1..i + 3)?).ok()?;
            roh.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            roh.push(bytes[i]);
            i += 1;
        }
    }
    use std::os::unix::ffi::OsStringExt;
    Some(PathBuf::from(std::ffi::OsString::from_vec(roh)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Prozentkodierung wird aufgelöst, fremde Rechner und Schemata abgelehnt.
    #[test]
    fn uri_wird_pfad() {
        assert_eq!(
            datei_uri_in_pfad("file:///home/a/b%20c.txt"),
            Some(PathBuf::from("/home/a/b c.txt"))
        );
        assert_eq!(
            datei_uri_in_pfad("file://localhost/home/%C3%A4.txt"),
            Some(PathBuf::from("/home/ä.txt"))
        );
        assert_eq!(datei_uri_in_pfad("file://anderer/home/x"), None);
        assert_eq!(datei_uri_in_pfad("https://x/y"), None);
        assert_eq!(datei_uri_in_pfad("file:///kaputt%2"), None);
    }

    /// Der Anfragepfad folgt der Portal-Spezifikation.
    #[test]
    fn anfragepfad() {
        assert_eq!(
            anfrage_pfad(":1.42", "eisscholle7"),
            "/org/freedesktop/portal/desktop/request/1_42/eisscholle7"
        );
    }
}
