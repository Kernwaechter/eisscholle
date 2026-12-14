// SPDX-License-Identifier: GPL-3.0-or-later
//! Datenträgererkennung über udisks2 (System-Bus).
//!
//! udisks2 ist der Dienst, den Plasma selbst zum Ein- und Aushängen von USB-Platten
//! benutzt. Wir **lesen** nur, was er über Laufwerke weiß; wir hängen nichts ein
//! und formatieren nichts. Das Einhängen übernimmt wie gewohnt der Desktop.
//!
//! Als Sicherungsziel kommt in Frage, was
//! 1. ein Dateisystem trägt,
//! 2. nicht als Systemdatenträger oder „ignorieren" markiert ist und
//! 3. an einem Wechsellaufwerk hängt (USB oder als „entfernbar" gemeldet).

use std::collections::HashMap;
use std::path::PathBuf;

use eisscholle_core::datentraeger::Datentraeger;
use zbus::zvariant::{OwnedObjectPath, OwnedValue};

/// Schnittstellen-Eigenschaften eines Objekts: Name -> Wert.
type Eigenschaften = HashMap<String, OwnedValue>;
/// Alle Schnittstellen eines Objekts.
type Schnittstellen = HashMap<String, Eigenschaften>;
/// Alle Objekte von udisks2, wie `GetManagedObjects` sie liefert.
pub type Objekte = HashMap<String, Schnittstellen>;

const BLOCK: &str = "org.freedesktop.UDisks2.Block";
const DATEISYSTEM: &str = "org.freedesktop.UDisks2.Filesystem";
const LAUFWERK: &str = "org.freedesktop.UDisks2.Drive";

/// Liest eine Zeichenkette; leer, wenn die Eigenschaft fehlt oder anders typisiert ist.
fn text(e: &Eigenschaften, name: &str) -> String {
    e.get(name)
        .and_then(|v| <&str>::try_from(v).ok())
        .map(str::to_owned)
        .unwrap_or_default()
}

/// Liest einen Wahrheitswert; `false`, wenn er fehlt.
fn wahr(e: &Eigenschaften, name: &str) -> bool {
    e.get(name)
        .and_then(|v| bool::try_from(v).ok())
        .unwrap_or(false)
}

/// Liest ein Byte-Feld, das C-artig mit 0 endet (so liefert udisks Pfade), als Text.
fn bytes_text(wert: &OwnedValue) -> Option<String> {
    let bytes = Vec::<u8>::try_from(wert.try_clone().ok()?).ok()?;
    let ende = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    Some(String::from_utf8_lossy(&bytes[..ende]).into_owned())
}

/// Erster Einhängepunkt aus der Liste `MountPoints` (Feld von Byte-Feldern).
fn erster_einhaengepunkt(e: &Eigenschaften) -> Option<PathBuf> {
    let liste = Vec::<Vec<u8>>::try_from(e.get("MountPoints")?.try_clone().ok()?).ok()?;
    let erster = liste.first()?;
    let ende = erster.iter().position(|&b| b == 0).unwrap_or(erster.len());
    let pfad = String::from_utf8_lossy(&erster[..ende]).into_owned();
    (!pfad.is_empty()).then(|| PathBuf::from(pfad))
}

/// Wählt aus allen udisks-Objekten die als Sicherungsziel geeigneten Datenträger.
///
/// Als eigene Funktion ohne Bus-Zugriff, damit sie mit nachgebauten Objekten
/// getestet werden kann.
pub fn kandidaten_aus(objekte: &Objekte) -> Vec<Datentraeger> {
    let mut gefunden = Vec::new();
    for schnittstellen in objekte.values() {
        let (Some(block), Some(dateisystem)) =
            (schnittstellen.get(BLOCK), schnittstellen.get(DATEISYSTEM))
        else {
            continue;
        };
        if wahr(block, "HintSystem") || wahr(block, "HintIgnore") {
            continue;
        }
        // Zum Block gehört ein Laufwerk (Pfad in `Drive`); dessen Eigenschaften
        // entscheiden, ob es ein Wechsellaufwerk ist.
        let laufwerk_pfad = block
            .get("Drive")
            .and_then(|v| OwnedObjectPath::try_from(v.try_clone().ok()?).ok())
            .map(|p| p.to_string());
        let wechsel = laufwerk_pfad
            .as_deref()
            .and_then(|p| objekte.get(p))
            .and_then(|s| s.get(LAUFWERK))
            .is_some_and(|l| wahr(l, "Removable") || text(l, "ConnectionBus") == "usb");
        if !wechsel {
            continue;
        }
        let Some(gerat) = block.get("Device").and_then(bytes_text) else {
            continue;
        };
        let groesse = block
            .get("Size")
            .and_then(|v| u64::try_from(v).ok())
            .unwrap_or(0);
        gefunden.push(Datentraeger {
            gerat,
            bezeichnung: text(block, "IdLabel"),
            uuid: text(block, "IdUUID"),
            dateisystem: text(block, "IdType"),
            einhaengepunkt: erster_einhaengepunkt(dateisystem),
            groesse,
        });
    }
    // Stabile Reihenfolge, damit die Anzeige nicht springt.
    gefunden.sort_by(|a, b| a.gerat.cmp(&b.gerat));
    gefunden
}

