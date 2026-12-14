// SPDX-License-Identifier: GPL-3.0-or-later
//! Ablage der Repository-Passwörter im Schlüsselbund des Nutzers.
//!
//! Nutzt die Secret-Service-Schnittstelle von freedesktop.org. In Plasma
//! beantwortet sie KWallet, unter GNOME der GNOME-Schlüsselbund; wir müssen uns
//! darum nicht kümmern. Das Passwort liegt also nie in einer Datei der Eisscholle.
//!
//! Ein Eintrag wird über zwei Merkmale gefunden: `anwendung = eisscholle` und
//! `repository = <UUID des Datenträgers>`. So passt jeder Sicherungsdatenträger
//! zu genau einem Passwort, egal an welchem Anschluss er steckt.

use std::collections::HashMap;

/// Merkmale, unter denen der Eintrag eines Datenträgers abgelegt ist.
fn merkmale(uuid: &str) -> HashMap<&'static str, String> {
    HashMap::from([
        ("anwendung", "eisscholle".to_string()),
        ("repository", uuid.to_string()),
    ])
}

/// Speichert das Passwort des Repositories zu `uuid`. Ein vorhandener Eintrag
/// wird ersetzt.
pub fn speichern(uuid: &str, passwort: &str) -> Result<(), String> {
    zbus::block_on(async {
        let bund = oo7::Keyring::new()
            .await
            .map_err(|e| format!("Schlüsselbund nicht erreichbar: {e}"))?;
        bund.create_item(
            &format!("Eisscholle: Sicherung {uuid}"),
            &merkmale(uuid),
            passwort.as_bytes(),
            true,
        )
        .await
        .map_err(|e| format!("Passwort konnte nicht gespeichert werden: {e}"))?;
        Ok(())
    })
}

/// Liest das Passwort des Repositories zu `uuid`; `None`, wenn keines abgelegt ist.
pub fn lesen(uuid: &str) -> Result<Option<String>, String> {
    zbus::block_on(async {
        let bund = oo7::Keyring::new()
            .await
            .map_err(|e| format!("Schlüsselbund nicht erreichbar: {e}"))?;
        let treffer = bund
            .search_items(&merkmale(uuid))
            .await
            .map_err(|e| format!("Suche im Schlüsselbund fehlgeschlagen: {e}"))?;
        let Some(eintrag) = treffer.first() else {
            return Ok(None);
        };
        let geheimnis = eintrag
            .secret()
            .await
            .map_err(|e| format!("Passwort nicht lesbar: {e}"))?;
        Ok(Some(
            String::from_utf8_lossy(geheimnis.as_bytes()).into_owned(),
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Die Merkmale enthalten Anwendung und UUID, sonst nichts.
    #[test]
    fn merkmale_sind_anwendung_und_uuid() {
        let m = merkmale("1234-ABCD");
        assert_eq!(m.len(), 2);
        assert_eq!(m["repository"], "1234-ABCD");
    }

    /// Ende-zu-Ende gegen einen echten Secret-Service im Benutzer-Bus.
    /// Nur auf Anforderung (`--ignored`, z. B. unter gnome-keyring).
    #[test]
    #[ignore = "braucht einen Secret-Service (KWallet oder gnome-keyring) im Benutzer-Bus"]
    fn kreislauf_gegen_echten_schluesselbund() {
        let uuid = format!("test-{}", std::process::id());
        assert_eq!(lesen(&uuid).unwrap(), None);
        speichern(&uuid, "geheim-1").unwrap();
        assert_eq!(lesen(&uuid).unwrap().as_deref(), Some("geheim-1"));
        speichern(&uuid, "geheim-2").unwrap();
        assert_eq!(lesen(&uuid).unwrap().as_deref(), Some("geheim-2"));
    }
}
