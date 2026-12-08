// SPDX-License-Identifier: GPL-3.0-or-later
//! „Einmal sichern": Was der Zeitplan (systemd-Timer) und das Einstecken des
//! Ziel-Datenträgers auslösen.
//!
//! Die Entscheidung, ob gesichert wird, ist von allem Äußeren getrennt
//! ([`entscheide`]) und damit einfach zu testen. Wichtig ist die Haltung:
//! **Ein nicht eingesteckter Datenträger ist kein Fehler.** Wer die Platte nur
//! gelegentlich anschließt, soll keine roten Fehlermeldungen vom Zeitplan
//! bekommen; die Sicherung wartet dann einfach auf das nächste Mal.

use std::path::{Path, PathBuf};

use eisscholle_core::datentraeger::Datentraeger;
use eisscholle_core::einstellungen::{self, Einstellungen};
use eisscholle_core::pruefung::{finde_programm, suchpfade_aus_umgebung};
use eisscholle_core::sicherung::Restic;

use crate::ablauf::{self, Bund};
use crate::udisks;

/// Ergebnis der Überlegung, ob jetzt gesichert werden kann.
#[derive(Debug, PartialEq, Eq)]
pub enum Entscheidung {
    /// Es ist noch kein Sicherungsziel eingerichtet.
    KeinZiel,
    /// Das Ziel ist nicht eingesteckt oder nicht eingehängt.
    ZielNichtBereit,
    /// Es kann gesichert werden: auf dieses Ziel, eingehängt hier.
    Sichern {
        /// UUID des Ziels (für den Schlüssel im Schlüsselbund).
        uuid: String,
        /// Wo das Ziel eingehängt ist.
        einhaengepunkt: PathBuf,
    },
}

/// Entscheidet anhand der Einstellungen und der gerade vorhandenen Datenträger.
pub fn entscheide(einstellungen: &Einstellungen, kandidaten: &[Datentraeger]) -> Entscheidung {
    let Some(ziel) = einstellungen.ziel_uuid.as_deref() else {
        return Entscheidung::KeinZiel;
    };
    kandidaten
        .iter()
        .find(|d| d.uuid == ziel)
        .and_then(|d| d.einhaengepunkt.clone())
        .map_or(Entscheidung::ZielNichtBereit, |einhaengepunkt| {
            Entscheidung::Sichern {
                uuid: ziel.to_string(),
                einhaengepunkt,
            }
        })
}

/// Sichert das Zuhause auf das eingerichtete Ziel, falls es bereit ist.
///
/// Gibt eine Meldung für das Protokoll zurück. `Err` nur bei echten Problemen
/// (restic fehlt, Schlüssel fehlt, Sicherung schlägt fehl), nicht wenn nur das
/// Ziel nicht eingesteckt ist.
pub fn einmal_sichern() -> Result<String, String> {
    let pfad = einstellungen::standard_pfad().ok_or("Kein Konfigurationsordner (HOME fehlt)")?;
    let einst = einstellungen::laden(&pfad).map_err(|e| e.to_string())?;
    let kandidaten =
        udisks::datentraeger_lesen().map_err(|e| format!("udisks2 nicht erreichbar: {e}"))?;
    match entscheide(&einst, &kandidaten) {
        Entscheidung::KeinZiel => {
            Ok("Noch kein Sicherungsziel eingerichtet, nichts zu tun.".into())
        }
        Entscheidung::ZielNichtBereit => {
            Ok("Sicherungsdatenträger ist nicht eingesteckt, übersprungen.".into())
        }
        Entscheidung::Sichern {
            uuid,
            einhaengepunkt,
        } => {
            let programm = finde_programm("restic", &suchpfade_aus_umgebung())
                .ok_or("restic ist nicht installiert")?;
            let home = std::env::var_os("HOME")
                .map(PathBuf::from)
                .ok_or("HOME fehlt")?;
            let z = ablauf::sichern(
                &Restic::neu(programm),
                &Bund,
                &uuid,
                &einhaengepunkt,
                &[Path::new(&home)],
            )?;
            Ok(format!(
                "Gesichert: Version {} ({} neu, {} geändert).",
                &z.snapshot_id[..z.snapshot_id.len().min(8)],
                z.files_new,
                z.files_changed
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn platte(uuid: &str, punkt: Option<&str>) -> Datentraeger {
        Datentraeger {
            gerat: "/dev/sdb1".into(),
            bezeichnung: String::new(),
            uuid: uuid.into(),
            dateisystem: "ext4".into(),
            einhaengepunkt: punkt.map(PathBuf::from),
            groesse: 1,
        }
    }

    /// Ohne Ziel wird nichts gesichert.
    #[test]
    fn ohne_ziel_kein_sichern() {
        assert_eq!(
            entscheide(&Einstellungen::default(), &[platte("A", Some("/m"))]),
            Entscheidung::KeinZiel
        );
    }

    /// Ziel nicht eingesteckt: kein Fehler, nur „nicht bereit".
    #[test]
    fn nicht_eingestecktes_ziel_ist_nicht_bereit() {
        let e = Einstellungen {
            ziel_uuid: Some("Z".into()),
            ..Default::default()
        };
        assert_eq!(
            entscheide(&e, &[platte("A", Some("/m"))]),
            Entscheidung::ZielNichtBereit
        );
    }

    /// Ziel eingesteckt, aber noch nicht eingehängt: ebenfalls nicht bereit.
    #[test]
    fn nicht_eingehaengtes_ziel_ist_nicht_bereit() {
        let e = Einstellungen {
            ziel_uuid: Some("Z".into()),
            ..Default::default()
        };
        assert_eq!(
            entscheide(&e, &[platte("Z", None)]),
            Entscheidung::ZielNichtBereit
        );
    }

    /// Ziel eingehängt: sichern, auf den richtigen Datenträger unter vielen.
    #[test]
    fn eingehaengtes_ziel_wird_gesichert() {
        let e = Einstellungen {
            ziel_uuid: Some("Z".into()),
            ..Default::default()
        };
        let k = [platte("A", Some("/a")), platte("Z", Some("/z"))];
        assert_eq!(
            entscheide(&e, &k),
            Entscheidung::Sichern {
                uuid: "Z".into(),
                einhaengepunkt: "/z".into()
            }
        );
    }
}