/// Fragt udisks2 über den System-Bus und liefert die geeigneten Datenträger.
pub fn datentraeger_lesen() -> zbus::Result<Vec<Datentraeger>> {
    let verbindung = zbus::blocking::Connection::system()?;
    let proxy = zbus::blocking::fdo::ObjectManagerProxy::builder(&verbindung)
        .destination("org.freedesktop.UDisks2")?
        .path("/org/freedesktop/UDisks2")?
        .build()?;
    let roh = proxy.get_managed_objects()?;
    // In eine einfache Struktur umbauen, die nicht an zbus-Pfadtypen hängt.
    let objekte: Objekte = roh
        .into_iter()
        .map(|(pfad, schnittstellen)| {
            let s = schnittstellen
                .into_iter()
                .map(|(name, eig)| (name.to_string(), eig))
                .collect();
            (pfad.to_string(), s)
        })
        .collect();
    Ok(kandidaten_aus(&objekte))
}

#[cfg(test)]
mod tests {
    use super::*;
    use zbus::zvariant::{ObjectPath, Value};

    /// Baut einen OwnedValue aus einem beliebigen Value.
    fn ov(v: impl Into<Value<'static>>) -> OwnedValue {
        OwnedValue::try_from(v.into()).unwrap()
    }

    /// Nachgebautes Objektpaar (Block mit Dateisystem + Laufwerk) wie bei udisks2.
    fn objekte(system: bool, removable: bool, bus: &str) -> Objekte {
        let mut block = Eigenschaften::new();
        block.insert("Device".into(), ov(b"/dev/sdb1\0".to_vec()));
        block.insert("IdLabel".into(), ov("Sicherung"));
        block.insert("IdUUID".into(), ov("1234-ABCD"));
        block.insert("IdType".into(), ov("ext4"));
        block.insert("Size".into(), ov(2_000_398_934_016u64));
        block.insert("HintSystem".into(), ov(system));
        block.insert(
            "Drive".into(),
            ov(ObjectPath::try_from("/org/freedesktop/UDisks2/drives/X").unwrap()),
        );
        let mut fs = Eigenschaften::new();
        fs.insert(
            "MountPoints".into(),
            ov(vec![b"/run/media/v/Sicherung\0".to_vec()]),
        );
        let mut drive = Eigenschaften::new();
        drive.insert("Removable".into(), ov(removable));
        drive.insert("ConnectionBus".into(), ov(bus.to_string()));

        let mut o = Objekte::new();
        o.insert(
            "/org/freedesktop/UDisks2/block_devices/sdb1".into(),
            Schnittstellen::from([(BLOCK.into(), block), (DATEISYSTEM.into(), fs)]),
        );
        o.insert(
            "/org/freedesktop/UDisks2/drives/X".into(),
            Schnittstellen::from([(LAUFWERK.into(), drive)]),
        );
        o
    }

    /// Eine USB-Platte mit Dateisystem wird erkannt, samt Einhängepunkt.
    #[test]
    fn usb_platte_wird_erkannt() {
        let k = kandidaten_aus(&objekte(false, true, "usb"));
        assert_eq!(k.len(), 1);
        assert_eq!(k[0].gerat, "/dev/sdb1");
        assert_eq!(k[0].bezeichnung, "Sicherung");
        assert_eq!(
            k[0].einhaengepunkt,
            Some(PathBuf::from("/run/media/v/Sicherung"))
        );
    }

    /// Systemdatenträger (z. B. die interne SSD) werden nie angeboten.
    #[test]
    fn systemdatentraeger_wird_ignoriert() {
        assert!(kandidaten_aus(&objekte(true, true, "usb")).is_empty());
    }

    /// Eine fest eingebaute interne Platte (nicht entfernbar, kein USB) fällt raus.
    #[test]
    fn interne_platte_wird_ignoriert() {
        assert!(kandidaten_aus(&objekte(false, false, "sata")).is_empty());
    }

    /// Ein USB-Bus genügt, auch wenn das Laufwerk nicht als „entfernbar" meldet
    /// (typisch bei externen Festplatten).
    #[test]
    fn usb_bus_genuegt_auch_ohne_removable() {
        assert_eq!(kandidaten_aus(&objekte(false, false, "usb")).len(), 1);
    }
}
