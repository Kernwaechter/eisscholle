// SPDX-License-Identifier: GPL-3.0-or-later
//! Beschreibung eines Datenträgers, der als Sicherungsziel in Frage kommt.
//!
//! Der Kern kennt nur diese schlichte Beschreibung. Wie sie entsteht (der Dienst
//! liest sie von udisks2 über D-Bus), ist Sache des Dienstes. So bleibt der Kern
//! ohne D-Bus testbar und die beiden Oberflächen sehen dieselben Daten.

use std::path::PathBuf;

/// Ein eingesteckter, für die Sicherung geeigneter Datenträger.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Datentraeger {
    /// Gerätedatei, z. B. `/dev/sdb1`.
    pub gerat: String,
    /// Name des Datenträgers (Volume-Label); leer, wenn keiner vergeben ist.
    pub bezeichnung: String,
    /// Eindeutige Kennung des Dateisystems. Daran erkennt die Eisscholle den
    /// Datenträger wieder, auch wenn er an einem anderen Anschluss steckt.
    pub uuid: String,
    /// Art des Dateisystems, z. B. `ext4`, `btrfs`, `exfat`.
    pub dateisystem: String,
    /// Wo der Datenträger eingehängt ist; `None`, wenn nicht eingehängt.
    pub einhaengepunkt: Option<PathBuf>,
    /// Größe in Bytes.
    pub groesse: u64,
}

impl Datentraeger {
    /// Name für die Anzeige: Bezeichnung, sonst die Gerätedatei.
    pub fn anzeigename(&self) -> &str {
        if self.bezeichnung.is_empty() {
            &self.gerat
        } else {
            &self.bezeichnung
        }
    }

    /// Größe als lesbarer Text in Gigabyte (Dezimal, wie auf Datenträgern üblich).
    pub fn groesse_text(&self) -> String {
        format!("{:.0} GB", self.groesse as f64 / 1_000_000_000.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn beispiel(bezeichnung: &str) -> Datentraeger {
        Datentraeger {
            gerat: "/dev/sdb1".into(),
            bezeichnung: bezeichnung.into(),
            uuid: "u".into(),
            dateisystem: "ext4".into(),
            einhaengepunkt: None,
            groesse: 2_000_398_934_016,
        }
    }

    /// Ohne Bezeichnung zeigt die Oberfläche die Gerätedatei.
    #[test]
    fn anzeigename_faellt_auf_geraet_zurueck() {
        assert_eq!(beispiel("").anzeigename(), "/dev/sdb1");
        assert_eq!(beispiel("Sicherung").anzeigename(), "Sicherung");
    }

    /// Eine 2-TB-Platte wird als „2000 GB" gezeigt.
    #[test]
    fn groesse_wird_in_gigabyte_gezeigt() {
        assert_eq!(beispiel("").groesse_text(), "2000 GB");
    }
}
