// SPDX-License-Identifier: GPL-3.0-or-later
//! Formatierungs- und JSON-Helfer für die QML-Oberfläche.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use eisscholle_core::datentraeger::Datentraeger;
use eisscholle_core::problemreport::Bereich;
use eisscholle_core::pruefung::{Pruefergebnis, Pruefstatus};
use eisscholle_core::sicherung::Dateiversion;

/// Wandelt `2026-12-06T10:15:00.1+01:00` in `06.12.2026 10:15`.
pub fn zeit_deutsch(zeit: &str) -> String {
    let (Some(datum), Some(uhr)) = (zeit.get(..10), zeit.get(11..16)) else {
        return zeit.to_string();
    };
    let teile: Vec<&str> = datum.split('-').collect();
    match teile.as_slice() {
        [j, m, t] if zeit.as_bytes().get(10) == Some(&b'T') => format!("{t}.{m}.{j} {uhr}"),
        _ => zeit.to_string(),
    }
}

/// Größe lesbar (dezimal: B, KB, MB, GB).
pub fn groesse_text(bytes: u64) -> String {
    const EINHEITEN: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut wert = bytes as f64;
    let mut stufe = 0;
    while wert >= 1000.0 && stufe < EINHEITEN.len() - 1 {
        wert /= 1000.0;
        stufe += 1;
    }
    if stufe == 0 {
        format!("{bytes} B")
    } else {
        format!("{wert:.1} {}", EINHEITEN[stufe])
    }
}

/// Liest `--datei <Pfad>` oder `--datei=<Pfad>` aus den Startargumenten.
pub fn datei_aus_argumenten(args: impl IntoIterator<Item = String>) -> Option<PathBuf> {
    let mut args = args.into_iter();
    while let Some(a) = args.next() {
        let wert = if a == "--datei" {
            args.next()
        } else {
            a.strip_prefix("--datei=").map(str::to_string)
        };
        if let Some(w) = wert.filter(|w| !w.is_empty()) {
            let p = PathBuf::from(&w);
            return Some(if p.is_absolute() {
                p
            } else {
                std::env::current_dir().map_or(p.clone(), |cwd| cwd.join(&p))
            });
        }
    }
    None
}

/// Vorschlag für den Wiederherstellungsordner: `~/Wiederhergestellt-<Datum>`.
pub fn vorschlag_ordner(home: &str, datum: &str) -> String {
    format!("{}/Wiederhergestellt-{datum}", home.trim_end_matches('/'))
}

/// Installationsbefehl für gesicherte Programme.
pub fn installationsbefehl(liste: &Path) -> String {
    format!("sudo apt install $(cat '{}')", liste.display())
}

/// Pfad der Programmliste im wiederhergestellten Zuhause.
pub fn programmliste_in(zuhause: &Path) -> PathBuf {
    zuhause.join(".local/share/eisscholle/programme.txt")
}

/// Dateiname für den lokalen Problembericht.
pub fn report_dateiname(datum: &str) -> String {
    format!("Eisscholle-Problembericht-{datum}.md")
}

/// Maskiert einen String sicher für JSON-Literale.
pub fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Serialisiert Systemprüfungsergebnisse als JSON-Array für QML.
pub fn pruefung_zu_json(ergebnisse: &[Pruefergebnis]) -> String {
    let items: Vec<String> = ergebnisse
        .iter()
        .map(|e| {
            let ok = e.status == Pruefstatus::InOrdnung;
            let pfad = e
                .gefunden
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_default();
            format!(
                "{{\"kennung\":{},\"name\":{},\"ok\":{},\"pfad\":{},\"befehl\":{},\"paket\":{}}}",
                json_str(e.punkt.kennung),
                json_str(e.punkt.anzeigename),
                ok,
                json_str(&pfad),
                json_str(e.punkt.installationsbefehl),
                json_str(e.punkt.paket),
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

/// Serialisiert Datenträger als JSON-Array für QML.
pub fn datentraeger_zu_json(platten: &[Datentraeger]) -> String {
    let items: Vec<String> = platten
        .iter()
        .map(|d| {
            let mount = d
                .einhaengepunkt
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_default();
            format!(
                "{{\"name\":{},\"gerat\":{},\"uuid\":{},\"dateisystem\":{},\"einhaengepunkt\":{},\"groesse\":{}}}",
                json_str(d.anzeigename()),
                json_str(&d.gerat),
                json_str(&d.uuid),
                json_str(&d.dateisystem),
                json_str(&mount),
                json_str(&d.groesse_text()),
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

/// Serialisiert Dateiversionen als JSON-Array für QML.
pub fn versionen_zu_json(fassungen: &[Dateiversion]) -> String {
    let items: Vec<String> = fassungen
        .iter()
        .map(|v| {
            format!(
                "{{\"id\":{},\"sicherungszeit\":{},\"aenderungszeit\":{},\"groesse\":{}}}",
                json_str(&v.snapshot_id),
                json_str(&zeit_deutsch(&v.snapshot_zeit)),
                json_str(&zeit_deutsch(&v.mtime)),
                json_str(&groesse_text(v.groesse)),
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

/// Serialisiert Problembericht-Bereiche als JSON-Array für QML.
pub fn bereiche_zu_json() -> String {
    let items: Vec<String> = Bereich::ALLE
        .iter()
        .enumerate()
        .map(|(idx, b)| {
            // Protokoll standardmäßig abgewählt (wie in gui-cosmic).
            let standard = !matches!(b, Bereich::Protokoll);
            format!(
                "{{\"index\":{},\"titel\":{},\"beschreibung\":{},\"standard\":{}}}",
                idx,
                json_str(b.titel()),
                json_str(b.beschreibung()),
                standard,
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zeit_deutsch_formatiert_rfc3339() {
        assert_eq!(
            zeit_deutsch("2026-12-06T10:15:00.1+01:00"),
            "06.12.2026 10:15"
        );
        assert_eq!(zeit_deutsch("ungueltig"), "ungueltig");
    }

    #[test]
    fn groesse_text_skaliert_dezimal() {
        assert_eq!(groesse_text(512), "512 B");
        assert_eq!(groesse_text(2_500_000), "2.5 MB");
    }

    #[test]
    fn datei_arg_wird_erkannt() {
        let p = datei_aus_argumenten(["--datei".into(), "/tmp/test.txt".into()]);
        assert_eq!(p, Some(PathBuf::from("/tmp/test.txt")));
    }

    #[test]
    fn json_str_escaped_sonderzeichen() {
        assert_eq!(json_str("a\"b\\c\nd"), "\"a\\\"b\\\\c\\nd\"");
    }
}
