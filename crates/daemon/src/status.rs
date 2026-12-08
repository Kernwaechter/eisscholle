// SPDX-License-Identifier: GPL-3.0-or-later
//! Gesamtstand der Sicherung für die Übersicht der Oberflächen.
//!
//! Die Ermittlung ist von Bus, Platte und restic getrennt ([`ermitteln`]), damit
//! jeder Fall ohne Hardware testbar ist. Es gibt vier Zustände:
//!
//! * `kein_ziel`: Noch nichts eingerichtet.
//! * `nicht_bereit`: Eingerichtet, aber der Datenträger ist nicht eingesteckt oder
//!   nicht eingehängt. Das ist normal und kein Fehler.
//! * `bereit`: Datenträger da; letzte Sicherung und Zahl der Versionen bekannt.
//! * `fehler`: Etwas ging schief; `hinweis` sagt, was.

use std::path::Path;

use eisscholle_core::datentraeger::Datentraeger;
use eisscholle_core::einstellungen::Einstellungen;

/// Der Stand, wie er über D-Bus zur Oberfläche geht.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    /// `kein_ziel`, `nicht_bereit`, `bereit` oder `fehler`.
    pub zustand: &'static str,
    /// Anzeigename des Sicherungsdatenträgers (leer bei `kein_ziel`).
    pub ziel_name: String,
    /// Zeit der letzten Sicherung (RFC 3339); leer, wenn es noch keine gibt.
    pub letzte_zeit: String,
    /// Zahl der Versionen im Repository.
    pub anzahl: u32,
    /// Erklärung bei `fehler`; sonst leer.
    pub hinweis: String,
}

impl Status {
    fn neu(zustand: &'static str) -> Self {
        Self {
            zustand,
            ziel_name: String::new(),
            letzte_zeit: String::new(),
            anzahl: 0,
            hinweis: String::new(),
        }
    }
}

/// Ermittelt den Stand aus Einstellungen und vorhandenen Datenträgern.
///
/// `stand` liefert bei bereitem Ziel (UUID, Einhängepunkt) die Zeit der letzten
/// Version und die Zahl der Versionen; es wird nur dann aufgerufen, wenn der
/// Datenträger wirklich bereit ist.
pub fn ermitteln(
    einst: &Einstellungen,
    kandidaten: &[Datentraeger],
    stand: impl FnOnce(&str, &Path) -> Result<(Option<String>, usize), String>,
) -> Status {
    let Some(uuid) = einst.ziel_uuid.as_deref() else {
        return Status::neu("kein_ziel");
    };
    let platte = kandidaten.iter().find(|d| d.uuid == uuid);
    let ziel_name = platte.map_or_else(
        || "Sicherungsdatenträger".to_string(),
        |d| d.anzeigename().to_string(),
    );
    let Some(punkt) = platte.and_then(|d| d.einhaengepunkt.as_deref()) else {
        return Status {
            ziel_name,
            ..Status::neu("nicht_bereit")
        };
    };
    match stand(uuid, punkt) {
        Ok((zeit, anzahl)) => Status {
            ziel_name,
            letzte_zeit: zeit.unwrap_or_default(),
            anzahl: u32::try_from(anzahl).unwrap_or(u32::MAX),
            ..Status::neu("bereit")
        },
        Err(hinweis) => Status {
            ziel_name,
            hinweis,
            ..Status::neu("fehler")
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn platte(uuid: &str, punkt: Option<&str>) -> Datentraeger {
        Datentraeger {
            gerat: "/dev/sdb1".into(),
            bezeichnung: "Sicherung".into(),
            uuid: uuid.into(),
            dateisystem: "ext4".into(),
            einhaengepunkt: punkt.map(PathBuf::from),
            groesse: 1,
        }
    }

    fn mit_ziel(uuid: &str) -> Einstellungen {
        Einstellungen {
            ziel_uuid: Some(uuid.into()),
            ..Default::default()
        }
    }

    /// Ohne Ziel: `kein_ziel`, ohne den Stand abzufragen.
    #[test]
    fn ohne_ziel() {
        let s = ermitteln(&Einstellungen::default(), &[], |_, _| {
            panic!("darf nicht aufgerufen werden")
        });
        assert_eq!(s.zustand, "kein_ziel");
    }

    /// Ziel nicht da oder nicht eingehängt: `nicht_bereit`, Name bleibt bekannt, wenn die Platte steckt.
    #[test]
    fn nicht_bereit() {
        let s = ermitteln(&mit_ziel("Z"), &[], |_, _| panic!("nein"));
        assert_eq!(s.zustand, "nicht_bereit");
        let s = ermitteln(&mit_ziel("Z"), &[platte("Z", None)], |_, _| panic!("nein"));
        assert_eq!(
            (s.zustand, s.ziel_name.as_str()),
            ("nicht_bereit", "Sicherung")
        );
    }

    /// Bereit: letzte Zeit und Anzahl kommen vom Stand.
    #[test]
    fn bereit() {
        let s = ermitteln(&mit_ziel("Z"), &[platte("Z", Some("/m"))], |u, p| {
            assert_eq!((u, p), ("Z", Path::new("/m")));
            Ok((Some("2026-12-07T10:00:00+01:00".into()), 3))
        });
        assert_eq!((s.zustand, s.anzahl), ("bereit", 3));
        assert!(s.letzte_zeit.starts_with("2026-12-07"));
    }

    /// Fehler beim Lesen des Stands werden als Hinweis durchgereicht.
    #[test]
    fn fehler() {
        let s = ermitteln(&mit_ziel("Z"), &[platte("Z", Some("/m"))], |_, _| {
            Err("kein Schlüssel".into())
        });
        assert_eq!(
            (s.zustand, s.hinweis.as_str()),
            ("fehler", "kein Schlüssel")
        );
    }
}
