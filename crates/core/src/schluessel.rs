// SPDX-License-Identifier: GPL-3.0-or-later
//! Wiederherstellungsschlüssel: das Passwort des Sicherungs-Repositories.
//!
//! **Idee:** Beim Einrichten erzeugt die Eisscholle ein langes Zufallspasswort.
//! Es liegt im Schlüsselbund des Nutzers (unter COSMIC der GNOME-Schlüsselbund),
//! damit niemand es tippen muss.
//! Zusätzlich wird es dem Nutzer **einmal** gezeigt, zum Ausdrucken oder
//! Aufschreiben. Wer den Rechner verliert, kommt mit diesem Schlüssel an seine
//! Sicherung auf einem neuen Gerät; ohne ihn ist sie nicht mehr lesbar. Das ist
//! gewollt (Verschlüsselung), und genau deshalb wird er so deutlich gezeigt.
//!
//! Der Zufall kommt vom Betriebssystem (`/dev/urandom`), nicht aus einem eigenen
//! Zufallszahlengenerator.

use std::fs::File;
use std::io::Read;

/// Zeichenvorrat: Base32 ohne die leicht verwechselbaren Zeichen 0/O und 1/I.
/// 32 Zeichen, also genau 5 Bit je Zeichen, daher ohne Verzerrung ziehbar.
const ZEICHEN: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

/// Anzahl der Zeichen: 32 Zeichen × 5 Bit = 160 Bit Zufall.
const LAENGE: usize = 32;

/// Formt rohe Zufallsbytes in einen Schlüssel der Form `XXXX-XXXX-...` (8 Gruppen).
///
/// Als eigene Funktion, damit sie mit festen Bytes testbar ist.
/// Es werden nur die unteren 5 Bit jedes Bytes genutzt; da 32 ein Teiler von 256
/// ist, entsteht keine Verzerrung.
pub fn schluessel_aus_bytes(zufall: &[u8; LAENGE]) -> String {
    let mut text = String::with_capacity(LAENGE + LAENGE / 4 - 1);
    for (i, byte) in zufall.iter().enumerate() {
        if i > 0 && i % 4 == 0 {
            text.push('-');
        }
        text.push(ZEICHEN[(byte & 0x1F) as usize] as char);
    }
    text
}

/// Erzeugt einen neuen Wiederherstellungsschlüssel aus Betriebssystem-Zufall.
pub fn neuer_schluessel() -> std::io::Result<String> {
    let mut zufall = [0u8; LAENGE];
    File::open("/dev/urandom")?.read_exact(&mut zufall)?;
    Ok(schluessel_aus_bytes(&zufall))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Form: 8 Gruppen zu je 4 Zeichen, durch Bindestriche getrennt.
    #[test]
    fn schluessel_hat_acht_gruppen_zu_vier() {
        let s = schluessel_aus_bytes(&[0u8; LAENGE]);
        assert_eq!(s, "AAAA-AAAA-AAAA-AAAA-AAAA-AAAA-AAAA-AAAA");
        assert_eq!(s.split('-').count(), 8);
    }

    /// Verwechselbare Zeichen kommen nie vor, egal welche Bytes hereinkommen.
    #[test]
    fn keine_verwechselbaren_zeichen() {
        let mut alle = [0u8; LAENGE];
        for (i, b) in alle.iter_mut().enumerate() {
            *b = (i as u8).wrapping_mul(37);
        }
        let s = schluessel_aus_bytes(&alle);
        assert!(!s.contains(['0', 'O', '1', 'I']));
    }

    /// Zwei frische Schlüssel unterscheiden sich (160 Bit Zufall).
    #[test]
    fn frische_schluessel_sind_verschieden() {
        assert_ne!(neuer_schluessel().unwrap(), neuer_schluessel().unwrap());
    }
}
