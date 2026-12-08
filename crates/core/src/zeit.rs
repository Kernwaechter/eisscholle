// SPDX-License-Identifier: GPL-3.0-or-later
//! Kleine Zeithelfer ohne Zusatzbibliothek.

/// Heutiges Datum als `JJJJ-MM-TT` (aus der Systemzeit, ohne Zusatzbibliothek).
pub fn heute() -> String {
    // Tage seit 1970-01-01 in ein Datum umrechnen (Algorithmus von Howard Hinnant).
    let tage = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() / 86_400) as i64;
    let z = tage + 719_468;
    let era = z.div_euclid(146_097);
    let tag_der_era = z.rem_euclid(146_097);
    let jahr_der_era =
        (tag_der_era - tag_der_era / 1460 + tag_der_era / 36_524 - tag_der_era / 146_096) / 365;
    let tag_im_jahr = tag_der_era - (365 * jahr_der_era + jahr_der_era / 4 - jahr_der_era / 100);
    let mp = (5 * tag_im_jahr + 2) / 153;
    let tag = tag_im_jahr - (153 * mp + 2) / 5 + 1;
    let monat = if mp < 10 { mp + 3 } else { mp - 9 };
    let jahr = jahr_der_era + era * 400 + i64::from(monat <= 2);
    format!("{jahr:04}-{monat:02}-{tag:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Das Datum hat die Form JJJJ-MM-TT.
    #[test]
    fn datum_hat_form() {
        let d = heute();
        assert_eq!(d.len(), 10);
        assert!(d.starts_with("20"), "{d}");
        assert_eq!(&d[4..5], "-");
        assert_eq!(&d[7..8], "-");
    }
}
